use super::*;
#[derive(Clone, Debug)]
pub(super) enum Edit {
    Like(String, bool),
    Create(String, bool),
    Rename(String, String),
    Add(String, String),
    Remove(String, String),
    Move(String, usize, usize),
}
fn id<'a>(link: &'a str, kind: &str) -> Result<&'a str, String> {
    if !link.starts_with(kind) || uri(link).as_deref() != Some(link) {
        return Err("Identificador no válido.".into());
    }
    Ok(link.rsplit(':').next().unwrap())
}
impl Edit {
    fn request(&self) -> Result<(&'static str, String, Option<Value>), String> {
        let list = |link: &str| -> Result<String, String> {
            Ok(format!("playlists/{}", id(link, "spotify:playlist:")?))
        };
        let name = |s: &str| -> Result<String, String> {
            if s.trim().is_empty() || s.chars().count() > 100 || s.chars().any(char::is_control) {
                return Err("Escribe un nombre válido.".into());
            }
            Ok(s.trim().into())
        };
        Ok(match self {
            Self::Like(link, save) => {
                id(link, "spotify:track:")?;
                (
                    if *save { "PUT" } else { "DELETE" },
                    format!("me/library?uris={link}"),
                    None,
                )
            }
            Self::Create(s, collab) => (
                "POST",
                "me/playlists".into(),
                Some(json!({"name":name(s)?,"public":false,"collaborative":collab})),
            ),
            Self::Rename(p, s) => ("PUT", list(p)?, Some(json!({"name":name(s)?}))),
            Self::Add(p, u) => {
                id(u, "spotify:track:")?;
                (
                    "POST",
                    format!("{}/items", list(p)?),
                    Some(json!({"uris":[u]})),
                )
            }
            Self::Remove(p, u) => {
                id(u, "spotify:track:")?;
                (
                    "DELETE",
                    format!("{}/items", list(p)?),
                    Some(json!({"items":[{"uri":u}]})),
                )
            }
            Self::Move(p, from, to) => (
                "PUT",
                format!("{}/items", list(p)?),
                Some(
                    json!({"range_start":from,"insert_before":if to>from{to+1}else{*to},"range_length":1}),
                ),
            ),
        })
    }
    pub(super) fn run(&self) -> Result<Value, String> {
        let (method, path, body) = self.request()?;
        web::api(method, &path, body.as_ref())
    }
}
pub(super) enum Dialog {
    Name(Option<String>, String, bool),
    Confirm(Edit, String),
}
impl Library {
    pub(super) fn submit(&mut self, ctx: &egui::Context, edit: Edit) {
        if self.pending.is_some() {
            return;
        }
        self.dialog = None;
        if !self.extended {
            self.feedback =
                "En Cuenta pulsa «Volver a autorizar» para permitir los cambios.".into();
            return;
        }
        self.feedback.clear();
        self.pending = Some(streaming::spawn(ctx, move || {
            let result = edit.run();
            Response::Edited(edit, result)
        }));
    }
    pub(super) fn after_edit(&mut self, edit: Edit, result: Result<Value, String>) {
        let data = match result {
            Ok(v) => v,
            Err(m) => {
                self.feedback = m;
                return;
            }
        };
        self.feedback = "Cambio guardado en Spotify.".into();
        match edit {
            Edit::Like(link, on) => {
                if self.current_uri == link {
                    self.current_saved = on;
                    self.checking = None;
                }
                self.likes.loaded = false;
                for page in self.chunks.values_mut() {
                    if page.rows.iter().any(|r| r.url == link) {
                        Arc::make_mut(&mut page.hearts).insert(link.clone(), on);
                    }
                }
                if !on && self.likes.page.rows.len() == 1 {
                    self.likes.offset = self.likes.offset.saturating_sub(20);
                }
                for view in [&mut self.search, &mut self.history, &mut self.discover]
                    .into_iter()
                    .chain(self.details.iter_mut())
                    .chain(self.playlist.iter_mut())
                {
                    if view.page.rows.iter().any(|r| r.url == link) {
                        Arc::make_mut(&mut view.page.hearts).insert(link.clone(), on);
                    }
                }
                self.feedback = if on {
                    "Se agregó a Me gusta."
                } else {
                    "Se quitó de Me gusta."
                }
                .into();
            }
            Edit::Create(name, collab) => {
                self.lists = View::new(Source::Lists);
                self.tab = Tab::Lists;
                if self.picking.is_none()
                    && let Some(link) = data["uri"]
                        .as_str()
                        .and_then(uri)
                        .filter(|s| s.starts_with("spotify:playlist:"))
                {
                    self.playlist = Some(View::new(Source::Playlist(link, name)));
                }
                if collab {
                    self.feedback="Lista colaborativa creada. Ábrela en Spotify y elige «Invitar a colaboradores» para compartir el acceso.".into();
                }
            }
            Edit::Rename(link, name) => {
                self.lists.loaded = false;
                if let Some(v) = &mut self.playlist
                    && matches!(&v.source,Source::Playlist(p,_) if p==&link)
                {
                    v.source = Source::Playlist(link, name);
                }
            }
            Edit::Add(p, _) => {
                self.picking = None;
                self.lists.loaded = false;
                if let Some(v) = &mut self.playlist
                    && matches!(&v.source,Source::Playlist(link,_) if link==&p)
                {
                    v.loaded = false;
                }
                self.feedback = "Canción añadida a la playlist de Spotify.".into();
            }
            Edit::Remove(p, _) | Edit::Move(p, ..) => {
                self.lists.loaded = false;
                if let Some(v) = &mut self.playlist
                    && matches!(&v.source,Source::Playlist(link,_) if link==&p)
                {
                    if v.page.count == 1 {
                        v.offset = v.offset.saturating_sub(20);
                    }
                    v.loaded = false;
                }
            }
        }
    }
    pub(super) fn editor(&mut self, ui: &mut Ui) {
        if !self.feedback.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(ACCENT, &self.feedback);
                if ui.small_button("×").clicked() {
                    self.feedback.clear();
                }
            });
        }
        if self.tab == Tab::Lists
            && let Some(item) = &self.picking
        {
            let title = item.title.clone();
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Elige una playlist para «{title}»"));
                if ui.button("Cancelar").clicked() {
                    self.picking = None;
                }
            });
        }
        let Some(dialog) = &mut self.dialog else {
            return;
        };
        let mut cancel = false;
        let mut submit = None;
        egui::Window::new("Editar en Spotify")
            .id(egui::Id::new("edit-spotify"))
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .default_width(380.)
            .show(ui.ctx(), |ui| {
                match dialog {
                    Dialog::Name(link, name, collab) => {
                        ui.label(if link.is_none() {
                            "Nueva playlist privada"
                        } else {
                            "Cambiar nombre de la playlist"
                        });
                        let field = ui.add(
                            egui::TextEdit::singleline(name)
                                .desired_width(345.)
                                .char_limit(100)
                                .hint_text("Nombre de la playlist"),
                        );
                        if link.is_none() {
                            ui.checkbox(collab, "Colaborativa · invitar desde Spotify oficial");
                        }
                        if (ui
                            .add_enabled(!name.trim().is_empty(), Button::new("Guardar en Spotify"))
                            .clicked()
                            || field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                            && !name.trim().is_empty()
                        {
                            submit = Some(if let Some(link) = link {
                                Edit::Rename(link.clone(), name.clone())
                            } else {
                                Edit::Create(name.clone(), *collab)
                            });
                        }
                    }
                    Dialog::Confirm(edit, question) => {
                        ui.label(question.as_str());
                        if ui.button("Confirmar en Spotify").clicked() {
                            submit = Some(edit.clone())
                        }
                    }
                }
                cancel = ui.button("Cancelar").clicked()
                    || ui.input(|i| i.key_pressed(egui::Key::Escape));
            });
        if cancel {
            self.dialog = None
        } else if let Some(edit) = submit {
            self.submit(ui.ctx(), edit);
        }
    }
    pub(in crate::spotify) fn pick(&mut self, item: Item) {
        self.details.clear();
        self.picking = Some(item);
        self.playlist = None;
        self.tab = Tab::Lists;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edits_are_explicit_and_scoped() {
        let t = "spotify:track:0123456789012345678901".to_string();
        let p = t.replace("track", "playlist");
        let (_, path, body) = Edit::Create("Lista".into(), true).request().unwrap();
        assert_eq!(path, "me/playlists");
        assert_eq!(
            body.unwrap(),
            json!({"name":"Lista","public":false,"collaborative":true})
        );
        assert_eq!(Edit::Like(t.clone(), false).request().unwrap().0, "DELETE");
        assert_eq!(Edit::Like(t.clone(), true).request().unwrap().0, "PUT");
        assert!(Edit::Add(t.clone(), p.clone()).request().is_err());
        assert!(
            Edit::Add(p.clone(), format!("{t}&bad=2"))
                .request()
                .is_err()
        );
        assert_eq!(
            Edit::Remove(p.clone(), t.clone())
                .request()
                .unwrap()
                .2
                .unwrap()["items"][0]["uri"],
            t
        );
        assert_eq!(
            Edit::Move(p.clone(), 3, 4).request().unwrap().2.unwrap()["insert_before"],
            5
        );
        assert_eq!(
            Edit::Move(p, 4, 3).request().unwrap().2.unwrap()["insert_before"],
            3
        );
    }
}
