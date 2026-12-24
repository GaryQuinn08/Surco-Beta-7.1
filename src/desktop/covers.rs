use super::{ACCENT, PURPLE, Song, draw_record, egui, normalize};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, SyncSender},
};
use surco::read_cover_up_to;

const MAX_BYTES: usize = 24 * 1024 * 1024;

pub type AlbumKey = (String, String);

pub fn album_key(song: &Song) -> AlbumKey {
    let artist = song.album_artist.as_deref().unwrap_or(&song.artist);
    if song.id.starts_with("yt:") || song.album == "Sin álbum" {
        // Untagged singles in the same folder can have different embedded covers.
        return (song.id.clone(), String::new());
    }
    (normalize(&song.album), normalize(artist))
}

struct Request {
    key: AlbumKey,
    paths: Vec<PathBuf>,
}

struct Thumbnail {
    image: Option<egui::TextureHandle>,
    last_seen: u64,
}

pub struct Covers {
    pub jam: HashMap<String, egui::TextureHandle>,
    sources: HashMap<AlbumKey, Vec<PathBuf>>,
    keys: HashMap<String, AlbumKey>,
    pending: HashSet<AlbumKey>,
    cache: HashMap<AlbumKey, Thumbnail>,
    requests: SyncSender<Request>,
    results: Receiver<(AlbumKey, Option<egui::ColorImage>)>,
    frame: u64,
}

