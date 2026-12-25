#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod audio;
mod covers;
mod equalizer;
mod guide;
mod jam;
mod layout;
mod list_filter;
#[cfg(target_os = "linux")]
mod media;
mod modes;
mod platform;
mod receiver;
mod spotify;
mod streaming;
#[cfg(windows)]
mod windows;
use jam::Control;
mod widgets;

use audio::{Audio, PlaybackEvent};
use eframe::egui::{self, Color32, Frame, Margin, RichText, Stroke, Ui, Vec2};
use serde::{Deserialize, Serialize};
use std::process::Command;
use std::{
    collections::{BTreeMap, HashSet},
    path::PathBuf,
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};
use surco::{Library, Song, scan};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

const BACKGROUND: Color32 = Color32::from_rgb(17, 17, 24);
const PANEL: Color32 = Color32::from_rgb(25, 24, 34);
const LINE: Color32 = Color32::from_rgb(45, 42, 56);
const TEXT: Color32 = Color32::from_rgb(248, 244, 255);
const MUTED: Color32 = Color32::from_rgb(177, 170, 194);
const ACCENT: Color32 = Color32::from_rgb(211, 177, 255);
const PURPLE: Color32 = Color32::from_rgb(62, 44, 85);
const APP_ID: &str = "com.surco.Beta";
const BUILD_LABEL: &str = "Surco Beta 7.1 · revisión 2026-12-25";

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Preferences {
    guide_pending: bool,
    yt_saved: Vec<streaming::Track>,
    yt_autoplay_off: bool,
    yt_recent: Vec<streaming::Track>,
    folder: Option<PathBuf>,
    favorites: HashSet<String>,
    spotify_saved: Vec<(String, String)>,
    volume: Option<f32>,
    jam_name: String,
    equalizer: equalizer::Equalizer,
}

#[derive(Clone, Copy, PartialEq)]
enum Section {
    Library,
    Explore,
    Platforms,
    Spotify,
    Albums,
    Artists,
    Favorites,
    Queue,
    Jam,
}

impl Section {
    fn name(self) -> &'static str {
        match self {
            Self::Library => "Biblioteca",
            Self::Explore => "Explorar",
            Self::Platforms => "Plataformas",
            Self::Spotify => "Spotify",
            Self::Albums => "Álbumes",
            Self::Artists => "Artistas",
            Self::Favorites => "Favoritas",
            Self::Queue => "Cola",
            Self::Jam => "Jam",
        }
    }
}

#[derive(Clone)]
struct Group {
    title: String,
    subtitle: String,
    tracks: Vec<usize>,
}

enum TrackAction {
    Download,
    Remove,
    Toggle,
    Play,
    Favorite,
    Enqueue,
}

type ScanResult = Result<(PathBuf, Library), String>;

struct Desktop {
    yt_ctx: egui::Context,
    guide: Option<guide::Guide>,
    receiver: receiver::Manager,
    users: receiver::users::Panel,
    #[cfg(target_os = "linux")]
    keys: media::Keys,
    streams: streaming::Panel,
    spotify: spotify::Spotify,
    explore: receiver::explore::Explore,
    downloads: receiver::downloads::Downloads,
    config: Preferences,
    eq_open: bool,
    eq_pending: Option<Instant>,
    jam: Option<jam::Room>,
    jam_name: String,
    invitation: String,
    library: Vec<Song>,
    searchable: Vec<String>,
    visible: Vec<usize>,
    albums: Vec<Group>,
    artists: Vec<Group>,
    featured: Vec<usize>,
    group: Option<Group>,
    section: Section,
    search: String,
    query_dirty: bool,
    scan: Option<Receiver<ScanResult>>,
    chooser: Option<Receiver<Option<PathBuf>>>,
    #[cfg(windows)]
    windows_server: windows::ServerPanel,
    modes: modes::Modes,
    folder_dialog: bool,
    folder_input: String,
    folder_error: Option<String>,
    audio: Option<Audio>,
    covers: covers::Covers,
    before_mute: f32,
    queue: Vec<Song>,
    position: Option<usize>,
    playing: bool,
    paused: bool,
    repeat: bool,
    shuffle: bool,
    elapsed: f64,
    duration: f64,
    next_poll: Instant,
    volume: f32,
    message: Option<(String, Instant)>,
}

