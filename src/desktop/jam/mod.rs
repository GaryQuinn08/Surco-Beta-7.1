pub(crate) mod network;
mod panel;

use super::*;
use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use network::{Event, Network, Start, random_id};
use std::collections::HashMap;

const CAPACITY: usize = 100;

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Track {
    id: String,
    title: String,
    artist: String,
    album: String,
    seconds: u64,
    format: String,
    guest: bool,
}

impl Track {
    fn from_song(song: &Song, guest: bool) -> Result<Self> {
        let shorten = |value: &str| {
            value
                .chars()
                .filter(|c| !c.is_control())
                .take(160)
                .collect()
        };
        Ok(Self {
            id: random_id()?,
            title: shorten(&song.title),
            artist: shorten(&song.artist),
            album: shorten(&song.album),
            seconds: song.seconds,
            format: song.format.into(),
            guest,
        })
    }

    fn valid_id(id: &str) -> bool {
        id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
    }

    fn remote_song(&self, bridge: &str) -> Result<Song> {
        ensure!(
            Self::valid_id(&self.id)
                && self.seconds <= 604800
                && [&self.title, &self.artist, &self.album]
                    .iter()
                    .all(|s| s.len() <= 640 && !s.chars().any(char::is_control)),
            "Metadatos de pista inválidos."
        );
        let format = ["MP3", "FLAC", "AAC", "OGG", "OPUS", "WAV"]
            .into_iter()
            .find(|&name| name == self.format)
            .ok_or_else(|| anyhow::anyhow!("Formato de pista desconocido."))?;
        Ok(Song {
            id: self.id.clone(),
            title: self.title.clone(),
            artist: self.artist.clone(),
            album: self.album.clone(),
            seconds: self.seconds,
            format,
            number: None,
            disc: None,
            album_artist: None,
            bytes: 0,
            version: 0,
            path: PathBuf::from(format!("{bridge}/{}", self.id)),
        })
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) enum Control {
    Toggle,
    Next,
    Previous,
    Seek(f64),
    Select(String),
    Remove(String),
    Repeat,
    Shuffle,
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) enum Packet {
    Offer(Track),
    Queue(Vec<Track>),
    Clock {
        now: Option<String>,
        elapsed: f64,
        paused: bool,
        playing: bool,
        repeat: bool,
        shuffle: bool,
        permitted: bool,
        votes: [bool; 2],
    },
    Control(Control),
    Vote(String),
    Reaction(u8),
    Rejected(String),
    Artwork(String, String),
}

pub(super) fn validate_name(name: &str) -> Result<()> {
    ensure!(
        !name.trim().is_empty()
            && name.chars().count() <= 24
            && !name.chars().any(char::is_control),
        "Escribe un nombre de hasta 24 caracteres."
    );
    Ok(())
}

pub(super) struct Room {
    network: Network,
    pub(super) host: bool,
    remote: bool,
    name: String,
    code: Option<String>,
    peer: Option<String>,
    bridge: String,
    tracks: Vec<Track>,
    local: HashMap<String, Song>,
    permitted: bool,
    votes: [bool; 2],
    reaction: Option<(String, Instant)>,
    next_sync: Instant,
    last_seek: Option<Instant>,
    last_track: Option<String>,
    art_jobs: mpsc::SyncSender<String>,
    art_requested: HashSet<String>,
    pub(super) previous: (Vec<Song>, Option<usize>, bool, bool),
}

impl Room {
    pub(super) fn connected(&self) -> bool {
        self.peer.is_some()
    }

    pub(super) fn owner(&self, index: usize) -> &str {
        if self
            .tracks
            .get(index)
            .is_some_and(|track| track.guest == self.host)
        {
            self.peer.as_deref().unwrap_or("Invitado")
        } else {
            "Tú"
        }
    }

    fn publish_queue(&mut self) {
        self.next_sync = Instant::now();
        if self.connected() {
            self.network.send(Packet::Queue(self.tracks.clone()));
            self.share_artwork();
        }
    }

    fn share_artwork(&mut self) {
        self.art_requested.retain(|id| self.local.contains_key(id));
        for track in &self.tracks {
            if self.local.contains_key(&track.id) && self.art_requested.insert(track.id.clone()) {
                let _ = self.art_jobs.try_send(track.id.clone());
            }
        }
    }

