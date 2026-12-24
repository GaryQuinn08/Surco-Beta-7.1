mod mobile_link;
use anyhow::{Context, Result, ensure};
use mobile_link::{endpoint, transfer};
use std::{
    io::{Read, Write},
    net::Ipv4Addr,
    sync::Arc,
    time::Duration,
};
use subtle::ConstantTimeEq;
use tokio::{net::TcpStream, sync::Semaphore, time::timeout};

#[tokio::main(worker_threads = 2)]
async fn main() -> Result<()> {
    let port: u16 = std::env::args()
        .nth(1)
        .context("Falta el puerto de Surco")?
        .parse()?;
    let key = std::env::var("SURCO_LINK_TOKEN")?;
    ensure!(
        key.len() == 48 && key.bytes().all(|b| b.is_ascii_hexdigit()),
        "Código inválido"
    );
    let key = Arc::new(key);
    // stdin is a private pipe owned by the launcher. Revoke access even if it crashes.
    std::thread::spawn(|| {
        let _ = std::io::stdin().read(&mut [0; 1]);
        std::process::exit(0);
    });
    let ep = endpoint(true).await?;
    timeout(Duration::from_secs(25), ep.online()).await?;
    let relay = ep
        .addr()
        .relay_urls()
        .next()
        .cloned()
        .context("Sin enlace")?;
    println!("{}|{}", ep.id(), relay);
    std::io::stdout().flush()?;
    let peers = Arc::new(Semaphore::new(12));
    let streams = Arc::new(Semaphore::new(32));
    while let Some(incoming) = ep.accept().await {
        let Ok(peer) = peers.clone().try_acquire_owned() else {
            incoming.refuse();
            continue;
        };
        let key = key.clone();
        let streams = streams.clone();
        tokio::spawn(async move {
            let _peer = peer;
            let Ok(Ok(conn)) = timeout(Duration::from_secs(10), incoming).await else {
                return;
            };
            while let Ok(Ok((tx, mut rx))) =
                timeout(Duration::from_secs(90), conn.accept_bi()).await
            {
                let Ok(slot) = streams.clone().try_acquire_owned() else {
                    break;
                };
                let key = key.clone();
                tokio::spawn(async move {
                    let _slot = slot;
                    let mut supplied = [0; 48];
                    if !matches!(
                        timeout(Duration::from_secs(6), rx.read_exact(&mut supplied)).await,
                        Ok(Ok(_))
                    ) || !bool::from(key.as_bytes().ct_eq(&supplied))
                    {
                        return;
                    }
                    if let Ok(socket) = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await {
                        let _ = timeout(Duration::from_secs(7200), transfer(socket, tx, rx)).await;
                    }
                });
            }
        });
    }
    Ok(())
}
