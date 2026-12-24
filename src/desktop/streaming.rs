// YouTube Music metadata is separate from short-lived, in-memory playback URLs.
mod collection;
use super::*;
use egui::{Button, vec2};
use std::{path::Path, process::Stdio};
use url::Url;
use widgets::{Icon, area, button, hit, icon, text};
const RED: Color32 = Color32::from_rgb(255, 115, 126);
const ENGINE: &str = concat!(
    include_str!("../../linux/music_filter.py"),
    "\n",
    include_str!("../../linux/youtube_music.py")
);
const ACCOUNT: &str = concat!(
    include_str!("../../linux/music_filter.py"),
    "\n",
    include_str!("../../linux/youtube_account.py")
);
type Result<T> = std::result::Result<T, &'static str>;
const NETWORK: &str = "YouTube Music no respondió. Comprueba la conexión y vuelve a intentarlo.";
const UNAVAILABLE: &str = "Esta canción no está disponible para reproducción directa. Prueba otra versión o abre el sitio oficial.";
pub(super) fn spawn<T: Send + 'static>(
    ctx: &egui::Context,
    f: impl FnOnce() -> T + Send + 'static,
) -> Receiver<T> {
    let (tx, rx) = mpsc::channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let _ = tx.send(f());
        ctx.request_repaint();
    });
    rx
}
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub(super) struct Track {
    pub(super) id: String,
    title: String,
    artist: String,
    album: String,
    image: String,
    seconds: u64,
    music: bool,
}
fn safe(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}
fn video(id: &str) -> bool {
    id.len() == 11 && safe(id)
}
fn allowed(raw: &str, domains: &[&str]) -> bool {
    raw.len() <= 8192
        && Url::parse(raw).is_ok_and(|u| {
            u.scheme() == "https"
                && u.port().is_none()
                && u.username().is_empty()
                && u.password().is_none()
                && u.host_str().is_some_and(|h| {
                    domains
                        .iter()
                        .any(|d| h == *d || h.ends_with(&format!(".{d}")))
                })
        })
}
fn target(input: &str) -> Result<(&'static str, String)> {
    let input = input.trim();
    if input.is_empty() {
        return Err("Escribe una canción, artista o enlace de YouTube Music.");
    }
    if !input.contains("://") {
        return Ok(("search", input.into()));
    }
    let u = Url::parse(input).map_err(|_| "Enlace no válido.")?;
    if allowed(input, &["youtube.com", "youtu.be"]) {
        let param = |name: &str| {
            u.query_pairs()
                .find(|(n, _)| n == name)
                .map(|(_, v)| v.into_owned())
        };
        if let Some(id) = param("v").or_else(|| {
            u.host_str()
                .filter(|h| *h == "youtu.be")
                .map(|_| u.path()[1..].into())
        }) && video(&id)
        {
            return Ok(("track", id));
        }
        if let Some(id) = param("list")
            && safe(&id)
        {
            return Ok(("playlist", id));
        }
    }
    Err("Usa el enlace de una canción o una playlist pública de YouTube Music.")
}
impl Track {
    pub(super) fn song(&self) -> Song {
        let art = if allowed(
            &self.image,
            &["ytimg.com", "googleusercontent.com", "ggpht.com"],
        ) {
            self.image.clone()
        } else {
            format!("https://i.ytimg.com/vi/{}/mqdefault.jpg", self.id)
        };
        Song {
            id: format!("yt:{}", self.id),
            title: self.title.clone(),
            artist: self.artist.clone(),
            album: self.album.clone(),
            album_artist: None,
            number: None,
            disc: None,
            seconds: self.seconds,
            bytes: 0,
            version: 0,
            format: "YTM",
            path: format!("yt-cover:{art}").into(),
        }
    }
    pub(super) fn from_song(s: &Song) -> Self {
        Self {
            id: s.id.trim_start_matches("yt:").into(),
            title: s.title.clone(),
            artist: s.artist.clone(),
            album: s.album.clone(),
            seconds: s.seconds,
            music: true,
            image: s
                .path
                .to_string_lossy()
                .trim_start_matches("yt-cover:")
                .into(),
        }
    }
}
pub(super) fn cover(raw: &str) -> Option<egui::ColorImage> {
    if !allowed(raw, &["ytimg.com", "googleusercontent.com", "ggpht.com"]) {
        return None;
    }
    let out = Command::new("curl")
        .args([
            "-q",
            "-fs",
            "--max-time",
            "5",
            "--max-filesize",
            "700000",
            "--proto",
            "=https",
            raw,
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    covers::decode_at(&out.stdout, 112)
}
fn modules() -> PathBuf {
    #[cfg(windows)] { return windows::install().join("yt6"); }
    let exe = std::env::current_exe().unwrap_or_default();
    let path = exe
        .parent()
        .unwrap_or(Path::new("/usr/bin"))
        .join("../lib/surco-beta/yt6");
    if path.is_dir() {
        return path;
    }
    platform::home().join(".local/lib/surco-beta/yt6")
}
fn request<T: serde::de::DeserializeOwned>(mode: &str, key: &str) -> Result<T> {
    let program=format!("import threading,os\n_guard=threading.Timer(28,lambda:os._exit(124));_guard.daemon=True;_guard.start()\n{ENGINE}");
    let out = platform::python()
        .args(["-IB", "-c", &program])
        .arg(modules())
        .args([mode, key])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|_| NETWORK)?;
    if out.status.code() == Some(3) {
        return Err("Faltan componentes de YouTube Music. Reinstala el paquete de la Beta 7.");
    }
    if !out.status.success() || out.stdout.len() > 512000 {
        return Err(if mode == "audio" {
            UNAVAILABLE
        } else {
            NETWORK
        });
    }
    serde_json::from_slice(&out.stdout).map_err(|_| NETWORK)
}
#[derive(Deserialize)]
struct Stream {
    url: String,
    ext: String,
}
// A dropped job cancels its helper. Never keep a resolver alive during a song.
struct Lookup {
    id: String,
    at: Instant,
    result: Receiver<Result<Stream>>,
    _keep: mpsc::Sender<()>,
}
impl Lookup {
    fn new(ctx: &egui::Context, id: String) -> Self {
        let key = id.trim_start_matches("yt:").to_owned();
        let (keep, stop) = mpsc::channel::<()>();
        let result = spawn(ctx, move || {
            if !video(&key) {
                return Err(UNAVAILABLE);
            }
            // Coalesce rapid skip presses before starting a Python process.
            if !matches!(
                stop.recv_timeout(Duration::from_millis(150)),
                Err(mpsc::RecvTimeoutError::Timeout)
            ) {
                return Err(UNAVAILABLE);
            }
            let mut child = platform::python()
                .args(["-IB", "-c", ENGINE])
                .arg(modules())
                .args(["audio", &key])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|_| NETWORK)?;
            let start = Instant::now();
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) => (),
                    Err(_) => {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(NETWORK);
                    }
                }
                if start.elapsed() > Duration::from_secs(28)
                    || !matches!(
                        stop.recv_timeout(Duration::from_millis(65)),
                        Err(mpsc::RecvTimeoutError::Timeout)
                    )
                {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(UNAVAILABLE);
                }
            }
            let output = child.wait_with_output().map_err(|_| NETWORK)?;
            if !output.status.success() {
                return Err(UNAVAILABLE);
            }
            let s: Stream = serde_json::from_slice(&output.stdout).map_err(|_| UNAVAILABLE)?;
            if !allowed(&s.url, &["googlevideo.com"]) || !matches!(s.ext.as_str(), "m4a" | "webm") {
                return Err(UNAVAILABLE);
            }
            Ok(s)
        });
        Self {
            id,
            at: Instant::now(),
            result,
            _keep: keep,
        }
    }
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Library {
    total: usize,
    mode: String,
    key: String,
    batch: Option<Vec<Track>>,
    #[serde(skip)]
    rows: collection::Collection,
    #[serde(skip)]
    filter: crate::list_filter::ListFilter,
    error: String,
}
struct Radio {
    seed: String,
    result: Receiver<Result<Vec<Track>>>,
    waiting: bool,
}

