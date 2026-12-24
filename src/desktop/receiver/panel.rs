use super::*;
use crate::{
    ACCENT, Desktop, MUTED, PANEL, PURPLE, Section, TEXT, covers,
    egui::{Color32, RichText, Ui},
    normalize,
};

use std::time::Instant;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Filter {
    #[default]
    All,
    Local,
    Server(usize),
    Downloads,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Saved {
    profile: Profile,
    #[serde(default)]
    paused: bool,
}

struct Connection {
    saved: Saved,
    feed: Option<Feed>,
    songs: Vec<Song>,
    busy: bool,
    retry: Option<Instant>,
    revoked: bool,
}
impl Connection {
    fn new(saved: Saved) -> Self {
        Self {
            saved,
            feed: None,
            songs: Vec::new(),
            busy: false,
            retry: None,
            revoked: false,
        }
    }
    fn member(&self) -> Option<users::Member> {
        self.feed.as_ref()?.guest.read().ok()?.clone()
    }
    fn refresh(&mut self, ctx: &egui::Context) {
        if self.busy || self.saved.paused {
            return;
        }
        self.retry = None;
        self.revoked = false;
        self.busy = true;
        if !self
            .feed
            .as_ref()
            .is_some_and(|f| f.refresh.try_send(()).is_ok())
        {
            self.feed = Some(Feed::start(ctx, self.saved.profile.clone()));
        }
    }
    fn result(&self) -> Option<Result<Vec<Song>, ()>> {
        match self.feed.as_ref()?.results.try_recv() {
            Ok(v) => Some(v),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Err(())),
        }
    }
    fn poll(&mut self, ctx: &egui::Context) -> bool {
        if let Some(t) = self.retry {
            if t <= Instant::now() {
                self.refresh(ctx);
            } else {
                ctx.request_repaint_after(t.saturating_duration_since(Instant::now()));
            }
        }
        let Some(result) = self.result() else {
            return false;
        };
        self.busy = false;
        self.revoked = self.member().is_some_and(|m| m.name.is_empty());
        if !self.revoked
            && let Ok(tracks) = result
        {
            self.songs = tracks;
            return true;
        }
        self.feed = None;
        self.songs.clear();
        if !self.revoked {
            let delay = Duration::from_secs(40);
            self.retry = Some(Instant::now() + delay);
            ctx.request_repaint_after(delay);
        }
        true
    }
}