impl Desktop {
    fn new(cc: &eframe::CreationContext<'_>, folder: Option<PathBuf>) -> Self {
        widgets::fonts(&cc.egui_ctx);
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = BACKGROUND;
        visuals.window_fill = PANEL;
        visuals.override_text_color = Some(TEXT);
        visuals.extreme_bg_color = Color32::from_rgb(20, 19, 28);
        visuals.widgets.inactive.bg_fill = LINE;
        visuals.slider_trailing_fill = true;
        visuals.widgets.inactive.weak_bg_fill = PANEL;
        visuals.widgets.hovered.weak_bg_fill = PURPLE;
        visuals.widgets.active.weak_bg_fill = PURPLE;
        visuals.selection.bg_fill = PURPLE;
        visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
        cc.egui_ctx.set_visuals(visuals);
        let mut style = (*cc.egui_ctx.style()).clone();
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(10.0, 5.0);
        cc.egui_ctx.set_style(style);

        let mut config: Preferences = cc
            .storage
            .and_then(|storage| eframe::get_value(storage, "surco"))
            .unwrap_or_else(|| Preferences {
                guide_pending: true,
                ..Default::default()
            });
        config.equalizer.sanitize();
        let preferred = folder.or_else(|| config.folder.clone());
        let volume = config.volume.unwrap_or(85.0).clamp(0.0, 100.0);
        let (audio, message) = (None, None);
        let mut app = Self {
            yt_ctx: cc.egui_ctx.clone(),
            guide: config.guide_pending.then(guide::Guide::new),
            receiver: Default::default(),
            users: Default::default(),
            #[cfg(target_os = "linux")]
            keys: Default::default(),
            streams: Default::default(),
            spotify: Default::default(),
            explore: Default::default(),
            downloads: receiver::downloads::Downloads::new(),
            jam_name: if config.jam_name.is_empty() {
                "Oyente".to_owned()
            } else {
                config.jam_name.clone()
            },
            eq_open: false,
            eq_pending: Some(Instant::now()),
            jam: None,
            invitation: String::new(),
            config,
            library: Vec::new(),
            searchable: Vec::new(),
            visible: Vec::new(),
            albums: Vec::new(),
            artists: Vec::new(),
            featured: Vec::new(),
            group: None,
            section: Section::Platforms,
            search: String::new(),
            query_dirty: true,
            scan: None,
            chooser: None,
            #[cfg(windows)]
            windows_server: Default::default(),
            modes: modes::Modes::load(),
            folder_dialog: false,
            folder_input: String::new(),
            folder_error: None,
            audio,
            covers: covers::Covers::new(&cc.egui_ctx, &[], None),
            before_mute: 85.,
            queue: Vec::new(),
            position: None,
            playing: false,
            paused: false,
            repeat: false,
            shuffle: false,
            elapsed: 0.0,
            duration: 0.0,
            next_poll: Instant::now(),
            volume,
            message,
        };
        if app.modes.mode=="servidor"{return app;}
        app.merge_music(&cc.egui_ctx);
        app.receiver.startup(&cc.egui_ctx);
        if let Some(path) = preferred {
            app.load_folder(path, &cc.egui_ctx);
        }
        app
    }

    fn show_folder_dialog(&mut self) {
        // Keep the attempted path when retrying a failed scan, even if another
        // library is currently loaded.
        if self.folder_error.is_none() && self.scan.is_none() {
            self.folder_input = self.config.folder.as_ref()
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_default();
        }
        self.folder_dialog = true;
    }