fn recommendations(mut tracks: Vec<Track>, queue: &[Song], recent: &[Track]) -> Vec<Song> {
    let mut ids: HashSet<String> = queue
        .iter()
        .filter_map(|s| s.id.strip_prefix("yt:").map(str::to_owned))
        .collect();
    ids.extend(recent.iter().map(|t| t.id.clone()));
    let mut names: HashSet<_> = queue
        .iter()
        .map(|s| (normalize(&s.artist), normalize(&s.title)))
        .collect();
    names.extend(
        recent
            .iter()
            .map(|t| (normalize(&t.artist), normalize(&t.title))),
    );
    tracks.retain(|t| {
        t.music
            && video(&t.id)
            && !t.title.trim().is_empty()
            && !t.artist.trim().is_empty()
            && ids.insert(t.id.clone())
            && names.insert((normalize(&t.artist), normalize(&t.title)))
    });
    // Choose within the first matches to preserve similarity to the seed.
    tracks.truncate(12);
    shuffle(&mut tracks);
    tracks.iter().take(5).map(Track::song).collect()
}

fn radio_seed(queue: &[Song], position: Option<usize>, excluded: bool) -> Option<&str> {
    let i = position?;
    if excluded || i.checked_add(1)? != queue.len() {
        return None;
    }
    queue.get(i)?.id.strip_prefix("yt:").filter(|id| video(id))
}

