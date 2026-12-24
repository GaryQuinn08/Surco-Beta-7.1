// The official Spotify Soloist process owns login, decoding and the audio sink.
// Only local playback commands and presentation metadata cross this boundary.
mod catalog;
mod output;
mod playback;
mod mirror;
mod room;
mod web;
use super::*;
use egui::{Button, Rect, vec2};
use serde_json::{Value, json};
use std::{
    fs,
    io::ErrorKind,
    net::{Ipv4Addr, TcpStream},
    path::Path,
    process::{Child, Stdio},
    thread,
};
use tungstenite::{Message, client::client_with_config, protocol::WebSocketConfig};
use widgets::{Icon, area, button, hit, icon, play_button, text};
const GREEN: Color32 = Color32::from_rgb(76, 217, 144);
pub(super) const RETURN_URL: &str = web::REDIRECT;
const DASH: &str = "https://developer.spotify.com/dashboard/soloist";

fn home() -> PathBuf {
    platform::home()
}
fn data() -> PathBuf {
    home().join(".local/share/com.surco.beta/soloist")
}
fn cache() -> PathBuf {
    home().join(".cache/surco-beta/soloist")
}
fn executable() -> PathBuf {
    let user = home().join(if cfg!(windows) {".local/lib/surco-beta/soloist.exe"} else {".local/lib/surco-beta/soloist"});
    if user.is_file() {
        user
    } else {
        PathBuf::from(if cfg!(windows) {"soloist.exe"} else {"soloist"})
    }
}
fn available() -> bool {
    let usable = |p: &Path| {
        p.metadata()
            .is_ok_and(|m| m.is_file() && {
                #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; m.permissions().mode() & 0o111 != 0 }
                #[cfg(windows)] { true }
            })
    };
    let bin = executable();
    if bin.is_absolute() {
        return usable(&bin);
    }
    std::env::var_os("PATH")
        .is_some_and(|paths| std::env::split_paths(&paths).any(|p| usable(&p.join(&bin))))
}
#[cfg(not(windows))]
fn install_player() -> bool {
    platform::command("/bin/sh")
        .args(["-c", include_str!("../../linux/instalar-soloist.sh")])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
        && available()
}
#[cfg(windows)]
fn install_player() -> bool {
    platform::command("powershell.exe").args(["-NoProfile","-NonInteractive","-ExecutionPolicy","Bypass","-File"])
        .arg(windows::install().join("scripts/instalar-soloist.ps1"))
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s|s.success()) && available()
}
fn private(path: &Path) -> std::io::Result<()> {
    platform::private_dir(path, true)?;
    if !path.symlink_metadata()?.is_dir() { return Err(ErrorKind::InvalidInput.into()); }
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; fs::set_permissions(path, fs::Permissions::from_mode(0o700))?; }
    Ok(())
}
fn configured() -> bool {
    data().join(".configured").is_file()
}
fn setup() -> bool {
    let root = data();
    if private(&root).is_err() {
        return false;
    }
    // The secret passes directly from the password field to Spotify's stdin.
    #[cfg(not(windows))]
    let Ok(mut dialog)=platform::command("zenity").args(["--entry","--hide-text","--width=460",
        "--title=Surco Beta · Vincular Spotify Premium",
        "--text=Pega la clave de Spotify Soloist. Se guarda únicamente en esta PC mediante la herramienta oficial.",
        "--ok-label=Guardar en esta PC","--cancel-label=Cancelar"])
        .stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else{return false};
    #[cfg(windows)]
    let Ok(mut dialog)=platform::command("powershell.exe").args(["-NoProfile","-STA","-ExecutionPolicy","Bypass","-File"])
        .arg(windows::install().join("scripts/soloist-key.ps1"))
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else {return false};
    let input = dialog.stdout.take().unwrap();
    let ok = platform::command(executable())
        .arg("setup-api-key")
        .arg("--data-dir")
        .arg(&root)
        .stdin(input)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    dialog.wait().is_ok_and(|s| s.success())
        && ok
        && fs::write(root.join(".configured"), b"").is_ok()
}
fn uri(input: &str) -> Option<String> {
    let raw = input.trim();
    let mut parts;
    let (kind, id) = if let Some(rest) = raw.strip_prefix("spotify:") {
        rest.split_once(':')?
    } else {
        let u = url::Url::parse(raw).ok()?;
        if u.scheme() != "https"
            || u.host_str() != Some("open.spotify.com")
            || !u.username().is_empty()
            || u.password().is_some()
            || u.port().is_some()
        {
            return None;
        }
        parts = u.path().trim_matches('/').to_owned();
        if parts.starts_with("intl-") {
            parts = parts.split_once('/')?.1.to_owned();
        }
        parts.split_once('/')?
    };
    if !matches!(kind, "track" | "album" | "playlist" | "episode")
        || id.len() != 22
        || !id.bytes().all(|c| c.is_ascii_alphanumeric())
    {
        return None;
    }
    Some(format!("spotify:{kind}:{id}"))
}
fn label(v: &Value) -> String {
    v.as_str()
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .take(180)
        .collect()
}
#[derive(Clone, Default, Debug)]
struct Item {
    search_artist:String,
    url: String,
    title: String,
    artist: String,
    art: String,
    length: u64,
    artist_ref: Option<(String, String)>,
    album_ref: Option<(String, String)>,
    index: usize,
}
impl Item {
    fn parse(v: &Value) -> Self {
        let d = &v["decorations"];
        let images = d["visual_identity"]["cover"].as_array();
        let art = images
            .and_then(|a| {
                a.iter()
                    .find(|i| i["size"] == "default")
                    .or_else(|| a.first())
            })
            .map(|i| label(&i["url"]))
            .unwrap_or_default();
        let artist = d["creators"]
            .as_array()
            .into_iter()
            .flatten()
            .take(5)
            .map(|c| {
                let c = if c["entity"].is_object() {
                    &c["entity"]
                } else {
                    c
                };
                label(&c["decorations"]["identity"]["name"])
            })
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        Self {
            url: uri(v["uri"].as_str().unwrap_or("")).unwrap_or_default(),
            title: label(&d["identity"]["name"]),
            artist,
            art,
            length: d["playback"]["duration_ms"].as_u64().unwrap_or(0),
            ..Item::default()
        }
    }
}
fn valid_art(url: &str) -> bool {
    let Some((host, path)) = url.strip_prefix("https://").and_then(|u| u.split_once('/')) else {
        return false;
    };
    let Some((kind, id)) = path.split_once('/') else {
        return false;
    };
    if !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return false;
    }
    match host {
        "i.scdn.co" | "image-cdn-ak.spotifycdn.com" | "image-cdn-fa.spotifycdn.com" => {
            kind == "image" && (20..=100).contains(&id.len())
        }
        "mosaic.scdn.co" => matches!(kind, "60" | "64" | "300" | "640") && id.len() == 160,
        _ => false,
    }
}
fn artwork(url: &str) -> Option<egui::ColorImage> {
    artwork_at(url, 192)
}
fn artwork_at(url: &str, size: u32) -> Option<egui::ColorImage> {
    if !valid_art(url) {
        return None;
    }
    let out = platform::command("curl")
        .args([
            "-q",
            "-fsS",
            "--proto",
            "=https",
            "--max-time",
            "6",
            "--max-filesize",
            "1500000",
            url,
        ])
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() || out.stdout.len() > 1500000 {
        return None;
    }
    covers::decode_at(&out.stdout, size)
}
struct Engine {
    output:Option<output::Output>,
    child: Child,
    tx: mpsc::SyncSender<Value>,
    rx: Receiver<Value>,
}
impl Drop for Engine {
    fn drop(&mut self) {
        // Signal only the child we spawned. Preserve Soloist's session across launches.
        if matches!(self.child.try_wait(), Ok(None)) {
            #[cfg(unix)]
            let _ = platform::command("kill")
                .args(["-TERM", &self.child.id().to_string()])
                .status();
            #[cfg(windows)] let _ = self.child.kill();
            for _ in 0..20 {
                if let Ok(Some(_)) = self.child.try_wait() {
                    return;
                }
                thread::sleep(Duration::from_millis(20));
            }
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}
fn bridge(
    root: &Path,
    ctx: &egui::Context,
    commands: mpsc::Receiver<Value>,
    events: mpsc::SyncSender<Value>,
) {
    // Retry while the process creates its runtime port. Never connect off-host.
    let mut attempts = 0;
    let mut held = None;
    loop {
        let port = fs::read_to_string(root.join("ws.port"))
            .ok()
            .and_then(|s| s.trim().parse::<u16>().ok());
        if let Some(port) = port
            && let Ok(stream) = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
        {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
            let options = WebSocketConfig::default()
                .read_buffer_size(8192)
                .write_buffer_size(0)
                .max_frame_size(Some(2 << 20))
                .max_message_size(Some(2 << 20));
            if let Ok((mut ws, _)) =
                client_with_config(format!("ws://127.0.0.1:{port}/"), stream, Some(options))
            {
                attempts = 0;
                let _ = ws
                    .get_mut()
                    .set_read_timeout(Some(Duration::from_millis(220)));
                loop {
                    match held.take().map(Ok).unwrap_or_else(|| commands.try_recv()) {
                        Ok(c) => {
                            if ws.send(Message::Text(c.to_string().into())).is_err() {
                                break;
                            }
                        }
                        Err(mpsc::TryRecvError::Disconnected) => return,
                        Err(mpsc::TryRecvError::Empty) => {}
                    }
                    match ws.read() {
                        Ok(Message::Text(t)) => {
                            if let Ok(event) = serde_json::from_str::<Value>(&t) {
                                if events.send(event).is_err() {
                                    return;
                                }
                                ctx.request_repaint();
                            }
                        }
                        Ok(Message::Close(_)) => break,
                        Ok(_) => {}
                        Err(tungstenite::Error::Io(ref e))
                            if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                        Err(_) => break,
                    }
                }
            }
        }
        attempts += 1;
        if attempts >= 60 {
            let _ = events.send(json!({"type":"offline"}));
            ctx.request_repaint();
            return;
        }
        if held.is_none() {
            match commands.recv_timeout(Duration::from_millis(200)) {
                Ok(command) => held = Some(command),
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
                Err(mpsc::RecvTimeoutError::Timeout) => {},
            }
        } else {
            thread::sleep(Duration::from_millis(200));
        }
    }
}
impl Engine {
    fn new(ctx: &egui::Context) -> std::io::Result<Self> {
        let root = data();
        let tmp = cache();
        private(&root)?;
        private(&tmp)?;
        let output=output::Output::open(&tmp);
        let mut cmd=platform::command(executable());
        if let Some(eq)=&output {cmd.arg("--audio-device").arg(&eq.name);}
        let child = cmd.args([
                "--device-name",
                "Surco Beta",
                "--ws",
                "127.0.0.1:0",
                "--cache-size",
                "100",
                "--initial-volume",
                "18",
            ])
            .arg("--data-dir")
            .arg(&root)
            .arg("--cache-dir")
            .arg(&tmp)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let (tx, commands) = mpsc::sync_channel(16);
        let (events, rx) = mpsc::sync_channel(24);
        let ctx = ctx.clone();
        thread::spawn(move || bridge(&root, &ctx, commands, events));
        Ok(Self { child, tx, rx,output })
    }
}
#[derive(Default)]
pub(super) struct Spotify {
    library: catalog::Library,
    room: room::Room,
    list_play: Option<playback::Request>,
    copy_prompt: Option<playback::Selection>,
    copy_confirmed: bool,
    option_change: Option<(Instant, bool, u8)>,
    shuffle: bool,
    repeat: u8,
    waiting: Option<catalog::Playback>,
    engine: Option<Engine>,
    setup: Option<Receiver<bool>>,
    install: Option<Receiver<bool>>,
    has_engine: Option<bool>,
    ready: bool,
    logged: bool,
    active: bool,
    status: String,
    song: Item,
    context: Item,
    next: Vec<Item>,
    volume: u8,
    pos: f64,
    speed: f64,
    stamp: Option<Instant>,
    notice: String,
    link: String,
    name: String,
    filter: String,
    confirm: bool,
    art: Option<egui::TextureHandle>,
    pending: Option<Receiver<Option<egui::ColorImage>>>,
    requested: String,
    last_sync: Option<Instant>,
    idle: Option<Instant>,
}
impl Spotify {
    pub(super) fn show_account(&mut self) {
        self.library.tab = catalog::Tab::Account;
    }
    pub(super) fn running(&self) -> bool {
        self.engine.is_some()
    }
    pub(super) fn stop(&mut self) {
        self.list_play = None;
        self.copy_prompt = None;
        self.copy_confirmed = false;
        self.option_change = None;
        self.engine = None;
        self.room.leave();
        self.library.release_art();
        self.shuffle = false;
        self.repeat = 0;
        self.waiting = None;
        self.ready = false;
        self.logged = false;
        self.active = false;
        self.status.clear();
        self.song = Item::default();
        self.context = Item::default();
        self.next.clear();
        self.art = None;
        self.pending = None;
        self.requested.clear();
        self.pos = 0.;
        self.stamp = None;
        self.idle = None;
        self.last_sync = None;
        self.notice.clear();
    }
    fn start(&mut self, ctx: &egui::Context) {
        self.stop();
        match Engine::new(ctx) {
            Ok(e) => {
                self.engine = Some(e);
                self.idle = Some(Instant::now());
                ctx.request_repaint();
            }
            Err(_) => {
                self.notice =
                    "No se pudo abrir Spotify Soloist. Revisa la instalación de la beta.".into()
            }
        }
    }
    fn send(&mut self, mut c: Value) {
        c["type"] = json!("command");
        if let Some(e) = &self.engine
            && e.tx.try_send(c).is_err()
        {
            self.notice = "El reproductor está ocupado. Inténtalo de nuevo.".into();
        }
    }
    fn control(&mut self, cmd: &str) {
        if matches!(cmd, "pause" | "play" | "skip_next" | "skip_prev" | "deactivate") {
            self.list_play = None;
        }
        self.send(json!({"command":cmd}));
    }
    fn playing(&self) -> bool {
        self.active && matches!(self.status.as_str(), "playing" | "buffering")
    }
    fn position(&self) -> f64 {
        let dt = if self.playing() {
            self.stamp
                .map(|v| v.elapsed().as_secs_f64() * self.speed)
                .unwrap_or(0.)
        } else {
            0.
        };
        (self.pos + dt).min(self.song.length as f64 / 1000.)
    }
    fn set_position(&mut self, p: &Value) {
        self.pos = p["position_ms"].as_f64().unwrap_or(0.) / 1000.;
        self.speed = p["speed"].as_f64().unwrap_or(1.);
        self.stamp = Some(Instant::now());
    }
    fn event(&mut self, v: &Value) {
        if matches!(
            v["type"].as_str(),
            Some("options_changed" | "playback_state")
        ) && v["options"].is_object()
        {
            if let Some(on) = v["options"]["shuffle"].as_bool() { self.shuffle = on; }
            if let Some(mode) = v["options"]["repeat"].as_str() {
                self.repeat = match mode { "context" => 1, "track" => 2, _ => 0 };
            }
            if self.option_change.is_some_and(|(_, s, r)| s == self.shuffle && r == self.repeat) {
                self.option_change = None;
            }
        }
        match v["type"].as_str().unwrap_or_default() {
            "auth_state" => {
                self.ready = true;
                self.logged = v["logged_in"] == true;
                self.active = v["is_active"] == true;
                if self.logged {
                    self.control("get_state");
                    self.send(json!({"command":"get_queue","limit":8}));
                } else {
                    self.song = Item::default();
                    self.context = Item::default();
                    self.next.clear();
                    self.status.clear();
                }
            }
            "playback_state" => {
                self.logged = true;
                self.ready = true;
                self.active = v["is_active"] == true;
                self.status = label(&v["status"]);
                self.song = Item::parse(&v["item"]);
                self.context = Item::parse(&v["context"]);
                self.set_position(&v["position"]);
                self.volume = v["volume"].as_u64().unwrap_or(0).min(100) as u8;
            }
            "queue_changed" => {
                self.next = v["upcoming"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .take(30)
                    .map(|x| Item::parse(&x["item"]))
                    .filter(|x| !x.url.is_empty())
                    .collect();
            }
            "track_changed" => {
                self.song = Item::parse(&v["item"]);
                self.pos = 0.;
                self.stamp = Some(Instant::now());
                self.notice.clear();
            }
            "playback_changed" => {
                self.pos = self.position();
                self.stamp = Some(Instant::now());
                self.status = label(&v["status"]);
                if self.playing() {
                    self.notice.clear();
                }
            }
            "device_changed" => {
                self.active = v["is_active"] == true;
                if self.active {
                    self.control("get_state");
                }
            }
            "position_sync" => self.set_position(&v["position"]),
            "volume_changed" => self.volume = v["volume"].as_u64().unwrap_or(0).min(100) as u8,
            "context_changed" => self.context = Item::parse(&v["context"]),
            "offline" => {
                self.stop();
                self.notice="No se pudo conectar con Soloist. Cierra otras instancias e inténtalo de nuevo.".into();
            }
            "command_result" if matches!(v["command"].as_str(),Some("set_shuffle" | "set_repeat_context" | "set_repeat_track")) => self.control("get_state"),
            "error" => { self.option_change = None; self.notice =
                "Spotify rechazó la operación. Revisa la sesión y la disponibilidad de la pista."
                    .into(); },
            _ => {}
        }
    }
    pub(super) fn tick(&mut self, ctx: &egui::Context) {
        self.library.tick(ctx);
        if let Some(done) = self.install.as_ref().and_then(|r| r.try_recv().ok()) {
            self.install = None;
            self.has_engine = Some(done);
            self.notice=if done{"Soloist está instalado. Ya puedes vincular el audio."}else{"No se pudo instalar Soloist. Comprueba la conexión y consulta la guía de instalación para tu sistema."}.into();
        }
        if let Some(done) = self.setup.as_ref().and_then(|r| r.try_recv().ok()) {
            self.setup = None;
            if done {
                self.start(ctx)
            } else {
                self.notice = "No se guardó la clave. Vuelve a intentarlo desde Configurar.".into();
            }
        }
        if let Some(e) = &mut self.engine
            && let Ok(Some(exit)) = e.child.try_wait()
        {
            self.stop();
            self.notice = if exit.code() == Some(10) {
                "Spotify requiere una versión más reciente de Soloist."
            } else {
                "Soloist se cerró. Revisa la clave o si ya está abierto en otra ventana."
            }
            .into();
        }
        if !self.running() {
            return;
        }
        while let Some(v) = self.engine.as_ref().and_then(|e| e.rx.try_recv().ok()) {
            self.event(&v);
        }
        if self.logged
            && let Some(command) = self.waiting.take()
        {
            self.choose(ctx, command);
        }
        if let Some(result) = self.list_play.as_ref().and_then(|r| r.result.try_recv().ok()) {
            self.list_play = None;
            self.notice = match result { Ok(()) => { self.control("get_state"); self.send(json!({"command":"get_queue","limit":8})); "Lista enviada a Spotify.".into() }, Err(e) => e };
        }
        if self.option_change.is_some_and(|(t,_,_)| t.elapsed() > Duration::from_secs(6)) {
            self.option_change = None;
            self.notice = "Spotify no confirmó el cambio de aleatorio o repetición. Inténtalo de nuevo.".into();
            self.control("get_state");
        }
        self.room_tick();
        if self.playing() || self.room.live() {
            self.idle = None;
        } else if self.idle.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(600) {
            self.stop();
            self.notice =
                "Spotify se cerró tras 10 minutos sin reproducción para liberar memoria.".into();
            return;
        }
        if self.logged
            && self
                .last_sync
                .is_none_or(|t| t.elapsed() > Duration::from_secs(20))
        {
            self.last_sync = Some(Instant::now());
            self.control("get_state");
        }
        if self.requested != self.song.art {
            self.art = None;
            self.requested = self.song.art.clone();
            self.pending = None;
            if !self.requested.is_empty() {
                let link = self.requested.clone();
                self.pending = Some(streaming::spawn(ctx, move || artwork(&link)));
            }
        }
        if let Some(img) = self.pending.as_ref().and_then(|r| r.try_recv().ok()) {
            self.pending = None;
            self.art = img.map(|i| ctx.load_texture("Spotify", i, egui::TextureOptions::LINEAR));
        }
        ctx.request_repaint_after(Duration::from_millis(if self.playing() {
            500
        } else {
            1650
        }));
    }
    fn choose(&mut self, ctx: &egui::Context, command: catalog::Playback) {
        if !self.running() && configured() {
            self.start(ctx);
        }
        if self.running() && !self.ready {
            self.waiting = Some(command);
            return;
        }
        if !self.logged {
            self.notice = "Primero vincula Spotify Soloist para escuchar en esta PC.".into();
            return;
        }
        if self.list_play.is_some() {
            self.notice = "Espera a que termine de prepararse la lista de Spotify.".into();
            return;
        }
        match command {
            catalog::Playback::Selection(selection) => {
                if self.room.guest() || self.room.jam_mode { return; }
                if !web::playback_allowed() {
                    self.notice = "Para reproducir la lista completa, abre Cuenta → Volver a autorizar y permite controlar la reproducción.".into();
                    self.show_account();
                    return;
                }
                if selection.is_likes() && !self.copy_confirmed {
                    self.copy_prompt = Some(selection);
                    return;
                }
                if !self.active { self.control("activate"); }
                self.notice = "Preparando la lista completa en Spotify…".into();
                self.list_play = Some(playback::Request::start(ctx, selection));
            }
            catalog::Playback::Play(link) => self.open_track(&link),
            catalog::Playback::Plan(link, title, front) => self.plan(link, title, front),
            catalog::Playback::Queue(link, title) if self.room.live() => {
                self.plan(link, title, false)
            }
            catalog::Playback::Queue(link, _) => {
                if self.room.jam_mode && !self.active {
                    self.notice =
                        "Selecciona Surco Beta desde Spotify para conservar la Jam.".into();
                    return;
                }
                if !self.active {
                    self.control("activate");
                }
                self.send(json!({"command":"add_to_queue","uri":link}));
            }
        }
    }
    fn plan(&mut self, link: String, title: String, front: bool) {
        self.notice = match self.room.add(room::Entry::new(link, title), front) {
            Ok(()) => if self.room.live() {
                "Canción enviada a la sala."
            } else {
                "Canción añadida a la cola editable."
            }
            .into(),
            Err(e) => e,
        };
    }
    fn open_track(&mut self, link: &str) {
        self.list_play = None;
        if self.room.guest() {
            self.notice =
                "El anfitrión controla la reproducción. Usa + para aportar canciones.".into();
            return;
        }
        if self.room.jam_mode {
            self.notice = "Usa + para añadir una pista o desactiva el modo de cola en Jam.".into();
            return;
        }
        let Some(uri) = uri(link) else {
            self.notice =
                "Usa el enlace de una canción, álbum, playlist o episodio de Spotify.".into();
            return;
        };
        if !self.logged {
            self.notice = "Primero vincula tu cuenta de Spotify.".into();
            return;
        }
        self.notice.clear();
        if !self.active {
            self.control("activate");
        }
        self.send(json!({"command":"play","uri":uri}));
    }
    fn next_spotify(&mut self) {
        if !self.room.jam_mode
            && let Some(link) = self.room.pop()
        {
            self.open_track(&link);
        } else {
            self.control("skip_next");
        }
    }
    fn set_shuffle(&mut self) {
        if self.option_change.is_some() { return; }
        self.option_change = Some((Instant::now(), !self.shuffle, self.repeat));
        self.send(json!({"command":"set_shuffle","enabled":!self.shuffle}));
    }
    fn set_repeat(&mut self, mode: u8) {
        if self.option_change.is_some() { return; }
        self.option_change = Some((Instant::now(), self.shuffle, mode));
        let context = mode == 1;
        for (cmd, enabled) in if context {
            [("set_repeat_track", false), ("set_repeat_context", true)]
        } else {
            [
                ("set_repeat_context", false),
                ("set_repeat_track", mode == 2),
            ]
        } {
            self.send(json!({"command":cmd,"enabled":enabled}));
        }
    }
    #[cfg(target_os = "linux")]
    pub(super) fn media_state(&self) -> Value {
        json!({"track":0,"title":self.song.title,"artist":self.song.artist,"duration":self.song.length as f64/1000.,
            "position":(self.position()*2.).floor()/2.,"volume":self.volume as f64/100.,
            "status":if self.playing(){"Playing"}else if self.active{"Paused"}else{"Stopped"},"next":self.logged && !self.room.guest()})
    }
    #[cfg(target_os = "linux")]
    pub(super) fn media_action(&mut self, action: &str, value: f64) {
        if !self.logged || self.room.guest() || (self.room.jam_mode && !self.active) {
            return;
        }
        match action {
            "toggle" => self.toggle(),
            "play" if !self.playing() => self.toggle(),
            "pause" | "stop" if self.playing() => self.toggle(),
            "next" => self.next_spotify(),
            "previous" => self.control("skip_prev"),
            "volume" => {
                self.volume = (value.clamp(0., 1.) * 100.).round() as u8;
                self.send(json!({"command":"set_volume","volume":self.volume}));
            }
            "seek" | "relative" if self.active => {
                let pos = if action == "relative" {
                    self.position() + value
                } else {
                    value
                };
                self.send(json!({"command":"seek","position_ms":(pos*1000.).clamp(0.,self.song.length as f64) as u64}));
            }
            _ => {}
        }
    }
    pub(super) fn toggle(&mut self) {
        if self.room.guest() || self.room.jam_mode && !self.active {
            return;
        }
        if !self.logged {
            return;
        }
        if !self.active {
            self.control("activate");
        }
        self.control(if self.playing() { "pause" } else { "play" });
    }
}

fn action(ui: &mut Ui, label: &str, primary: bool) -> bool {
    ui.add(
        Button::new(RichText::new(label).size(13.).strong().color(if primary {
            BACKGROUND
        } else {
            TEXT
        }))
        .min_size(vec2(0., 32.))
        .fill(if primary { GREEN } else { PURPLE })
        .corner_radius(17),
    )
    .clicked()
}
fn save(saved: &mut Vec<(String, String)>, url: &str, name: &str) {
    if let Some(uri) = uri(url) {
        saved.retain(|(link, _)| *link != uri);
        let name = if name.trim().is_empty() {
            uri.clone()
        } else {
            name.trim().chars().take(120).collect()
        };
        saved.insert(0, (uri, name));
        saved.truncate(150);
    }
}
impl Spotify {
    fn cover(&self, ui: &Ui, r: Rect) {
        ui.painter()
            .rect_filled(r, 9, Color32::from_rgb(33, 61, 53));
        if let Some(tex) = &self.art {
            egui::Image::new(tex).corner_radius(9).paint_at(ui, r);
        } else {
            icon(ui, r.center(), r.width() * 0.55, Icon::Wave, GREEN);
        }
    }
    pub(super) fn like_message(&mut self)->Option<String>{self.library.like_message.take()}
    pub(super) fn apply_eq(&mut self,eq:equalizer::Equalizer)->bool{
        let Some(engine)=self.engine.as_mut() else{return true};
        if let Some(output)=engine.output.as_mut(){
            if output.apply(eq){return true;}
        }
        false
    }
    pub(super) fn bar(&mut self, ui: &mut Ui,eq_open:&mut bool,enabled:bool) -> bool {
        let r = ui.max_rect();
        let mid = r.center_top() + vec2(0., 31.);
        let art = Rect::from_center_size(r.left_center() + vec2(46., 0.), Vec2::splat(55.));
        self.cover(ui, art);
        let heart=art.right_center()+vec2(r.width()*0.30-76.,0.);
        let w=(heart.x-art.right()-34.).max(32.);
        if self.logged {self.library.current_heart(ui,heart,&self.song.url);}
        let eq_at=r.right_center()-vec2(if r.width()<880.{166.}else{212.},0.);
        if button(ui,eq_at,Icon::Equalizer,"Ecualizador",*eq_open||enabled){*eq_open=true;}
        text(
            ui,
            art.right_center() + vec2(12., -10.),
            if self.song.title.is_empty() {
                "Spotify"
            } else {
                &self.song.title
            },
            14.,
            TEXT,
            true,
            w,
        );
        text(
            ui,
            art.right_center() + vec2(12., 11.),
            if self.song.artist.is_empty() {
                "Spotify Connect"
            } else {
                &self.song.artist
            },
            12.,
            GREEN,
            false,
            w,
        );
        if self.logged {
            if !self.room.guest() {
                if button(
                    ui,
                    mid - vec2(97., 0.),
                    Icon::Shuffle,
                    "Aleatorio en Spotify",
                    self.shuffle,
                ) {
                    self.set_shuffle();
                }
                if button(
                    ui,
                    mid + vec2(97., 0.),
                    Icon::Repeat,
                    match self.repeat {
                        0 => "Repetir lista",
                        1 => "Repetir canción",
                        _ => "Desactivar repetición",
                    },
                    self.repeat != 0,
                ) {
                    self.set_repeat((self.repeat + 1) % 3);
                }
                if self.repeat == 2 {
                    widgets::center_text(ui, mid + vec2(110., -10.), "1", 11., GREEN);
                }
                if button(
                    ui,
                    mid - vec2(50., 0.),
                    Icon::Prev,
                    "Anterior en Spotify",
                    false,
                ) {
                    self.control("skip_prev");
                }
                if play_button(ui, mid, !self.playing()) {
                    self.toggle();
                }
                if button(
                    ui,
                    mid + vec2(50., 0.),
                    Icon::Next,
                    "Siguiente en Spotify",
                    false,
                ) {
                    self.next_spotify();
                }
            } else {
                widgets::center_text(ui, mid, "Sala · Sincronizado con el anfitrión", 13., GREEN);
            }
            let len = self.song.length as f64 / 1000.;
            let pos = self.position();
            let rail = Rect::from_center_size(
                r.center_bottom() - vec2(0., 21.),
                vec2((r.width() * 0.4 - 76.).min(430.), 18.),
            );
            widgets::center_text(
                ui,
                rail.left_center() - vec2(30., 0.),
                &time_label(pos),
                11.,
                MUTED,
            );
            widgets::center_text(
                ui,
                rail.right_center() + vec2(30., 0.),
                &time_label(len),
                11.,
                MUTED,
            );
            if let Some(v) = widgets::slider(
                ui,
                rail,
                "spotify-seek",
                (pos / len.max(1.)) as f32,
                len > 0. && self.active && !self.room.guest(),
            ) && !ui.input(|i| i.pointer.primary_down())
            {
                self.send(json!({"command":"seek","position_ms":(v as f64*self.song.length as f64) as u64}));
            }
            let vol = Rect::from_center_size(r.right_center() - vec2(if r.width()<880.{64.}else{96.}, 0.), vec2(if r.width()<880.{78.}else{115.}, 20.));
            icon(
                ui,
                vol.left_center() - vec2(17., 0.),
                18.,
                Icon::Volume,
                MUTED,
            );
            if let Some(v) =
                widgets::slider(ui, vol, "spotify-volume", self.volume as f32 / 100., true)
            {
                self.volume = (v * 100.).round() as u8;
                if !ui.input(|i| i.pointer.primary_down()) {
                    self.send(json!({"command":"set_volume","volume":self.volume}));
                }
            }
        } else {
            widgets::center_text(ui, r.center(), "Esperando conexión con Spotify", 14., MUTED);
        }
        hit(ui, art.expand(3.), "spotify-cover", "Abrir Spotify").clicked()
    }
    fn spotify_queue(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("A continuación en Spotify")
                    .strong()
                    .size(17.),
            );
            if ui.button("Actualizar").clicked() {
                self.send(json!({"command":"get_queue","limit":30}));
            }
        });
        if self.next.is_empty() {
            ui.colored_label(MUTED, "Spotify no ha enviado más canciones.");
            return;
        }
        let mut chosen = None;
        egui::ScrollArea::vertical()
            .id_salt("native-queue")
            .max_height(158.)
            .show(ui, |ui| {
                for (i, item) in self.next.iter().enumerate() {
                    let r = area(ui, 31.);
                    if !self.room.jam_mode
                        && hit(ui, r, ("next-spotify", i), "Reproducir en Spotify").clicked()
                    {
                        chosen = Some(item.url.clone());
                    }
                    text(
                        ui,
                        r.left_center() + vec2(8., 0.),
                        &format!("{}    {}    {}", i + 1, item.title, item.artist),
                        13.,
                        MUTED,
                        false,
                        r.width() - 15.,
                    );
                }
            });
        if let Some(link) = chosen {
            self.open_track(&link);
        }
    }
    fn screen(
        &mut self,
        ui: &mut Ui,
        saved: &mut Vec<(String, String)>,
        jam: bool,
        guide: &mut Option<guide::Guide>,
    ) -> bool {
        if self.copy_prompt.is_some() {
            let mut accept=false; let mut cancel=false;
            egui::Modal::new(egui::Id::new("spotify-likes-copy")).show(ui.ctx(),|ui|{
                ui.set_max_width(430.);
                ui.heading("Reproducir todos tus Me gusta");
                ui.label("Surco creará o actualizará una playlist privada llamada «Surco · Me gusta». Spotify la usará como cola completa para siguiente, anterior, aleatorio y repetir.");
                ui.label("Tus favoritos originales no se modifican. Esta copia aparecerá en tus playlists. Surco reemplazará su contenido cuando cambien tus favoritos; no la uses para guardar otras canciones.");
                ui.horizontal(|ui|{accept=ui.button("Usar copia privada").clicked();cancel=ui.button("Cancelar").clicked();});
            });
            if cancel { self.copy_prompt=None; }
            if accept {
                self.copy_confirmed=true;
                if let Some(selection)=self.copy_prompt.take() { self.choose(ui.ctx(),catalog::Playback::Selection(selection)); }
            }
        }
        let mut back = false;
        egui::ScrollArea::vertical().id_salt("spotify-body").auto_shrink([false,false]).show(ui,|ui|{
            ui.horizontal(|ui|{
                if ui.link("‹  Plataformas").clicked(){back=true;}
                ui.label(RichText::new("  /  Spotify Premium").color(MUTED));
            });
            ui.add_space(3.);
            ui.horizontal(|ui|{
                ui.label(RichText::new("Spotify").color(TEXT).size(29.).strong());
                ui.label(RichText::new("  ●  Soloist").color(GREEN).size(13.).strong());
                if ui.link("Guía de Spotify").clicked(){*guide=Some(guide::Guide::at("Spotify · requisitos"));}
            });
            if jam{ui.colored_label(ACCENT,"Sal de la Jam para usar Spotify en esta PC.");return;}
            if self.list_play.is_some() {
                ui.horizontal(|ui| { ui.spinner(); ui.label("Preparando lista de Spotify…");
                    if ui.button("Cancelar").clicked() { self.list_play=None; self.notice="Preparación cancelada. La copia puede estar incompleta; vuelve a reproducir para actualizarla.".into(); }
                });
            }
            if self.option_change.is_some() { ui.horizontal(|ui| { ui.spinner(); ui.label("Esperando confirmación de Spotify…"); }); }
            if !self.notice.is_empty(){ui.horizontal_wrapped(|ui|{ui.colored_label(ACCENT,&self.notice);if ui.small_button("×").clicked(){self.notice.clear();}});}
            if self.list_play.is_some() { return; }
            let configured=configured();
            if !self.running(){
                Frame::new().fill(PANEL).corner_radius(14).inner_margin(Margin::same(18)).show(ui,|ui|{
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(if configured{"Escucha en esta PC"}else{"Vincula tu cuenta Premium"}).size(20.).strong().color(TEXT));
                    if !*self.has_engine.get_or_insert_with(available){
                        ui.label("Para escuchar aquí necesitas el reproductor oficial Soloist. Se descarga directamente de Spotify y se instala solo para tu usuario.");
                        ui.horizontal_wrapped(|ui|{
                            if self.install.is_some(){ui.spinner(); ui.label("Instalando Soloist…");}
                            else if action(ui,"Instalar Soloist",true){self.install=Some(streaming::spawn(ui.ctx(),install_player));}
                            if ui.link("Información de Spotify ↗").clicked(){catalog::open_url("https://developer.spotify.com/personal/documentation/soloist".into());}
                        });
                        return;
                    }
                    if configured{
                        ui.label(RichText::new("Inicia el reproductor oficial de Spotify dentro de Surco. Si ya vinculaste tu teléfono, se recuperará tu sesión.").color(MUTED).size(14.));
                    }else{
                        ui.label(RichText::new("1. Genera una clave de Spotify Soloist con tu cuenta Premium. El navegador solo se usa para este trámite.").color(MUTED).size(14.));
                        ui.label(RichText::new("2. Guarda la clave en esta PC. Desde Spotify en el teléfono, elige Surco Beta en Dispositivos.").color(MUTED).size(14.));
                    }
                    ui.add_space(5.);
                    ui.horizontal_wrapped(|ui|{
                        if action(ui,"Panel de Soloist ↗",false){
                            catalog::open_url(DASH.into());
                        }
                        if ui.button("Copiar enlace").clicked(){
                            ui.ctx().copy_text(DASH.into());self.notice="Enlace de Soloist copiado.".into();
                        }
                        if self.setup.is_some(){ui.spinner();ui.label("Esperando la clave…");}
                        else{
                            if configured&&action(ui,"Iniciar Spotify",true){self.start(ui.ctx());}
                            if action(ui,if configured{"Configurar"}else{"Guardar clave"},!configured){
                                if configured {catalog::open_url(DASH.into());}
                                self.setup=Some(streaming::spawn(ui.ctx(),setup));
                            }
                        }
                    });
                });
            }else{
                let r=area(ui,112.);
                ui.painter().rect_filled(r,14,Color32::from_rgb(29,40,42));
                let art=Rect::from_center_size(r.left_center()+vec2(57.,0.),Vec2::splat(88.));
                self.cover(ui,art);
                let left=r.left_center()+vec2(118.,0.);
                let w=r.width()-133.;
                let heading=if !self.ready{"INICIANDO"}else if !self.logged{"VINCULAR DISPOSITIVO"}else if !self.active{"CUENTA CONECTADA"}else if self.playing(){"REPRODUCIENDO EN ESTA PC"}else{"SURCO BETA  ·  SPOTIFY CONNECT"};
                text(ui,left-vec2(0.,30.),heading,11.,GREEN,true,w);
                text(ui,left,if !self.ready{"Abriendo Spotify…"}else if !self.logged{"Elige «Surco Beta» en tu teléfono"}else if self.song.title.is_empty(){"Listo para escuchar"}else{&self.song.title},20.,TEXT,true,w);
                text(ui,left+vec2(0.,28.),if !self.logged{"Spotify → Dispositivos · Usa la misma red Wi-Fi"}else if self.song.artist.is_empty(){"Busca una canción o elige una playlist para escucharla aquí."}else{&self.song.artist},13.,MUTED,false,w);
                ui.horizontal_wrapped(|ui|{
                    if self.logged&&!self.active&&!self.room.jam_mode&&!self.room.guest()&&action(ui,"Escuchar aquí",true){self.control("activate");}
                    if self.logged&&self.song.url.starts_with("spotify:track:")&&action(ui,"+ Playlist",false){self.library.pick(self.song.clone());}
                    if self.logged&&!self.song.url.is_empty()&&action(ui,"Guardar enlace",false){save(saved,&self.song.url,&format!("{} · {}",self.song.title,self.song.artist));}
                    if self.logged&&!self.context.url.is_empty()&&self.context.url!=self.song.url&&action(ui,"Guardar lista o álbum",false){save(saved,&self.context.url,&self.context.title);}
                    if action(ui,"Cerrar Spotify",false){self.stop();}
                });
            }
            ui.add_space(5.);
            if self.room.jam_mode && self.library.tab!=catalog::Tab::Jam{ui.colored_label(GREEN,"Jam · Se añadirán pistas a la cola de Spotify sin cambiar de dispositivo.");}
            if let Some(command)=self.library.show(ui,&self.song.url,self.room.live(),self.room.guest()||self.room.jam_mode){self.choose(ui.ctx(),command);}
            if self.library.tab==catalog::Tab::Jam{
                if let Some(link)=self.room.panel(ui,self.logged,self.active){self.open_track(&link);}
                if self.room.jam_mode{self.spotify_queue(ui);}
            }
            if self.library.tab==catalog::Tab::Links{
            if !self.room.jam_mode && let Some(link)=self.room.queue_ui(ui){self.open_track(&link);}
            if !self.room.live(){self.spotify_queue(ui);}
            ui.add_space(5.);
            ui.label(RichText::new("Reproducir un enlace").size(18.).strong().color(TEXT));
            ui.horizontal(|ui|{
                let w=(ui.available_width()-114.).max(170.);
                let input=ui.add_sized([w,34.],egui::TextEdit::singleline(&mut self.link).hint_text("Canción, playlist, álbum o episodio de Spotify").char_limit(1200).margin(Margin::symmetric(9,7)));
                if action(ui,"Reproducir",true)||(input.lost_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter))){
                    self.open_track(&self.link.clone());
                }
            });
            if !self.link.trim().is_empty(){
                ui.horizontal_wrapped(|ui|{
                    ui.add(egui::TextEdit::singleline(&mut self.name).hint_text("Nombre para guardarlo").char_limit(100).desired_width(220.));
                    if action(ui,"Guardar",false){
                        if uri(&self.link).is_some(){save(saved,&self.link,&self.name);self.link.clear();self.name.clear();self.notice.clear();}
                        else{self.notice="Enlace de Spotify no válido.".into();}
                    }
                    if self.logged && uri(&self.link).is_some_and(|s|s.starts_with("spotify:track:")) && action(ui,"Añadir a la cola",false){
                        self.choose(ui.ctx(),catalog::Playback::Queue(uri(&self.link).unwrap(),if self.name.trim().is_empty(){uri(&self.link).unwrap()}else{self.name.clone()}));
                    }
                });
            }
            ui.add_space(4.);
            ui.horizontal(|ui|{
                ui.label(RichText::new("Guardados en Surco").size(18.).strong().color(TEXT));
                if !saved.is_empty(){ui.add(egui::TextEdit::singleline(&mut self.filter).desired_width(160.).hint_text("Buscar guardados").char_limit(80));}
            });
            if saved.is_empty(){ui.label(RichText::new("Guarda accesos para volver a escucharlos desde aquí. No se descargan archivos.").size(13.).color(MUTED));}
            let mut chosen=None;let mut remove=None;
            let filter=normalize(&self.filter);
            for (i,(link,name)) in saved.iter().enumerate().filter(|(_,(_,name))|normalize(name).contains(&filter)){
                let r=area(ui,32.);
                let mut row=r;row.max.x-=40.;
                if hit(ui,row,("saved-spotify",i),"Escuchar").clicked(){chosen=Some(link.clone());}
                icon(ui,row.left_center()+vec2(13.,0.),16.,Icon::Play,GREEN);
                text(ui,row.left_center()+vec2(34.,0.),name,14.,TEXT,false,row.width()-36.);
                ui.push_id(("unsave",i),|ui|{if button(ui,r.right_center()-vec2(18.,0.),Icon::Close,"Quitar de guardados",false){remove=Some(i);}});
            }
            if let Some(i)=remove{saved.remove(i);}
            if let Some(link)=chosen{self.open_track(&link);}
            ui.add_space(6.);
            }
            if self.library.tab==catalog::Tab::Account && configured&&self.setup.is_none(){
                if !self.confirm{
                    if ui.link("Desvincular el audio de Soloist").clicked(){self.confirm=true;}
                }else{
                    ui.label("Se borrarán la sesión y la clave de Soloist de esta beta. La biblioteca y los enlaces guardados se conservan.");
                    ui.horizontal(|ui|{
                        if ui.button("Cancelar").clicked(){self.confirm=false;}
                        if ui.button("Desvincular").clicked(){
                            self.stop();self.confirm=false;
                            for path in [data(),cache()]{
                                if path.exists()&&fs::remove_dir_all(&path).is_err(){self.notice="No se pudieron eliminar todos los datos de Soloist.".into();}
                            }
                        }
                    });
                }
            }
        });
        back
    }
}