    fn load_folder(&mut self, path: PathBuf, ctx: &egui::Context) {
        self.folder_error = None;
        self.folder_input = path.to_string_lossy().into_owned();
        let (send, receive) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = path
                .canonicalize()
                .and_then(|path| scan(&path).map(|library| (path, library)))
                .map_err(|error| format!("No se pudo abrir la carpeta: {error}"));
            let _ = send.send(result);
            ctx.request_repaint();
        });
        self.scan = Some(receive);
    }

    #[cfg(not(windows))]
    fn open_chooser(&mut self, ctx: &egui::Context) {
        if self.chooser.is_some() {
            return;
        }
        let (send, receive) = mpsc::channel();
        let ctx = ctx.clone();
        let attempted = PathBuf::from(&self.folder_input);
        let initial = attempted.is_dir().then_some(attempted)
            .or_else(|| self.config.folder.clone()).or_else(default_music_folder);
        std::thread::spawn(move || {
            let mut command = Command::new("zenity");
            command.args([
                "--file-selection",
                "--directory",
                "--title=Carpeta de música",
            ]);
            if let Some(path) = initial {
                command.arg(format!("--filename={}/", path.display()));
            }
            let path = command
                .output()
                .ok()
                .filter(|output| output.status.success())
                .and_then(|output| {
                    let path = String::from_utf8(output.stdout).ok()?;
                    Some(PathBuf::from(path.trim_end_matches('\n')))
                });
            let _ = send.send(path);
            ctx.request_repaint();
        });
        self.chooser = Some(receive);
    }

    fn notice(&mut self, message: impl Into<String>) {
        self.message = Some((message.into(), Instant::now()));
    }

    fn update_jobs(&mut self, ctx: &egui::Context) {
        if let Some(result) = self.scan.as_ref().and_then(|scan| scan.try_recv().ok()) {
            self.scan = None;
            match result {
                Ok((path, library)) => {
                    self.config.folder = Some(path);
                    self.receiver.local = library.songs;
                    self.merge_music(ctx);
                }
                Err(error) => {
                    self.folder_error = Some(format!("{error}. Comprueba que la carpeta exista, que el disco esté conectado y que tu usuario tenga permiso de lectura."));
                    self.folder_dialog = true;
                },
            }
        }
        if let Some(path) = self
            .chooser
            .as_ref()
            .and_then(|chooser| chooser.try_recv().ok())
        {
            self.chooser = None;
            if let Some(path) = path {
                self.folder_dialog = false;
                self.load_folder(path, ctx);
            }
        }
    }

    fn rebuild_visible(&mut self) {
        if !self.query_dirty {
            return;
        }
        self.query_dirty = false;

        let query = normalize(self.search.trim());
        self.visible = if !query.is_empty() {
            self.searchable
                .iter()
                .enumerate()
                .filter_map(|(index, text)| {
                    query
                        .split_whitespace()
                        .all(|word| text.contains(word))
                        .then_some(index)
                })
                .collect()
        } else if let Some(group) = &self.group {
            group.tracks.clone()
        } else if self.section == Section::Favorites {
            self.library
                .iter()
                .enumerate()
                .filter_map(|(index, song)| {
                    self.config.favorites.contains(&song.id).then_some(index)
                })
                .collect()
        } else if matches!(self.section, Section::Albums | Section::Artists) {
            Vec::new()
        } else {
            (0..self.library.len()).collect()
        };
    }

    fn select(&mut self, section: Section) {
        if section == Section::Platforms {
            self.streams.open = false;
        }
        if self.section != section || self.group.is_some() || !self.search.is_empty() {
            self.section = section;
            self.group = None;
            self.search.clear();
            self.query_dirty = true;
        }
    }

    fn play_visible(&mut self, selected: Option<usize>) {
        if self.jam.is_some() {
            self.notice("Usa + para compartir una canción en la Jam.");
            return;
        }
        if self.visible.is_empty() {
            return;
        }
        let selected = selected.map(|index| self.library[index].id.clone());
        self.queue = self
            .visible
            .iter()
            .map(|index| self.library[*index].clone())
            .collect();
        self.position = None;
        if self.shuffle {
            shuffle(&mut self.queue);
            if let Some(index) = selected
                .as_ref()
                .and_then(|id| self.queue.iter().position(|song| &song.id == id))
            {
                self.queue.swap(0, index);
            }
        }
        let index = selected
            .as_ref()
            .and_then(|id| self.queue.iter().position(|song| &song.id == id))
            .unwrap_or(0);
        self.play(index);
    }

    fn play(&mut self, index: usize) {
        let Some(song) = self.queue.get(index) else {
            return;
        };
        if self.spotify.running() {
            self.spotify.stop();
        }
        if song.id.starts_with("yt:") {
            self.yt_begin(index);
            return;
        }
        self.streams.cancel();
        let playable = self
            .downloads
            .saved
            .get(&song.id)
            .filter(|s| s.path.is_file())
            .unwrap_or(song)
            .clone();
        self.start_audio(index, &playable);
    }
    fn start_audio(&mut self, index: usize, playable: &Song) {
        if self.audio.is_none() {
            match Audio::new(None) {
                Ok(audio) => {
                    let _ = audio.volume(self.volume);
                    let _ = audio.equalize(&self.config.equalizer);
                    self.audio = Some(audio);
                }
                Err(message) => {
                    self.notice(message);
                    return;
                }
            }
        }
        let Some(audio) = &mut self.audio else {
            self.notice(platform::AUDIO_ERROR);
            return;
        };
        audio.poll();
        let result = audio.load(&playable.path, playable.format);
        if let Err(error) = result {
            self.notice(error);
            return;
        }
        self.position = Some(index);
        self.playing = true;
        self.paused = false;
        self.elapsed = 0.0;
        self.duration = playable.seconds as f64;
        self.next_poll = Instant::now();
    }

    fn advance(&mut self, from_end: bool) {
        if self.queue.is_empty() {
            return;
        }
        let index = self.position.map_or(0, |index| index + 1);
        if index < self.queue.len() {
            self.play(index);
        } else if self.repeat {
            self.play(0);
        } else if from_end
            || (self.jam.is_none()
                && !self.config.yt_autoplay_off
                && self.queue.last().is_some_and(|s| s.id.starts_with("yt:")))
        {
            self.playing = false;
            self.elapsed = self.duration;
            if !from_end {
                self.stop_track();
                self.position = Some(index - 1);
            }
            self.finish_youtube_queue();
        }
    }

    fn previous(&mut self) {
        let Some(index) = self.position else { return };
        if self.elapsed > 3.0 || index == 0 {
            if self.playing {
                self.seek(0.0);
            } else {
                self.play(index);
            }
        } else {
            self.play(index - 1);
        }
    }

    fn toggle(&mut self) {
        if self.streams.loading() {
            self.streams.cancel();
            return;
        }
        if self.playing {
            if let Some(audio) = &self.audio {
                let paused = !self.paused;
                match audio.set_paused(paused) {
                    Ok(()) => {
                        self.paused = paused;
                        self.next_poll = Instant::now();
                    }
                    Err(error) => self.notice(error),
                }
            }
        } else if self.queue.is_empty() {
            self.play_visible(None);
        } else {
            self.play(self.position.unwrap_or(0));
        }
    }

    fn seek(&mut self, seconds: f64) {
        if let Some(audio) = &self.audio {
            match audio.seek(seconds) {
                Ok(()) => self.elapsed = seconds,
                Err(error) => self.notice(error),
            }
        }
    }

    fn poll_audio(&mut self, ctx: &egui::Context) {
        if !self.playing {
            // Keep the same native player while the next remote URL is being resolved.
            if self.jam.is_none() && self.audio.is_some() && !self.streams.loading() && !cfg!(test)
            {
                self.audio = None;
            }
            return;
        }
        let now = Instant::now();
        if self.next_poll > now {
            ctx.request_repaint_after(self.next_poll - now);
            return;
        }
        let interval = if self.paused {
            Duration::from_millis(450)
        } else {
            Duration::from_millis(120)
        };
        self.next_poll = now + interval;
        ctx.request_repaint_after(interval);
        let Some(audio) = &mut self.audio else { return };
        let event = audio.poll();
        match event {
            Some(PlaybackEvent::Finished) => {
                if self.jam.as_ref().is_some_and(|room| !room.host) {
                    self.playing = false;
                } else {
                    self.advance(true);
                }
            }
            Some(PlaybackEvent::Error) => {
                self.playing = false;
                if self
                    .position
                    .and_then(|i| self.queue.get(i))
                    .is_some_and(|s| s.id.starts_with("yt:"))
                {
                    if self.elapsed < 1.
                        && let Some(index) = self.position
                        && self.yt_retry(index)
                    {
                        return;
                    }
                    self.streams.audio_error();
                    self.notice("YouTube Music no pudo reproducir la canción.");
                } else if self
                    .position
                    .and_then(|i| self.queue.get(i))
                    .is_some_and(|s| s.id.starts_with("catalog:"))
                {
                    self.notice(
                        "No se pudo escuchar la pista. Comprueba la conexión o prueba otra fuente.",
                    );
                } else if self
                    .position
                    .and_then(|i| self.queue.get(i))
                    .is_some_and(receiver::is_remote)
                {
                    self.notice("No se pudo reproducir desde el servidor. Comprueba su conexión y actualiza la biblioteca.");
                } else {
                    self.notice("No se pudo reproducir esa pista. Comprueba el archivo y la salida de audio.");
                }
            }
            None => {
                self.paused = audio.paused();
                if let Some(time) = audio.seconds(c"time-pos") {
                    self.elapsed = time;
                }
                if let Some(duration) = audio.seconds(c"duration") {
                    self.duration = duration;
                }
            }
        }
    }

    fn folder_window(&mut self, ctx: &egui::Context) {
        let mut open = self.folder_dialog;
        let mut confirm = false;
        egui::Window::new("Carpeta de música")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label("Elige cualquier carpeta que tu usuario pueda leer.");
                ui.label("Puede estar en tu PC, un disco externo o una unidad montada.");
                ui.label("Escanearla no la comparte automáticamente con otros usuarios.");
                if self.scan.is_some() {
                    ui.label("Leyendo tu carpeta de música…");
                }
                if let Some(error) = &self.folder_error {
                    ui.add(egui::Label::new(RichText::new(error).color(Color32::from_rgb(255, 150, 150))).wrap());
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.folder_input)
                        .hint_text("/ruta/a/tu/música")
                        .desired_width(440.0),
                );
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(self.chooser.is_none() && self.scan.is_none(), egui::Button::new("Examinar…"))
                        .clicked()
                    {
                        self.open_chooser(ctx);
                    }
                    confirm = ui
                        .add_enabled(
                            !self.folder_input.is_empty() && self.scan.is_none() && self.chooser.is_none(),
                            egui::Button::new("Abrir carpeta"),
                        )
                        .clicked();
                });
            });
        if confirm {
            self.load_folder(PathBuf::from(&self.folder_input), ctx);
        }
        self.folder_dialog = open && !confirm;
    }
}