    fn prune(&mut self) {
        let active: HashSet<_> = self.tracks.iter().map(|track| track.id.as_str()).collect();
        self.local.retain(|key, _| active.contains(key.as_str()));
        self.network
            .shares
            .write()
            .unwrap()
            .retain(|key, _| active.contains(key.as_str()));
    }
}

impl Desktop {
    pub(crate) fn join_server_room(&mut self, ctx: &egui::Context, code: String) {
        if self.jam.is_some() {
            return;
        }
        if self.jam_name.trim().is_empty() {
            self.jam_name = "Invitado".into();
        }
        self.select(Section::Jam);
        self.start_jam(ctx, Start::Join(code));
    }
    pub(crate) fn shareable_room(&self) -> Option<String> {
        self.jam
            .as_ref()
            .filter(|r| r.host && r.remote && !r.connected())
            .and_then(|r| r.code.clone())
    }
    fn start_jam(&mut self, ctx: &egui::Context, mode: Start) {
        let name = self.jam_name.trim().to_owned();
        if let Err(error) = validate_name(&name) {
            self.notice(error.to_string());
            return;
        }
        let host = matches!(mode, Start::Host { .. });
        let remote = matches!(mode, Start::Host { remote: true });
        let network = Network::start(ctx.clone(), mode, name.clone());
        let previous = (
            std::mem::take(&mut self.queue),
            self.position.take(),
            self.repeat,
            self.shuffle,
        );
        self.stop_track();
        self.repeat = false;
        self.shuffle = false;
        self.config.jam_name = name.clone();
        self.invitation.clear();
        self.message = None;
        let art_jobs = network.artwork_worker();
        self.spotify.stop();
        self.jam = Some(Room {
            art_jobs,
            art_requested: HashSet::new(),
            network,
            host,
            remote,
            name,
            code: None,
            peer: None,
            bridge: String::new(),
            tracks: vec![],
            local: HashMap::new(),
            permitted: true,
            votes: [false; 2],
            reaction: None,
            next_sync: Instant::now(),
            last_seek: None,
            last_track: None,
            previous,
        });
    }

    pub(super) fn stop_track(&mut self) {
        self.streams.cancel();
        self.playing = false;
        self.paused = false;
        self.elapsed = 0.;
        self.duration = 0.;
        if let Some(audio) = &self.audio {
            let _ = audio.stop();
        }
    }

    fn leave_jam(&mut self, reason: &str) {
        if let Some(room) = self.jam.take() {
            self.stop_track();
            self.covers.jam.clear();
            (self.queue, self.position, self.repeat, self.shuffle) = room.previous;
            if let Some(index) = self.position {
                self.duration = self.queue[index].seconds as f64;
            }
            self.select(Section::Jam);
            self.notice(reason);
        }
    }

    pub(super) fn add_to_jam(&mut self, index: usize) {
        let Some(room) = &mut self.jam else {
            return;
        };
        if room.tracks.len() >= CAPACITY || room.local.len() >= CAPACITY {
            self.notice("La Jam admite hasta 100 canciones. Quita una para continuar.");
            return;
        }
        if !room.connected() && !room.host {
            self.notice("Espera a que se conecte la Jam.");
            return;
        }
        let Some(song) = self.library.get(index) else {
            return;
        };
        if crate::receiver::is_remote(song) {
            self.notice("En la Jam puedes compartir las canciones locales de esta PC.");
            return;
        }
        let Ok(track) = Track::from_song(song, !room.host) else {
            self.notice("No se pudo compartir la pista.");
            return;
        };
        room.network
            .shares
            .write()
            .unwrap()
            .insert(track.id.clone(), song.path.clone());
        room.local.insert(track.id.clone(), song.clone());
        if room.host {
            room.tracks.push(track);
            self.queue.push(song.clone());
            room.publish_queue();
        } else if !room.network.send(Packet::Offer(track.clone())) {
            room.network.shares.write().unwrap().remove(&track.id);
            room.local.remove(&track.id);
            self.notice("No se pudo enviar la pista. Inténtalo de nuevo.");
            return;
        }
        self.notice("Canción añadida a la Jam.");
    }

