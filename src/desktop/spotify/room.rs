// The official Spotify Jam is managed by Spotify. Surco's two-person mode
// coordinates two independent Soloist sessions using only track IDs and controls.
use super::*;
use crate::jam::network::{Event, Network, Start};
const CAP: usize = 80;
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub(super) struct Entry {
    pub uri: String,
    pub title: String,
}
impl Entry {
    pub fn new(uri: String, title: String) -> Self {
        Self {
            uri,
            title: title
                .chars()
                .filter(|c| !c.is_control())
                .take(130)
                .collect(),
        }
    }
    fn valid(&self) -> bool {
        track(&self.uri) && self.title.len() <= 520 && !self.title.chars().any(char::is_control)
    }
}
fn track(s: &str) -> bool {
    s.starts_with("spotify:track:") && uri(s).as_deref() == Some(s)
}
#[derive(Serialize, Deserialize)]
enum Wire {
    Suggest(Entry),
    List(Vec<Entry>),
    Clock {
        link: String,
        ms: u64,
        playing: bool,
    },
    Full,
}
struct Session {
    host: bool,
    net: Network<Wire>,
    invite: String,
    peer: String,
    stamp: Option<Instant>,
    last_play: Option<Instant>,
    last_adjust: Option<Instant>,
    last_status: Option<bool>,
}
impl Session {
    fn send(&self, packet: Wire) -> bool {
        self.net.send(packet)
    }
}
#[derive(Default)]
pub(super) struct Room {
    session: Option<Session>,
    name: String,
    code: String,
    official: String,
    queue: Vec<Entry>,
    saved: Vec<Entry>,
    last: Option<(String, bool, u64, u64)>,
    advancing: Option<String>,
    pub message: String,
    pub jam_mode: bool,
}
fn official_link(value: &str) -> bool {
    let Ok(url) = url::Url::parse(value.trim()) else {
        return false;
    };
    value.len() <= 2048
        && url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && match url.host_str() {
            Some("spotify.link" | "spotify.app.link") => url.path().len() > 1,
            Some("open.spotify.com") => {
                url.path().starts_with("/socialsession/")
                    || url.path().starts_with("/jam/")
                    || url.path().starts_with("/join/")
            }
            _ => false,
        }
}
impl Room {
    pub fn live(&self) -> bool {
        self.session.is_some()
    }
    pub fn guest(&self) -> bool {
        self.session.as_ref().is_some_and(|s| !s.host)
    }
    pub fn leave(&mut self) {
        if self.session.take().is_some() {
            self.queue = std::mem::take(&mut self.saved);
        }
        self.last = None;
        self.advancing = None;
        self.message.clear();
        self.jam_mode = false;
    }
    fn start(&mut self, ctx: &egui::Context, mode: Start) {
        let name = self.name.trim().to_owned();
        if let Err(e) = crate::jam::validate_name(&name) {
            self.message = e.to_string();
            return;
        }
        let host = matches!(mode, Start::Host { .. });
        let mode = match mode {
            Start::Join(code) => {
                let Some(code) = code.trim().strip_prefix("duo1-") else {
                    self.message =
                        "Usa una invitación de Surco para Spotify que empiece por duo1-.".into();
                    return;
                };
                Start::Join(format!("surco1-{code}"))
            }
            other => other,
        };
        self.leave();
        self.code.clear();
        self.saved = std::mem::take(&mut self.queue);
        self.session = Some(Session {
            host,
            net: Network::controls(ctx.clone(), mode, name),
            peer: String::new(),
            invite: String::new(),
            stamp: None,
            last_play: None,
            last_adjust: None,
            last_status: None,
        });
    }
    fn publish(&self) {
        if let Some(s) = &self.session
            && s.host
            && !s.peer.is_empty()
        {
            s.send(Wire::List(self.queue.clone()));
        }
    }
    pub fn add(&mut self, entry: Entry, front: bool) -> Result<(), String> {
        if !entry.valid() {
            return Err("Elige una canción de Spotify.".into());
        }
        if self.queue.len() >= CAP {
            return Err(format!("La cola admite {CAP} canciones."));
        }
        if let Some(s) = &self.session
            && !s.host
        {
            if s.peer.is_empty() || !s.send(Wire::Suggest(entry)) {
                return Err("Espera a que se conecte la otra persona.".into());
            }
        } else {
            if front {
                self.queue.insert(0, entry)
            } else {
                self.queue.push(entry)
            }
            self.publish();
        }
        Ok(())
    }
    pub fn pop(&mut self) -> Option<String> {
        if self.guest() || self.queue.is_empty() {
            return None;
        }
        self.last = None;
        let item = self.queue.remove(0);
        self.publish();
        Some(item.uri)
    }
    pub fn queue_ui(&mut self, ui: &mut Ui) -> Option<String> {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(if self.live() {
                    "Cola compartida"
                } else {
                    "Cola editable de Surco"
                })
                .color(TEXT)
                .size(17.)
                .strong(),
            );
            if !self.queue.is_empty() && !self.guest() && ui.button("Vaciar cola").clicked() {
                self.queue.clear();
                self.publish();
            }
        });
        if self.queue.is_empty() {
            ui.colored_label(MUTED,if self.live(){"Usen + en Buscar o Me gusta para aportar canciones."}else{"En el menú ••• de una canción elige «Escuchar después» o «Añadir a la cola editable»."});
            return None;
        }
        let mut action = None;
        let guest = self.guest();
        egui::ScrollArea::vertical()
            .id_salt("editable")
            .max_height(196.)
            .show(ui, |ui| {
                for (i, item) in self.queue.iter().enumerate() {
                    let r = area(ui, 31.);
                    let mut row = r;
                    row.max.x -= 107.;
                    if !guest && hit(ui, row, ("play-planned", i), "Reproducir ahora").clicked() {
                        action = Some((i, 0));
                    }
                    text(
                        ui,
                        row.left_center(),
                        &format!("{}    {}", i + 1, item.title),
                        13.,
                        TEXT,
                        false,
                        row.width(),
                    );
                    if !guest {
                        ui.push_id(("planned", i), |ui| {
                            for (j, t) in ["↑", "↓", "×"].into_iter().enumerate() {
                                if (j == 0 && i == 0) || (j == 1 && i + 1 == self.queue.len()) {
                                    continue;
                                }
                                if ui
                                    .put(
                                        Rect::from_center_size(
                                            r.right_center() - vec2(89. - j as f32 * 34., 0.),
                                            vec2(30., 26.),
                                        ),
                                        Button::new(t),
                                    )
                                    .on_hover_text(["Subir", "Bajar", "Quitar"][j])
                                    .clicked()
                                {
                                    action = Some((i, j + 1));
                                }
                            }
                        });
                    }
                }
            });
        if let Some((i, op)) = action {
            match op {
                0 => {
                    let link = self.queue.remove(i).uri;
                    self.last = None;
                    self.publish();
                    return Some(link);
                }
                1 => self.queue.swap(i, i - 1),
                2 => self.queue.swap(i, i + 1),
                _ => {
                    self.queue.remove(i);
                }
            }
            self.publish();
        }
        None
    }
    pub fn panel(&mut self, ui: &mut Ui, logged: bool, active: bool) -> Option<String> {
        if !self.message.is_empty() {
            ui.colored_label(ACCENT, &self.message);
        }
        if self.live() {
            let s = self.session.as_ref().unwrap();
            let mut leave = false;
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(if s.host {
                        "Anfitrión · Surco"
                    } else {
                        "Invitado · Surco"
                    })
                    .strong()
                    .color(GREEN),
                );
                if !s.peer.is_empty() {
                    ui.label(format!(
                        "Con {} · El anfitrión controla la reproducción",
                        s.peer
                    ));
                } else if !s.invite.is_empty() {
                    if action(ui, "Copiar invitación", true) {
                        ui.ctx().copy_text(s.invite.clone());
                        self.message =
                            "Invitación copiada. Compártela en privado con una persona.".into();
                    }
                    ui.label("Esperando a tu invitado…");
                } else {
                    ui.spinner();
                    ui.label("Conectando…");
                }
                leave = ui
                    .button(if s.host { "Terminar sala" } else { "Salir" })
                    .clicked();
            });
            if leave {
                self.leave();
                return None;
            }
            return self.queue_ui(ui);
        }
        Frame::new().fill(PANEL).inner_margin(Margin::same(13)).corner_radius(12).show(ui,|ui|{
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Jam de Spotify   ·   Tu amigo usa Spotify oficial").strong().color(GREEN).size(16.));
            ui.label("Inicia o acepta en Spotify y elige Surco Beta en Dispositivos. A distancia ambos necesitan Premium.");
            ui.horizontal_wrapped(|ui|{
                ui.add(egui::TextEdit::singleline(&mut self.official).password(true).char_limit(2048).desired_width(245.).hint_text("Enlace de invitación de Spotify"));
                if ui.button("Abrir invitación ↗").clicked(){
                    if official_link(&self.official){catalog::open_url(self.official.trim().to_owned());self.official.clear();}
                    else{self.message="Usa un enlace de Jam de spotify.link o de open.spotify.com.".into();}
                }
                if ui.link("Cómo invitar ↗").clicked(){catalog::open_url("https://support.spotify.com/mx/article/jam/".into());}
            });
            ui.checkbox(&mut self.jam_mode,"Usar + y los clics en canciones para añadir a la cola sin cambiar de dispositivo");
            ui.colored_label(MUTED,if active{"Surco Beta está activo. Comprueba en Spotify si la Jam sigue conectada."}else{"Surco Beta está inactivo. Selecciona esta PC desde Spotify antes de enviar canciones."});
        });
        ui.add_space(6.);
        ui.label(
            RichText::new("Sala de Surco   ·   Dos cuentas Premium en Surco Beta")
                .strong()
                .size(16.),
        );
        ui.label(
            "Al unirte compartirás tu nombre y pistas. Se sincroniza la posición con el anfitrión.",
        );
        ui.add_enabled_ui(logged && !self.jam_mode, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.name)
                        .hint_text("Tu nombre")
                        .desired_width(150.)
                        .char_limit(24),
                );
                if action(ui, "Crear por Internet", true) {
                    self.start(ui.ctx(), Start::Host { remote: true });
                }
                if action(ui, "En red local", false) {
                    self.start(ui.ctx(), Start::Host { remote: false });
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.code)
                        .hint_text("Invitación duo1-…")
                        .password(true)
                        .desired_width(255.)
                        .char_limit(4110),
                );
                if action(ui, "Unirme y escuchar", false) {
                    self.start(ui.ctx(), Start::Join(self.code.clone()));
                }
            });
        });
        None
    }
}
impl Spotify {
    pub(crate) fn jam_tab(&mut self) {
        self.library.tab = catalog::Tab::Jam;
    }
    fn incoming_sync(&mut self, link: &str, ms: u64, playing: bool, latency: f64) {
        if !track(link) || ms > 86_400_000 || !self.logged {
            return;
        }
        let s = self.room.session.as_mut().unwrap();
        if s.host {
            return;
        }
        let mut commands = Vec::new();
        let different = self.song.url != link || !self.active;
        if different {
            if !playing
                || s.last_play
                    .is_some_and(|t| t.elapsed() < Duration::from_secs(6))
            {
                return;
            }
            s.last_play = Some(Instant::now());
            s.last_adjust = None;
            if !self.active {
                commands.push(json!({"command":"activate"}));
            }
            commands.push(json!({"command":"play","uri":link}));
        } else {
            s.last_play = None;
            if playing != self.playing() {
                commands.push(json!({"command":if playing{"play"}else{"pause"}}));
            }
            let target = ms
                + if playing {
                    (1000. * latency.clamp(0., 2.)) as u64
                } else {
                    0
                };
            if (self.position() * 1000. - target as f64).abs() > 1700.
                && self
                    .room
                    .session
                    .as_ref()
                    .unwrap()
                    .last_adjust
                    .is_none_or(|t| t.elapsed() > Duration::from_secs(4))
            {
                self.room.session.as_mut().unwrap().last_adjust = Some(Instant::now());
                commands.push(json!({"command":"seek","position_ms":target.min(self.song.length.saturating_sub(1))}));
            }
        }
        for c in commands {
            self.send(c);
        }
    }
    pub(super) fn room_tick(&mut self) {
        for _ in 0..16 {
            let Some(s) = self.room.session.as_mut() else {
                break;
            };
            let event = match s.net.events.try_recv() {
                Ok(e) => e,
                Err(tokio::sync::mpsc::error::TryRecvError::Empty) => break,
                Err(_) => Event::Closed("Se cerró la conexión de la sala.".into()),
            };
            match event {
                Event::Invite(code) => s.invite = code.replacen("surco1-", "duo1-", 1),
                Event::Connected { name, .. } => {
                    s.peer = name;
                    s.invite.clear();
                    self.room.message.clear();
                    self.room.publish();
                }
                Event::Closed(reason) => {
                    if self.room.guest() && self.playing() {
                        self.control("pause");
                    }
                    self.room.leave();
                    self.notice = reason;
                    break;
                }
                Event::Packet(packet, stamp, lag) => match packet {
                    Wire::Suggest(item) if s.host && item.valid() => {
                        if self.room.queue.len() >= CAP {
                            s.send(Wire::Full);
                        } else {
                            self.room.queue.push(item);
                            self.room.publish();
                        }
                    }
                    Wire::List(items)
                        if !s.host && items.len() <= CAP && items.iter().all(Entry::valid) =>
                    {
                        self.room.queue = items
                    }
                    Wire::Clock { link, ms, playing } if !s.host => {
                        self.incoming_sync(&link, ms, playing, lag + stamp.elapsed().as_secs_f64())
                    }
                    Wire::Full if !s.host => self.notice = "La cola de la sala está llena.".into(),
                    _ => (),
                },
            }
        }
        let playing = self.playing();
        let ms = (1000. * self.position()) as u64;
        if let Some(s) = &mut self.room.session {
            if !s.host {
                return;
            }
            if !s.peer.is_empty()
                && (s.last_status != Some(playing)
                    || s.stamp
                        .is_none_or(|t| t.elapsed() > Duration::from_millis(950)))
            {
                s.last_status = Some(playing);
                s.stamp = Some(Instant::now());
                if track(&self.song.url) && self.active {
                    s.send(Wire::Clock {
                        link: self.song.url.clone(),
                        ms,
                        playing,
                    });
                }
            }
        }
        if let Some(previous) = &self.room.advancing {
            if previous == &self.song.url && ms > 2000 {
                return;
            }
            self.room.advancing = None;
        }
        if self.room.queue.is_empty() || self.room.jam_mode {
            self.room.last = None;
            return;
        }
        let prior = self
            .room
            .last
            .replace((self.song.url.clone(), playing, ms, self.song.length));
        if let Some((old, true, pos, len)) = prior
            && len > 1000
            && pos + 1800 >= len
            && (self.song.url != old
                || ms < pos.saturating_sub(1000)
                || (!playing && ms + 350 >= len)
                || ms >= len)
            && self.active
            && let Some(link) = self.room.pop()
        {
            self.room.advancing = Some(self.song.url.clone());
            self.open_track(&link);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invitation_validation() {
        assert!(official_link("https://spotify.link/abc"));
        assert!(!official_link("https://spotify.link.evil.example/abc"));
        assert!(!official_link("https://user@spotify.link/abc"));
        assert!(!official_link("file:///etc/passwd"));
        assert!(!track("spotify:album:0123456789012345678901"));
    }
    fn pair(remote: bool) {
        let ctx = egui::Context::default();
        let mut a = Spotify::default();
        let mut b = Spotify::default();
        a.room.name = "Ana".into();
        b.room.name = "Luis".into();
        a.room.start(&ctx, Start::Host { remote });
        let start = Instant::now();
        let mut phase = 0;
        let song = Entry::new(
            "spotify:track:0123456789012345678901".into(),
            "Prueba".into(),
        );
        loop {
            a.room_tick();
            b.room_tick();
            assert!(
                start.elapsed() < Duration::from_secs(45),
                "phase {phase} {} {}",
                a.notice,
                b.notice
            );
            match phase {
                0 if a
                    .room
                    .session
                    .as_ref()
                    .is_some_and(|s| !s.invite.is_empty()) =>
                {
                    b.room.start(
                        &ctx,
                        Start::Join(a.room.session.as_ref().unwrap().invite.clone()),
                    );
                    phase = 1;
                }
                1 if b.room.session.as_ref().is_some_and(|s| !s.peer.is_empty()) => {
                    b.room.add(song.clone(), false).unwrap();
                    phase = 2;
                }
                2 if b.room.queue.len() == 1 && a.room.queue == b.room.queue => {
                    assert_eq!(a.room.pop(), Some(song.uri.clone()));
                    phase = 3;
                }
                3 if b.room.queue.is_empty() => {
                    a.room.add(song.clone(), true).unwrap();
                    phase = 4;
                }
                4 if b.room.queue == a.room.queue => {
                    assert!(b.room.guest());
                    break;
                }
                _ => (),
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
    #[test]
    fn local_room() {
        pair(false)
    }
    #[test]
    #[ignore = "uses the public relay for an isolated test invitation"]
    fn remote_room() {
        pair(true)
    }
}