impl Desktop {
    pub(super) fn spotify_panel(&mut self, ui: &mut Ui) {
        if self.spotify.screen(
            ui,
            &mut self.config.spotify_saved,
            self.jam.is_some(),
            &mut self.guide,
        ) {
            self.select(Section::Platforms);
        }
    }
    pub(super) fn enter_spotify(&mut self, ctx: &egui::Context) {
        self.select(Section::Spotify);
        if self.jam.is_some() || self.spotify.running() {
            return;
        }
        if configured() {
            self.stop_track();
            self.audio = None;
            self.spotify.start(ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "1234567890123456789012";
    #[test]
    fn link_validation() {
        assert_eq!(
            uri(&format!(
                "https://open.spotify.com/intl-es/track/{ID}?si=private"
            ))
            .unwrap(),
            format!("spotify:track:{ID}")
        );
        for s in [
            "spotify:track:abc",
            "https://open.spotify.com.evil.test/track/1234567890123456789012",
            "file:///tmp/song",
            "spotify:artist:1234567890123456789012",
            "spotify:track:1234567890123456789012:bad",
        ] {
            assert!(uri(s).is_none());
        }
    }
    #[test]
    fn native_events_and_queue() {
        let mut s = Spotify::default();
        let item = json!({"uri":format!("spotify:track:{ID}"),"decorations":{"identity":{"name":"Hola"},"creators":[{"decorations":{"identity":{"name":"Ana"}}}],"playback":{"duration_ms":160000}}});
        s.event(&json!({"type":"auth_state","logged_in":true,"is_active":false}));
        assert!(s.logged && !s.active);
        s.event(&json!({"type":"playback_state","item":item,"position":{"position_ms":25000,"speed":1.0},"is_active":true,"status":"playing","volume":28}));
        assert!(s.playing());
        assert_eq!(s.song.artist, "Ana");
        assert_eq!(s.volume, 28);
        assert!((25.0..26.0).contains(&s.position()));
        s.event(&json!({"type":"queue_changed","upcoming":[{"item":item}]}));
        assert_eq!(s.next.len(), 1);
        s.event(&json!({"type":"auth_state","logged_in":false,"is_active":false}));
        assert!(!s.logged && s.next.is_empty() && s.song.url.is_empty());
    }
    #[test]
    fn shuffle_repeat_wait_for_confirmation_and_preserve_partial_options() {
        let mut s = Spotify::default();
        s.set_shuffle();
        assert!(!s.shuffle);
        assert!(s.option_change.is_some());
        s.event(&json!({"type":"options_changed","options":{"shuffle":true}}));
        assert!(s.shuffle && s.option_change.is_none());
        for (mode,name) in [(1,"context"),(2,"track"),(0,"off")] {
            s.set_repeat(mode);
            assert!(s.option_change.is_some());
            s.event(&json!({"type":"options_changed","options":{"repeat":name}}));
            assert_eq!(s.repeat,mode);
            assert!(s.shuffle);
            assert!(s.option_change.is_none());
        }
        s.set_shuffle();
        s.event(&json!({"type":"error"}));
        assert!(s.shuffle && s.option_change.is_none());
        assert!(!s.notice.is_empty());
    }
    #[test]
    fn bridge_keeps_commands_while_soloist_starts() {
        let root = std::env::temp_dir().join(format!("surco-bridge-{}",std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let _ = fs::remove_file(root.join("ws.port"));
        let (tx,rx) = mpsc::sync_channel(16);
        let (events,_received) = mpsc::sync_channel(24);
        let path=root.clone();
        let worker=thread::spawn(move || bridge(&path,&egui::Context::default(),rx,events));
        tx.send(json!({"type":"command","command":"set_shuffle","enabled":true})).unwrap();
        thread::sleep(Duration::from_millis(300));
        let listener=std::net::TcpListener::bind(("127.0.0.1",0)).unwrap();
        fs::write(root.join("ws.port"),listener.local_addr().unwrap().port().to_string()).unwrap();
        listener.set_nonblocking(true).unwrap();
        let until=Instant::now();
        let stream=loop {
            if let Ok((s,_))=listener.accept() { break s; }
            assert!(until.elapsed()<Duration::from_secs(4));
            thread::sleep(Duration::from_millis(10));
        };
        stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut ws=tungstenite::accept(stream).unwrap();
        let message=ws.read().unwrap().into_text().unwrap();
        let v:Value=serde_json::from_str(&message).unwrap();
        assert_eq!(v["command"],"set_shuffle");
        assert_eq!(v["enabled"],true);
        drop(tx);
        worker.join().unwrap();
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn no_download_links() {
        assert!(artwork("http://127.0.0.1/").is_none());
        assert!(artwork("https://i.scdn.co/image/../a").is_none());
    }
}