#[derive(Default)]
pub(super) struct Panel {
    pub(super) open: bool,
    query: String,
    results: Vec<Track>,
    tab: usize,
    job: Option<Receiver<Result<Vec<Track>>>>,
    pending: Option<Lookup>,
    next: Option<Lookup>,
    radio: Option<Radio>,
    tried_again: bool,
    error: Option<&'static str>,
    label: String,
    account: Option<std::process::Child>,
    imported: Option<Receiver<Result<Library>>>,
    library: Library,
    google_error: String,
    liked: HashSet<String>,
    rating: bool,
    permission: bool,
    toast: Option<(String, Instant)>,
}
impl Drop for Panel {
    fn drop(&mut self) {
        self.close_account();
    }
}
impl Panel {
    pub(super) fn audio_error(&mut self) {
        self.error = Some(UNAVAILABLE);
    }
    pub(super) fn cancel(&mut self) {
        self.pending = None;
        self.next = None;
        self.radio = None;
    }
    pub(super) fn loading(&self) -> bool {
        self.pending.is_some() || self.radio.as_ref().is_some_and(|r| r.waiting)
    }
    fn google_root() -> PathBuf {
        let root = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                platform::home().join(".config")
            });
        root.join("surco-beta/google")
    }
    fn linked() -> bool {
        Self::google_root().join("session.json").is_file()
    }
    fn inform(&mut self, message: impl Into<String>) {
        self.toast = Some((message.into(), Instant::now()));
    }
    pub(super) fn love(&mut self, ui: &mut Ui, at: egui::Pos2, id: &str) {
        let on = self.liked.contains(id);
        if widgets::player_heart(ui, at, on, RED, "Me gusta de YouTube Music") {
            if on {
                self.inform("Ya está en Me gusta de YouTube Music.");
            } else if self.account.is_some() || self.job.is_some() {
                self.inform("Espera a que termine la consulta de YouTube Music.");
            } else if video(id) {
                self.inform("Guardando en YouTube Music…");
                self.portal(ui.ctx(), "like", id, "");
            }
        }
    }
    pub(super) fn rating_ui(&mut self, ctx: &egui::Context, spotify: Option<String>) {
        if let Some(msg) = spotify {
            self.inform(msg);
        }
        if self.permission {
            let response=egui::Modal::new("google-like".into()).show(ctx,|ui|{
                ui.set_width(400.);
                ui.heading("Me gusta en YouTube Music");
                ui.label("Google necesita permiso adicional para guardar canciones en tu cuenta. Es un permiso amplio de YouTube. Surco lo usará para marcar Me gusta cuando pulses el corazón.");
                ui.label("Elige el mismo canal. Después de autorizar, pulsa el corazón de nuevo para guardar la canción.");
                ui.horizontal(|ui|{
                    if ui.button("Autorizar con Google").clicked(){self.permission=false; self.portal(ctx,"enable-likes","","");}
                    if ui.button("Cancelar").clicked(){self.permission=false;}
                });
            });
            if response.should_close() {
                self.permission = false;
            }
        }
        if let Some((msg, at)) = &self.toast
            && at.elapsed() < Duration::from_secs(5)
        {
            egui::Area::new("surco-like-notice".into())
                .order(egui::Order::Foreground)
                .anchor(egui::Align2::CENTER_BOTTOM, vec2(0., -98.))
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_max_width(460.);
                        ui.label(msg.as_str());
                    });
                });
            ctx.request_repaint_after(Duration::from_secs(5).saturating_sub(at.elapsed()));
        }
    }
    fn close_account(&mut self) {
        self.rating = false;
        if let Some(mut c) = self.account.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        self.imported = None;
    }
    fn portal(&mut self, ctx: &egui::Context, tab: &str, key: &str, page: &str) {
        if self.account.is_some() || self.job.is_some() {
            return;
        }
        let mut cmd = platform::python();
        if tab == "playlist" {
            cmd.args(["-IB", "-c", ENGINE])
                .arg(modules())
                .args([tab, key]);
        } else {
            cmd.args(["-IB", "-c", ACCOUNT, tab, key, page]);
        }
        let Ok(mut child) = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            self.error = Some("No se pudo abrir la ventana de cuenta.");
            return;
        };
        let pipe = child.stdout.take().unwrap();
        self.imported = Some(spawn(ctx, move || collection::read(pipe)));
        self.google_error.clear();
        self.rating = matches!(tab, "like" | "enable-likes");
        self.account = Some(child);
        self.error = None;
    }
    fn search(&mut self, ctx: &egui::Context, mode: &'static str, key: String, label: String) {
        if self.job.is_some() || self.account.is_some() {
            return;
        }
        self.tab = 0;
        self.library = Library::default();
        self.label = label;
        self.error = None;
        self.results.clear();
        if mode == "playlist" {
            self.portal(ctx, mode, &key, "");
        } else {
            self.job = Some(spawn(ctx, move || request(mode, &key)));
        }
    }
    fn show_result(&mut self, r: Result<Vec<Track>>) {
        match r {
            Err(e) => self.error = Some(e),
            Ok(mut rows) => {
                rows.retain(|t| t.music && video(&t.id) && !t.title.is_empty());
                rows.truncate(50);
                self.results = rows;
                self.error = self
                    .results
                    .is_empty()
                    .then_some("No hay canciones disponibles. Prueba otra búsqueda.");
            }
        }
    }
    fn tick(&mut self) {
        if let Some(r) = self.job.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.job = None;
            self.show_result(r)
        }
        if let Some(r) = self.imported.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.imported = None;
            let ok = self
                .account
                .take()
                .is_some_and(|mut c| c.wait().is_ok_and(|s| s.success()));
            if std::mem::take(&mut self.rating) {
                match r {
                    Ok(lib) if ok && lib.mode == "permission" => {self.toast=None;self.permission = true;},
                    Ok(lib) if ok && lib.mode == "enabled" => {
                        self.liked.clear();
                        if !matches!(self.library.mode.as_str(), "" | "playlist") {
                            self.library = Default::default();
                            self.label.clear();
                        }
                        self.inform("Google autorizado. Pulsa el corazón para guardar la canción.");
                    }
                    Ok(lib) if ok && lib.mode == "liked" => {
                        self.liked.insert(lib.key);
                        self.inform("Se agregó a Me gusta de YouTube Music.");
                    }
                    Ok(lib) if !lib.error.is_empty() => self.inform(lib.error),
                    _ => self.inform("No se pudo guardar el cambio en YouTube Music."),
                }
                return;
            }
            match r {
                Ok(lib) if ok && lib.error.is_empty() => {
                    self.job = None;
                    self.results.clear();
                    self.tab = 3;
                    if lib.mode == "disconnect" {
                        self.liked.clear();
                        self.label.clear();
                    }
                    if matches!(
                        lib.mode.as_str(),
                        "likes" | "tracks" | "artist" | "album" | "playlist"
                    ) {
                        self.tab = 0;
                        if matches!(self.library.mode.as_str(), "artists" | "albums" | "lists") {
                            if let Some(name) = (0..self.library.total)
                                .filter_map(|i| self.library.rows.get(i))
                                .find(|item| item.id == lib.key)
                            {
                                self.label = name.title;
                            }
                        }
                        if lib.mode == "likes" {
                            self.liked = (0..lib.total)
                                .filter_map(|i| lib.rows.get(i).map(|t| t.id))
                                .collect();
                            self.label = "Me gusta · Solo música".into();
                        }
                        if lib.mode == "playlist" {
                            self.label = "Playlist".into();
                        }
                        if lib.total == 0 {
                            self.error =
                                Some("No se encontraron canciones verificables en esta selección.");
                        }
                    }
                    self.library = lib;
                }
                Ok(lib) if !lib.error.is_empty() => self.google_error = lib.error,
                Err(e) => self.google_error = e.into(),
                _ => self.google_error = "No se pudo consultar la cuenta de Google.".into(),
            }
        }
    }
    fn library_buttons(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for (mode, title) in [
                ("likes", "Me gusta"),
                ("artists", "Artistas"),
                ("albums", "Álbumes"),
                ("lists", "Mis playlists"),
            ] {
                if ui.button(title).clicked() {
                    self.portal(ui.ctx(), mode, "", "");
                }
            }
            let lib = &self.library;
            let (mode, key) = (lib.mode.clone(), lib.key.clone());
            if ui
                .small_button("Actualizar")
                .on_hover_text("Revisar la biblioteca de nuevo")
                .clicked()
            {
                if mode == "playlist" {
                    self.portal(ui.ctx(), "playlist", &key, "");
                } else {
                    self.portal(
                        ui.ctx(),
                        "reload",
                        if mode.is_empty() { "likes" } else { &mode },
                        &key,
                    );
                }
            }
        });
    }
}
impl Preferences {
    pub(super) fn yt_favorite(&mut self, t: &Track) {
        if let Some(i) = self.yt_saved.iter().position(|a| a.id == t.id) {
            self.yt_saved.remove(i);
        } else {
            self.yt_saved.insert(0, t.clone());
        }
    }
}
impl Desktop {
    pub(super) fn yt_retry(&mut self, index: usize) -> bool {
        if self.streams.tried_again {
            return false;
        }
        self.streams.next = None;
        self.yt_begin(index);
        self.streams.tried_again = true;
        true
    }
    pub(super) fn yt_begin(&mut self, index: usize) {
        self.streams.tried_again = false;
        let id = self.queue[index].id.clone();
        let prepared = self
            .streams
            .next
            .take()
            .filter(|n| n.id == id && n.at.elapsed() < Duration::from_secs(90));
        self.stop_track();
        self.position = Some(index);
        self.streams.error = None;
        self.streams.pending = Some(prepared.unwrap_or_else(|| Lookup::new(&self.yt_ctx, id)));
    }
    fn current_seed(&self) -> Option<&str> {
        radio_seed(
            &self.queue,
            self.position,
            self.config.yt_autoplay_off
                || self.repeat
                || self.jam.is_some()
                || self.spotify.running(),
        )
    }