#[derive(Default)]
pub(crate) struct Manager {
    pub local: Vec<Song>,
    servers: Vec<Connection>,
    routes: HashMap<String, (usize, usize)>,
    all_count: usize,
    pub open: bool,
    pub filter: Filter,
    pending: Option<Connection>,
    pub(super) guest_key: Option<String>,
    draft: Profile,
    form: bool,
    paste_until: Option<Instant>,
    status: String,
    confirm_remove: Option<usize>,
}
impl Manager {
    pub fn startup(&mut self, ctx: &egui::Context) {
        if cfg!(test) {
            return;
        }
        match Self::load_saved() {
            Ok(saved) => self.restore(ctx, saved),
            Err(_) => self.status = "No se pudieron leer los servidores guardados.".into(),
        }
    }
    fn load_saved() -> Result<Vec<Saved>> {
        let file = root().join("receivers.json");
        if file.try_exists()? {
            return Ok(serde_json::from_slice(&fs::read(file)?)?);
        }
        // A legacy empty receiver is an explicit disconnect, even if Termux is paired.
        Ok(Profile::load("receiver.json")
            .or_else(|| Profile::load("termux.json"))
            .filter(|p| !p.name.is_empty())
            .map(|profile| Saved {
                profile,
                paused: false,
            })
            .into_iter()
            .collect())
    }
    fn restore(&mut self, ctx: &egui::Context, saved: Vec<Saved>) {
        for entry in saved {
            if self.find(&entry.profile).is_none() {
                let mut server = Connection::new(entry);
                server.refresh(ctx);
                self.servers.push(server);
            }
        }
    }
    fn find(&self, p: &Profile) -> Option<usize> {
        let identity = p.identity();
        self.servers
            .iter()
            .position(|s| s.saved.profile.identity() == identity)
    }
    fn saved(&self) -> Vec<Saved> {
        self.servers.iter().map(|s| s.saved.clone()).collect()
    }
    fn connect(&mut self, ctx: &egui::Context, mut p: Profile) {
        self.status.clear();
        let existing = self.find(&p);
        if let Some(i) = existing {
            p.library_key = self.servers[i].saved.profile.key();
            if p.name.is_empty() {
                p.name = self.servers[i].saved.profile.name.clone();
            }
        }
        // Two pinned LAN servers can use the same address on different networks.
        // Keep old IDs for known servers, and isolate any new library sharing their namespace.
        if existing.is_none()
            && self
                .servers
                .iter()
                .any(|s| s.saved.profile.key() == p.key())
        {
            p.library_key = surco::hex(Sha256::digest(p.identity()));
        }
        if p.name.is_empty() {
            p.name = "Surco".into();
        }
        let base = p.name.clone();
        let mut n = 2;
        while self
            .servers
            .iter()
            .enumerate()
            .any(|(i, s)| Some(i) != existing && s.saved.profile.name.eq_ignore_ascii_case(&p.name))
        {
            p.name = format!("{base} {n}");
            n += 1;
        }
        let mut trial = Connection::new(Saved {
            profile: p,
            paused: false,
        });
        trial.refresh(ctx);
        self.pending = Some(trial);
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some() || self.servers.iter().any(|s| s.busy)
    }
    fn server(&self, song: &Song) -> Option<&Connection> {
        self.servers.get(self.routes.get(&song.id)?.0)
    }
    pub(crate) fn track(&self, id: &str) -> Option<&Song> {
        let &(i, j) = self.routes.get(id)?;
        self.servers.get(i)?.songs.get(j)
    }
    pub fn name(&self, song: &Song) -> &str {
        self.server(song)
            .map(|s| s.saved.profile.name.as_str())
            .unwrap_or("Servidor")
    }
    pub fn may_download(&self, song: &Song) -> bool {
        self.server(song)
            .is_some_and(|s| s.feed.is_some() && s.member().is_none_or(|m| m.download))
    }
    pub(super) fn download_feed(&self, song: &Song) -> Option<&Feed> {
        if !self.may_download(song) {
            return None;
        }
        self.server(song)?.feed.as_ref()
    }
    fn guest(&self) -> Option<&Connection> {
        let key = self.guest_key.as_ref()?;
        self.servers
            .iter()
            .find(|s| s.saved.profile.key() == *key && s.feed.is_some())
    }
    pub(super) fn guest_profile(&self) -> Option<Profile> {
        Some(self.guest()?.saved.profile.clone())
    }
    pub(super) fn member(&self) -> Option<users::Member> {
        self.guest()?.member()
    }
    pub fn refresh(&mut self, ctx: &egui::Context) {
        for server in &mut self.servers {
            server.refresh(ctx);
        }
    }
    pub(super) fn refresh_one(&mut self, ctx: &egui::Context, p: Option<Profile>) {
        if let Some(i) = p.and_then(|p| self.find(&p)) {
            self.servers[i].refresh(ctx);
        }
    }
    fn reindex(&mut self) -> Artwork {
        self.routes.clear();
        let mut artwork = HashMap::new();
        for (i, s) in self.servers.iter().enumerate() {
            if let (Some(f), Some(base)) = (&s.feed, s.songs.first().and_then(|s| s.path.parent()))
            {
                artwork.insert(base.to_owned(), f.art.clone());
            }
            for (j, song) in s.songs.iter().enumerate() {
                self.routes.insert(song.id.clone(), (i, j));
            }
        }
        Artwork(artwork)
    }
    #[cfg(test)]
    pub(super) fn attach(&mut self, profile: Profile, feed: Feed, songs: Vec<Song>) {
        let mut server = Connection::new(Saved {
            profile,
            paused: false,
        });
        server.feed = Some(feed);
        server.songs = songs;
        self.servers.push(server);
        self.reindex();
    }
    pub fn show(&mut self, _ctx: &egui::Context) {
        self.open = true;
    }
}

