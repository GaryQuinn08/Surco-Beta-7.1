mod editor;
mod filter;
use super::*;
use editor::{Dialog, Edit};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Search,
    Lists,
    Likes,
    Links,
    History,
    Discover,
    Jam,
    Account,
}
#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub(super) enum Source {
    Search(String),
    Artists(String),
    Albums(String),
    Disc(String, String),
    Album(String, String),
    History,
    Top,
    Discover,
    Lists,
    Likes,
    Playlist(String, String),
}
impl Source {
    fn continuous(&self) -> bool {
        matches!(self, Self::Likes | Self::Lists | Self::Playlist(..))
    }
    fn limit(&self) -> usize {
        if matches!(self, Self::History) || self.continuous() {
            50
        } else if self.is_search() {
            10
        } else {
            20
        }
    }
    fn is_search(&self) -> bool {
        matches!(self, Self::Search(_) | Self::Artists(_) | Self::Albums(_))
    }
    fn path(&self, offset: usize) -> String {
        let (endpoint, query) = match self {
            Self::Search(q) | Self::Artists(q) | Self::Albums(q) => ("search".into(), Some(q)),
            Self::History => return "me/player/recently-played?limit=50".into(),
            Self::Top => {
                return format!("me/top/tracks?time_range=short_term&limit=20&offset={offset}");
            }
            Self::Discover => return "me/top/artists?limit=3&time_range=medium_term".into(),
            Self::Disc(id, _) => {
                return format!(
                    "artists/{id}/albums?include_groups=album,single,appears_on,compilation&limit=20&offset={offset}"
                );
            }
            Self::Album(link, _) => (
                format!(
                    "albums/{}/tracks",
                    link.trim_start_matches("spotify:album:")
                ),
                None,
            ),
            Self::Lists => ("me/playlists".into(), None),
            Self::Likes => ("me/tracks".into(), None),
            Self::Playlist(link, _) => (
                format!(
                    "playlists/{}/items",
                    link.trim_start_matches("spotify:playlist:")
                ),
                None,
            ),
        };
        let mut params = url::form_urlencoded::Serializer::new(String::new());
        if let Some(q) = query {
            params
                .append_pair(
                    "type",
                    match self {
                        Self::Artists(_) => "artist",
                        Self::Albums(_) => "album",
                        _ => "track",
                    },
                )
                .append_pair("q", q);
        }
        params
            .append_pair("limit", &self.limit().to_string())
            .append_pair("offset", &offset.to_string());
        format!("{endpoint}?{}", params.finish())
    }
}
fn is_id(id: &str) -> bool {
    id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric())
}
fn collection(v: &Value, artist: bool) -> Option<Item> {
    let id = v["id"].as_str().filter(|s| is_id(s))?;
    let kind = if artist { "artist" } else { "album" };
    let title = label(&v["name"]);
    if title.is_empty() {
        return None;
    }
    let art = v["images"]
        .as_array()
        .and_then(|a| {
            a.iter()
                .rev()
                .find_map(|i| i["url"].as_str().filter(|u| valid_art(u)))
        })
        .unwrap_or_default()
        .to_owned();
    let artist = if artist {
        "Artista  ·  Ver discografía".into()
    } else {
        format!(
            "{}  ·  {}  ·  {} pistas",
            label(&v["artists"][0]["name"]),
            label(&v["release_date"]),
            v["total_tracks"].as_u64().unwrap_or_default()
        )
    };
    Some(Item {
        url: format!("spotify:{kind}:{id}"),
        title,
        artist,
        art,
        ..Item::default()
    })
}
fn row(v: &Value, playlist: bool) -> Option<Item> {
    let v = if v["item"].is_object() {
        &v["item"]
    } else if v["track"].is_object() {
        &v["track"]
    } else {
        v
    };
    let url = uri(v["uri"].as_str()?)?;
    if v["is_local"] == true
        || v["is_playable"] == false
        || if playlist {
            !url.starts_with("spotify:playlist:")
        } else {
            !url.starts_with("spotify:track:") && !url.starts_with("spotify:episode:")
        }
    {
        return None;
    }
    let title = label(&v["name"]);
    if title.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    if playlist {
        parts.push(label(&v["owner"]["display_name"]));
        if let Some(n) = v["items"]["total"]
            .as_u64()
            .or_else(|| v["tracks"]["total"].as_u64())
        {
            parts.push(format!("{n} pistas"));
        }
    } else {
        parts.push(
            v["artists"]
                .as_array()
                .into_iter()
                .flatten()
                .take(6)
                .map(|a| label(&a["name"]))
                .collect::<Vec<_>>()
                .join(", "),
        );
        parts.push(label(&v["album"]["name"]));
        if v["show"].is_object() {
            parts.push(label(&v["show"]["name"]));
        }
    }
    parts.retain(|s| !s.is_empty());
    let images = if v["album"].is_object() {
        &v["album"]["images"]
    } else {
        &v["images"]
    };
    let art = images
        .as_array()
        .and_then(|a| {
            a.iter()
                .filter(|i| i["url"].as_str().is_some_and(valid_art))
                .min_by_key(|i| i["width"].as_u64().unwrap_or(u64::MAX))
        })
        .and_then(|i| i["url"].as_str().map(str::to_owned))
        .unwrap_or_default();
    Some(Item {
        url,
        title,
        search_artist: if playlist {
            String::new()
        } else {
            v["artists"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|a| label(&a["name"]))
                .collect::<Vec<_>>()
                .join(" ")
        },
        artist: parts.join("  ·  "),
        art,
        length: v["duration_ms"].as_u64().unwrap_or(0),
        artist_ref: v["artists"][0]["id"]
            .as_str()
            .filter(|id| is_id(id))
            .map(|id| (id.into(), label(&v["artists"][0]["name"]))),
        album_ref: v["album"]["uri"]
            .as_str()
            .and_then(uri)
            .filter(|u| u.starts_with("spotify:album:"))
            .map(|link| (link, label(&v["album"]["name"]))),
        ..Item::default()
    })
}
#[derive(Default)]
struct Page {
    rows: Arc<[Item]>,
    total: Option<u64>,
    hearts: Arc<BTreeMap<String, bool>>,
    count: usize,
    next: bool,
}
impl Page {
    fn fetch(source: &Source, offset: usize) -> Result<Self, String> {
        let mut data = web::get(&source.path(offset))?;
        if *source == Source::Discover {
            // Use Spotify's ordering directly. No listening profile is kept locally.
            let mut releases = Vec::new();
            let mut seen = HashSet::new();
            for artist in data["items"].as_array().into_iter().flatten().take(3) {
                let Some(id) = artist["id"].as_str().filter(|s| is_id(s)) else {
                    continue;
                };
                let albums = web::get(&format!(
                    "artists/{id}/albums?include_groups=album,single&limit=4"
                ))?;
                for a in albums["items"].as_array().into_iter().flatten().take(4) {
                    if seen.insert(label(&a["id"])) {
                        releases.push(a.clone());
                    }
                }
            }
            releases.sort_by(|a, b| b["release_date"].as_str().cmp(&a["release_date"].as_str()));
            data = json!({"items":releases,"total":releases.len()});
        }
        let mut page = Self::parse(source, &data, offset)?;
        let tracks: Vec<_> = page
            .rows
            .iter()
            .filter(|r| r.url.starts_with("spotify:track:"))
            .map(|r| r.url.as_str())
            .collect();
        if *source == Source::Likes {
            for t in tracks {
                Arc::make_mut(&mut page.hearts).insert(t.to_owned(), true);
            }
        } else {
            for chunk in tracks.chunks(40) {
                if let Ok(states) =
                    web::get(&format!("me/library/contains?uris={}", chunk.join(",")))
                    && let Some(states) = states.as_array()
                {
                    for (t, on) in chunk.iter().zip(states) {
                        if let Some(on) = on.as_bool() {
                            Arc::make_mut(&mut page.hearts).insert((*t).to_owned(), on);
                        }
                    }
                }
            }
        }
        Ok(page)
    }
    fn parse(source: &Source, v: &Value, offset: usize) -> Result<Self, String> {
        let v = match source {
            Source::Search(_) => &v["tracks"],
            Source::Artists(_) => &v["artists"],
            Source::Albums(_) => &v["albums"],
            _ => v,
        };
        let array = v["items"]
            .as_array()
            .ok_or("Spotify no devolvió una lista de canciones válida.")?;
        let rows: Arc<[Item]> = array
            .iter()
            .take(source.limit())
            .enumerate()
            .filter_map(|(i, x)| {
                let mut item = match source {
                    Source::Artists(_) => collection(x, true),
                    Source::Albums(_) | Source::Disc(..) | Source::Discover => collection(x, false),
                    _ => row(x, *source == Source::Lists),
                }?;
                item.index = offset + i;
                Some(item)
            })
            .collect();
        let count = array.len();
        let total = v["total"].as_u64();
        // Never follow a response URL with a bearer token. Build every page locally.
        let next = count > 0
            && v["next"].is_string()
            && !matches!(source, Source::History | Source::Discover)
            && (!source.is_search() || offset + source.limit() <= 1000);
        Ok(Self {
            hearts: Default::default(),
            rows,
            total,
            count,
            next,
        })
    }
}
struct View {
    source: Source,
    offset: usize,
    page: Page,
    loaded: bool,
    error: String,
}
impl View {
    fn new(source: Source) -> Self {
        Self {
            source,
            offset: 0,
            page: Page::default(),
            loaded: false,
            error: String::new(),
        }
    }
}
enum Response {
    Auth(Result<(), String>),
    Forget(Result<(), String>),
    Data(Source, usize, Result<Page, String>),
    Edited(Edit, Result<Value, String>),
}
pub enum Playback {
    Play(String),
    Selection(super::playback::Selection),
    Queue(String, String),
    Plan(String, String, bool),
}
pub struct Library {
    playback_cache: super::playback::Cache,
    pub tab: Tab,
    linked: bool,
    extended: bool,
    feedback: String,
    dialog: Option<Dialog>,
    picking: Option<Item>,
    kind: u8,
    details: Vec<View>,
    history: View,
    discover: View,
    client: String,
    query: String,
    auth_message: String,
    pending: Option<Receiver<Response>>,
    auth_link: Arc<std::sync::Mutex<String>>,
    filter: filter::Filter,
    visible_pages: HashSet<usize>,
    current_uri: String,
    current_saved: bool,
    checking: Option<Receiver<bool>>,
    pub(super) like_message: Option<String>,
    chunk_source: Option<Source>,
    chunks: BTreeMap<usize, Page>,
    fetching: Option<(usize, Receiver<Result<Page, String>>)>,
    fetch_error: Option<(usize, String)>,
    cancel: Option<Arc<AtomicBool>>,
    lists: View,
    likes: View,
    search: View,
    playlist: Option<View>,
    order: std::collections::VecDeque<String>,
    thumbs: std::collections::HashMap<String, Option<egui::TextureHandle>>,
    loading: Vec<(String, Receiver<Option<egui::ColorImage>>)>,
}
impl Default for Library {
    fn default() -> Self {
        Self {
            playback_cache: Default::default(),
            tab: Tab::Search,
            linked: web::connected(),
            extended: web::extended(),
            feedback: String::new(),
            dialog: None,
            picking: None,
            kind: 0,
            details: Vec::new(),
            history: View::new(Source::History),
            discover: View::new(Source::Discover),
            client: web::client_id(),
            query: String::new(),
            auth_message: String::new(),
            pending: None,
            auth_link: Default::default(),
            filter: Default::default(),
            visible_pages: Default::default(),
            current_uri: String::new(),
            current_saved: false,
            checking: None,
            like_message: None,
            chunk_source: None,
            chunks: Default::default(),
            fetching: None,
            fetch_error: None,
            cancel: None,
            lists: View::new(Source::Lists),
            likes: View::new(Source::Likes),
            search: View::new(Source::Search(String::new())),
            playlist: None,
            thumbs: Default::default(),
            order: Default::default(),
            loading: Vec::new(),
        }
    }
}
impl Library {
    fn view(&self) -> &View {
        if let Some(view) = self.details.last() {
            return view;
        }
        match self.tab {
            Tab::History => &self.history,
            Tab::Discover => &self.discover,
            Tab::Lists => self.playlist.as_ref().unwrap_or(&self.lists),
            Tab::Likes => &self.likes,
            _ => &self.search,
        }
    }
    pub(super) fn current_heart(&mut self, ui: &mut Ui, at: egui::Pos2, link: &str) {
        if !link.starts_with("spotify:track:") {
            return;
        }
        if self.current_uri != link {
            self.current_uri = link.to_owned();
            self.current_saved = false;
            self.checking = None;
            if self.linked {
                let path = format!("me/library/contains?uris={link}");
                self.checking = Some(streaming::spawn(ui.ctx(), move || {
                    web::get(&path)
                        .ok()
                        .and_then(|v| v[0].as_bool())
                        .unwrap_or(false)
                }));
            }
        }
        if let Some(on) = self.checking.as_ref().and_then(|r| r.try_recv().ok()) {
            self.current_saved = on;
            self.checking = None;
        }
        if widgets::player_heart(ui, at, self.current_saved, GREEN, "Me gusta de Spotify") {
            if !self.linked || !self.extended {
                self.like_message = Some(
                    "Vincula la biblioteca en Spotify → Cuenta y permite guardar canciones.".into(),
                );
            } else if self.current_saved {
                self.like_message = Some("Ya está en tus Me gusta de Spotify.".into());
            } else if self.pending.is_some() {
                self.like_message = Some("Espera a que termine la consulta de Spotify.".into());
            } else {
                self.submit(ui.ctx(), Edit::Like(link.to_owned(), true));
            }
        }
    }
    fn reset_chunks(&mut self, source: &Source) {
        if *source == Source::Likes { self.playback_cache.clear(); }
        self.filter = Default::default();
        self.visible_pages.clear();
        self.chunk_source = Some(source.clone());
        self.chunks.clear();
        self.fetching = None;
        self.fetch_error = None;
    }
    fn load(&mut self, ctx: &egui::Context, source: Source, offset: usize) {
        if self.pending.is_some() {
            return;
        }
        if source.continuous() {
            self.reset_chunks(&source);
        }
        self.pending = Some(streaming::spawn(ctx, move || {
            let result = Page::fetch(&source, offset);
            Response::Data(source, offset, result)
        }));
    }
    pub fn release_art(&mut self) {
        self.loading.clear();
        self.order.clear();
        self.thumbs.clear();
    }
    pub fn tick(&mut self, ctx: &egui::Context) {
        self.loading.retain(|(url, r)| match r.try_recv() {
            Ok(img) => {
                if self.thumbs.len() >= 32
                    && let Some(old) = self.order.pop_front()
                {
                    self.thumbs.remove(&old);
                }
                self.order.push_back(url.clone());
                self.thumbs.insert(
                    url.clone(),
                    img.map(|i| {
                        ctx.load_texture("Spotify miniatura", i, egui::TextureOptions::LINEAR)
                    }),
                );
                false
            }
            Err(mpsc::TryRecvError::Empty) => true,
            _ => false,
        });
        if let Some((start, rx)) = &self.fetching {
            let start = *start;
            let result = match rx.try_recv() {
                Ok(r) => Some(r),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(_) => Some(Err("Se interrumpió la carga de canciones.".into())),
            };
            if let Some(r) = result {
                self.fetching = None;
                match r {
                    Ok(page) => {
                        if self.chunks.len() >= 8
                            && let Some(old) = self
                                .chunks
                                .keys()
                                .copied()
                                .filter(|i| !self.visible_pages.contains(i))
                                .max_by_key(|i| i.abs_diff(start))
                        {
                            self.chunks.remove(&old);
                        }
                        self.chunks.insert(start, page);
                    }
                    Err(e) => self.fetch_error = Some((start, e)),
                }
            }
        }
        let Some(rx) = &self.pending else { return };
        let response = match rx.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(_) => {
                self.pending = None;
                self.cancel = None;
                self.auth_link = Default::default();
                self.auth_message = "No se pudo completar la operación.".into();
                return;
            }
        };
        self.pending = None;
        self.cancel = None;
        self.auth_link = Default::default();
        match response {
            Response::Auth(Ok(())) | Response::Forget(Ok(())) => {
                let tab = self.tab;
                *self = Self::default();
                self.tab = if self.linked && tab != Tab::Account {
                    tab
                } else if self.linked {
                    Tab::Lists
                } else {
                    Tab::Account
                };
            }
            Response::Auth(Err(e)) | Response::Forget(Err(e)) => self.auth_message = e,
            Response::Edited(edit, result) => {
                let like = matches!(edit, Edit::Like(..));
                self.after_edit(edit, result);
                if like {
                    self.playback_cache.clear();
                    self.like_message = Some(self.feedback.clone());
                }
            }
            Response::Data(source, offset, result) => {
                let view = match &source {
                    Source::Search(_) | Source::Artists(_) | Source::Albums(_) => &mut self.search,
                    Source::History => &mut self.history,
                    Source::Top | Source::Discover => &mut self.discover,
                    Source::Album(..) | Source::Disc(..) => {
                        let Some(v) = self.details.last_mut().filter(|v| v.source == source) else {
                            return;
                        };
                        v
                    }
                    Source::Lists => &mut self.lists,
                    Source::Likes => &mut self.likes,
                    Source::Playlist(..) => {
                        let Some(view) = self.playlist.as_mut() else {
                            return;
                        };
                        if view.source != source {
                            return;
                        }
                        view
                    }
                };
                *view = View::new(source);
                view.loaded = true;
                view.offset = offset;
                match result {
                    Ok(page) => view.page = page,
                    Err(message) => view.error = message,
                }
            }
        }
    }
    fn account(&mut self, ui: &mut Ui) {
        Frame::new().fill(PANEL).corner_radius(13).inner_margin(Margin::same(16)).show(ui,|ui|{
            ui.set_width(ui.available_width());
            ui.label(RichText::new(if self.linked{"Biblioteca conectada"}else{"Conecta tu biblioteca de Spotify"}).strong().color(TEXT).size(18.));
            if let Some(cancel)=&self.cancel{
                ui.horizontal_wrapped(|ui|{
                    ui.spinner();ui.label("Autoriza el acceso en el navegador de esta PC.");
                    let link=self.auth_link.lock().unwrap().clone();
                    if !link.is_empty(){
                        if ui.button("Abrir navegador ↗").clicked(){open_url(link.clone());}
                        if ui.button("Copiar enlace").on_hover_text("Ábrelo en esta PC. No compartas el enlace.").clicked(){ui.ctx().copy_text(link);}
                    }
                    if ui.button("Cancelar").clicked(){cancel.store(true,Ordering::Relaxed);}
                });
                return;
            }
            ui.label(RichText::new("Para conservar la cola de Me gusta y playlists, autoriza también consultar y controlar la reproducción. Se usa la misma cuenta Premium que Soloist.").size(13.).color(MUTED));
            ui.label(RichText::new("Conecta la misma cuenta que en Soloist para consultar historial y favoritos, y editar listas y Me gusta.").size(13.).color(MUTED));
            if self.linked && self.tab==Tab::Account && ui.button("Desvincular copia de Me gusta").on_hover_text("Olvida su referencia en esta PC. No elimina la playlist de Spotify; la próxima reproducción preparará una nueva copia privada.").clicked() {
                self.feedback = match super::mirror::forget(){Ok(())=>"Copia desvinculada en esta PC.".into(),Err(e)=>e};
            }
            if !self.linked || self.tab==Tab::Account{
                ui.horizontal_wrapped(|ui|{
                    if ui.link("Panel de Spotify ↗").clicked(){open_url("https://developer.spotify.com/dashboard".into());}
                    ui.label("Crea una app personal con Web API y registra esta dirección.");
                });
                ui.horizontal_wrapped(|ui|{
                    ui.monospace(web::REDIRECT);
                    if ui.button("Copiar dirección").clicked(){ui.ctx().copy_text(web::REDIRECT.into());}
                });
                ui.add_space(4.);
                ui.horizontal_wrapped(|ui|{
                    ui.add(egui::TextEdit::singleline(&mut self.client).password(true).desired_width(270.).hint_text("Client ID de 32 caracteres").char_limit(64).margin(Margin::symmetric(8,7)));
                    if action(ui,if self.linked{"Volver a autorizar"}else{"Conectar biblioteca"},true) && self.pending.is_none(){
                        let id=self.client.trim().to_owned();
                        if web::valid(&id){
                            let cancel=Arc::new(AtomicBool::new(false));
                            self.cancel=Some(cancel.clone());self.auth_message.clear();
                            let link=self.auth_link.clone();
                            let ctx=ui.ctx().clone();
                            self.pending=Some(streaming::spawn(ui.ctx(),move||Response::Auth(web::authorize(&id,&cancel,link,ctx))));
                        }else{self.auth_message="Introduce el Client ID de la app. No uses la clave de Soloist ni el Client Secret.".into();}
                    }
                });
            }
            if !self.auth_message.is_empty(){ui.colored_label(ACCENT,&self.auth_message);}
            if self.linked && ui.link("Cerrar sesión de la biblioteca en esta PC").clicked() && self.pending.is_none(){
                self.pending=Some(streaming::spawn(ui.ctx(),||Response::Forget(web::forget())));
            }
        });
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        playing: &str,
        shared: bool,
        protect: bool,
    ) -> Option<Playback> {
        ui.horizontal_wrapped(|ui| {
            for (tab, title) in [
                (Tab::Search, "Buscar"),
                (Tab::Lists, "Mis playlists"),
                (Tab::Likes, "Me gusta"),
                (Tab::Discover, "Para ti"),
                (Tab::History, "Historial"),
                (Tab::Links, "Cola"),
                (Tab::Jam, if shared { "Jam · 2" } else { "Jam" }),
                (Tab::Account, "Cuenta"),
            ] {
                if action(ui, title, self.tab == tab) {
                    if tab == Tab::Lists && self.tab == tab {
                        self.playlist = None;
                    }
                    self.details.clear();
                    self.feedback.clear();
                    self.dialog = None;
                    if tab != Tab::Lists {
                        self.picking = None;
                    }
                    if tab == Tab::History && self.tab != tab {
                        self.history.loaded = false;
                    }
                    self.tab = tab;
                }
            }
        });
        ui.add_space(6.);
        if matches!(self.tab, Tab::Links | Tab::Jam) {
            return None;
        }
        if !self.linked || self.tab == Tab::Account {
            self.account(ui);
            return None;
        }
        self.editor(ui);
        let busy = self.pending.is_some();
        if self.dialog.is_some() {
            return None;
        }
        let mut playback = None;
        if !self.details.is_empty() {
            if ui.link("‹  Volver").clicked() {
                self.details.pop();
                return None;
            }
        } else if self.tab == Tab::Search {
            ui.horizontal_wrapped(|ui| {
                for (i, s) in ["Canciones", "Artistas", "Álbumes"].iter().enumerate() {
                    if ui.selectable_label(self.kind == i as u8, *s).clicked() && !busy {
                        self.kind = i as u8;
                        if !self.query.trim().is_empty() {
                            self.search_query(ui.ctx());
                        }
                    }
                }
            });
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 100.).max(120.);
                let edit = ui.add_sized(
                    [w, 34.],
                    egui::TextEdit::singleline(&mut self.query)
                        .hint_text("Busca una canción, un artista o un álbum en Spotify")
                        .char_limit(150)
                        .margin(Margin::symmetric(9, 7)),
                );
                if (action(ui, "Buscar", true)
                    || (edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))))
                    && !busy
                    && !self.query.trim().is_empty()
                {
                    self.search_query(ui.ctx());
                }
            });
        }
        if self.details.is_empty() && self.tab == Tab::Discover {
            ui.horizontal_wrapped(|ui| {
                for (source, title) in [
                    (Source::Discover, "Novedades de tus artistas"),
                    (Source::Top, "Tus más escuchadas"),
                ] {
                    if ui
                        .selectable_label(self.discover.source == source, title)
                        .clicked()
                        && !busy
                    {
                        self.discover = View::new(source);
                    }
                }
            });
        }
        if self.details.is_empty() && self.tab == Tab::Lists {
            ui.horizontal_wrapped(|ui|{
                if let Some(v)=&self.playlist && let Source::Playlist(link,title)=&v.source{
                    let (link,title)=(link.clone(),title.clone());
                    if ui.link("‹ Mis playlists").clicked(){self.playlist=None;}
                    if ui.button("Renombrar").clicked(){self.dialog=Some(Dialog::Name(Some(link.clone()),title,false));}
                    if ui.button("Copiar enlace").on_hover_text("El enlace por sí solo no concede permiso para colaborar").clicked(){ui.ctx().copy_text(public_link(&link));self.feedback="Enlace copiado. Usa «Invitar a colaboradores» en Spotify para dar acceso.".into();}
                    if ui.link("Abrir en Spotify ↗").clicked(){open_url(public_link(&link));}
                }else if ui.button("+ Nueva playlist").clicked(){self.dialog=Some(Dialog::Name(None,String::new(),false));}
            });
        }
        if !self.view().loaded && (self.tab != Tab::Search || !self.details.is_empty()) && !busy {
            self.load(ui.ctx(), self.view().source.clone(), self.view().offset);
        }
        if self.pending.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Consultando Spotify…");
            });
            return None;
        }
        if !self.view().loaded {
            ui.colored_label(
                MUTED,
                "Pulsa Intro para buscar. Elige una canción para escucharla en esta PC.",
            );
            return None;
        }
        let source = self.view().source.clone();
        if source.continuous() && self.chunk_source.as_ref() != Some(&source) {
            self.reset_chunks(&source);
        }
        let view = self.view();
        let offset = view.offset;
        let page = &view.page;
        let limit = source.limit();
        let title = match &source {
            Source::Lists => "Mis playlists",
            Source::Likes => "Canciones que te gustan",
            Source::Playlist(_, title) => title.as_str(),
            Source::Search(q) | Source::Artists(q) | Source::Albums(q) => q.as_str(),
            Source::Disc(_, s) | Source::Album(_, s) => s.as_str(),
            Source::History => "Últimas canciones",
            Source::Top => "Últimas cuatro semanas",
            Source::Discover => "Lanzamientos de tus artistas frecuentes",
        };
        let header = area(ui, 34.);
        let play = matches!(source, Source::Playlist(..) | Source::Album(..));
        let range = if page.count == 0 {
            String::new()
        } else {
            format!(
                "{}–{}{}",
                offset + 1,
                offset + page.count,
                page.total.map_or_else(String::new, |n| format!(" de {n}"))
            )
        };
        text(
            ui,
            header.left_center(),
            title,
            16.,
            TEXT,
            true,
            header.width() - 310.,
        );
        let right = header.right_center();
        let mut target = None;
        let total = page.total.unwrap_or(0).min(1_000_000) as usize;
        if source.continuous() {
            text(
                ui,
                right - vec2(175., 0.),
                &format!(
                    "{total} {}",
                    if source == Source::Lists {
                        "playlists"
                    } else {
                        "canciones"
                    }
                ),
                13.,
                MUTED,
                false,
                137.,
            );
        } else if total > limit && !source.is_search() {
            let bounds = Rect::from_center_size(right - vec2(179., 0.), vec2(158., 28.));
            let btn = ui
                .put(
                    bounds,
                    Button::new(RichText::new(format!("{range}   ▾")).size(12.).color(TEXT))
                        .fill(PANEL)
                        .corner_radius(12),
                )
                .on_hover_text("Ir a otra página");
            let id = btn.id.with("page-input");
            let pages = total.div_ceil(limit);
            if btn.clicked() {
                ui.data_mut(|d| d.insert_temp(id, String::new()));
            }
            egui::Popup::menu(&btn)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    ui.set_min_width(180.);
                    ui.label(format!("Página {} de {pages}", offset / limit + 1));
                    ui.horizontal(|ui| {
                        let mut value = ui
                            .data_mut(|d| d.get_temp::<String>(id))
                            .unwrap_or_default();
                        let input = ui.add(
                            egui::TextEdit::singleline(&mut value)
                                .desired_width(82.)
                                .char_limit(6)
                                .hint_text("Página"),
                        );
                        if btn.clicked() {
                            input.request_focus();
                        }
                        let page = value
                            .trim()
                            .parse::<usize>()
                            .ok()
                            .filter(|v| (1..=pages).contains(v));
                        ui.data_mut(|d| d.insert_temp(id, value));
                        if (ui.add_enabled(page.is_some(), Button::new("Ir")).clicked()
                            || (input.lost_focus()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter))))
                            && let Some(n) = page
                        {
                            target = Some((n - 1) * limit);
                            ui.close();
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Primera").clicked() {
                            target = Some(0);
                            ui.close();
                        }
                        if ui.button("Última").clicked() {
                            target = Some((pages - 1) * limit);
                            ui.close();
                        }
                    });
                });
        } else {
            text(ui, right - vec2(252., 0.), &range, 12., MUTED, false, 151.);
        }
        if offset > 0
            && button(
                ui,
                right - vec2(81., 0.),
                Icon::Prev,
                "Página anterior",
                false,
            )
        {
            target = Some(offset.saturating_sub(limit));
        }
        if !source.continuous()
            && page.next
            && button(
                ui,
                right - vec2(49., 0.),
                Icon::Next,
                "Página siguiente",
                false,
            )
        {
            target = Some(offset + limit);
        }
        if button(
            ui,
            right - vec2(16., 0.),
            Icon::Refresh,
            "Actualizar",
            false,
        ) {
            target = Some(offset);
        }
        if play
            && let Source::Playlist(link, _) | Source::Album(link, _) = &source
            && button(
                ui,
                right - vec2(282., 0.),
                Icon::Play,
                "Reproducir todo",
                false,
            )
        {
            playback = Some(Playback::Play(link.clone()));
        }
        if let Some(offset) = target {
            self.load(ui.ctx(), source, offset);
            return None;
        }
        if !view.error.is_empty() {
            ui.colored_label(ACCENT, &view.error);
            return playback;
        }
        if page.rows.is_empty() && !(source.continuous() && total > 0) {
            ui.colored_label(
                MUTED,
                if page.count > 0 {
                    "No hay pistas disponibles para reproducir en esta página."
                } else {
                    match source {
                        Source::Search(_) | Source::Artists(_) | Source::Albums(_) => {
                            "Sin resultados. Prueba con otro título o artista."
                        }
                        Source::Lists => "No tienes playlists en esta cuenta.",
                        Source::Likes => "Todavía no has guardado canciones en Me gusta.",
                        _ => "Todavía no hay contenido disponible.",
                    }
                },
            );
            return playback;
        }
        let rows = page.rows.clone();
        let hearts = page.hearts.clone();
        let count = page.count;

        let (hits, reset_scroll) = if matches!(source, Source::Playlist(..) | Source::Likes) {
            let first = if source == Source::Likes {
                &self.likes.page
            } else {
                &self.playlist.as_ref().unwrap().page
            };
            self.filter.show(ui, &source, first, &self.chunks, total)
        } else {
            (None, false)
        };
        let mut selected = None;
        let continuous = source.continuous();
        let length = if continuous {
            total.max(count)
        } else {
            rows.len()
        };
        if continuous && let Some((_, reason)) = &self.fetch_error {
            let retry = ui
                .horizontal_wrapped(|ui| {
                    ui.colored_label(ACCENT, reason);
                    ui.button("Reintentar").clicked()
                })
                .inner;
            if retry {
                self.fetch_error = None;
            }
        }
        let full_length = length;
        let length = hits.as_ref().map_or(length, |pos| pos.len());
        let mut scroll = egui::ScrollArea::vertical().id_salt(("spotify-results", &source, offset));
        if hits.is_some() {
            scroll = scroll.id_salt(("spotify-filter", &source));
            if reset_scroll {
                scroll = scroll.vertical_scroll_offset(0.);
            }
        }
        scroll.max_height((ui.available_height() - 8.).max(180.))
            .auto_shrink([false, true])
            .show_rows(ui, 51.,length, |ui,visible| {
                let original=|i:usize|hits.as_ref().map_or(i,|pos|pos[i]);
                self.visible_pages.clear();
                if continuous {
                    self.visible_pages.extend(visible.clone().map(|i|original(i)/limit*limit));
                }
                if continuous && self.fetching.is_none() && self.fetch_error.is_none(){
                    let end=if hits.is_some(){visible.end}else{(visible.end+16).min(length)};
                    if let Some(start)=(visible.start..end).map(|i|original(i)/limit*limit)
                        .find(|i|*i>0&&!self.chunks.contains_key(i)){
                        let current=source.clone();
                        self.fetching=Some((start,streaming::spawn(ui.ctx(),move||Page::fetch(&current,start))));
                    }
                }
                for display in visible {
                    let idx=original(display);
                    let rect = area(ui, 51.);
                    let start=idx/limit*limit;
                    let part=if !continuous||start==0 {Some(rows.clone())} else {self.chunks.get(&start).map(|p|p.rows.clone())};
                    let Some(item)=part.as_ref().and_then(|r|if continuous {r.iter().find(|t|t.index==idx)}else{r.get(idx)}) else {
                        let msg=if part.is_some() {"Canción no disponible"}else if self.fetch_error.is_some() {"Pendiente de carga"}else{"Cargando canción…"};
                        text(ui,rect.left_center(),msg,13.,MUTED,false,rect.width());continue;
                    };
                    if !ui.is_rect_visible(rect) {
                        continue;
                    }
                    let list = source==Source::Lists;
                    let album=item.url.starts_with("spotify:album:");
                    let artist=item.url.starts_with("spotify:artist:");
                    let track=item.url.starts_with("spotify:track:");
                    let mut row=rect;row.max.x-=if track{159.}else{81.};
                    let hint=if list&&self.picking.is_some(){"Añadir a esta playlist"}else if artist{"Ver discografía"}else if list||album{"Ver canciones"}else if protect{"Añadir a la cola"}else{"Escuchar en esta PC"};
                    let response=hit(ui,row,("spotify-result",idx),hint);
                    let current = item.url == playing;
                    if response.hovered() || current {
                        ui.painter().rect_filled(rect, 8, PANEL);
                    }
                    let cover = Rect::from_center_size(
                        rect.left_center() + vec2(24., 0.),
                        Vec2::splat(41.),
                    );
                    self.thumbnail(ui, cover, &item.art, list);
                    let w=row.width()-65.;
                    text(
                        ui,
                        row.left_center() + vec2(56., -10.),
                        &item.title,
                        14.,
                        if current { GREEN } else { TEXT },
                        true,
                        w,
                    );
                    text(
                        ui,
                        row.left_center() + vec2(56., 11.),
                        &item.artist,
                        12.,
                        MUTED,
                        false,
                        w,
                    );
                    if response.clicked(){
                        if list && let Some(t)=&self.picking{
                            self.dialog=Some(Dialog::Confirm(Edit::Add(item.url.clone(),t.url.clone()),format!("¿Añadir «{}» a «{}»?",t.title,item.title)));
                        }else if list{selected=Some(Source::Playlist(item.url.clone(),item.title.clone()));}
                        else if artist{selected=Some(Source::Disc(item.url[15..].to_owned(),item.title.clone()));}
                        else if album{selected=Some(Source::Album(item.url.clone(),item.title.clone()));}
                        else if protect&&track{playback=Some(Playback::Queue(item.url.clone(),item.title.clone()));}
                        else{playback=Some(super::playback::Selection::from_row(&source,item,&self.playback_cache));}
                    }
                    let right=rect.right_center();
                    // Overlay controls without allocating an extra gap in the virtual list.
                    {
                        let mut actions = ui.new_child(egui::UiBuilder::new().id_salt(("spotify-actions",idx)).max_rect(rect));
                        let ui=&mut actions;
                        if track{
                            let sec=item.length/1000;
                            text(ui,right-vec2(157.,0.),&format!("{}:{:02}",sec/60,sec%60),12.,MUTED,false,44.);
                            let liked=if source==Source::Likes {Some(true)}else if continuous && start>0 {self.chunks.get(&start).and_then(|p|p.hearts.get(&item.url)).copied()}else{hearts.get(&item.url).copied()};
                            if button(ui,right-vec2(95.,0.),Icon::Heart,if liked==Some(true){"Quitar de Me gusta"}else{"Añadir a Me gusta"},liked==Some(true)){
                                if liked==Some(true){
                                    self.dialog=Some(Dialog::Confirm(Edit::Like(item.url.clone(),false),format!("¿Quitar «{}» de Me gusta?",item.title)));
                                }else{self.submit(ui.ctx(),Edit::Like(item.url.clone(),true));}
                            }
                            if button(ui,right-vec2(57.,0.),Icon::Add,if shared{"Añadir a la sala"}else{"Añadir a la cola de Spotify"},false){playback=Some(Playback::Queue(item.url.clone(),item.title.clone()));}
                            let btn=ui.put(Rect::from_center_size(right-vec2(20.,0.),vec2(34.,29.)),Button::new("•••").frame(false)).on_hover_text("Más opciones");
                            egui::Popup::menu(&btn).show(|ui|{
                                if ui.button("Añadir a playlist…").clicked(){self.pick(item.clone());}
                                if !protect{
                                    if ui.button("Escuchar después").clicked(){playback=Some(Playback::Plan(item.url.clone(),item.title.clone(),true));}
                                    if ui.button(if shared{"Añadir a la sala"}else{"Añadir a la cola editable"}).clicked(){playback=Some(Playback::Plan(item.url.clone(),item.title.clone(),false));}
                                }
                                if let Some((id,title))=&item.artist_ref && ui.button("Ver discografía").clicked(){selected=Some(Source::Disc(id.clone(),title.clone()));}
                                if let Some((link,title))=&item.album_ref && ui.button("Ver álbum").clicked(){selected=Some(Source::Album(link.clone(),title.clone()));}
                                if let Source::Playlist(p,_)=&source{
                                    if item.index>0&&ui.button("Subir en la playlist").clicked(){self.submit(ui.ctx(),Edit::Move(p.clone(),item.index,item.index-1));}
                                    if item.index+1<full_length &&ui.button("Bajar en la playlist").clicked(){self.submit(ui.ctx(),Edit::Move(p.clone(),item.index,item.index+1));}
                                    if ui.button("Quitar de la playlist…").clicked(){self.dialog=Some(Dialog::Confirm(Edit::Remove(p.clone(),item.url.clone()),format!("¿Quitar todas las apariciones de «{}» de esta playlist?",item.title)));}
                                }
                                if ui.button("Copiar enlace").clicked(){ui.ctx().copy_text(public_link(&item.url));}
                                if ui.button("Abrir en Spotify ↗").clicked(){open_url(public_link(&item.url));}
                            });
                        }else{
                            if !artist && button(ui,right-vec2(57.,0.),Icon::Play,"Reproducir",false){playback=Some(Playback::Play(item.url.clone()));}
                            if button(ui,right-vec2(19.,0.),Icon::Chevron,"Abrir en Spotify",false){open_url(public_link(&item.url));}
                        }
                    }
                }
            });
        if let Some(source) = selected {
            if matches!(source, Source::Playlist(..)) {
                self.playlist = Some(View::new(source));
            } else {
                if self.details.len() >= 4 {
                    self.details.remove(0);
                }
                self.details.push(View::new(source));
            }
            ui.ctx().request_repaint();
        }
        playback
    }
    fn search_query(&mut self, ctx: &egui::Context) {
        let q = self.query.trim().to_owned();
        self.load(
            ctx,
            match self.kind {
                1 => Source::Artists(q),
                2 => Source::Albums(q),
                _ => Source::Search(q),
            },
            0,
        );
    }
    fn thumbnail(&mut self, ui: &Ui, r: Rect, url: &str, list: bool) {
        if let Some(Some(texture)) = self.thumbs.get(url) {
            if self.order.back().map(String::as_str) != Some(url)
                && let Some(i) = self.order.iter().position(|key| key == url)
                && let Some(key) = self.order.remove(i)
            {
                self.order.push_back(key);
            }
            egui::Image::new(texture).corner_radius(5).paint_at(ui, r);
            return;
        }
        ui.painter()
            .rect_filled(r, 5, Color32::from_rgb(33, 61, 53));
        icon(
            ui,
            r.center(),
            19.,
            if list { Icon::Queue } else { Icon::Play },
            GREEN,
        );
        if !url.is_empty()
            && self.loading.len() < 2
            && !self.thumbs.contains_key(url)
            && !self.loading.iter().any(|(u, _)| u == url)
        {
            let link = url.to_owned();
            self.loading.push((
                link.clone(),
                streaming::spawn(ui.ctx(), move || artwork_at(&link, 80)),
            ));
        }
    }
}
fn public_link(uri: &str) -> String {
    format!(
        "https://open.spotify.com/{}",
        uri.trim_start_matches("spotify:").replace(':', "/")
    )
}
pub(super) fn open_url(url: String) {
    if !url.starts_with("https://") {
        return;
    }
    #[cfg(windows)] { windows::open_url(&url); return; }
    #[cfg(not(windows))]
    thread::spawn(move || {
        for (app, args) in [("xdg-open", &[][..]), ("gio", &["open"][..])] {
            if Command::new(app)
                .args(args)
                .arg(&url)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
            {
                break;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_spotify_artwork_origins() {
        let mosaic = format!("https://mosaic.scdn.co/300/{}", "a".repeat(160));
        assert!(valid_art(&mosaic));
        assert!(valid_art(
            "https://image-cdn-ak.spotifycdn.com/image/01234567890123456789"
        ));
        assert!(!valid_art(
            "https://i.scdn.co.example.com/image/01234567890123456789"
        ));
        assert!(!valid_art(
            "https://i.scdn.co/image/01234567890123456789?url=x"
        ));
        let p=row(&json!({"name":"Prueba","uri":"spotify:playlist:0123456789012345678901","images":[{"url":mosaic}]}),true).unwrap();
        assert_eq!(p.art, mosaic);
    }
    #[test]
    fn thumbnail_memory_bound() {
        let img = image::RgbImage::new(240, 240);
        let mut data = std::io::Cursor::new(Vec::new());
        img.write_to(&mut data, image::ImageFormat::Png).unwrap();
        assert_eq!(
            covers::decode_at(data.get_ref(), 80).unwrap().size,
            [80, 80]
        );
        assert_eq!(covers::decode(data.get_ref()).unwrap().size, [192, 192]);
    }
    #[test]
    fn likes_keep_global_positions_when_jumping_to_end() {
        let likes = Source::Likes;
        let last = 2750;
        assert_eq!(likes.path(last), "me/tracks?limit=50&offset=2750");
        let page = Page::parse(
            &likes,
            &json!({"items":[{"track":sample()}],"total":2751}),
            last,
        )
        .unwrap();
        assert_eq!(page.rows[0].index, last);
        assert_eq!(page.total, Some(2751));
        let gap = Page::parse(
            &likes,
            &json!({"items":[null,{"track":sample()}],"total":2751}),
            50,
        )
        .unwrap();
        assert_eq!(gap.rows[0].index, 51);
    }
    #[test]
    fn likes_scroll_to_last_track_without_loading_middle() {
        let mut library = Library {
            linked: true,
            extended: true,
            tab: Tab::Likes,
            chunk_source: Some(Source::Likes),
            ..Default::default()
        };
        let mut track = sample();
        track["album"]["images"] = json!([]);
        let batch = |start: usize, n: usize| {
            Page::parse(
                &Source::Likes,
                &json!({"items":vec![json!({"track":track});n],"total":2751}),
                start,
            )
            .unwrap()
        };
        library.likes.loaded = true;
        library.likes.page = batch(0, 50);
        library.chunks.insert(2700, batch(2700, 50));
        library.chunks.insert(2750, batch(2750, 1));
        // Block network requests even if the viewport calculation regresses.
        library.fetch_error = Some((100, "sin red".into()));
        let ctx = egui::Context::default();
        crate::widgets::fonts(&ctx);
        let mut end = 0.;
        for position in [0., 200000., 200000.] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(900., 480.),
                )),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let id = ui.make_persistent_id(egui::Id::new((
                        "spotify-results",
                        &Source::Likes,
                        0usize,
                    )));
                    let mut state = egui::scroll_area::State::default();
                    state.offset.y = position;
                    state.store(ctx, id);
                    library.show(ui, "", false, false);
                    end = egui::scroll_area::State::load(ctx, id).unwrap().offset.y;
                });
            });
        }
        assert!(end > 135000. && end < 200000., "{end}");
        assert_eq!(library.chunks.len(), 2);
        assert!(library.fetching.is_none());
    }
    #[test]
    fn playlists_cache_isolated_and_exact_positions() {
        let mut library = Library::default();
        let source = Source::Playlist("spotify:playlist:0123456789012345678901".into(), "A".into());
        assert!(source.continuous() && Source::Lists.continuous());
        assert_eq!(source.limit(), 50);
        library.reset_chunks(&source);
        let page = Page::parse(
            &source,
            &json!({"total":5002,"items":[null,{"item":sample()}]}),
            5000,
        )
        .unwrap();
        assert_eq!(page.rows[0].index, 5001);
        library.chunks.insert(5000, page);
        library.reset_chunks(&Source::Lists);
        assert!(library.chunks.is_empty());
    }
    fn sample() -> Value {
        json!({"uri":"spotify:track:0123456789012345678901","name":"Azul","artists":[{"name":"Uno"},{"name":"Dos"}],"album":{"name":"Mar","images":[{"width":640,"url":"https://i.scdn.co/image/aaaaaaaaaaaaaaaaaaaa"},{"width":64,"url":"https://i.scdn.co/image/bbbbbbbbbbbbbbbbbbbb"}]},"duration_ms":123000})
    }
    #[test]
    fn search_encodes_query_without_extra_parameters() {
        let s = Source::Search("café & q=#".into());
        assert_eq!(
            s.path(10),
            "search?type=track&q=caf%C3%A9+%26+q%3D%23&limit=10&offset=10"
        );
        let p = Page::parse(
            &s,
            &json!({"tracks":{"items":[sample()],"next":"https://invalid.example/","total":24}}),
            10,
        )
        .unwrap();
        assert!(p.next);
        assert_eq!(p.rows[0].artist, "Uno, Dos  ·  Mar");
        assert_eq!(
            p.rows[0].art,
            "https://i.scdn.co/image/bbbbbbbbbbbbbbbbbbbb"
        );
        assert_eq!(p.rows[0].length, 123000);
    }
    #[test]
    fn playlists_and_likes_accept_both_wrapper_formats() {
        let data =
            json!({"items":[{"item":sample()},{"track":sample()},{"track":null},null],"next":null});
        for source in [
            Source::Likes,
            Source::Playlist(
                "spotify:playlist:0123456789012345678901".into(),
                "Prueba".into(),
            ),
        ] {
            let page = Page::parse(&source, &data, 0).unwrap();
            assert!(!page.next);
            assert_eq!(page.rows.len(), 2);
        }
        let p=row(&json!({"name":"Prueba","uri":"spotify:playlist:0123456789012345678901","items":{"total":12},"owner":{"display_name":"Ana"}}),true).unwrap();
        assert_eq!(p.artist, "Ana  ·  12 pistas");
        assert_eq!(
            Source::Playlist(p.url, p.title).path(20),
            "playlists/0123456789012345678901/items?limit=50&offset=20"
        );
        assert_eq!(Source::Likes.path(0), "me/tracks?limit=50&offset=0");
    }
    #[test]
    fn skips_unavailable_or_untrusted_items() {
        let mut song = sample();
        song["is_playable"] = json!(false);
        assert!(row(&song, false).is_none());
        song["is_playable"] = json!(true);
        song["is_local"] = json!(true);
        assert!(row(&song, false).is_none());
        song["is_local"] = json!(false);
        song["uri"] = json!("https://example.com/track/0123456789012345678901");
        assert!(row(&song, false).is_none());
        assert!(row(&sample(), true).is_none());
        assert!(Page::parse(&Source::Likes, &json!({}), 0).is_err());
    }
}