    fn prepare_radio(&mut self, waiting: bool) {
        let Some(seed) = self.current_seed().map(str::to_owned) else {
            self.streams.radio = None;
            return;
        };
        if let Some(r) = &mut self.streams.radio
            && r.seed == seed
        {
            r.waiting |= waiting;
            return;
        }
        let key = seed.clone();
        self.streams.radio = Some(Radio {
            seed,
            waiting,
            result: spawn(&self.yt_ctx, move || request("radio", &key)),
        });
    }

    pub(super) fn finish_youtube_queue(&mut self) {
        self.prepare_radio(true);
        self.yt_ctx.request_repaint();
    }

    fn poll_radio(&mut self) {
        if let Some(r) = &self.streams.radio {
            if self.current_seed() != Some(&r.seed) {
                let waiting = r.waiting;
                self.streams.radio = None;
                // An explicitly queued track takes precedence during a lookup.
                if waiting
                    && self.jam.is_none()
                    && !self.spotify.running()
                    && !self.playing
                    && let Some(i) = self.position
                    && self.queue.get(i + 1).is_some()
                {
                    self.play(i + 1);
                }
                return;
            }
            if !r.waiting {
                return;
            }
            let result = match r.result.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => Err(NETWORK),
                Ok(result) => result,
            };
            self.streams.radio = None;
            match result {
                Ok(rows) => {
                    let songs = recommendations(rows, &self.queue, &self.config.yt_recent);
                    if songs.is_empty() {
                        self.notice("No encontré más canciones similares sin repetir.");
                        return;
                    }
                    // Never grow an unattended radio session indefinitely.
                    let trim = self.queue.len().saturating_sub(195);
                    self.queue.drain(..trim);
                    let index = self.queue.len();
                    self.queue.extend(songs);
                    self.play(index);
                    self.notice("Reproducción automática · Música relacionada");
                }
                Err(_) => {
                    self.notice("No se pudieron cargar las recomendaciones de YouTube Music.")
                }
            }
        } else if self.playing
            && !self.paused
            && self.duration > 0.
            && self.duration - self.elapsed <= 25.
            && self.current_seed().is_some()
        {
            self.prepare_radio(false);
        }
    }

    pub(super) fn yt_poll(&mut self) {
        self.streams.tick();
        self.poll_radio();
        // Keep only the next URL, and only near a transition. Never preload audio.
        if self.playing
            && !self.paused
            && self.jam.is_none()
            && self.duration > 0.
            && self.duration - self.elapsed <= 14.
            && let Some(i) = self.position
            && self.queue.get(i).is_some_and(|s| s.id.starts_with("yt:"))
            && let Some(song) = self.queue.get(i + 1).filter(|s| s.id.starts_with("yt:"))
            && self.streams.next.as_ref().is_none_or(|n| n.id != song.id)
        {
            self.streams.next = Some(Lookup::new(&self.yt_ctx, song.id.clone()));
        } else if self.paused || self.duration - self.elapsed > 16. {
            self.streams.next = None;
        }
        let Some(job) = &self.streams.pending else {
            return;
        };
        let id = &job.id;
        let result = match job.result.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(_) => Err(UNAVAILABLE),
        };
        let current = self
            .position
            .filter(|&i| self.queue.get(i).is_some_and(|s| &s.id == id));
        self.streams.pending = None;
        let Some(index) = current else { return };
        match result {
            Ok(stream) => {
                let t = Track::from_song(&self.queue[index]);
                let mut playable = self.queue[index].clone();
                playable.path = stream.url.into();
                playable.format = if stream.ext == "m4a" {
                    "AAC"
                } else {
                    "YTM-WEBM"
                };
                self.start_audio(index, &playable);
                if self.playing {
                    self.config.yt_recent.retain(|x| x.id != t.id);
                    self.config.yt_recent.insert(0, t);
                    self.config.yt_recent.truncate(50);
                }
            }
            Err(e) => {
                if e == UNAVAILABLE && self.yt_retry(index) {
                    return;
                }
                self.streams.error = Some(e);
                self.notice(e);
            }
        }
    }
    pub(super) fn platforms_panel(&mut self, ui: &mut Ui) {
        if self.streams.open {
            self.youtube(ui);
            return;
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("Plataformas").size(29.).strong().color(TEXT));
            ui.label(RichText::new("BETA 7.1").color(ACCENT).strong());
        });
        ui.add_space(9.);
        for (i, name, sub, c, bg) in [
            (
                0,
                "Spotify Premium",
                "Tu biblioteca y Spotify Connect",
                Color32::from_rgb(76, 217, 144),
                Color32::from_rgb(28, 49, 46),
            ),
            (
                1,
                "YouTube Music",
                "Canciones, playlists y mezclas  ·  Solo audio",
                RED,
                Color32::from_rgb(54, 32, 44),
            ),
        ] {
            let r = area(ui, 85.);
            let resp = hit(ui, r, ("platform", i), name);
            ui.painter()
                .rect_filled(r, 14, if resp.hovered() { LINE } else { bg });
            let at = r.left_center() + vec2(35., 0.);
            if i == 0 {
                icon(ui, at, 28., Icon::Wave, c)
            } else {
                ui.painter().circle_stroke(at, 15., Stroke::new(2_f32, c));
                icon(ui, at, 17., Icon::Play, c)
            }
            text(
                ui,
                at + vec2(33., -11.),
                name,
                18.,
                TEXT,
                true,
                r.width() - 158.,
            );
            text(
                ui,
                at + vec2(33., 13.),
                sub,
                13.,
                MUTED,
                false,
                r.width() - 158.,
            );
            text(
                ui,
                r.right_center() - vec2(77., 0.),
                "Abrir",
                14.,
                c,
                true,
                52.,
            );
            icon(ui, r.right_center() - vec2(24., 0.), 18., Icon::Chevron, c);
            if resp.clicked() {
                if i == 0 {
                    self.enter_spotify(ui.ctx())
                } else {
                    self.streams.open = true
                }
                return;
            }
        }
        ui.add_space(14.);
        ui.label(RichText::new("Tu música").size(19.).strong());
        ui.horizontal_wrapped(|ui| {
            if ui.button("Biblioteca").clicked() {
                self.select(Section::Library)
            }
            if ui.button("Servidores").clicked() {
                self.receiver.show(ui.ctx())
            }
            if ui.button("Guía de uso").clicked() {
                self.guide = Some(guide::Guide::new())
            }
        });
    }
    fn youtube(&mut self, ui: &mut Ui) {
        let p = &mut self.streams;
        ui.horizontal(|ui| {
            if ui.link("‹  Plataformas").clicked() {
                p.open = false;
            }
            if ui.link("Guía de YouTube Music").clicked() {
                self.guide = Some(guide::Guide::at("YouTube Music"));
            }
        });
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("YouTube Music")
                    .size(27.)
                    .strong()
                    .color(TEXT),
            );
            ui.label(RichText::new("●  Solo audio").color(RED).size(13.));
            let mut active = !self.config.yt_autoplay_off;
            if ui
                .checkbox(&mut active, "Reproducción automática")
                .on_hover_text(
                    "Continúa con música similar al terminar la cola. Repetir tiene prioridad.",
                )
                .changed()
            {
                self.config.yt_autoplay_off = !active;
                if !active {
                    p.radio = None;
                }
            }
        });
        let mut search = false;
        ui.horizontal(|ui| {
            let f = ui.add_sized(
                [ui.available_width() - 101., 38.],
                egui::TextEdit::singleline(&mut p.query)
                    .hint_text("Canción, artista o enlace de playlist")
                    .char_limit(360)
                    .margin(Margin::symmetric(12, 10)),
            );
            search = f.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            search |= ui
                .add_enabled(
                    p.job.is_none(),
                    Button::new(RichText::new("Buscar").color(BACKGROUND).strong())
                        .fill(RED)
                        .corner_radius(18)
                        .min_size(vec2(90., 38.)),
                )
                .clicked();
        });
        if search {
            match target(&p.query) {
                Ok((m, k)) => p.search(
                    ui.ctx(),
                    m,
                    k,
                    if m == "playlist" {
                        "Playlist".into()
                    } else {
                        "Resultados".into()
                    },
                ),
                Err(e) => p.error = Some(e),
            }
        }
        ui.horizontal_wrapped(|ui| {
            for (i, s) in ["Canciones", "Guardadas", "Recientes", "Cuenta", "Cola"]
                .iter()
                .enumerate()
            {
                let active = p.tab == i;
                if ui
                    .add(
                        Button::new(RichText::new(*s).color(if active { ACCENT } else { TEXT }))
                            .fill(if active { PURPLE } else { PANEL })
                            .corner_radius(16)
                            .min_size(vec2(0., 31.)),
                    )
                    .clicked()
                {
                    p.tab = i;
                    p.error = None;
                    if i == 3 && Panel::linked() && p.library.mode.is_empty() && p.account.is_none()
                    {
                        p.portal(ui.ctx(), "likes", "", "");
                    }
                }
            }
        });
        if p.tab == 4 {
            p.tab = 0;
            self.select(Section::Queue);
            return;
        }
        if let Some(e) = p.error {
            ui.colored_label(ACCENT, e);
            if e == UNAVAILABLE
                && let Some(id) = self
                    .position
                    .and_then(|i| self.queue.get(i))
                    .and_then(|t| t.id.strip_prefix("yt:"))
                && video(id)
            {
                ui.hyperlink_to(
                    "Abrir en YouTube Music ↗",
                    format!("https://music.youtube.com/watch?v={id}"),
                );
            }
        }
        if p.radio.as_ref().is_some_and(|r| r.waiting) {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Buscando música relacionada…");
                if ui.button("Cancelar").clicked() {
                    p.radio = None;
                }
            });
        }
        if p.pending.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(if p.tried_again {
                    "Reintentando la conexión…"
                } else {
                    "Conectando con YouTube Music…"
                });
                if ui.small_button("Cancelar").clicked() {
                    p.pending = None;
                }
            });
        }
        if !p.google_error.is_empty() {
            ui.colored_label(ACCENT, &p.google_error);
        }
        if p.account.is_some() {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label(if p.rating{"Esperando a Google…"}else{"Buscando solo música… La primera revisión puede tardar. Si abriste Google, completa allí el acceso."});
                if ui.button("Cancelar").clicked() {
                    p.close_account();
                }
            });
        }
        if p.tab == 0
            && matches!(
                p.library.mode.as_str(),
                "tracks" | "likes" | "album" | "artist"
            )
        {
            p.library_buttons(ui);
        }
        if p.tab == 3 {
            let linked = Panel::linked();
            ui.add_space(6.);
            ui.label(RichText::new("Tu música de YouTube").size(20.).strong());
            if linked {
                p.library_buttons(ui);
                ui.label(
                    RichText::new(
                        "Artistas y álbumes de tus Me gusta · Solo canciones identificadas",
                    )
                    .color(MUTED),
                );
            } else {
                ui.label("Consulta tus canciones y playlists con permiso de solo lectura. Elige tu canal en el navegador.");
                if Panel::google_root().join("client.json").is_file()
                    || {
                        #[cfg(windows)] { windows::install().join("google-desktop.json").is_file() }
                        #[cfg(not(windows))] { Path::new("/usr/lib/surco-beta/google-desktop.json").is_file() }
                    }
                {
                    if ui.button("Iniciar sesión con Google").clicked() {
                        p.portal(ui.ctx(), "link", "", "");
                    }
                } else {
                    ui.label("Edición comunitaria sin credenciales. Puedes buscar música sin cuenta o configurar tu cliente de Google.");
                    ui.collapsing("Configurar Google por primera vez", |ui| {
                        ui.hyperlink_to(
                            "1. Habilita YouTube Data API v3 ↗",
                            "https://console.cloud.google.com/apis/library/youtube.googleapis.com",
                        );
                        ui.hyperlink_to(
                            "2. Usa público externo en pruebas y agrega tu correo ↗",
                            "https://console.cloud.google.com/auth/audience",
                        );
                        ui.hyperlink_to(
                            "3. Crea un cliente de escritorio y descarga su JSON ↗",
                            "https://console.cloud.google.com/auth/clients",
                        );
                        if ui.button("Seleccionar JSON e iniciar sesión").clicked() {
                            p.portal(ui.ctx(), "choose", "", "");
                        }
                    });
                }
            }
            ui.collapsing("Cuenta y privacidad", |ui| {
                if linked {
                    if ui.button("Renovar acceso con Google").clicked() {
                        p.portal(ui.ctx(), "link", "", "");
                    }
                    if ui
                        .button("Desvincular y borrar el índice musical")
                        .clicked()
                    {
                        p.portal(ui.ctx(), "disconnect", "", "");
                    }
                }
                ui.hyperlink_to(
                    "Administrar permisos en Google ↗",
                    "https://myaccount.google.com/connections",
                );
                if ui.button("Borrar recientes de esta PC").clicked() {
                    self.config.yt_recent.clear();
                }
                if ui
                    .button("Configurar cliente propio de escritorio…")
                    .clicked()
                {
                    p.portal(ui.ctx(), "choose", "", "");
                }
            });
            let (title, detail) = match p.library.mode.as_str() {
                "lists" => ("Mis playlists", "tracks"),
                "artists" => ("Artistas", "artist"),
                "albums" => ("Álbumes", "album"),
                _ => return,
            };
            ui.separator();
            ui.label(RichText::new(format!("{title}  ·  {}", p.library.total)).strong());
            if p.library.total == 0 {
                ui.label("No se encontraron coincidencias con datos musicales suficientes.");
            }
            let mut chosen = None;
            egui::ScrollArea::vertical()
                .id_salt(("yt-groups", detail))
                .show_rows(ui, 56., p.library.total, |ui, range| {
                    for index in range {
                        let Some(t) = p.library.rows.get(index) else {
                            continue;
                        };
                        let r = area(ui, 56.);
                        let resp = hit(ui, r, ("music-group", index), "Abrir canciones");
                        if resp.hovered() {
                            ui.painter().rect_filled(r, 9, LINE);
                        }
                        self.covers.draw(
                            ui,
                            &t.song(),
                            egui::Rect::from_center_size(
                                r.left_center() + vec2(27., 0.),
                                vec2(46., 46.),
                            ),
                            7,
                        );
                        let at = r.left_center() + vec2(62., 0.);
                        text(
                            ui,
                            at - vec2(0., 10.),
                            &t.title,
                            15.,
                            TEXT,
                            true,
                            r.width() - 80.,
                        );
                        text(
                            ui,
                            at + vec2(0., 10.),
                            &t.artist,
                            13.,
                            MUTED,
                            false,
                            r.width() - 80.,
                        );
                        if resp.clicked() && safe(&t.id) {
                            chosen = Some(t.id.clone());
                        }
                    }
                });
            if let Some(id) = chosen {
                p.portal(ui.ctx(), detail, &id, "");
            }
            return;
        }
        if p.job.is_some() && p.tab == 0 {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Buscando música…");
            });
            return;
        }
        let filtered: Vec<Track>;
        let rows = match p.tab {
            1 | 2 => {
                let local = if p.tab == 1 {
                    &self.config.yt_saved
                } else {
                    &self.config.yt_recent
                };
                if local.iter().all(|t| t.music) {
                    local
                } else {
                    filtered = local.iter().filter(|t| t.music).cloned().collect();
                    &filtered
                }
            }
            _ => &p.results,
        };
        let header = match p.tab {
            1 => "Guardadas en Surco",
            2 => "Escuchadas en esta PC",
            _ => &p.label,
        }
        .to_owned();
        let collection = p.tab == 0
            && p.library.total > 0
            && matches!(
                p.library.mode.as_str(),
                "tracks" | "likes" | "album" | "artist" | "playlist"
            );
        let length = if collection {
            p.library.total
        } else {
            rows.len()
        };
        if length == 0 {
            if p.tab == 0 && !p.library.mode.is_empty() {
                return;
            }
            ui.add_space(14.);
            if p.tab == 0 {
                ui.label(RichText::new("¿Qué quieres escuchar?").size(20.).strong());
                ui.label(RichText::new("Busca música sin iniciar sesión o pega el enlace de una canción o playlist pública.").color(MUTED));
                ui.horizontal_wrapped(|ui| {
                    for name in ["Rock en español", "Lofi", "Jazz", "Boleros", "Metal"] {
                        if ui.button(name).clicked() {
                            p.query = name.into();
                            p.search(ui.ctx(), "search", name.into(), name.into())
                        }
                    }
                });
                ui.add_space(9.);
                ui.label("Con el corazón guardas canciones en esta PC. Pulsa la onda junto a una pista para descubrir música parecida.");
            } else {
                ui.label(if p.tab == 1 {
                    "Pulsa el corazón junto a una canción para guardarla aquí."
                } else {
                    "Aquí aparecerán las últimas 50 canciones que escuches en Surco."
                });
            }
            return;
        }
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{header}  ·  {}", length))
                    .strong()
                    .size(15.),
            );
            if p.tab == 0 && ui.small_button("Limpiar").clicked() {
                p.query.clear();
                p.label.clear();
                p.library = Library::default();
            }
        });
        if p.tab == 0 && p.label.is_empty() {
            p.results.clear();
            return;
        }
        let mut changed = false;
        let hits =
            if collection && matches!(p.library.mode.as_str(), "playlist" | "tracks" | "likes") {
                let likes = p.library.mode == "likes";
                p.library.filter.field(ui, likes);
                changed = p.library.filter.changed;
                p.library.filter.results(ui, false)
            } else {
                None
            };
        let length = hits.as_ref().map_or(length, |positions| positions.len());
        let mut action = None;
        let scroll = egui::ScrollArea::vertical().id_salt((
            "yt",
            hits.is_some(),
            p.tab,
            &p.label,
            &p.library.key,
            rows.first().map(|t| &t.id),
        ));
        let scroll = if changed && hits.is_some() {
            scroll.vertical_scroll_offset(0.)
        } else {
            scroll
        };
        scroll.show_rows(ui, 52., length, |ui, range| {
            for row in range {
                let i = hits.as_ref().map_or(row, |pos| pos[row]);
                let loaded;
                let t = if collection {
                    loaded = p.library.rows.get(i);
                    let Some(track) = loaded.as_ref() else {
                        area(ui, 52.);
                        continue;
                    };
                    track
                } else {
                    &rows[i]
                };
                let song = t.song();
                let r = area(ui, 52.);
                let mut body = r;
                body.max.x -= 123.;
                let resp = hit(ui, body, ("yt", i), "Reproducir desde aquí");
                let active = self
                    .position
                    .and_then(|x| self.queue.get(x))
                    .is_some_and(|s| s.id == song.id);
                if active || resp.hovered() {
                    ui.painter()
                        .rect_filled(r, 9, if active { PURPLE } else { LINE });
                }
                self.covers.draw(
                    ui,
                    &song,
                    egui::Rect::from_center_size(r.left_center() + vec2(26., 0.), Vec2::splat(44.)),
                    6,
                );
                let a = r.left_center() + vec2(60., 0.);
                text(
                    ui,
                    a - vec2(0., 10.),
                    &song.title,
                    14.,
                    if active { ACCENT } else { TEXT },
                    true,
                    body.width() - 64.,
                );
                text(
                    ui,
                    a + vec2(0., 10.),
                    &song.artist,
                    13.,
                    MUTED,
                    false,
                    body.width() - 64.,
                );
                if resp.clicked() {
                    action = Some((i, 0))
                }
                let saved = self.config.yt_saved.iter().any(|s| s.id == t.id);
                {
                    let mut child =
                        ui.new_child(egui::UiBuilder::new().id_salt(("yt-row", i)).max_rect(r));
                    let ui = &mut child;
                    for (n, ico, help) in [
                        (1, Icon::Wave, "Crear mezcla con canciones parecidas"),
                        (
                            2,
                            Icon::Bookmark,
                            if saved {
                                "Quitar de guardadas"
                            } else {
                                "Guardar en esta PC"
                            },
                        ),
                        (3, Icon::Add, "Añadir a la cola"),
                    ] {
                        if button(
                            ui,
                            r.right_center() - vec2(138. - 40. * n as f32, 0.),
                            ico,
                            help,
                            n == 2 && saved,
                        ) {
                            action = Some((i, n));
                        }
                    }
                }
            }
        });
        if let Some((i, op)) = action {
            let Some(t) = (if collection {
                p.library.rows.get(i)
            } else {
                rows.get(i).cloned()
            }) else {
                return;
            };
            match op {
                1 => p.search(
                    ui.ctx(),
                    "radio",
                    t.id,
                    format!("Mix · {}", t.title.chars().take(25).collect::<String>()),
                ),
                2 => self.config.yt_favorite(&t),
                _ if self.jam.is_some() => {
                    p.error = Some("Sal de la Jam de archivos para escuchar YouTube Music.")
                }
                3 => {
                    self.queue.push(t.song());
                    p.error = Some("Añadida a la cola de Surco.");
                }
                _ => {
                    let queue = if collection {
                        match p.library.rows.queue() {
                            Ok(q) => q,
                            Err(e) => {
                                p.error = Some(e);
                                return;
                            }
                        }
                    } else {
                        rows.iter().map(Track::song).collect()
                    };
                    self.stop_track();
                    self.queue = queue;
                    self.play(i);
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Consulta de solo lectura con una cuenta de prueba ya vinculada"]
    fn google_library_live() {
        let ctx = egui::Context::default();
        let mut panel = Panel::default();
        let fetch = |p: &mut Panel, mode: &str, key: &str, page: &str| {
            p.portal(&ctx, mode, key, page);
            let start = Instant::now();
            while p.account.is_some() && start.elapsed() < Duration::from_secs(50) {
                std::thread::sleep(Duration::from_millis(25));
                p.tick();
            }
            assert!(p.account.is_none() && p.google_error.is_empty() && p.error.is_none());
            assert_eq!(p.library.mode, mode);
            assert_eq!(
                p.tab,
                if matches!(mode, "lists" | "artists" | "albums") {
                    3
                } else {
                    0
                }
            );
            let _ = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| p.library_buttons(ui));
            });
            println!("{}: {}", mode, p.results.len() + p.library.total);
        };
        for (mode, detail) in [
            ("lists", "tracks"),
            ("artists", "artist"),
            ("albums", "album"),
        ] {
            fetch(&mut panel, mode, "", "");
            if let Some(item) = panel.library.rows.get(0) {
                assert!(safe(&item.id));
                fetch(&mut panel, detail, &item.id, "");
                assert!(panel.label == item.title);
                assert!(panel.library.total > 0);
            }
        }
        fetch(&mut panel, "likes", "", "");
        assert!((0..panel.library.total).all(|i| panel.library.rows.get(i).unwrap().music));
    }
    fn sample(id: &str, title: &str) -> Track {
        Track {
            id: id.into(),
            title: title.into(),
            artist: "Grupo".into(),
            music: true,
            ..Default::default()
        }
    }
    #[test]
    fn radio_respects_queue_and_source() {
        let mut q = vec![
            sample("AAAAAAAAAAA", "Uno").song(),
            sample("BBBBBBBBBBB", "Dos").song(),
        ];
        assert!(radio_seed(&q, Some(0), false).is_none());
        assert!(radio_seed(&q, Some(1), true).is_none());
        assert_eq!(radio_seed(&q, Some(1), false), Some("BBBBBBBBBBB"));
        q[1].id = "local".into();
        assert!(radio_seed(&q, Some(1), false).is_none());
    }
    #[test]
    fn radio_filters_unverified_recent_and_duplicate_music() {
        let seed = sample("AAAAAAAAAAA", "Uno");
        let recent = sample("BBBBBBBBBBB", "Dos");
        let mut vlog = sample("CCCCCCCCCCC", "Vlog");
        vlog.music = false;
        let song = sample("DDDDDDDDDDD", "Tres");
        let output = recommendations(
            vec![
                seed.clone(),
                recent.clone(),
                vlog,
                song.clone(),
                song,
                sample("EEEEEEEEEEE", "TRES"),
            ],
            &[seed.song()],
            &[recent],
        );
        assert_eq!(output.len(), 1);
        assert_eq!(output[0].id, "yt:DDDDDDDDDDD");
    }
    #[test]
    #[ignore = "Consulta pública de recomendaciones de YouTube Music"]
    fn radio_live() {
        let seed = sample("fJ9rUzIMcZQ", "Bohemian Rhapsody");
        let rows = request("radio", &seed.id).unwrap();
        let list = recommendations(rows, &[seed.song()], &[]);
        assert!(!list.is_empty() && list.len() <= 5 && list.iter().all(|s| s.id != seed.song().id));
    }
    #[test]
    fn reject_legacy_video_without_music_proof() {
        let mut p = Panel::default();
        let old: Track = serde_json::from_str(r#"{"id":"abcdefghijk","title":"vlog"}"#).unwrap();
        let music = Track {
            id: "12345678901".into(),
            title: "Pista".into(),
            music: true,
            ..Default::default()
        };
        p.show_result(Ok(vec![old, music]));
        assert_eq!(p.results.len(), 1);
        assert!(p.results[0].music);
    }
    #[test]
    fn cancel_before_start() {
        let job = Lookup::new(&egui::Context::default(), "yt:fJ9rUzIMcZQ".into());
        drop(job._keep);
        assert!(
            job.result
                .recv_timeout(Duration::from_secs(2))
                .unwrap()
                .is_err()
        );
    }
    #[test]
    fn public_links() {
        assert_eq!(
            target("https://youtu.be/fJ9rUzIMcZQ?t=5").unwrap().0,
            "track"
        );
        assert_eq!(
            target("https://music.youtube.com/playlist?list=PL123")
                .unwrap()
                .0,
            "playlist"
        );
        assert!(target("https://youtube.com.invalid/watch?v=fJ9rUzIMcZQ").is_err());
        assert!(target("file:///tmp/x").is_err());
        assert!(!video("../notvalid"));
    }
    #[test]
    fn media_domains() {
        assert!(allowed(
            "https://r1.googlevideo.com/test",
            &["googlevideo.com"]
        ));
        for s in [
            "https://googlevideo.com.test/",
            "https://googlevideo.com@localhost/",
            "http://googlevideo.com",
            "file:///etc/passwd",
        ] {
            assert!(!allowed(s, &["googlevideo.com"]))
        }
    }
    #[test]
    fn local_saved() {
        let mut p = Preferences::default();
        let t = Track {
            id: "fJ9rUzIMcZQ".into(),
            ..Default::default()
        };
        p.yt_favorite(&t);
        assert_eq!(p.yt_saved.len(), 1);
        assert_eq!(Track::from_song(&t.song()).id, t.id);
        p.yt_favorite(&t);
        assert!(p.yt_saved.is_empty());
    }
}