impl Desktop {
    pub(crate) fn merge_music(&mut self, ctx: &egui::Context) {
        let r = &mut self.receiver;
        let art = r.reindex();
        self.library.clear();
        let extra = self
            .downloads
            .saved
            .values()
            .filter(|s| !r.routes.contains_key(&s.id));
        r.all_count = r.local.len() + r.routes.len() + extra.clone().count();
        if matches!(r.filter, Filter::All | Filter::Local) {
            self.library.extend(r.local.iter().cloned());
        }
        for (i, s) in r.servers.iter().enumerate() {
            if r.filter == Filter::All || r.filter == Filter::Server(i) {
                self.library.extend(s.songs.iter().cloned());
            }
        }
        if r.filter == Filter::Downloads {
            self.library.extend(self.downloads.saved.values().cloned());
        }
        if r.filter == Filter::All {
            self.library.extend(extra.cloned());
        }
        if r.filter == Filter::Downloads
            || (r.filter == Filter::All
                && (!r.routes.is_empty() || !self.downloads.saved.is_empty()))
        {
            self.library.sort_by_cached_key(|s| normalize(&s.title));
        }
        self.index_groups();
        let mut covers = covers::Covers::new(ctx, &self.library, Some(art));
        covers.jam = std::mem::take(&mut self.covers.jam);
        self.covers = covers;
        self.searchable = self
            .library
            .iter()
            .map(|s| {
                normalize(&format!(
                    "{} {} {} {}",
                    s.title,
                    s.artist,
                    s.album,
                    if is_remote(s) {
                        self.receiver.name(s)
                    } else {
                        ""
                    }
                ))
            })
            .collect();
        self.group = None;
        self.query_dirty = true;
    }