impl eframe::App for Desktop {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.modes.mode=="servidor" {
            self.modes.show(ctx);
            if self.modes.mode=="servidor" {
                if !self.modes.open {ctx.send_viewport_cmd(egui::ViewportCommand::Close);}
                return;
            }
            self.merge_music(ctx);
            self.receiver.startup(ctx);
            if let Some(path)=self.config.folder.clone(){self.load_folder(path,ctx);}
        }
        self.update_jobs(ctx);
        self.poll_receiver(ctx);
        self.poll_explore(ctx);
        self.poll_downloads(ctx);
        self.spotify.tick(ctx);
        self.yt_poll();
        self.poll_audio(ctx);
        #[cfg(target_os = "linux")]
        self.media_keys(ctx);
        self.update_jam(ctx);
        self.covers.update(ctx);
        if self.guide.is_none() && ctx.input(|i| i.key_pressed(egui::Key::F1)) {
            self.guide = Some(guide::Guide::new());
        }
        if self.guide.is_none()
            && ctx.memory(|memory| memory.focused().is_none())
            && ctx.input(|input| input.key_pressed(egui::Key::Space))
        {
            if self.spotify.running() {
                self.spotify.toggle();
            } else {
                self.control(Control::Toggle);
            }
        }
        self.footer(ctx);
        self.side(ctx);
        self.main_panel(ctx);
        if self.folder_dialog {
            self.folder_window(ctx);
        }
        self.update_equalizer(ctx);
        self.streams.rating_ui(ctx,self.spotify.like_message());
        self.receiver_window(ctx);
        self.users_window(ctx);
        #[cfg(windows)]
        self.windows_server_window(ctx);
        self.download_dialog(ctx);
        { self.modes.show(ctx); if self.modes.open {return;} }
        self.guide_window(ctx);
    }

    fn save(&mut self, store: &mut dyn eframe::Storage) {
        self.config.volume = Some(self.volume);
        eframe::set_value(store, "surco", &self.config);
    }
}