    pub(super) fn control(&mut self, command: Control) {
        if let Some(room) = &mut self.jam {
            if !room.host {
                if room.permitted && room.connected() {
                    room.network.send(Packet::Control(command));
                } else {
                    self.notice("El anfitrión tiene el control de la Jam.");
                }
                return;
            }
            room.next_sync = Instant::now();
        }
        let selecting = matches!(command, Control::Select(_));
        match command {
            Control::Select(id) | Control::Remove(id) => {
                let Some(room) = &mut self.jam else {
                    return;
                };
                let Some(index) = room.tracks.iter().position(|track| track.id == id) else {
                    return;
                };
                if selecting {
                    self.play(index);
                } else if self.position != Some(index) {
                    self.covers.jam.remove(&id);
                    room.tracks.remove(index);
                    self.queue.remove(index);
                    if let Some(position) = self.position
                        && position > index
                    {
                        self.position = Some(position - 1);
                    }
                    room.prune();
                    room.publish_queue();
                }
            }
            Control::Toggle => {
                if self.jam.is_some() && self.queue.is_empty() {
                    self.notice("Añade una canción con el botón +.");
                } else {
                    self.toggle();
                }
            }
            Control::Next => self.advance(false),
            Control::Previous => self.previous(),
            Control::Seek(value)
                if self.playing && value.is_finite() && value >= 0. && value <= self.duration =>
            {
                self.seek(value)
            }
            Control::Seek(_) => (),
            Control::Repeat => self.repeat = !self.repeat,
            Control::Shuffle => {
                self.shuffle = !self.shuffle;
                if self.shuffle {
                    let start = self.position.map_or(0, |i| i + 1);
                    if let Some(room) = &mut self.jam {
                        let mut order: Vec<usize> = (start..self.queue.len()).collect();
                        shuffle(&mut order);
                        let songs = self.queue.clone();
                        let tracks = room.tracks.clone();
                        for (offset, index) in order.into_iter().enumerate() {
                            self.queue[start + offset] = songs[index].clone();
                            room.tracks[start + offset] = tracks[index].clone();
                        }
                        room.publish_queue();
                    } else {
                        shuffle(&mut self.queue[start..]);
                    }
                }
            }
        }
    }

    pub(super) fn jam_queue_action(&mut self, index: usize, remove: bool) {
        if let Some(track) = self.jam.as_ref().and_then(|room| room.tracks.get(index)) {
            let id = track.id.clone();
            self.control(if remove {
                Control::Remove(id)
            } else {
                Control::Select(id)
            });
        }
    }

    fn vote(&mut self, from_guest: bool) {
        let Some(room) = &mut self.jam else {
            return;
        };
        let Some(index) = self.position else {
            return;
        };
        if !room.host {
            room.network
                .send(Packet::Vote(room.tracks[index].id.clone()));
            return;
        }
        room.votes[usize::from(from_guest)] = true;
        room.next_sync = Instant::now();
        if room.votes == [true, true] {
            room.votes = [false; 2];
            self.advance(false);
        }
    }

    pub(super) fn update_jam(&mut self, ctx: &egui::Context) {
        if self.jam.is_none() {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(100));
        for _ in 0..32 {
            let Some(room) = &mut self.jam else {
                return;
            };
            match room.network.events.try_recv() {
                Ok(Event::Invite(code)) => room.code = Some(code),
                Ok(Event::Connected { name, bridge }) => {
                    room.peer = Some(name);
                    room.code = None;
                    room.bridge = bridge;
                    if room.host {
                        room.publish_queue();
                    }
                }
                Ok(Event::Packet(packet, arrival, delay)) => {
                    if let Err(error) = self.receive_jam(ctx, packet, arrival, delay) {
                        self.leave_jam(&error.to_string());
                        return;
                    }
                }
                Ok(Event::Closed(message)) => {
                    self.leave_jam(&message);
                    return;
                }
                Err(tokio::sync::mpsc::error::TryRecvError::Empty) => break,
                Err(_) => {
                    self.leave_jam("Se perdió la conexión con la Jam.");
                    return;
                }
            }
        }
        let Some(room) = &mut self.jam else {
            return;
        };
        if !room.host || !room.connected() {
            return;
        }
        let now = self
            .position
            .and_then(|index| room.tracks.get(index))
            .map(|t| t.id.clone());
        if room.last_track != now {
            room.last_track = now.clone();
            room.votes = [false; 2];
            room.next_sync = Instant::now();
        }
        if Instant::now() >= room.next_sync {
            room.next_sync = Instant::now() + Duration::from_millis(450);
            let elapsed = self
                .audio
                .as_ref()
                .and_then(|a| a.seconds(c"time-pos"))
                .unwrap_or(self.elapsed);
            room.network.send(Packet::Clock {
                now,
                elapsed: elapsed.max(0.),
                playing: self.playing,
                paused: self.paused,
                repeat: self.repeat,
                shuffle: self.shuffle,
                permitted: room.permitted,
                votes: room.votes,
            });
        }
    }