    // A missing server must not invalidate another server's queue or saved copies.
    fn sync_remote_queue(&mut self) {
        let (queue, position) = match &mut self.jam {
            Some(j) => (&mut j.previous.0, &mut j.previous.1),
            None => (&mut self.queue, &mut self.position),
        };
        let old = *position;
        let mut next = None;
        let mut kept = 0;
        let mut index = 0;
        queue.retain_mut(|song| {
            let current = Some(index) == old;
            index += 1;
            if is_remote(song) {
                let Some(track) = self
                    .receiver
                    .track(&song.id)
                    .or_else(|| self.downloads.saved.get(&song.id))
                else {
                    return false;
                };
                if song.path != track.path {
                    *song = track.clone();
                }
            }
            if current {
                next = Some(kept);
            }
            kept += 1;
            true
        });
        *position = next;
        if self.jam.is_none() && old.is_some() && next.is_none() {
            if let Some(audio) = &self.audio {
                let _ = audio.stop();
            }
            self.playing = false;
            self.paused = false;
            self.elapsed = 0.;
            self.duration = 0.;
        }
    }
    pub(crate) fn poll_receiver(&mut self, ctx: &egui::Context) {
        let r = &mut self.receiver;
        let mut changed = false;
        for server in &mut r.servers {
            changed |= server.poll(ctx);
        }
        let mut added = false;
        if let Some(result) = r.pending.as_ref().and_then(Connection::result) {
            let mut trial = r.pending.take().unwrap();
            match result {
                Ok(tracks)=>{
                    trial.songs=tracks;
                    trial.busy=false;
                    let name=trial.saved.profile.name.clone();
                    let existing=r.find(&trial.saved.profile);
                    if let Some(i)=existing {r.servers[i]=trial;}else{r.servers.push(trial);}
                    r.status=if save_profiles(&r.saved()).is_err(){"Conectado solo por esta sesión. No se pudo guardar el acceso.".into()}
                       else if existing.is_some(){format!("Acceso actualizado para {name}.")}else{format!("{name} se añadió a Todo.")};
                    r.form=false;r.paste_until=None;
                    r.draft=Default::default();
                    r.filter=Filter::All;
                    added=true;
                    changed=true;
                }
                Err(())=>r.status="No se pudo conectar. Comprueba el usuario, la contraseña y la conexión. Tus otras bibliotecas siguen disponibles.".into(),
            }
        }
        if changed {
            if let Filter::Server(i) = r.filter
                && r.servers[i].feed.is_none()
            {
                r.filter = Filter::All;
            }
            if added {
                self.select(Section::Library);
            }
            self.merge_music(ctx);
            self.sync_remote_queue();
        }
    }
    fn change_server(&mut self, ctx: &egui::Context, i: usize, remove: bool) {
        let r = &mut self.receiver;
        let mut saved = r.saved();
        if remove {
            saved.remove(i);
        } else {
            saved[i].paused = !saved[i].paused;
        }
        if save_profiles(&saved).is_err() {
            r.status = "No se pudo guardar el cambio.".into();
            return;
        }
        r.status.clear();
        if remove {
            r.servers.remove(i);
        } else {
            let mut server = Connection::new(saved[i].clone());
            server.refresh(ctx);
            r.servers[i] = server;
        }
        if let Filter::Server(j) = r.filter {
            if i == j {
                r.filter = Filter::All;
            } else if remove && i < j {
                r.filter = Filter::Server(j - 1);
            }
        }
        self.merge_music(ctx);
        self.sync_remote_queue();
    }
    pub(crate) fn sources_row(&mut self, ui: &mut Ui) {
        let r = &self.receiver;
        let mut filter = r.filter;
        let mut open = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            let mut choices = vec![
                (Filter::All, format!("Todo  {}", r.all_count)),
                (Filter::Local, format!("Esta PC  {}", r.local.len())),
            ];
            let online: Vec<_> = r
                .servers
                .iter()
                .enumerate()
                .filter(|(_, s)| s.feed.is_some() && (!s.busy || !s.songs.is_empty()))
                .collect();
            if online.len() <= 2 {
                for &(i, s) in &online {
                    choices.push((
                        Filter::Server(i),
                        format!("{}  {}", s.saved.profile.name, s.songs.len()),
                    ));
                }
            }
            choices.push((
                Filter::Downloads,
                format!("Descargas  {}", self.downloads.saved.len()),
            ));
            for (choice, label) in choices {
                let active = choice == r.filter;
                let b = egui::Button::new(RichText::new(label).size(13.).color(if active {
                    ACCENT
                } else {
                    TEXT
                }))
                .fill(if active { PURPLE } else { PANEL })
                .corner_radius(16)
                .min_size(egui::vec2(0., 31.));
                if ui.add(b).clicked() {
                    filter = choice;
                }
            }
            if online.len() > 2 {
                let label = match r.filter {
                    Filter::Server(i) => r.servers[i].saved.profile.name.clone(),
                    _ => format!("Por servidor ({})", online.len()),
                };
                egui::ComboBox::from_id_salt("library-source")
                    .selected_text(label)
                    .show_ui(ui, |ui| {
                        for &(i, s) in &online {
                            ui.selectable_value(
                                &mut filter,
                                Filter::Server(i),
                                format!("{}  ·  {}", s.saved.profile.name, s.songs.len()),
                            );
                        }
                    });
            }
            let label = if r.servers.is_empty() {
                "+ Conectar servidor".into()
            } else {
                format!("Servidores  {}/{}", online.len(), r.servers.len())
            };
            if ui
                .add(egui::Button::new(RichText::new(label).size(13.).color(ACCENT)).frame(false))
                .clicked()
            {
                open = true;
            }
        });
        if open {
            self.receiver.show(ui.ctx());
        }
        if filter != self.receiver.filter {
            self.receiver.filter = filter;
            self.merge_music(ui.ctx());
            self.rebuild_visible();
        }
        ui.add_space(12.);
    }
    pub(crate) fn receiver_window(&mut self, ctx: &egui::Context) {
        if !self.receiver.open {
            return;
        }
        let mut open = true;

        let mut change = None;
        let mut view = None;
        let mut users = None;
        let r = &mut self.receiver;
        egui::Window::new("Servidores").open(&mut open).anchor(egui::Align2::CENTER_CENTER,[0.,0.]).collapsible(false).resizable(false)
            .default_width(500.).show(ctx,|ui|{
            ui.set_width(485.);
            ui.spacing_mut().item_spacing.y=10.;
            ui.add_space(3.);
            ui.label(RichText::new("Mis servidores").color(TEXT).size(18.).strong());
            if r.form {
                if let Some(deadline)=r.paste_until {
                    let pasted=ctx.input_mut(|i|{
                        let pos=i.events.iter().position(|e|matches!(e,egui::Event::Paste(_)))?;
                        if let egui::Event::Paste(text)=i.events.remove(pos){Some(text)}else{None}
                    });
                    if let Some(value)=pasted {
                        r.paste_until=None;
                        let address=value.trim();
                        if let Some(parsed)=Profile::parse_address(address) {
                            r.draft.code=parsed;
                            r.status.clear();
                        } else {
                            r.draft.code.clear();
                            r.status="Pega la dirección completa que genera el servidor para tu red local o para Internet.".into();
                        }
                    } else if Instant::now()>=deadline {
                        r.paste_until=None;
                        r.status="No se encontró una dirección. Cópiala desde el servidor e inténtalo de nuevo.".into();
                    }
                }
                ui.label(RichText::new("En el servidor, copia la dirección para Internet o el enlace HTTPS local. Pégalo aquí para identificar el equipo.").size(13.).color(MUTED));
                ui.add_enabled_ui(r.pending.is_none(),|ui|{
                    ui.horizontal(|ui|{
                        let linked=!r.draft.code.is_empty();
                        if ui.button(if linked{"Cambiar servidor"}else{"Pegar dirección"}).clicked(){
                            if let Some(id)=ctx.memory(|m|m.focused()){ctx.memory_mut(|m|m.surrender_focus(id));}
                            r.draft=Default::default();
                            r.status.clear();
                            r.paste_until=Some(Instant::now()+Duration::from_secs(1));
                            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                            ctx.request_repaint_after(Duration::from_millis(1050));
                        }
                        if let Some(id)=r.draft.code.split('|').nth(1){
                            ui.colored_label(ACCENT,if id.starts_with("https://"){id.to_string()}else{format!("Servidor · {}",&id[..8])});
                        }
                    });
                    ui.label("Usuario");
                    ui.add(egui::TextEdit::singleline(&mut r.draft.user).hint_text("Tu usuario del servidor").char_limit(32).desired_width(f32::INFINITY));
                    ui.label("Contraseña");
                    let pw=ui.add(egui::TextEdit::singleline(&mut r.draft.password).password(true).hint_text("Tu contraseña").char_limit(128).desired_width(f32::INFINITY));
                    let enter=pw.lost_focus() && ui.input(|i|i.key_pressed(egui::Key::Enter));
                    ui.label(RichText::new("Surco recordará el acceso en esta PC.").size(12.).color(MUTED));
                    let ready=r.paste_until.is_none() && r.draft.ready_for_login();
                    if ui.add_enabled(ready,egui::Button::new("Conectar").fill(PURPLE)).clicked() || (ready && enter) {
                        let mut profile=r.draft.clone();
                        if profile.apply_access(){
                            r.draft.password.clear();
                            r.connect(ctx,profile);
                        }
                    }
                });
                if ui.button("Volver").clicked(){r.form=false;r.paste_until=None;r.draft=Default::default();r.status.clear();r.pending=None;}
            }else{
                ui.horizontal_wrapped(|ui|{
                    if ui.add_enabled(r.pending.is_none(),egui::Button::new(if r.servers.is_empty(){"Conectar servidor"}else{"+ Otro servidor"}).fill(PURPLE)).clicked(){r.form=true;r.status.clear();}
                    if r.servers.len()>1 && ui.button("Actualizar todos").clicked(){r.refresh(ctx);}
                    if r.pending.is_some(){ui.spinner();}
                });
                if !r.servers.is_empty(){
                    ui.label(RichText::new("En Biblioteca → Todo verás juntas las canciones de esta PC y de los servidores conectados.").size(13.).color(MUTED));
                    egui::ScrollArea::vertical().max_height((ctx.content_rect().height()-420.).clamp(125.,320.)).id_salt("connected-servers").show(ui,|ui|{
                        for (i,s) in r.servers.iter_mut().enumerate(){
                            ui.push_id(i,|ui|{
                                let live=s.feed.is_some() && (!s.busy||!s.songs.is_empty());
                                ui.separator();
                                ui.horizontal_wrapped(|ui|{
                                    ui.label(RichText::new(&s.saved.profile.name).size(16.).strong().color(TEXT));
                                    let status=if s.saved.paused{"Desconectado".into()}else if s.revoked{"Acceso retirado · Pide una invitación nueva".into()}else if s.busy{"Conectando…".into()}else if live && s.songs.len()==1{"●  1 canción".into()}else if live{format!("●  {} canciones",s.songs.len())}else{"Sin conexión · Reintentando automáticamente".into()};
                                    ui.colored_label(if live{Color32::from_rgb(133,222,178)}else{MUTED},status);
                                });
                                if live && let Some(m)=s.member(){
                                    ui.label(RichText::new(format!("{}  ·  {}",m.name,m.summary())).color(ACCENT).size(12.));
                                    if (m.upload||m.jam) && ui.button("Aportar música y Jams").clicked(){r.guest_key=Some(s.saved.profile.key());users=Some(2);}
                                }
                                ui.horizontal_wrapped(|ui|{
                                    if live && ui.button("Escuchar").clicked(){view=Some(i);}
                                    if !s.saved.paused && ui.add_enabled(!s.busy,egui::Button::new(if live{"Actualizar"}else{"Reintentar"})).clicked(){s.refresh(ctx);}
                                    if ui.button(if s.saved.paused{"Reconectar"}else{"Desconectar"}).clicked(){change=Some((i,false));}
                                    if ui.button("Olvidar").clicked(){r.confirm_remove=Some(i);}
                                });
                            });
                        }
                    });
                }
                ui.separator();
                if root().join("profile.json").exists() || root().join("termux-owner").exists(){
                    if ui.add(egui::Button::new(RichText::new("Usuarios y permisos").color(PANEL).strong()).fill(ACCENT).corner_radius(17).min_size(egui::vec2(200.,34.))).clicked(){
                        users=Some(if root().join("profile.json").exists(){0}else{1});
                    }
                }
                if ui.button(format!("Modo de esta PC · {}  ›",self.modes.label())).clicked(){self.modes.open=true;}
            }
            if !r.status.is_empty(){ui.colored_label(ACCENT,&r.status);}
            if r.form&&r.pending.is_some(){ui.spinner();}
        });
        if let Some(i) = r.confirm_remove {
            let dialog=egui::Modal::new(egui::Id::new("forget-server")).show(ctx,|ui|{
                ui.set_width(350.);
                ui.heading(format!("¿Olvidar {}?",r.servers[i].saved.profile.name));
                ui.label("Conservarás las descargas. Para volver a conectarte necesitarás la dirección del servidor y tus credenciales.");
                ui.horizontal(|ui|{
                    if ui.button("Cancelar").clicked(){r.confirm_remove=None;}
                    if ui.button("Olvidar servidor").clicked(){change=Some((i,true));r.confirm_remove=None;}
                });
            });
            if dialog.should_close() {
                r.confirm_remove = None;
            }
        }
        if !open {
            r.confirm_remove = None;
            r.pending = None;
            r.draft = Default::default();
            r.form = false;
            r.paste_until = None;
        }
        r.open = open && users.is_none();
        if let Some(which) = users {
            self.users.show(which, ctx);
        }
        if let Some((i, remove)) = change {
            self.change_server(ctx, i, remove);
        }
        if let Some(i) = view {
            self.receiver.open = false;
            self.receiver.filter = Filter::Server(i);
            self.select(Section::Library);
            self.merge_music(ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pairing_identity_is_independent_of_name_and_password() {
        let p = Profile {
            code: "surco-pc2|host|relay|token|certificate|first".into(),
            ..Default::default()
        };
        let q = Profile {
            name: "Otro nombre".into(),
            code: "surco-pc1|https://localhost:4000|certificate|second".into(),
            ..Default::default()
        };
        assert_eq!(p.identity(), q.identity());
        let mut manager = Manager::default();
        manager.servers.push(Connection::new(Saved {
            profile: p,
            paused: true,
        }));
        assert_eq!(manager.find(&q), Some(0));
        let json = serde_json::to_vec(&manager.saved()).unwrap();
        let mut restored = Manager::default();
        restored.restore(
            &egui::Context::default(),
            serde_json::from_slice(&json).unwrap(),
        );
        assert!(!restored.busy());
        assert_eq!(restored.find(&q), Some(0));
    }
    #[test]
    #[ignore = "requires two disposable servers with one song each, first grants downloads"]
    fn two_libraries_and_independent_permissions() {
        let Some(path) = std::env::var_os("SURCO_TEST_MULTI") else {
            return;
        };
        let ctx = egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let mut d = Desktop::new(&cc, None);
        d.scan = None;
        let profiles: Vec<Saved> = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert_eq!(profiles.len(), 2);
        d.receiver.restore(&ctx, profiles.clone());
        let wait = |d: &mut Desktop| {
            for _ in 0..500 {
                d.poll_receiver(&ctx);
                if !d.receiver.busy() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(30));
            }
            panic!("catalog timed out");
        };
        wait(&mut d);
        assert_eq!(d.library.len(), 2);
        let a = d.receiver.servers[0].songs[0].clone();
        let b = d.receiver.servers[1].songs[0].clone();
        assert_ne!(a.id, b.id);
        assert_eq!(d.receiver.name(&a), profiles[0].profile.name);
        assert_eq!(d.receiver.name(&b), profiles[1].profile.name);
        assert!(d.receiver.download_feed(&a).is_some());
        assert!(d.receiver.download_feed(&b).is_none());
        let art = d.receiver.reindex();
        for s in [&a, &b] {
            assert!(image::load_from_memory(&art.get(&s.path).unwrap()).is_ok());
            let player = crate::Audio::new(Some(c"null")).unwrap();
            player.load(&s.path, s.format).unwrap();
            for _ in 0..100 {
                if player.seconds(c"time-pos").is_some_and(|v| v > 0.10) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            assert!(player.seconds(c"time-pos").is_some_and(|v| v > 0.10));
            player.stop().unwrap();
        }
        d.receiver.refresh(&ctx);
        wait(&mut d);
        assert_eq!(d.library.len(), 2);
        d.receiver.filter = Filter::Server(1);
        d.merge_music(&ctx);
        assert_eq!(d.library.len(), 1);
        assert_eq!(d.library[0].id, b.id);
        d.receiver.filter = Filter::All;
        d.queue = vec![a.clone(), b.clone()];
        d.position = Some(1);
        d.receiver.servers[0] = Connection::new(Saved {
            paused: true,
            ..profiles[0].clone()
        });
        d.merge_music(&ctx);
        d.sync_remote_queue();
        assert_eq!(d.position, Some(0));
        assert_eq!(d.queue.len(), 1);
        assert_eq!(d.queue[0].id, b.id);
        d.downloads.saved.insert(a.id.clone(), a.clone());
        d.receiver.servers[0].saved.paused = false;
        d.receiver.refresh(&ctx);
        wait(&mut d);
        assert_eq!(d.library.len(), 2);
        let mut bad = profiles[1].profile.clone();
        bad.code = "invalid".into();
        d.receiver.connect(&ctx, bad);
        wait(&mut d);
        assert_eq!(d.library.len(), 2);
        assert_eq!(d.receiver.servers.len(), 2);
        assert!(d.receiver.download_feed(&b).is_none());
    }
}
