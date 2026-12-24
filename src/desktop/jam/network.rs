//! One authenticated QUIC connection carries an ordered control stream and
//! independent audio streams. Only this process's player uses the HTTP bridge.
use super::{Packet, Track};
use anyhow::{Context, Result, bail, ensure};
use axum::{
    Router,
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use eframe::egui;
use iroh::{
    Endpoint, EndpointAddr, RelayMode, TransportAddr,
    defaults::prod::default_relay_map,
    endpoint::{Connection, RecvStream, SendStream, presets},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::HashMap,
    net::IpAddr,
    path::PathBuf,
    sync::{Arc, RwLock},
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;
use tokio::{
    io::{AsyncReadExt, AsyncSeekExt},
    sync::{Semaphore, mpsc},
    time::timeout,
};
use tokio_util::io::ReaderStream;

const ALPN: &[u8] = b"surco/jam/1";
const MAX_FRAME: usize = 512 * 1024;
const CONNECT: Duration = Duration::from_secs(22);

pub enum Start {
    Host { remote: bool },
    Join(String),
}

pub enum Event<P = Packet> {
    Invite(String),
    Connected { name: String, bridge: String },
    Packet(P, Instant, f64),
    Closed(String),
}

pub type Shares = Arc<RwLock<HashMap<String, PathBuf>>>;

pub struct Network<P = Packet> {
    pub events: mpsc::Receiver<Event<P>>,
    pub shares: Shares,
    outgoing: mpsc::Sender<P>,
}

impl<P: Serialize + DeserializeOwned + Send + 'static> Network<P> {
    pub fn controls(ctx: egui::Context, mode: Start, name: String) -> Self {
        Self::launch(ctx, mode, name, true)
    }
    pub fn send(&self, packet: P) -> bool {
        self.outgoing.try_send(packet).is_ok()
    }
    fn launch(ctx: egui::Context, mode: Start, name: String, controls: bool) -> Self {
        let (tx, events) = mpsc::channel(64);
        let (outgoing, rx) = mpsc::channel(64);
        let shares = Shares::default();
        let signals = Signals { tx, ctx };
        let files = shares.clone();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            if let Ok(rt) = runtime {
                rt.block_on(async {
                    let result = session(mode, name, &signals, rx, files, controls).await;
                    let message = result
                        .err()
                        .map(|error| error.to_string())
                        .unwrap_or_else(|| "La otra persona salió de la Jam.".into());
                    let _ = signals.emit(Event::Closed(message)).await;
                });
            }
        });
        Self {
            events,
            outgoing,
            shares,
        }
    }
}
impl Network {
    pub fn start(ctx: egui::Context, mode: Start, name: String) -> Self {
        Self::launch(ctx, mode, name, false)
    }
    pub fn artwork_worker(&self) -> std::sync::mpsc::SyncSender<String> {
        let (tx, rx) = std::sync::mpsc::sync_channel::<String>(super::CAPACITY);
        let files = self.shares.clone();
        let sender = self.outgoing.clone();
        std::thread::spawn(move || {
            for id in rx {
                if sender.is_closed() {
                    break;
                }
                let path = files.read().unwrap().get(&id).cloned();
                if let Some(path) = path
                    && let Some(rgb) = crate::covers::jam_thumbnail(&path)
                    && files.read().unwrap().contains_key(&id)
                {
                    let data = base64::engine::general_purpose::STANDARD.encode(rgb);
                    if sender.blocking_send(Packet::Artwork(id, data)).is_err() {
                        break;
                    }
                }
            }
        });
        tx
    }
}

struct Signals<P> {
    tx: mpsc::Sender<Event<P>>,
    ctx: egui::Context,
}

impl<P> Signals<P> {
    async fn emit(&self, event: Event<P>) -> Result<()> {
        self.tx
            .send(event)
            .await
            .map_err(|_| anyhow::anyhow!("Sesión cerrada"))?;
        self.ctx.request_repaint();
        Ok(())
    }
}

pub fn random_id() -> Result<String> {
    let mut key = [0_u8; 16];
    getrandom::fill(&mut key)
        .map_err(|_| anyhow::anyhow!("No se pudo generar la clave de la Jam."))?;
    Ok(surco::hex(key))
}

