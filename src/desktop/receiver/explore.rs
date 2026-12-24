use super::*;
use crate::{
    ACCENT, Desktop, LINE, MUTED, PANEL, PURPLE, TEXT,
    egui::{Button, Color32, Rect, RichText, Ui, vec2},
    widgets::{self, Icon},
};
use serde_json::json;
use std::{collections::HashSet, io::Write, process::Stdio};

const CATALOG: &str = include_str!("../../../dedicated/surco_catalog.py");
const PROVIDERS: [&str; 4] = ["Todos", "Wikimedia", "Internet Archive", "Jamendo"];
#[derive(Clone, Deserialize)]
struct Item {
    provider: String,
    #[serde(rename = "ref")]
    reference: String,
    title: String,
    artist: String,
    album: String,
    license: String,
    source: String,
    url: String,
    ext: String,
    size: u64,
    seconds: u64,
}
impl Item {
    fn key(&self) -> String {
        format!("{}:{}", self.provider, self.reference)
    }
    fn request(&self, client: &str) -> Value {
        json!({"action":"save","provider":self.provider,"ref":self.reference,"license":self.license,
            "client":if self.provider=="Jamendo"{client}else{""}})
    }
    fn preview(&self) -> Option<Song> {
        let u = url::Url::parse(&self.url).ok()?;
        let h = u.host_str()?;
        if u.scheme() != "https"
            || !(h == "upload.wikimedia.org" || h == "archive.org" || h.ends_with(".jamendo.com"))
        {
            return None;
        }
        Some(Song {
            id: format!("catalog:{}", self.key()),
            title: self.title.clone(),
            artist: self.artist.clone(),
            album: self.album.clone(),
            album_artist: None,
            number: None,
            disc: None,
            seconds: self.seconds,
            bytes: self.size,
            version: 0,
            format: super::format(&self.ext)?,
            path: self.url.clone().into(),
        })
    }
}
enum Event {
    Found(Result<Vec<Item>, String>),
    Accepted,
    Done(Result<String, String>, bool, String),
}
#[derive(Default)]
pub(crate) struct Explore {
    query: String,
    client: String,
    provider: usize,
    termux: bool,
    searching: bool,
    saving: bool,
    message: String,
    items: Vec<Item>,
    received: Option<mpsc::Receiver<Event>>,
    sender: Option<mpsc::Sender<Event>>,
    saved: HashSet<(String, bool)>,
    searched: bool,
}
fn helper(data: Value) -> Result<Value, String> {
    let mut child = crate::platform::python()
        .args(["-I", "-c", CATALOG])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Falta Python 3 para consultar el catálogo.")?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(data.to_string().as_bytes())
        .map_err(|_| "No se pudo iniciar la consulta.")?;
    let out = child
        .wait_with_output()
        .map_err(|_| "No se pudo leer el catálogo.")?;
    let response: Value =
        serde_json::from_slice(&out.stdout).map_err(|_| "No se recibió una respuesta válida.")?;
    if let Some(error) = response["error"].as_str() {
        return Err(error.to_owned());
    }
    Ok(response)
}
fn account() -> Result<(Profile, String)> {
    let p = Profile::load("termux.json").context("Sin vínculo")?;
    let owner = fs::read_to_string(root().join("termux-owner"))?
        .trim()
        .to_owned();
    ensure!(
        owner.len() == 64
            && owner.bytes().all(|b| b.is_ascii_hexdigit())
            && p.code.starts_with("surco-pc2|")
    );
    Ok((p, owner))
}
async fn post(t: &Transport, path: &str, data: &Value) -> Result<Value> {
    let r = t.request(path, Some(data.to_string()), None).await?;
    ensure!(r.status().is_success());
    let bytes = tokio::time::timeout(
        Duration::from_secs(15),
        axum::body::to_bytes(Body::new(r.into_body()), 8192),
    )
    .await??;
    Ok(serde_json::from_slice(&bytes)?)
}
async fn remote(mut data: Value, accepted: impl FnOnce()) -> Result<String, String> {
    let (profile, owner) =
        account().map_err(|_| "Necesitas vincular Termux con permiso para guardar música.")?;
    let client = Transport::open(&profile)
        .await
        .map_err(|_| "No hay conexión con Termux. Comprueba que esté encendido.")?;
    data["owner"] = json!(owner);
    let ack = post(&client, "/api/import", &data)
        .await
        .map_err(|_| "Termux no aceptó la solicitud. Comprueba si ya hay una descarga activa.")?;
    let job = ack["job"]
        .as_str()
        .ok_or("Respuesta de Termux incompleta.")?;
    accepted();
    let request = json!({"owner":owner,"job":job});
    let mut failed = 0;
    for _ in 0..600 {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let Ok(v) = post(&client, "/api/import/status", &request).await else {
            failed += 1;
            if failed >= 3 {
                break;
            }
            continue;
        };
        failed = 0;
        if let Some(e) = v["error"].as_str() {
            return Err(e.to_owned());
        }
        if let Some(s @ ("saved" | "exists")) = v["status"].as_str() {
            return Ok(s.into());
        }
    }
    Err("Termux recibió la solicitud. Actualiza su biblioteca para comprobar el resultado.".into())
}
impl Explore {
    fn sender(&mut self) -> mpsc::Sender<Event> {
        if self.sender.is_none() {
            let (tx, rx) = mpsc::channel();
            self.sender = Some(tx);
            self.received = Some(rx);
        }
        self.sender.as_ref().unwrap().clone()
    }
    fn search(&mut self, ctx: &egui::Context) {
        if self.searching || self.saving {
            return;
        }
        if self.query.trim().chars().count() < 2 {
            self.message = "Escribe el nombre de una canción, artista o álbum.".into();
            return;
        }
        let data = json!({"action":"search","provider":PROVIDERS[self.provider],"q":self.query.trim(),"client":self.client.trim()});
        self.searching = true;
        self.items.clear();
        self.message.clear();
        let send = self.sender();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = helper(data).and_then(|mut v| {
                serde_json::from_value(v["items"].take())
                    .map_err(|_| "La fuente no devolvió canciones válidas.".into())
            });
            let _ = send.send(Event::Found(result));
            ctx.request_repaint();
        });
    }
    fn save(&mut self, index: usize, folder: Option<PathBuf>, ctx: &egui::Context) {
        let item = &self.items[index];
        let key = item.key();
        let mut data = item.request(self.client.trim());
        let termux = self.termux;
        if !termux {
            let Some(dir) = folder else {
                self.message = "Elige una carpeta de música en la barra lateral.".into();
                return;
            };
            #[cfg(windows)]
            let dir = crate::windows::plain_path(&dir);
            data["folder"] = json!(dir);
            data["desktop"] = json!(true);
        }
        self.saving = true;
        self.message = if termux {
            "Enviando la solicitud a Termux…"
        } else {
            "Descargando en la carpeta de música de esta PC…"
        }
        .into();
        let send = self.sender();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = if termux {
                match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt.block_on(remote(data, || {
                        let _ = send.send(Event::Accepted);
                        ctx.request_repaint();
                    })),
                    Err(_) => Err("No se pudo iniciar el enlace.".into()),
                }
            } else {
                helper(data).and_then(|v| {
                    v["status"]
                        .as_str()
                        .map(str::to_owned)
                        .ok_or_else(|| "No se pudo guardar la pista.".into())
                })
            };
            let _ = send.send(Event::Done(r, termux, key));
            ctx.request_repaint();
        });
    }
}
fn link(url: &str) {
    if url.starts_with("https://") {
        #[cfg(windows)]
        crate::windows::open_url(url);
        #[cfg(not(windows))]
        let _ = std::process::Command::new("xdg-open")
            .arg(url)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|mut child| std::thread::spawn(move || child.wait()));
    }
}
fn pill(ui: &mut Ui, label: &str, active: bool) -> bool {
    ui.add(
        Button::new(
            RichText::new(label)
                .size(13.)
                .color(if active { ACCENT } else { TEXT }),
        )
        .fill(if active { PURPLE } else { PANEL })
        .corner_radius(16)
        .min_size(vec2(0., 31.)),
    )
    .clicked()
}
impl Desktop {
    pub(crate) fn poll_explore(&mut self, ctx: &egui::Context) {
        while let Some(event) = self
            .explore
            .received
            .as_ref()
            .and_then(|rx| rx.try_recv().ok())
        {
            let e = &mut self.explore;
            match event {
                Event::Found(result) => {
                    e.searching = false;
                    e.searched = true;
                    match result {
                        Ok(items) => {
                            e.items = items;
                            if e.items.is_empty() {
                                e.message =
                                    "No se encontraron pistas descargables. Prueba otra fuente."
                                        .into();
                            }
                        }
                        Err(err) => e.message = err,
                    }
                }
                Event::Accepted => {
                    e.message = "Termux está descargando. Ya puedes cerrar Surco.".into()
                }
                Event::Done(result, termux, key) => {
                    e.saving = false;
                    match result {
                        Err(err) => e.message = err,
                        Ok(status) => {
                            e.saved.insert((key, termux));
                            e.message = format!(
                                "{} en {}.",
                                if status == "exists" {
                                    "Ya estaba guardada"
                                } else {
                                    "Canción guardada"
                                },
                                if termux { "Termux" } else { "esta PC" }
                            );
                            if termux {
                                self.receiver.refresh_one(ctx, Profile::load("termux.json"));
                            } else if let Some(path) = self.config.folder.clone() {
                                self.load_folder(path, ctx);
                            }
                        }
                    }
                }
            }
        }
    }
    pub(crate) fn explore_panel(&mut self, ui: &mut Ui) {
        let e = &mut self.explore;
        let mut preview = None;
        let mut save = None;
        let mut search = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Explorar").size(29.).strong().color(TEXT));
            ui.add_space(8.);
            ui.label(
                RichText::new("Música con descarga autorizada")
                    .size(13.)
                    .color(MUTED),
            );
        });
        ui.add_space(7.);
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 106.).min(650.);
            let field = ui.add_sized(
                [width, 39.],
                egui::TextEdit::singleline(&mut e.query)
                    .char_limit(360)
                    .hint_text("Canción, artista, álbum o enlace")
                    .margin(egui::Margin::symmetric(12, 10))
                    .font(egui::FontId::proportional(15.)),
            );
            if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                search = true;
            }
            if ui
                .add_enabled(
                    !e.searching && !e.saving,
                    Button::new(RichText::new("Buscar").strong().color(PANEL))
                        .fill(ACCENT)
                        .min_size(vec2(94., 39.))
                        .corner_radius(20),
                )
                .clicked()
            {
                search = true;
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (i, p) in PROVIDERS.iter().enumerate() {
                if pill(ui, p, e.provider == i) && !e.searching && !e.saving && e.provider != i {
                    e.provider = i;
                    e.items.clear();
                    e.searched = false;
                    if !e.query.is_empty() && (i != 3 || !e.client.is_empty()) {
                        search = true;
                    }
                }
            }
        });
        if e.provider == 3 {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut e.client)
                        .hint_text("ID de cliente de Jamendo")
                        .password(true)
                        .char_limit(80),
                );
                if ui.link("Obtener ID").clicked() {
                    link("https://devportal.jamendo.com/");
                }
            });
        }
        if search {
            e.search(ui.ctx());
        }
        ui.add_space(2.);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Guardar en").color(MUTED));
            if pill(ui, "Esta PC", !e.termux) && !e.saving {
                e.termux = false;
            }
            if root().join("termux-owner").exists() && pill(ui, "Termux", e.termux) && !e.saving {
                e.termux = true;
            }
            if e.saving || e.searching {
                ui.spinner();
            }
        });
        let destination = if e.termux {
            "Carpeta de música del teléfono servidor".to_owned()
        } else {
            self.config
                .folder
                .as_ref()
                .map(|p| p.join("Surco Beta").display().to_string())
                .unwrap_or_else(|| "Elige la carpeta de música de tu PC".into())
        };
        ui.label(RichText::new(destination).size(12.).color(MUTED));
        if !e.message.is_empty() {
            ui.label(RichText::new(&e.message).color(ACCENT).size(13.));
        }
        if let Some((msg, t)) = &self.message
            && t.elapsed() < Duration::from_secs(4)
        {
            ui.colored_label(ACCENT, msg);
        }
        ui.add_space(4.);
        ui.separator();
        if e.searching {
            ui.label("Buscando música…");
            return;
        }
        if e.items.is_empty() {
            if !e.searched {
                ui.add_space(12.);
                ui.label(RichText::new("Prueba una búsqueda").size(18.).strong());
                ui.horizontal_wrapped(|ui| {
                    for q in ["Jazz", "Beethoven", "Blues", "Piano", "Guitarra"] {
                        if pill(ui, q, false) {
                            e.query = q.into();
                            e.search(ui.ctx());
                        }
                    }
                });
                ui.add_space(10.);
                ui.label(RichText::new("Escucha una pista antes de guardarla. Pulsa la fuente para consultar su licencia.").color(MUTED));
            }
            return;
        }
        let count = e.items.len();
        ui.label(RichText::new(format!("{count} resultados")).color(MUTED));
        egui::ScrollArea::vertical()
            .id_salt(("explore", e.provider, &e.query))
            .auto_shrink([false, false])
            .show_rows(ui, 63., count, |ui, rows| {
                for i in rows {
                    let x = &e.items[i];
                    let row = widgets::area(ui, 63.);
                    let current = self
                        .position
                        .and_then(|j| self.queue.get(j))
                        .is_some_and(|s| s.id == format!("catalog:{}", x.key()));
                    let live = current && self.playing && !self.paused;
                    let rect = Rect::from_min_max(row.min, row.right_bottom() - vec2(135., 21.));
                    let hit = widgets::hit(ui, rect, ("listen", i), "Escuchar");
                    if current || hit.hovered() {
                        ui.painter()
                            .rect_filled(row, 10, if current { PURPLE } else { LINE });
                    }
                    let center = row.left_center() + vec2(23., 0.);
                    ui.painter()
                        .circle_filled(center, 18., if current { ACCENT } else { PURPLE });
                    widgets::icon(
                        ui,
                        center,
                        17.,
                        if live { Icon::Pause } else { Icon::Play },
                        if current { PANEL } else { ACCENT },
                    );
                    if hit.clicked() {
                        preview = Some((i, current));
                    }
                    let left = row.left_top() + vec2(52., 12.);
                    let width = row.width() - 189.;
                    widgets::text(ui, left, &x.title, 14., TEXT, true, width);
                    widgets::text(
                        ui,
                        left + vec2(0., 19.),
                        &format!("{}  ·  {}", x.artist, x.album),
                        12.,
                        MUTED,
                        false,
                        width,
                    );
                    let source = Rect::from_min_size(row.min + vec2(52., 42.), vec2(width, 20.));
                    let credit =
                        widgets::hit(ui, source, ("source", i), "Ver fuente y condiciones de uso");
                    widgets::text(
                        ui,
                        source.left_center(),
                        &format!("{}  ·  {}  ↗", x.provider, x.license),
                        12.,
                        ACCENT,
                        false,
                        width,
                    );
                    if credit.clicked() {
                        link(&x.source);
                    }
                    let saved = e.saved.contains(&(x.key(), e.termux));
                    let dest =
                        Rect::from_center_size(row.right_center() - vec2(63., 8.), vec2(118., 30.));
                    let label = if saved {
                        "Guardada"
                    } else if e.saving {
                        "Espera…"
                    } else {
                        "Descargar"
                    };
                    if ui
                        .place(
                            dest,
                            Button::new(RichText::new(label).color(if saved {
                                Color32::from_rgb(126, 220, 174)
                            } else {
                                ACCENT
                            }))
                            .fill(PURPLE)
                            .corner_radius(16),
                        )
                        .clicked()
                        && !e.saving
                        && !saved
                    {
                        save = Some(i);
                    }
                    if x.size > 0 {
                        widgets::center_text(
                            ui,
                            dest.center() + vec2(0., 25.),
                            &format!("{:.1} MB", x.size as f64 / 1e6),
                            12.,
                            MUTED,
                        );
                    }
                }
            });
        if let Some(i) = save {
            e.save(i, self.config.folder.clone(), ui.ctx());
        }
        if let Some((i, current)) = preview {
            if self.jam.is_some() {
                self.notice("Sal de la Jam para escuchar una vista previa.");
            } else if current {
                self.toggle();
            } else if let Some(s) = self.explore.items[i].preview() {
                // A preview replaces only a previous preview, keeping the existing queue.
                self.queue.retain(|song| !song.id.starts_with("catalog:"));
                self.queue.push(s);
                self.position = None;
                self.play(self.queue.len() - 1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "Requires a paired Termux server and explicit opt-in to import a sample"]
    async fn termux_import() {
        if std::env::var("SURCO_TEST_IMPORT").as_deref() != Ok("1") {
            return;
        }
        let data =
            json!({"provider":"Wikimedia","ref":"86387401","license":"CC BY-SA 4.0","client":""});
        let (profile, _) = account().unwrap();
        let t = Transport::open(&profile).await.unwrap();
        assert!(post(&t, "/api/import", &data).await.is_err());
        assert_eq!(
            remote(data.clone(), || println!("Termux accepted"))
                .await
                .unwrap(),
            "saved"
        );
        assert_eq!(remote(data, || {}).await.unwrap(), "exists");
    }

    #[test]
    #[ignore = "Requires a live music catalog"]
    fn catalog_preview() {
        let result = helper(json!({"action":"search","q":"Jazz","provider":"Wikimedia"})).unwrap();
        let items: Vec<Item> = serde_json::from_value(result["items"].clone()).unwrap();
        let mut item = items
            .into_iter()
            .find(|i| i.size > 500000 && i.ext == "ogg")
            .unwrap();
        let track = item.preview().unwrap();
        item.url = "https://example.org/test.ogg".into();
        assert!(item.preview().is_none());
        let mut audio = crate::Audio::new(Some(c"null")).unwrap();
        audio.load(&track.path, track.format).unwrap();
        for _ in 0..240 {
            assert!(!matches!(audio.poll(), Some(crate::PlaybackEvent::Error)));
            if audio.seconds(c"time-pos").is_some_and(|s| s > 0.2) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("Preview did not start");
    }
}
