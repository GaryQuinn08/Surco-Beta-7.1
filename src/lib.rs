use lofty::{
    config::ParseOptions,
    file::{AudioFile, TaggedFileExt},
    picture::PictureType,
    probe::Probe,
    tag::{Accessor, ItemKey},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    path::{Path as FsPath, PathBuf},
    time::UNIX_EPOCH,
};
use walkdir::WalkDir;

// The decoder returns only a known constant, never a string borrowed from JSON.
pub type AudioFormat = &'static str;

#[derive(Clone, Serialize, Deserialize)]
pub struct Song {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: Option<String>,
    pub number: Option<u32>,
    pub disc: Option<u32>,
    pub seconds: u64,
    pub bytes: u64,
    pub version: u128,
    #[serde(deserialize_with = "song_format")]
    pub format: AudioFormat,
    #[serde(skip)]
    pub path: PathBuf,
}

fn song_format<'de, D: serde::Deserializer<'de>>(d: D) -> Result<&'static str, D::Error> {
    match String::deserialize(d)?.as_str() {
        "MP3" => Ok("MP3"),
        "FLAC" => Ok("FLAC"),
        "WAV" => Ok("WAV"),
        "AAC" => Ok("AAC"),
        "OGG" => Ok("OGG"),
        "OPUS" => Ok("OPUS"),
        _ => Err(serde::de::Error::custom("Formato de música desconocido")),
    }
}

pub struct Library {
    pub songs: Vec<Song>,
    pub by_id: HashMap<String, usize>,
}

pub fn hex(bytes: impl AsRef<[u8]>) -> String {
    bytes
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn scan(root: &FsPath) -> std::io::Result<Library> {
    std::fs::read_dir(root)?;
    let mut songs = Vec::new();
    let library_id = Sha256::digest(root.as_os_str().as_encoded_bytes());

    for entry in WalkDir::new(root).into_iter().filter_map(Result::ok) {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.into_path();
        let format = match path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("mp3") => "MP3",
            Some("flac") => "FLAC",
            Some("m4a" | "mp4") => "AAC",
            Some("ogg" | "oga") => "OGG",
            Some("opus") => "OPUS",
            Some("wav") => "WAV",
            _ => continue,
        };
        let Ok(metadata) = path.metadata() else {
            continue;
        };
        let relative = path
            .strip_prefix(root)
            .expect("WalkDir yields children of root");
        let mut id = Sha256::new();
        id.update(library_id);
        id.update(relative.as_os_str().as_encoded_bytes());
        let id = hex(id.finalize());
        let tagged = Probe::open(&path)
            .and_then(|probe| {
                probe
                    .options(ParseOptions::new().read_cover_art(false))
                    .read()
            })
            .ok();
        let tag = tagged
            .as_ref()
            .and_then(|file| file.primary_tag().or_else(|| file.first_tag()));
        let title = tag
            .and_then(Accessor::title)
            .filter(|value| !value.trim().is_empty())
            .map(|value| value.into_owned())
            .unwrap_or_else(|| {
                path.file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            });
        let artist = tag
            .and_then(Accessor::artist)
            .filter(|value| !value.trim().is_empty())
            .map(|value| value.into_owned())
            .unwrap_or_else(|| "Artista desconocido".into());
        let album = tag
            .and_then(Accessor::album)
            .filter(|value| !value.trim().is_empty())
            .map(|value| value.into_owned())
            .unwrap_or_else(|| "Sin álbum".into());
        songs.push(Song {
            id,
            title,
            artist,
            album,
            album_artist: tag
                .and_then(|tag| tag.get_string(&ItemKey::AlbumArtist))
                .filter(|value| !value.trim().is_empty())
                .map(str::to_owned),
            format,
            path,
            number: tag.and_then(Accessor::track),
            disc: tag.and_then(Accessor::disk),
            seconds: tagged
                .as_ref()
                .map_or(0, |file| file.properties().duration().as_secs()),
            bytes: metadata.len(),
            version: metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |duration| duration.as_millis()),
        });
    }

    songs.sort_by_cached_key(|song| {
        (
            song.artist.to_lowercase(),
            song.album.to_lowercase(),
            song.disc,
            song.number,
            song.title.to_lowercase(),
            song.id.clone(),
        )
    });
    let by_id = songs
        .iter()
        .enumerate()
        .map(|(index, song)| (song.id.clone(), index))
        .collect();
    Ok(Library { songs, by_id })
}

/// Read an embedded cover for the streaming endpoint.
pub fn read_cover(path: &FsPath) -> Option<(&'static str, Vec<u8>)> {
    read_cover_up_to(path, 8 * 1024 * 1024)
}

/// Prefer the front cover when a tag includes booklets or other artwork.
pub fn read_cover_up_to(path: &FsPath, max_bytes: usize) -> Option<(&'static str, Vec<u8>)> {
    let tagged = Probe::open(path)
        .ok()?
        .options(ParseOptions::new().read_properties(false))
        .read()
        .ok()?;
    let picture = tagged
        .tags()
        .iter()
        .flat_map(|tag| tag.pictures())
        .filter(|picture| picture.data().len() <= max_bytes)
        .filter_map(|picture| Some((picture, cover_type(picture.data())?)))
        .min_by_key(|(picture, _)| picture.pic_type() != PictureType::CoverFront)?;
    Some((picture.1, picture.0.data().to_vec()))
}

fn cover_type(data: &[u8]) -> Option<&'static str> {
    let mime = if data.starts_with(b"\xff\xd8\xff") {
        "image/jpeg"
    } else if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        "image/webp"
    } else {
        return None;
    };
    Some(mime)
}