#[derive(Serialize, Deserialize)]
struct Invitation {
    addr: EndpointAddr,
    token: String,
}

fn local_address(addr: IpAddr) -> bool {
    match addr {
        IpAddr::V4(ip) => {
            ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || (ip.octets()[0] == 100 && (64..=127).contains(&ip.octets()[1]))
        }
        IpAddr::V6(ip) => ip.is_unique_local() || ip.is_loopback(),
    }
}

impl Invitation {
    fn encode(&self) -> Result<String> {
        Ok(format!(
            "surco1-{}",
            URL_SAFE_NO_PAD.encode(serde_json::to_vec(self)?)
        ))
    }

    fn parse(code: &str) -> Result<Self> {
        let code = code
            .trim()
            .strip_prefix("surco1-")
            .context("Falta el prefijo de la invitación")?;
        ensure!(code.len() <= 4096, "Invitación demasiado larga");
        let invite: Self = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(code)?)?;
        ensure!(
            invite.token.len() == 32 && !invite.addr.is_empty() && invite.addr.addrs.len() <= 16,
            "Invitación incompleta"
        );
        let relays = default_relay_map();
        for address in &invite.addr.addrs {
            match address {
                TransportAddr::Relay(url) if relays.contains(url) => (),
                TransportAddr::Ip(ip) if local_address(ip.ip()) && ip.port() != 0 => (),
                _ => bail!("Dirección no admitida"),
            }
        }
        Ok(invite)
    }
}

#[derive(Serialize, Deserialize)]
struct Hello {
    name: String,
    token: String,
}

async fn write_frame<T: Serialize>(writer: &mut SendStream, value: &T) -> Result<()> {
    let bytes = serde_json::to_vec(value)?;
    ensure!(bytes.len() <= MAX_FRAME, "Mensaje demasiado grande");
    writer
        .write_all(&(bytes.len() as u32).to_be_bytes())
        .await?;
    writer.write_all(&bytes).await?;
    Ok(())
}

async fn read_frame<T: DeserializeOwned>(reader: &mut RecvStream, limit: usize) -> Result<T> {
    let len = reader.read_u32().await? as usize;
    ensure!(len <= limit, "Mensaje demasiado grande");
    let mut bytes = vec![0; len];
    reader.read_exact(&mut bytes).await?;
    Ok(serde_json::from_slice(&bytes)?)
}

async fn endpoint(remote: bool, alpn: &[u8]) -> Result<Endpoint> {
    let relay = if remote {
        RelayMode::Default
    } else {
        RelayMode::Disabled
    };
    let ep = Endpoint::builder(presets::Minimal)
        .relay_mode(relay)
        .alpns(vec![alpn.to_vec()])
        .bind()
        .await
        .context("No se pudo abrir la conexión de la Jam.")?;
    Ok(ep)
}

type Peer = (Connection, SendStream, RecvStream, String);

