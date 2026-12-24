// Saved tracks keep their server identity, but only a locally derived path is ever opened.
// A complete directory is published in one rename after a successful, checked transfer.
use super::*;
use crate::{ACCENT, Desktop, MUTED, PURPLE, Section, egui::Ui, widgets};
use http_body_util::BodyExt;
use std::{
    collections::VecDeque,
    path::Path as FsPath,
    sync::atomic::{AtomicU64, Ordering},
};
use tokio::{io::AsyncWriteExt, sync::oneshot, time::timeout};

fn key(id: &str) -> Option<&str> {
    id.strip_prefix("remote:")
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}
#[cfg(windows)]
fn storage() -> PathBuf {
    crate::windows::data().join("descargas")
}
#[cfg(not(windows))]
fn storage() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")
        })
        .join("com.surco.beta/descargas")
}
fn read_song(dir: &FsPath) -> Option<Song> {
    if !dir.symlink_metadata().ok()?.is_dir() {
        return None;
    }
    let metadata = dir.join("song.json");
    if metadata.metadata().ok()?.len() > 128 * 1024 {
        return None;
    }
    let mut s: Song = serde_json::from_slice(&fs::read(metadata).ok()?).ok()?;
    if key(&s.id)? != dir.file_name()?.to_str()? {
        return None;
    }
    s.path = dir.join("audio");
    let info = s.path.symlink_metadata().ok()?;
    (info.is_file() && s.bytes > 0 && info.len() == s.bytes).then_some(s)
}
struct Partial(PathBuf);
impl Drop for Partial {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
pub(super) struct Job {
    song: Song,
    dir: PathBuf,
    bytes: Arc<AtomicU64>,
    result: mpsc::Sender<Result<Song, ()>>,
    cancel: oneshot::Receiver<()>,
    ctx: egui::Context,
}
impl Job {
    pub(super) async fn run(mut self, src: Arc<Source>) {
        let result = tokio::select! {
            biased;
            _=&mut self.cancel=>Err(()),
            r=save(&src,&self.song,&self.dir,&self.bytes)=>r.map_err(|_|()),
        };
        let _ = self.result.send(result);
        self.ctx.request_repaint();
    }
}
async fn save(src: &Arc<Source>, song: &Song, root: &FsPath, bytes: &AtomicU64) -> Result<Song> {
    let id = key(&song.id).context("Identificador")?;
    let target = root.join(id);
    if let Some(saved) = read_song(&target) {
        return Ok(saved);
    }
    crate::platform::private_dir(root, true)?;
    let tmp = Partial(root.join(format!(".part-{}", random()?)));
    crate::platform::private_dir(&tmp.0, false)?;
    let mut file = tokio::fs::File::create(tmp.0.join("audio")).await?;
    let mut size = 0u64;
    // Retry a dropped connection once, validating the offset before appending.
    for attempt in 0..2 {
        let mut headers = HeaderMap::new();
        if size != 0 {
            headers.insert(header::RANGE, format!("bytes={size}-").parse()?);
        }
        let res = match media(src.clone(), id.to_owned(), headers, true).await {
            Ok(res) => res,
            Err(_) if attempt == 0 => continue,
            Err(_) => anyhow::bail!("Sin conexión"),
        };
        if size > 0 {
            ensure!(res.status() == StatusCode::PARTIAL_CONTENT && song.bytes > size);
            let expected = format!("bytes {size}-{}/{}", song.bytes - 1, song.bytes);
            ensure!(
                res.headers()
                    .get(header::CONTENT_RANGE)
                    .is_some_and(|h| h == expected.as_str())
            );
        } else {
            ensure!(res.status() == StatusCode::OK);
        }
        let length = res
            .headers()
            .get(header::CONTENT_LENGTH)
            .and_then(|h| h.to_str().ok()?.parse::<u64>().ok());
        if let Some(n) = length
            && song.bytes > 0
        {
            ensure!(n == song.bytes - size);
        }
        let start = size;
        let mut body = res.into_body();
        let complete = loop {
            match timeout(Duration::from_secs(35), body.frame()).await {
                Ok(Some(Ok(frame))) => {
                    if let Ok(chunk) = frame.into_data() {
                        size = size.checked_add(chunk.len() as u64).context("Tamaño")?;
                        ensure!(song.bytes == 0 || size <= song.bytes);
                        file.write_all(&chunk).await?;
                        bytes.store(size, Ordering::Relaxed);
                    }
                }
                Ok(None) => break true,
                _ => break false,
            }
        };
        if complete
            && size > 0
            && length.is_none_or(|n| n == size - start)
            && (song.bytes == 0 || size == song.bytes)
        {
            break;
        }
        ensure!(attempt == 0 && size < song.bytes);
    }
    ensure!(size > 0 && (song.bytes == 0 || size == song.bytes));
    file.flush().await?;
    file.sync_all().await?;
    drop(file);
    let mut saved = song.clone();
    saved.path = target.join("audio");
    saved.bytes = size;
    // Surco serves the original file including its embedded art. Other servers
    // may provide a separate cover.
    if src.sonic
        && let Ok(Some(art)) = timeout(Duration::from_secs(6), src.art(id)).await
    {
        let _ = tokio::fs::write(tmp.0.join("cover.jpg"), art).await;
    }
    fs::write(tmp.0.join("song.json"), serde_json::to_vec(&saved)?)?;
    if target.exists() {
        if let Some(existing) = read_song(&target) {
            return Ok(existing);
        }
        // Keep an invalid pre-existing entry aside rather than overwriting it.
        fs::rename(&target, root.join(format!(".incomplete-{}", random()?)))?;
    }
    fs::rename(&tmp.0, &target)?;
    Ok(saved)
}

struct Transfer {
    id: String,
    total: u64,
    bytes: Arc<AtomicU64>,
    result: mpsc::Receiver<Result<Song, ()>>,
    cancel: Option<oneshot::Sender<()>>,
}
enum Confirm {
    Remove(Song),
    List(Vec<Song>),
}
pub(crate) struct Downloads {
    pub saved: HashMap<String, Song>,
    root: PathBuf,
    pending: VecDeque<Song>,
    current: Option<Transfer>,
    confirm: Option<Confirm>,
}
impl Downloads {
    pub fn new() -> Self {
        Self::load(storage())
    }
    fn load(root: PathBuf) -> Self {
        let mut saved = HashMap::new();
        if let Ok(entries) = fs::read_dir(&root) {
            for entry in entries.flatten() {
                if entry.file_name().len() == 64
                    && let Some(song) = read_song(&entry.path())
                {
                    saved.insert(song.id.clone(), song);
                }
            }
        }
        Self {
            root,
            saved,
            pending: Default::default(),
            current: None,
            confirm: None,
        }
    }
    pub(crate) fn contains(&self, s: &Song) -> bool {
        self.saved.contains_key(&s.id)
    }
    fn busy(&self, s: &Song) -> bool {
        self.current.as_ref().is_some_and(|t| t.id == s.id)
            || self.pending.iter().any(|v| v.id == s.id)
    }
    fn available(&self, s: &Song) -> bool {
        is_remote(s) && !self.contains(s) && !self.busy(s) && s.path.starts_with("http:")
    }
    pub(crate) fn action(&mut self, s: Song) {
        if self.contains(&s) {
            self.confirm = Some(Confirm::Remove(s));
        } else if let Some(t) = self.current.as_mut().filter(|t| t.id == s.id) {
            if let Some(stop) = t.cancel.take() {
                let _ = stop.send(());
            }
        } else if self.busy(&s) {
            self.pending.retain(|v| v.id != s.id);
        } else if self.available(&s) {
            self.pending.push_back(s);
        }
    }
    pub(crate) fn button(&self, ui: &Ui, s: &Song, at: egui::Pos2) -> bool {
        use widgets::{Icon, button};
        if self.contains(s) {
            button(
                ui,
                at,
                Icon::Saved,
                "Disponible sin conexión · Eliminar descarga",
                true,
            )
        } else if self.busy(s) {
            button(ui, at, Icon::Close, "Cancelar descarga", true)
        } else if self.available(s) {
            button(
                ui,
                at,
                Icon::Download,
                &format!(
                    "Descargar para escuchar sin conexión  ·  {}",
                    size_text(s.bytes)
                ),
                false,
            )
        } else {
            false
        }
    }
    fn remove(&mut self, s: &Song) -> Result<()> {
        let dir = self.root.join(key(&s.id).context("Pista")?);
        ensure!(self.contains(s) && dir.symlink_metadata()?.is_dir());
        let trash = self.root.join(format!(".removed-{}", random()?));
        fs::rename(dir, &trash)?;
        self.saved.remove(&s.id);
        let _ = fs::remove_dir_all(trash);
        Ok(())
    }
}
fn size_text(n: u64) -> String {
    if n == 0 {
        "Tamaño desconocido".into()
    } else if n >= 1_000_000_000 {
        format!("{:.2} GB", n as f64 / 1e9)
    } else {
        format!("{:.1} MB", n as f64 / 1e6)
    }
}
impl Desktop {
    pub(crate) fn download_list(&mut self, ui: &mut Ui, at: egui::Rect) {
        if !self.visible.iter().any(|&i| {
            self.downloads.available(&self.library[i])
                && self.receiver.may_download(&self.library[i])
        }) {
            return;
        }
        let label = if self.section == Section::Albums && self.group.is_some() {
            "Descargar álbum"
        } else {
            "Descargar lista"
        };
        let button = egui::Button::new(egui::RichText::new(label).size(13.).color(ACCENT))
            .fill(PURPLE)
            .corner_radius(15);
        if ui.put(at, button).clicked() {
            let songs = self
                .visible
                .iter()
                .map(|&i| &self.library[i])
                .filter(|s| self.downloads.available(s) && self.receiver.may_download(s))
                .cloned()
                .collect();
            self.downloads.confirm = Some(Confirm::List(songs));
        }
    }
    pub(crate) fn poll_downloads(&mut self, ctx: &egui::Context) {
        if let Some(t) = &self.downloads.current {
            match t.result.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(150));
                    return;
                }
                Ok(Ok(s)) => {
                    self.downloads.saved.insert(s.id.clone(), s);
                    if self.receiver.filter == Filter::Downloads {
                        self.merge_music(ctx);
                    }
                    if self.downloads.pending.is_empty() {
                        self.notice("Descarga completada. Disponible sin conexión.");
                    }
                }
                _ if t.cancel.is_none() => self.notice("Descarga cancelada."),
                _ => {
                    self.notice(
                        "No se completó la descarga. Revisa la conexión y el espacio disponible.",
                    );
                }
            }
            self.downloads.current = None;
        }
        while let Some(song) = self.downloads.pending.pop_front() {
            if self.downloads.contains(&song) {
                continue;
            }
            let (result, rx) = mpsc::channel();
            let (stop, cancel) = oneshot::channel();
            let bytes = Arc::new(AtomicU64::new(0));
            let t = Transfer {
                id: song.id.clone(),
                total: song.bytes,
                bytes: bytes.clone(),
                result: rx,
                cancel: Some(stop),
            };
            let feed = self.receiver.download_feed(&song);
            let job = Job {
                song,
                dir: self.downloads.root.clone(),
                bytes,
                result,
                cancel,
                ctx: ctx.clone(),
            };
            if feed.is_some_and(|feed| feed.download.try_send(job).is_ok()) {
                self.downloads.current = Some(t);
            } else {
                self.notice("Se omitió una pista sin conexión o sin permiso de descarga.");
                continue;
            }
            ctx.request_repaint();
            break;
        }
    }
    pub(crate) fn download_bar(&mut self, ui: &mut Ui) {
        let d = &mut self.downloads;
        if let Some(t) = &mut d.current {
            ui.horizontal(|ui| {
                let n = t.bytes.load(Ordering::Relaxed);
                let label = if d.pending.is_empty() {
                    "Descargando".to_owned()
                } else {
                    format!("Descargando · {} en cola", d.pending.len())
                };
                ui.colored_label(ACCENT, label);
                if t.total > 0 {
                    ui.add(
                        egui::ProgressBar::new(n as f32 / t.total as f32)
                            .desired_width(132.)
                            .show_percentage()
                            .fill(PURPLE),
                    );
                } else {
                    ui.colored_label(MUTED, size_text(n));
                }
                if ui
                    .button(if d.pending.is_empty() {
                        "Cancelar"
                    } else {
                        "Cancelar todo"
                    })
                    .clicked()
                {
                    d.pending.clear();
                    if let Some(stop) = t.cancel.take() {
                        let _ = stop.send(());
                    }
                }
            });
        }
    }
    pub(crate) fn download_dialog(&mut self, ctx: &egui::Context) {
        let Some(confirm) = &self.downloads.confirm else {
            return;
        };
        let (title, message, action) = match confirm {
            Confirm::Remove(s) => (
                "¿Eliminar descarga?",
                format!(
                    "Se quitará «{}» de las descargas de esta PC. La canción original seguirá en el servidor.",
                    s.title
                ),
                "Eliminar de la PC",
            ),
            Confirm::List(songs) => {
                let total = if songs.iter().any(|s| s.bytes == 0) {
                    0
                } else {
                    songs.iter().fold(0u64, |n, s| n.saturating_add(s.bytes))
                };
                (
                    "Descargar para escuchar sin conexión",
                    format!(
                        "{}  ·  {}\nSe omiten las pistas locales, las ya descargadas y las que solo puedes escuchar.",
                        if songs.len() == 1 {
                            "1 canción".to_owned()
                        } else {
                            format!("{} canciones", songs.len())
                        },
                        size_text(total)
                    ),
                    "Descargar",
                )
            }
        };
        let mut accept = false;
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::new("offline-confirm")).show(ctx, |ui| {
            ui.set_width(390.);
            ui.heading(title);
            ui.add_space(6.);
            ui.label(message);
            ui.add_space(8.);
            ui.horizontal(|ui| {
                accept = ui.add(egui::Button::new(action).fill(PURPLE)).clicked();
                close = ui.button("Cancelar").clicked();
            });
        });
        if accept {
            match self.downloads.confirm.take().unwrap() {
                Confirm::List(songs) => {
                    for s in songs {
                        if self.downloads.available(&s) {
                            self.downloads.pending.push_back(s);
                        }
                    }
                    ctx.request_repaint();
                }
                Confirm::Remove(s) => {
                    if self.downloads.remove(&s).is_ok() {
                        let online = self.receiver.track(&s.id);
                        if let Some(remote) = online {
                            for item in &mut self.queue {
                                if item.id == s.id {
                                    *item = remote.clone();
                                }
                            }
                        } else {
                            if self.position.is_some_and(|i| self.queue[i].id == s.id) {
                                if let Some(a) = &self.audio {
                                    let _ = a.stop();
                                }
                                self.playing = false;
                                self.position = None;
                            } else if let Some(i) = self.position {
                                self.position =
                                    Some(self.queue[..i].iter().filter(|v| v.id != s.id).count());
                            }
                            self.queue.retain(|item| item.id != s.id);
                        }
                        self.merge_music(ctx);
                        self.notice("Se eliminó la copia de esta PC.");
                    } else {
                        self.notice("No se pudo eliminar la descarga.");
                    }
                }
            }
        } else if close || modal.should_close() {
            self.downloads.confirm = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dummy() -> Song {
        Song {
            id: format!("remote:{}", "a".repeat(64)),
            title: "Prueba".into(),
            artist: "Surco".into(),
            album: "Disco".into(),
            album_artist: None,
            number: None,
            disc: None,
            seconds: 10,
            bytes: 4,
            version: 0,
            format: "MP3",
            path: "http://127.0.0.1:1234/private-token/track".into(),
        }
    }
    #[test]
    fn partial_or_invalid_copies_are_ignored() {
        let root = Partial(std::env::temp_dir().join(random().unwrap()));
        let s = dummy();
        let dir = root.0.join(key(&s.id).unwrap());
        fs::create_dir_all(&dir).unwrap();
        let encoded = serde_json::to_string(&s).unwrap();
        assert!(!encoded.contains("private-token"));
        fs::write(dir.join("song.json"), encoded).unwrap();
        fs::write(dir.join("audio"), [1, 2, 3]).unwrap();
        assert!(Downloads::load(root.0.clone()).saved.is_empty());
        fs::write(dir.join("audio"), [1, 2, 3, 4]).unwrap();
        let mut manager = Downloads::load(root.0.clone());
        assert!(manager.contains(&s));
        assert_eq!(manager.saved[&s.id].path, dir.join("audio"));
        assert!(key("remote:../../escape").is_none());
        manager.remove(&s).unwrap();
        assert!(Downloads::load(root.0.clone()).saved.is_empty());
    }
    #[test]
    fn deduplicates_and_cancels_pending_tracks() {
        let mut d = Downloads::load(std::env::temp_dir().join(random().unwrap()));
        let s = dummy();
        d.action(s.clone());
        assert!(d.busy(&s) && !d.available(&s));
        d.action(s.clone());
        assert!(d.available(&s) && d.pending.is_empty());
    }
    #[test]
    #[ignore = "requires a paired Termux server"]
    fn termux_save_disconnect_restart_play_remove() {
        let temporary = Partial(std::env::temp_dir().join(random().unwrap()));
        let ctx = egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let mut d = Desktop::new(&cc, Some(temporary.0.clone()));
        d.scan = None;
        d.downloads = Downloads::load(temporary.0.clone());
        let feed = Feed::start(&ctx, Profile::load("termux.json").unwrap());
        let tracks = feed
            .results
            .recv_timeout(Duration::from_secs(65))
            .unwrap()
            .unwrap();
        let s = tracks
            .iter()
            .filter(|s| s.seconds > 20 && s.format == "MP3" && s.bytes > 0)
            .min_by_key(|s| s.bytes)
            .unwrap()
            .clone();
        d.receiver
            .attach(Profile::load("termux.json").unwrap(), feed, tracks);
        d.downloads.action(s.clone());
        for _ in 0..1200 {
            d.poll_downloads(&ctx);
            if d.downloads.current.is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(75));
        }
        assert!(d.downloads.contains(&s), "download failed");
        d.merge_music(&ctx);
        assert_eq!(d.library.iter().filter(|v| v.id == s.id).count(), 1);
        drop(d); // also drops the transport, authenticated session and loopback player
        let mut offline = Desktop::new(&cc, Some(temporary.0.clone()));
        offline.scan = None;
        offline.audio = Some(crate::Audio::new(Some(c"null")).unwrap());
        offline.downloads = Downloads::load(temporary.0.clone());
        offline.receiver.filter = Filter::Downloads;
        offline.merge_music(&ctx);
        offline.rebuild_visible();
        assert!(offline.receiver.track(&s.id).is_none());
        assert_eq!(offline.library.len(), 1);
        assert_eq!(offline.library[0].bytes, s.bytes);
        assert!(offline.library[0].path.is_file());
        offline.play_visible(None);
        for _ in 0..90 {
            offline.poll_audio(&ctx);
            if offline.elapsed > 0.2 {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(offline.elapsed > 0.2, "offline playback");
        offline.seek(12.);
        std::thread::sleep(Duration::from_millis(450));
        assert!(
            offline
                .audio
                .as_ref()
                .unwrap()
                .seconds(c"time-pos")
                .unwrap_or_default()
                >= 11.
        );
        offline.audio.as_ref().unwrap().stop().unwrap();
        offline.downloads.remove(&s).unwrap();
        assert!(Downloads::load(temporary.0.clone()).saved.is_empty());
        println!("Verified offline playback, seek, persistence, deduplication and removal");
    }
}