fn normalize(text: &str) -> String {
    text.nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

fn count_text(count: usize) -> String {
    format!(
        "{count} {}",
        if count == 1 { "canción" } else { "canciones" }
    )
}

fn time_label(seconds: f64) -> String {
    let seconds = seconds.max(0.0) as u64;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn draw_record(painter: &egui::Painter, center: egui::Pos2, radius: f32) {
    painter.circle(
        center,
        radius,
        Color32::from_rgb(30, 23, 42),
        Stroke::new(1.0_f32, ACCENT),
    );
    for portion in [0.48, 0.60, 0.72, 0.84, 0.94] {
        painter.circle_stroke(
            center,
            radius * portion,
            Stroke::new(1.0_f32, Color32::from_rgb(86, 66, 109)),
        );
    }
    painter.circle_filled(center, radius * 0.34, ACCENT);
    painter.circle_filled(center, radius * 0.055, PANEL);
}

fn shuffle<T>(items: &mut [T]) {
    for index in (1..items.len()).rev() {
        let Ok(value) = getrandom::u64() else { return };
        items.swap(index, (value % (index as u64 + 1)) as usize);
    }
}

#[cfg(windows)]
fn default_music_folder() -> Option<PathBuf> {
    windows::music_folder()
}
#[cfg(not(windows))]
fn default_music_folder() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let folder = Command::new("xdg-user-dir")
        .arg("MUSIC")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|output| PathBuf::from(output.trim_end_matches('\n')))
        .filter(|path| Some(path) != home.as_ref() && path.is_dir());
    folder.or_else(|| {
        home.and_then(|home| {
            ["Música", "Music"]
                .into_iter()
                .map(|folder| home.join(folder))
                .find(|path| path.is_dir())
        })
    })
}

fn main() -> eframe::Result {
    let argument = std::env::args_os().nth(1);
    if argument.as_deref() == Some(std::ffi::OsStr::new("--version")) {
        println!("{BUILD_LABEL}");
        return Ok(());
    }
    let folder = argument.map(PathBuf::from);
    let icon = image::load_from_memory(include_bytes!("../../ui/icon-192.png"))
        .expect("app icon is a valid PNG")
        .into_rgba8();
    let (width, height) = icon.dimensions();
    let viewport = egui::ViewportBuilder::default()
        .with_app_id(APP_ID)
        .with_title(BUILD_LABEL)
        .with_inner_size([1050.0, 700.0])
        .with_min_inner_size([750.0, 510.0])
        .with_icon(egui::IconData {
            rgba: icon.into_raw(),
            width,
            height,
        });
    eframe::run_native(
        APP_ID,
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(move |cc| Ok(Box::new(Desktop::new(cc, folder)))),
    )
}