async fn host<P>(ep: &Endpoint, remote: bool, name: &str, signals: &Signals<P>) -> Result<Peer> {
    let mut addr = EndpointAddr::new(ep.id());
    if remote {
        timeout(CONNECT,ep.online()).await.context("No hay conexión con la red de retransmisión. Revisa Internet o usa Red local mediante una VPN.")?;
        let relay = ep
            .addr()
            .relay_urls()
            .next()
            .cloned()
            .context("No se encontró un retransmisor para la Jam.")?;
        addr = addr.with_relay_url(relay);
    } else {
        for _ in 0..30 {
            for ip in ep
                .addr()
                .ip_addrs()
                .filter(|ip| local_address(ip.ip()))
                .take(16)
            {
                addr = addr.with_ip_addr(*ip);
            }
            if !addr.is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        ensure!(
            !addr.is_empty(),
            "Conéctate a una red local y vuelve a crear la Jam."
        );
    }
    let invite = Invitation {
        addr,
        token: random_id()?,
    };
    signals.emit(Event::Invite(invite.encode()?)).await?;
    while let Some(incoming) = ep.accept().await {
        let authenticate = async {
            let conn = incoming.await?;
            let (mut tx, mut rx) = conn.accept_bi().await?;
            let hello: Hello = read_frame(&mut rx, 1024).await?;
            ensure!(
                bool::from(hello.token.as_bytes().ct_eq(invite.token.as_bytes())),
                "Invitación no válida"
            );
            super::validate_name(&hello.name)?;
            write_frame(&mut tx, &name).await?;
            Ok::<_, anyhow::Error>((conn, tx, rx, hello.name))
        };
        if let Ok(Ok(peer)) = timeout(Duration::from_secs(7), authenticate).await {
            return Ok(peer);
        }
    }
    bail!("Se cerró la Jam.")
}

async fn join(ep: &Endpoint, invite: Invitation, name: String, alpn: &[u8]) -> Result<Peer> {
    let conn = ep.connect(invite.addr, alpn).await?;
    let (mut tx, mut rx) = conn.open_bi().await?;
    write_frame(
        &mut tx,
        &Hello {
            name,
            token: invite.token,
        },
    )
    .await?;
    let peer: String = read_frame(&mut rx, 1024).await?;
    super::validate_name(&peer)?;
    Ok((conn, tx, rx, peer))
}

async fn session<P: Serialize + DeserializeOwned>(
    mode: Start,
    name: String,
    signals: &Signals<P>,
    mut rx: mpsc::Receiver<P>,
    files: Shares,
    controls: bool,
) -> Result<()> {
    let alpn = if controls {
        b"surco/duo/1" as &[u8]
    } else {
        ALPN
    };
    let establish = async {
        let ep;
        let peer = match mode {
            Start::Host { remote } => {
                ep = endpoint(remote, alpn).await?;
                host(&ep, remote, &name, signals).await?
            }
            Start::Join(code) => {
                let invite = Invitation::parse(&code)
                    .context("La invitación no es válida. Pega el código completo.")?;
                ep = endpoint(invite.addr.relay_urls().next().is_some(), alpn).await?;
                timeout(CONNECT,join(&ep,invite,name,alpn)).await.context("El anfitrión no responde. Comprueba la red y la invitación.")?
                .context("No se pudo entrar. Verifica que la Jam esté abierta y la invitación sea correcta.")?
            }
        };
        Ok::<_, anyhow::Error>((ep, peer))
    };
    let (ep, (connection, mut writer, mut reader, peer)) = tokio::select! {
        result=establish=>result?,
        _=signals.tx.closed()=>return Ok(()),
    };
    ep.set_alpns(vec![]);
    let send = async {
        while let Some(packet) = rx.recv().await {
            write_frame(&mut writer, &packet).await?;
        }
        Ok::<(), anyhow::Error>(())
    };
    let receive = async {
        while let Ok(packet) =
            read_frame(&mut reader, if controls { 96 * 1024 } else { MAX_FRAME }).await
        {
            let latency = connection
                .paths()
                .iter()
                .find(|path| path.is_selected())
                .map_or(0., |path| path.rtt().as_secs_f64() * 0.5);
            signals
                .emit(Event::Packet(packet, Instant::now(), latency))
                .await?;
        }
        Ok::<(), anyhow::Error>(())
    };
    // This separate protocol never starts the file bridge or accepts audio streams.
    if controls {
        signals
            .emit(Event::Connected {
                name: peer,
                bridge: String::new(),
            })
            .await?;
        tokio::select! { _=signals.tx.closed()=>(),_=send=>(),_=receive=>(),_=connection.closed()=>() }
        connection.close(0u32.into(), b"bye");
        ep.close().await;
        return Ok(());
    }
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
    let prefix = random_id()?;
    let bridge = format!("http://{}/{prefix}", listener.local_addr()?);
    let router = Router::new()
        .route(&format!("/{prefix}/{{id}}"), get(stream_audio))
        .with_state(connection.clone());
    signals
        .emit(Event::Connected { name: peer, bridge })
        .await?;
    let serve = async {
        let slots = Arc::new(Semaphore::new(6));
        while let Ok((tx, rx)) = connection.accept_bi().await {
            let permit = slots.clone().acquire_owned().await?;
            let files = files.clone();
            tokio::spawn(async move {
                let _permit = permit;
                let _ = transfer(tx, rx, files).await;
            });
        }
        Ok::<(), anyhow::Error>(())
    };
    tokio::select! {
        _ = signals.tx.closed() => (),
        _ = send => (),
        _ = receive => (),
        _ = serve => (),
        _ = axum::serve(listener,router) => (),
        _ = connection.closed() => (),
    }
    connection.close(0u32.into(), b"bye");
    ep.close().await;
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct RangeRequest {
    id: String,
    range: Option<String>,
}

fn byte_range(header: Option<&str>, size: u64) -> Option<(u64, u64)> {
    if size == 0 {
        return None;
    }
    let Some(range) = header else {
        return Some((0, size - 1));
    };
    let (start, end) = range.strip_prefix("bytes=")?.split_once('-')?;
    if start.is_empty() {
        let suffix: u64 = end.parse().ok()?;
        return (suffix > 0).then_some((size.saturating_sub(suffix), size - 1));
    }
    let start: u64 = start.parse().ok()?;
    let end = if end.is_empty() {
        size - 1
    } else {
        end.parse::<u64>().ok()?.min(size - 1)
    };
    (start <= end).then_some((start, end))
}

async fn transfer(mut writer: SendStream, mut reader: RecvStream, files: Shares) -> Result<()> {
    let request: RangeRequest =
        timeout(Duration::from_secs(6), read_frame(&mut reader, 512)).await??;
    let path = files
        .read()
        .unwrap()
        .get(&request.id)
        .cloned()
        .context("Pista no compartida")?;
    let mut file = tokio::fs::File::open(&path).await?;
    let metadata = file.metadata().await?;
    ensure!(
        metadata.is_file() && path.canonicalize()? == path,
        "Archivo no válido"
    );
    let size = metadata.len();
    writer.write_all(&size.to_be_bytes()).await?;
    if let Some((first, last)) = byte_range(request.range.as_deref(), size) {
        file.seek(std::io::SeekFrom::Start(first)).await?;
        tokio::io::copy(&mut file.take(last - first + 1), &mut writer).await?;
    }
    writer.finish()?;
    Ok(())
}

async fn stream_audio(
    State(conn): State<Connection>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    if !Track::valid_id(&id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let range = headers
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let request = RangeRequest { id, range };
    let open = async {
        let (mut tx, mut rx) = conn.open_bi().await?;
        write_frame(&mut tx, &request).await?;
        tx.finish()?;
        let size = rx.read_u64().await?;
        Ok::<_, anyhow::Error>((rx, size))
    };
    let Ok(Ok((rx, size))) = timeout(Duration::from_secs(12), open).await else {
        return StatusCode::BAD_GATEWAY.into_response();
    };
    let Some((first, last)) = byte_range(request.range.as_deref(), size) else {
        return (
            StatusCode::RANGE_NOT_SATISFIABLE,
            [(header::CONTENT_RANGE, format!("bytes */{size}"))],
        )
            .into_response();
    };
    let len = last - first + 1;
    let body = Body::from_stream(ReaderStream::with_capacity(rx.take(len), 64 * 1024));
    let mut response = Response::builder()
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, len)
        .header(header::CACHE_CONTROL, "no-store")
        .header(header::CONTENT_TYPE, "application/octet-stream");
    if request.range.is_some() {
        response = response.status(StatusCode::PARTIAL_CONTENT).header(
            header::CONTENT_RANGE,
            format!("bytes {first}-{last}/{size}"),
        );
    }
    response.body(body).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges() {
        assert_eq!(byte_range(Some("bytes=100-"), 200), Some((100, 199)));
        assert_eq!(byte_range(Some("bytes=0-123"), 200), Some((0, 123)));
        assert_eq!(byte_range(Some("bytes=-4"), 200), Some((196, 199)));
        assert_eq!(byte_range(Some("bytes=200-"), 200), None);
        assert_eq!(byte_range(Some("bytes=0-0,2-5"), 200), None);
    }

    #[test]
    fn invalid_invitations() {
        for code in ["", "surco1-", "surco1-e30", "https://example.com/"] {
            assert!(Invitation::parse(code).is_err());
        }
    }
}