    fn receive_jam(
        &mut self,
        ctx: &egui::Context,
        packet: Packet,
        arrival: Instant,
        delay: f64,
    ) -> Result<()> {
        let room = self.jam.as_mut().unwrap();
        match packet {
            Packet::Offer(track) if room.host => {
                ensure!(
                    track.guest && !room.tracks.iter().any(|t| t.id == track.id),
                    "Pista no válida."
                );
                if room.tracks.len() >= CAPACITY {
                    room.network.send(Packet::Rejected(track.id));
                    room.publish_queue();
                    return Ok(());
                }
                self.queue.push(track.remote_song(&room.bridge)?);
                room.tracks.push(track);
                room.publish_queue();
            }
            Packet::Queue(tracks) if !room.host => {
                ensure!(tracks.len() <= CAPACITY, "Cola demasiado grande.");
                let mut queue = Vec::new();
                let mut ids = HashSet::new();
                for track in &tracks {
                    ensure!(ids.insert(&track.id), "Pista repetida.");
                    let song = if track.guest {
                        room.local
                            .get(&track.id)
                            .cloned()
                            .ok_or_else(|| anyhow::anyhow!("La pista no está disponible."))?
                    } else {
                        track.remote_song(&room.bridge)?
                    };
                    queue.push(song);
                }
                // Don't discard a just-sent offer while the host is still acknowledging it.
                let removed: Vec<_> = room
                    .tracks
                    .iter()
                    .filter(|t| !ids.contains(&t.id))
                    .map(|t| t.id.clone())
                    .collect();
                for id in removed {
                    room.local.remove(&id);
                    room.network.shares.write().unwrap().remove(&id);
                }
                self.position = self
                    .position
                    .and_then(|index| room.tracks.get(index))
                    .and_then(|playing| tracks.iter().position(|track| track.id == playing.id));
                self.covers.jam.retain(|id, _| ids.contains(id));
                self.queue = queue;
                room.tracks = tracks;
                room.share_artwork();
            }
            Packet::Control(action) if room.host && room.permitted => self.control(action),
            Packet::Vote(id) if room.host => {
                if self
                    .position
                    .and_then(|i| room.tracks.get(i))
                    .is_some_and(|t| t.id == id)
                {
                    self.vote(true);
                }
            }
            Packet::Clock {
                now,
                elapsed,
                paused,
                playing,
                repeat,
                shuffle,
                permitted,
                votes,
            } if !room.host => {
                room.permitted = permitted;
                room.votes = votes;
                self.repeat = repeat;
                self.shuffle = shuffle;
                ensure!(
                    elapsed.is_finite() && (0.0..=604800.).contains(&elapsed),
                    "Tiempo incorrecto."
                );
                let index = now
                    .as_ref()
                    .and_then(|id| room.tracks.iter().position(|track| &track.id == id));
                let changed = room.last_track != now;
                room.last_track = now;
                if !playing || index.is_none() {
                    if self.playing {
                        self.stop_track();
                    }
                    self.position = index;
                    self.elapsed = elapsed;
                    self.duration = index.map_or(0., |i| self.queue[i].seconds as f64);
                    return Ok(());
                }
                let index = index.unwrap();
                if changed
                    || self.position != Some(index)
                    || (!self.playing && elapsed + 0.6 < self.duration)
                {
                    room.last_seek = None;
                    self.play(index);
                }
                if let Some(audio) = &self.audio {
                    if self.paused != paused {
                        let _ = audio.set_paused(paused);
                        self.paused = paused;
                    }
                    let target = elapsed
                        + if paused {
                            0.
                        } else {
                            delay.min(1.) + arrival.elapsed().as_secs_f64()
                        };
                    let room = self.jam.as_mut().unwrap();
                    if let Some(current) = audio.seconds(c"time-pos")
                        && (target - current).abs() > 0.30
                        && room
                            .last_seek
                            .is_none_or(|time| time.elapsed() > Duration::from_millis(1150))
                    {
                        room.last_seek = Some(Instant::now());
                        let _ = audio.seek(target);
                    }
                }
            }
            Packet::Reaction(index) => {
                if let Some(reaction) = panel::REACTIONS.get(index as usize) {
                    let message = format!(
                        "{} · {reaction}",
                        room.peer.as_deref().unwrap_or("Invitado")
                    );
                    room.reaction = Some((message.clone(), Instant::now()));
                    if self.section != Section::Jam {
                        self.notice(message);
                    }
                }
            }
            Packet::Rejected(id) if !room.host && !room.tracks.iter().any(|t| t.id == id) => {
                room.network.shares.write().unwrap().remove(&id);
                room.local.remove(&id);
                self.notice("La cola de la Jam está llena.");
            }
            Packet::Artwork(id, data) => {
                use covers::JAM_EDGE;
                if room
                    .tracks
                    .iter()
                    .any(|t| t.id == id && t.guest == room.host)
                    && !self.covers.jam.contains_key(&id)
                    && data.len() == JAM_EDGE * JAM_EDGE * 4
                    && let Ok(rgb) = STANDARD.decode(data)
                    && rgb.len() == JAM_EDGE * JAM_EDGE * 3
                {
                    let image = egui::ColorImage::from_rgb([JAM_EDGE, JAM_EDGE], &rgb);
                    self.covers.jam.insert(
                        id,
                        ctx.load_texture("portada compartida", image, egui::TextureOptions::LINEAR),
                    );
                }
            }
            _ => (),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
