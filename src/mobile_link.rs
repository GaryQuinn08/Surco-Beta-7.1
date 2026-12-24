// The QR authenticates the peer and the HTTPS certificate independently.
// Each bidirectional stream carries exactly one TLS connection to Surco.
use anyhow::Result;
use iroh::{
    Endpoint, RelayMode,
    endpoint::{RecvStream, SendStream, presets},
};
use tokio::{
    io::{AsyncWriteExt, copy},
    net::TcpStream,
};

pub const ALPN: &[u8] = b"surco/phone/1";

pub async fn endpoint(host: bool) -> Result<Endpoint> {
    let mut builder = Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Default);
    if host {
        // Termux is a native process without a Java application context.
        #[cfg(target_os = "android")]
        {
            use iroh::dns::{DnsResolver, NameserverConfig};
            let mut dns = DnsResolver::builder();
            if let Ok(prefix) = std::env::var("PREFIX") {
                let config = std::fs::read_to_string(format!("{prefix}/etc/resolv.conf"))
                    .unwrap_or_default();
                for line in config.lines() {
                    let mut words = line.split_whitespace();
                    if words.next() == Some("nameserver") {
                        if let Some(ip) = words.next().and_then(|v| v.parse().ok()) {
                            dns = dns.add_nameserver_config(NameserverConfig::udp(ip));
                        }
                    }
                }
            }
            builder = builder.dns_resolver(dns.build());
        }
        builder = builder.alpns(vec![ALPN.to_vec()]);
        // Persist the same peer identity and rendezvous URL across boots.
        // A changed or damaged key must not silently create a different server.
        if let Some(key) = std::env::var_os("SURCO_LINK_SECRET") {
            let key = key
                .into_string()
                .map_err(|_| anyhow::anyhow!("Identidad no válida"))?;
            builder = builder.secret_key(
                key.parse()
                    .map_err(|_| anyhow::anyhow!("Identidad no válida"))?,
            );
        }
        if let Ok(value) = std::env::var("SURCO_RELAY") {
            let url: iroh::RelayUrl = value.parse()?;
            anyhow::ensure!(
                iroh::defaults::prod::default_relay_map().contains(&url),
                "Enlace desconocido"
            );
            builder = builder.relay_mode(RelayMode::custom([url]));
        }
    }
    Ok(builder.bind().await?)
}

pub async fn transfer(socket: TcpStream, mut tx: SendStream, mut rx: RecvStream) -> Result<()> {
    socket.set_nodelay(true)?;
    let (mut read, mut write) = socket.into_split();
    let up = async {
        copy(&mut read, &mut tx).await?;
        tx.finish()?;
        Ok::<_, anyhow::Error>(())
    };
    let down = async {
        copy(&mut rx, &mut write).await?;
        write.shutdown().await?;
        Ok::<_, anyhow::Error>(())
    };
    tokio::try_join!(up, down)?;
    Ok(())
}