impl Covers {
    pub fn new(
        ctx: &egui::Context,
        songs: &[Song],
        remote: Option<crate::receiver::Artwork>,
    ) -> Self {
        let (requests, jobs) = mpsc::sync_channel::<Request>(20);
        let (completed, results) = mpsc::sync_channel(2);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            for job in jobs {
                let cover = load_album(&job.paths, remote.as_ref());
                if completed.send((job.key, cover)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        let mut sources = HashMap::<_, Vec<_>>::new();
        let mut keys = HashMap::new();
        for song in songs {
            let key = album_key(song);
            keys.insert(song.id.clone(), key.clone());
            sources.entry(key).or_default().push(song.path.clone());
        }
        Self {
            jam: HashMap::new(),
            sources,
            keys,
            pending: HashSet::new(),
            cache: HashMap::new(),
            requests,
            results,
            frame: 0,
        }
    }

    pub fn update(&mut self, ctx: &egui::Context) {
        self.frame += 1;
        while let Ok((key, cover)) = self.results.try_recv() {
            self.pending.remove(&key);
            let image =
                cover.map(|data| ctx.load_texture("portada", data, egui::TextureOptions::LINEAR));
            self.cache.insert(
                key,
                Thumbnail {
                    image,
                    last_seen: self.frame,
                },
            );
        }
        // Only retain a bounded working set of album art on the GPU.
        while self.cache.len() > 32 {
            let oldest = self
                .cache
                .iter()
                .min_by_key(|(_, item)| item.last_seen)
                .unwrap()
                .0
                .clone();
            self.cache.remove(&oldest);
        }
    }

    pub fn draw(&mut self, ui: &egui::Ui, song: &Song, rect: egui::Rect, radius: u8) {
        if !ui.is_rect_visible(rect) {
            return;
        }
        if let Some(image) = self.jam.get(&song.id) {
            egui::Image::new(image)
                .corner_radius(radius)
                .paint_at(ui, rect);
            return;
        }
        let key = self
            .keys
            .get(&song.id)
            .cloned()
            .unwrap_or_else(|| album_key(song));
        if let Some(item) = self.cache.get_mut(&key) {
            item.last_seen = self.frame;
            if let Some(image) = &item.image {
                egui::Image::new(image)
                    .corner_radius(radius)
                    .paint_at(ui, rect);
                return;
            }
        } else if !self.pending.contains(&key) {
            let paths = self
                .sources
                .get(&key)
                .cloned()
                .unwrap_or_else(|| vec![song.path.clone()]);
            if self
                .requests
                .try_send(Request {
                    key: key.clone(),
                    paths,
                })
                .is_ok()
            {
                self.pending.insert(key);
            }
        }
        ui.painter().rect_filled(rect, radius, PURPLE);
        draw_record(ui.painter(), rect.center(), rect.width() * 0.34);
        if rect.width() > 100.0 {
            ui.painter()
                .circle_filled(rect.center(), rect.width() * 0.025, ACCENT);
        }
    }
}

fn load_album(
    paths: &[PathBuf],
    remote: Option<&crate::receiver::Artwork>,
) -> Option<egui::ColorImage> {
    if let Some(url) = paths
        .first()
        .and_then(|p| p.to_str())
        .and_then(|s| s.strip_prefix("yt-cover:"))
    {
        return super::streaming::cover(url);
    }
    let mut folders = HashSet::new();
    for path in paths {
        if path.starts_with("http:") {
            continue;
        }
        if let Some((_, bytes)) = read_cover_up_to(path, MAX_BYTES)
            && let Some(image) = decode(&bytes)
        {
            return Some(image);
        }
        if let Some(parent) = path.parent() {
            folders.insert(parent);
        }
    }
    folders.into_iter().find_map(folder_cover).or_else(|| {
        let path = paths.iter().find(|p| p.starts_with("http:"))?;
        decode(&remote?.get(path)?)
    })
}

fn folder_cover(folder: &Path) -> Option<egui::ColorImage> {
    let mut images = Vec::new();
    for entry in fs::read_dir(folder).ok()?.flatten() {
        let path = entry.path();
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if matches!(ext.as_str(), "png" | "jpeg" | "jpg" | "webp")
            && entry.file_type().is_ok_and(|kind| kind.is_file())
            && entry
                .metadata()
                .is_ok_and(|meta| meta.len() <= MAX_BYTES as u64)
        {
            let stem = path.file_stem()?.to_string_lossy().to_lowercase();
            let priority = [
                "cover",
                "folder",
                "front",
                "portada",
                "album",
                "caratula",
                "carátula",
            ]
            .iter()
            .position(|&name| stem == name);
            images.push((priority.unwrap_or(100), path));
        }
    }
    images.sort();
    images
        .iter()
        .filter(|(rank, _)| *rank < 100 || images.len() == 1)
        .find_map(|(_, path)| decode(&fs::read(path).ok()?))
}

pub(super) fn decode(bytes: &[u8]) -> Option<egui::ColorImage> {
    decode_at(bytes, 192)
}

pub(super) fn decode_at(bytes: &[u8], size: u32) -> Option<egui::ColorImage> {
    let size = size.clamp(1, 192);
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(6000);
    limits.max_image_height = Some(6000);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().ok()?;
    let edge = image.width().min(image.height());
    if edge == 0 {
        return None;
    }
    let square = if image.width() == image.height() {
        image
    } else {
        image.crop_imm(
            (image.width() - edge) / 2,
            (image.height() - edge) / 2,
            edge,
            edge,
        )
    };
    let thumbnail = square.thumbnail(size, size).into_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [thumbnail.width() as usize, thumbnail.height() as usize],
        thumbnail.as_raw(),
    ))
}

// A fixed-size RGB thumbnail lets the receiver avoid decoding untrusted image files.
// Only use embedded art. A separate image in the music folder wasn't selected for sharing.
pub(super) const JAM_EDGE: usize = 80;

pub(super) fn jam_thumbnail(path: &Path) -> Option<Vec<u8>> {
    let (_, bytes) = read_cover_up_to(path, MAX_BYTES)?;
    let image = decode(&bytes)?;
    let [width, height] = image.size;
    let mut rgb = Vec::with_capacity(3 * JAM_EDGE * JAM_EDGE);
    for y in 0..JAM_EDGE {
        for x in 0..JAM_EDGE {
            let color = image[(x * width / JAM_EDGE, y * height / JAM_EDGE)];
            rgb.extend_from_slice(&color.to_array()[..3]);
        }
    }
    Some(rgb)
}
