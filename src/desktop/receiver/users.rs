use super::*;
use crate::{
    ACCENT, Desktop, MUTED, PANEL, PURPLE, TEXT,
    egui::{self, Button, RichText, Ui, vec2},
};
use serde_json::json;
use std::{io::Write, process::Stdio, time::Instant};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Member {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) download: bool,
    pub(super) upload: bool,
    pub(super) jam: bool,
    pub(super) online: bool,
}
impl Member {
    pub(super) fn summary(&self) -> String {
        let mut parts = vec!["Escuchar"];
        if self.download {
            parts.push("Descargar")
        }
        if self.upload {
            parts.push("Aportar")
        }
        if self.jam {
            parts.push("Jams")
        }
        parts.join("  ·  ")
    }
}
async fn request(t: &Transport, path: &str, data: Value) -> Result<Value> {
    let r = t.request(path, Some(data.to_string()), None).await?;
    let status = r.status();
    if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
        anyhow::bail!(if path == "/api/me" {
            "revoked"
        } else {
            "Acceso denegado. Revisa el permiso de esta cuenta."
        });
    }
    if status == StatusCode::NOT_FOUND {
        anyhow::bail!("Actualiza el servidor para gestionar usuarios.")
    }
    let bytes = tokio::time::timeout(
        Duration::from_secs(20),
        axum::body::to_bytes(Body::new(r.into_body()), 128 * 1024),
    )
    .await??;
    let result: Value = serde_json::from_slice(&bytes)?;
    ensure!(
        status.is_success(),
        "{}",
        result["error"]
            .as_str()
            .unwrap_or("El servidor rechazó el cambio.")
    );
    Ok(result)
}
pub(super) async fn identity(t: &Transport) -> Result<Member> {
    let m: Member = serde_json::from_value(request(t, "/api/me", json!({})).await?)?;
    ensure!(!m.name.is_empty());
    Ok(m)
}

// Keep the original remote prefix for invitations, even when managing the PC over loopback.
fn admin(termux: bool) -> Result<(Profile, String, String)> {
    let mut p = Profile::load(if termux { "termux.json" } else { "state.json" })
        .context("Servidor sin configurar")?;
    let code = p.code.clone();
    let fields: Vec<_> = code.split('|').collect();
    ensure!(fields.len() == 6 && fields[0] == "surco-pc2");
    let key = fs::read_to_string(root().join(if termux { "termux-owner" } else { "import.key" }))?
        .trim()
        .to_owned();
    ensure!(key.len() == 64 && key.bytes().all(|c| c.is_ascii_hexdigit()));
    if !termux {
        let state: Value = serde_json::from_slice(&fs::read(root().join("state.json"))?)?;
        let port = state["port"].as_u64().context("Puerto")?;
        p.code = format!(
            "surco-pc1|https://127.0.0.1:{port}|{}|{}",
            fields[4], fields[5]
        );
    }
    Ok((p, key, code))
}
fn invitation(original: &str, password: &str) -> Result<String> {
    ensure!(password.len() == 48 && password.bytes().all(|b| b.is_ascii_hexdigit()));
    let (prefix, owner) = original.rsplit_once('|').context("Código")?;
    ensure!(owner != password && prefix.starts_with("surco-pc2|"));
    Ok(format!("{prefix}|{password}"))
}
pub(crate) fn qr(ctx: &egui::Context, code: &str) -> Option<egui::TextureHandle> {
    let mut proc=crate::platform::python().args(["-I","-c",r#"import qrcode,sys,base64
_,node,relay,key,pin,pw=sys.stdin.read().split('|')
raw=bytes([len(relay)])+relay.encode('ascii')+bytes.fromhex(node+key+pin+pw)
encoded=base64.b32encode(raw).decode().rstrip('=').translate(str.maketrans('ABCDEFGHIJKLMNOPQRSTUVWXYZ234567','0123456789ABCDEFGHJKMNPQRSTVWXYZ'))
qr=qrcode.QRCode(box_size=4,border=4)
qr.add_data('SURCO3:'+encoded)
qr.make_image().save(sys.stdout.buffer,format='PNG')"#]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    proc.stdin.take()?.write_all(code.as_bytes()).ok()?;
    let img = image::load_from_memory(&proc.wait_with_output().ok()?.stdout)
        .ok()?
        .to_rgba8();
    Some(ctx.load_texture(
        "invitación privada",
        egui::ColorImage::from_rgba_unmultiplied(
            [img.width() as usize, img.height() as usize],
            img.as_raw(),
        ),
        egui::TextureOptions::NEAREST,
    ))
}
enum Answer {
    Users(Value, Option<String>),
    Room(Value),
    Upload(bool),
}
async fn execute(which: usize, guest: Option<Profile>, mut data: Value) -> Result<Answer> {
    let op = data["op"].as_str().unwrap_or_default().to_owned();
    let (profile, original) = if which == 2 {
        (
            guest.context("Conecta primero el servidor.")?,
            String::new(),
        )
    } else {
        let (p, key, original) = admin(which == 1).context(if which == 1 {
            "Falta el vínculo de administración de Termux."
        } else {
            "Activa el servidor de esta PC para administrar usuarios."
        })?;
        data["owner"] = json!(key);
        (p, original)
    };
    let upload = if op == "upload" {
        #[cfg(windows)]
        let file = crate::windows::choose("file").context("Selección cancelada.")?;
        #[cfg(not(windows))]
        let file = {
            let o=std::process::Command::new("zenity").args(["--file-selection","--title=Elige una canción para aportar","--file-filter=Audio | *.mp3 *.ogg *.opus *.wav *.flac *.m4a *.MP3 *.FLAC *.WAV *.M4A *.OGG *.OPUS"]).output().context("No se pudo abrir el selector de archivos.")?;
            ensure!(o.status.success(), "Selección cancelada.");
            PathBuf::from(String::from_utf8(o.stdout)?.trim_end_matches('\n'))
        };
        Some(file)
    } else {
        None
    };
    let t = Transport::open(&profile)
        .await
        .context("No se pudo conectar. Revisa el servidor y su vínculo.")?;
    if which == 2 {
        ensure!(t.guest, "Vuelve a conectar tu invitación personal.")
    }
    if let Some(path) = upload {
        let status = t
            .upload(&path)
            .await
            .context("No se completó el envío. Usa audio de hasta 256 MB.")?;
        ensure!(
            status.is_success(),
            "{}",
            match status.as_u16() {
                403 => "No tienes permiso para aportar música.",
                429 => "El servidor está recibiendo otra canción.",
                507 => "El servidor no tiene espacio disponible.",
                _ => "No se pudo guardar. Revisa el formato y el espacio disponible.",
            }
        );
        return Ok(Answer::Upload(true));
    }
    if matches!(op.as_str(), "publish" | "find" | "clear") {
        return Ok(Answer::Room(request(&t, "/api/room", data).await?));
    }
    ensure!(which != 2);
    let mut response = request(&t, "/api/users", data).await?;
    let code = response["password"]
        .take()
        .as_str()
        .map(|pw| invitation(&original, pw))
        .transpose()?;
    Ok(Answer::Users(response, code))
}
#[derive(Default)]
pub(crate) struct Panel {
    open: bool,
    which: usize,
    revision: Option<u64>,
    list: Vec<Member>,
    editing: Option<Member>,
    confirm: Option<(String, Member)>,
    invite: Option<(String, String)>,
    texture: Option<egui::TextureHandle>,
    message: String,
    room: Option<(String, String)>,
    busy: Option<mpsc::Receiver<Result<Answer, String>>>,
    next: Option<Instant>,
}
impl Panel {
    pub(crate) fn show(&mut self, which: usize, ctx: &egui::Context) {
        *self = Self {
            open: true,
            which,
            ..Default::default()
        };
        if which != 2 {
            self.send(ctx, None, json!({"op":"list"}));
        }
    }
    fn send(&mut self, ctx: &egui::Context, profile: Option<Profile>, mut data: Value) {
        if self.busy.is_some() {
            return;
        }
        data["revision"] = json!(self.revision);
        let (tx, rx) = mpsc::channel();
        self.busy = Some(rx);
        self.message.clear();
        let ctx = ctx.clone();
        let which = self.which;
        std::thread::spawn(move || {
            let result = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|_| "No se pudo iniciar la conexión.".to_owned())
                .and_then(|rt| {
                    rt.block_on(execute(which, profile, data))
                        .map_err(|e| e.to_string())
                });
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }
    fn poll(&mut self, ctx: &egui::Context) -> bool {
        if let Some(answer) = self.busy.as_ref().and_then(|r| r.try_recv().ok()) {
            self.busy = None;
            self.next = Some(Instant::now() + Duration::from_secs(20));
            match answer {
                Err(e) => {
                    self.message = e;
                    self.next = None;
                }
                Ok(Answer::Users(mut data, code)) => {
                    self.revision = data["revision"].as_u64();
                    self.list = serde_json::from_value(data["users"].take()).unwrap_or_default();
                    if self.editing.take().is_some() || self.confirm.take().is_some() {
                        self.message = "Cambios guardados.".into();
                    }
                    if let Some(code) = code {
                        self.message.clear();
                        self.invite =
                            Some((data["name"].as_str().unwrap_or("Invitado").to_owned(), code));
                    }
                }
                Ok(Answer::Room(data)) => {
                    self.room = None;
                    self.message = if data["published"] == true || data["mine"] == true {
                        "Tu Jam está disponible para los usuarios autorizados durante 3 minutos."
                            .into()
                    } else if let (Some(name), Some(code)) =
                        (data["name"].as_str(), data["code"].as_str())
                    {
                        self.room = Some((name.into(), code.into()));
                        String::new()
                    } else {
                        "No hay una Jam anunciada.".into()
                    };
                }
                Ok(Answer::Upload(done)) => {
                    self.message = "La pista está en el servidor.".into();
                    return done;
                }
            }
        }
        if self.which != 2
            && self.busy.is_none()
            && self.editing.is_none()
            && self.invite.is_none()
            && self.confirm.is_none()
            && self.room.is_none()
            && let Some(t) = self.next
        {
            if Instant::now() >= t {
                self.send(ctx, None, json!({"op":"list"}));
            } else {
                ctx.request_repaint_after(t.saturating_duration_since(Instant::now()));
            }
        }
        false
    }
}
fn action(ui: &mut Ui, text: &str) -> bool {
    ui.add(
        Button::new(RichText::new(text).strong().color(PANEL))
            .fill(ACCENT)
            .min_size(vec2(95., 33.))
            .corner_radius(17),
    )
    .clicked()
}
impl Desktop {
    pub(crate) fn users_window(&mut self, ctx: &egui::Context) {
        if !self.users.open {
            return;
        }
        if self.users.poll(ctx) {
            self.receiver
                .refresh_one(ctx, self.receiver.guest_profile());
        }
        let guest = self.receiver.member();
        let server_name = self
            .receiver
            .guest_profile()
            .map(|p| p.name)
            .unwrap_or_default();
        let own_code = self.shareable_room();
        let in_jam = self.jam.is_some();
        let a = &mut self.users;
        let mut open = true;
        let mut back = false;
        let mut send = None;
        let mut join = None;
        let mut switch = None;
        let title = if a.which == 2 {
            "Mi acceso al servidor"
        } else {
            "Usuarios y permisos"
        };
        egui::Window::new(title).anchor(egui::Align2::CENTER_CENTER,[0.,0.]).open(&mut open).resizable(false).collapsible(false)
        .show(ctx,|ui|{
            ui.set_width(510.);
            ui.spacing_mut().item_spacing.y=9.;
            let busy=a.busy.is_some();
            ui.add_enabled_ui(!busy,|ui|{
                if a.which!=2{
                    ui.horizontal(|ui|{
                        for (i,name) in ["Esta PC","Termux"].iter().enumerate(){
                            if ui.selectable_label(i==a.which,*name).clicked() && i!=a.which{switch=Some(i);}
                        }
                        if a.editing.is_none() && a.confirm.is_none() && a.invite.is_none() && ui.button("Actualizar").clicked(){send=Some(json!({"op":"list"}));}
                    });
                    ui.separator();
                }
                if let Some((name,code))=&a.invite{
                    ui.label(RichText::new(format!("Invitación de {name}")).size(19.).strong());
                    ui.label("Copia el código ahora o escanea el QR. Si lo pierdes, crea otro con Renovar invitación.");
                    ui.label(RichText::new("Las invitaciones son para clientes compatibles. Esta Beta de Linux solo admite nuevas conexiones con usuario y contraseña.").color(MUTED));
                    let mut close=false;
                    ui.horizontal(|ui|{
                        if action(ui,"Copiar invitación"){ctx.copy_text(code.clone());a.message="Código copiado. Guárdalo antes de cerrar.".into();}
                        if ui.button("Mostrar QR").clicked(){a.texture=qr(ctx,code);if a.texture.is_none(){a.message="Usa la invitación de texto.".into();}}
                        close=ui.button("Listo").clicked();
                    });
                    if let Some(t)=&a.texture{ui.vertical_centered(|ui|{ui.image((t.id(),t.size_vec2()));});}
                    if close{a.texture=None;a.invite=None;a.message.clear();}
                }else if let Some((op,m))=&a.confirm{
                    let revoke=op=="revoke";
                    ui.label(RichText::new(format!("{} a {}",if revoke{"Retirar acceso"}else{"Renovar invitación"},m.name)).size(18.).strong());
                    ui.label("El código anterior y las sesiones de esta persona dejarán de funcionar. Las copias ya guardadas se conservan.");
                    let mut cancel=false;
                    ui.horizontal(|ui|{
                        if action(ui,if revoke{"Revocar acceso"}else{"Renovar código"}){send=Some(json!({"op":op,"id":m.id}));}
                        cancel=ui.button("Cancelar").clicked();
                    });
                    if cancel{a.confirm=None;a.message.clear();}
                }else if let Some(m)=&mut a.editing{
                    let new=m.id.is_empty();
                    ui.label(RichText::new(if new{"Nuevo usuario"}else{"Editar permisos"}).size(19.).strong());
                    ui.add(egui::TextEdit::singleline(&mut m.name).hint_text("Nombre de la persona").char_limit(32).desired_width(315.));
                    ui.label(RichText::new("El acceso incluye ver la biblioteca y escuchar música.").color(MUTED));
                    ui.checkbox(&mut m.download,"Descargar para escuchar sin conexión");
                    ui.checkbox(&mut m.upload,"Aportar archivos de música desde su PC");
                    ui.checkbox(&mut m.jam,"Publicar y encontrar Jams en este servidor");
                    let mut cancel=false;
                    ui.horizontal(|ui|{
                        if action(ui,if new{"Crear invitación"}else{"Guardar cambios"}){
                            if m.name.trim().is_empty(){a.message="Escribe un nombre.".into();}
                            else{send=Some(json!({"op":if new{"create"}else{"edit"},"id":m.id,"name":m.name.trim(),"download":m.download,"upload":m.upload,"jam":m.jam}));}
                        }
                        cancel=ui.button("Cancelar").clicked();
                    });
                    if cancel{a.editing=None;a.message.clear();}
                }else{
                    if a.which!=2{
                        ui.horizontal(|ui|{
                            if a.revision.is_some()&&action(ui,"+ Crear usuario"){a.editing=Some(Member::default());a.message.clear();}
                            let online=a.list.iter().filter(|m|m.online).count();
                            ui.label(RichText::new(format!("{} {}  ·  {online} en línea",a.list.len(),if a.list.len()==1{"usuario"}else{"usuarios"})).color(MUTED)).on_hover_text("Actividad en los últimos 65 segundos");
                        });
                        if a.list.is_empty()&&a.revision.is_some(){ui.label("Crea una invitación personal para compartir esta biblioteca.");}
                        egui::ScrollArea::vertical().max_height(224.).show(ui,|ui|{
                            for m in &a.list{
                                ui.push_id(&m.id,|ui|{
                                    egui::Frame::new().fill(PANEL).corner_radius(9).inner_margin(8).show(ui,|ui|{
                                        ui.set_min_width(ui.available_width());
                                        ui.horizontal(|ui|{
                                            ui.label(RichText::new(&m.name).strong().color(TEXT).size(15.));
                                            ui.colored_label(if m.online{egui::Color32::from_rgb(132,220,168)}else{MUTED},if m.online{"En línea"}else{"Sin conexión"});
                                        });
                                        ui.label(RichText::new(m.summary()).size(12.).color(MUTED));
                                        ui.horizontal(|ui|{
                                            if ui.add(Button::new("Editar").fill(PURPLE)).clicked(){a.editing=Some(m.clone());a.message.clear();}
                                            for (op,label) in [("renew","Renovar invitación"),("revoke","Revocar")]{
                                                if ui.button(label).clicked(){a.confirm=Some((op.into(),m.clone()));a.message.clear();}
                                            }
                                        });
                                    });
                                });
                            }
                        });
                        ui.label(RichText::new("Los códigos generales mantienen su acceso. Comparte solo invitaciones personales.").size(12.).color(MUTED));
                    }else if let Some(m)=&guest{
                        ui.label(RichText::new(format!("{}  ·  {}",server_name,m.name)).size(18.).strong());
                        ui.label(m.summary());
                        if m.upload && action(ui,"Aportar una canción"){send=Some(json!({"op":"upload"}));}
                        if m.upload{ui.label(RichText::new("El archivo se copiará a la biblioteca compartida. Máximo 256 MB.").color(MUTED).size(12.));}
                    }
                    if a.which!=2 && a.revision.is_some() || a.which==2 && guest.as_ref().is_some_and(|m|m.jam){
                        ui.separator();
                        ui.horizontal_wrapped(|ui|{
                            if let Some(code)=own_code{
                                if ui.button("Anunciar mi Jam").clicked(){send=Some(json!({"op":"publish","code":code}));}
                                if ui.button("Retirar anuncio").clicked(){send=Some(json!({"op":"clear"}));}
                            }else if !in_jam && ui.button("Buscar Jam").clicked(){send=Some(json!({"op":"find"}));}
                            if !in_jam && let Some((name,code))=&a.room && action(ui,&format!("Unirme a {name}")){join=Some(code.clone());}
                        });
                        if !in_jam{ui.label(RichText::new("Para anunciar una Jam, créala primero en Jam → Por Internet.").size(12.).color(MUTED));}
                    }
                    if ui.button("Volver a Servidores").clicked(){back=true;}
                }
            });
            if busy{ui.horizontal(|ui|{ui.spinner();ui.label("Conectando con el servidor…");});}
            if !a.message.is_empty(){ui.colored_label(ACCENT,&a.message);}
        });
        if let Some(which) = switch {
            a.show(which, ctx);
            return;
        }
        if let Some(data) = send {
            a.send(ctx, self.receiver.guest_profile(), data);
        }
        if (!open && a.busy.is_none()) || back || join.is_some() {
            *a = Panel::default();
        }
        if back {
            self.receiver.open = true;
        }
        if let Some(code) = join {
            self.join_server_room(ctx, code);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn never_share_an_owner_code() {
        let owner = "a".repeat(48);
        let original = format!("surco-pc2|id|relay|key|pin|{owner}");
        assert!(invitation(&original, &owner).is_err());
        assert!(invitation(&original, "").is_err());
        let guest = invitation(&original, &"b".repeat(48)).unwrap();
        assert!(!guest.contains(&owner));
    }

    #[tokio::test]
    #[ignore = "Only run against the two paired test servers with explicit opt-in"]
    async fn personal_invitation() -> Result<()> {
        if std::env::var("SURCO_TEST_USERS").as_deref() != Ok("1") {
            return Ok(());
        }
        for termux in [false, true] {
            let (p, key, original) = admin(termux)?;
            let t = Transport::open(&p).await?;
            let list = request(&t, "/api/users", json!({"op":"list","owner":key})).await?;
            let name = format!("QA-{}", &random()?[..10]);
            let added=request(&t,"/api/users",json!({"op":"create","name":name,"download":false,"upload":false,"jam":false,"revision":list["revision"],"owner":key})).await?;
            let uid = added["users"]
                .as_array()
                .unwrap()
                .iter()
                .find(|u| u["name"] == name)
                .unwrap()["id"]
                .clone();
            let check=async {
                let guest=Profile{code:invitation(&original,added["password"].as_str().context("Clave")?)?,..Default::default()};
                let connection=Transport::open(&guest).await?;
                ensure!(connection.guest);
                let who=identity(&connection).await?;
                ensure!(who.name==name && !who.download && !who.jam && !who.upload);
                ensure!(request(&connection,"/api/users",json!({"op":"list"})).await.is_err());
                let library:Value=serde_json::from_slice(&connection.bytes("/api/library",false,super::super::LIMIT).await?)?;
                let id=library["songs"][0]["id"].as_str().map(str::to_owned);
                let range=Some(axum::http::HeaderValue::from_static("bytes=0-2047"));
                if let Some(id)=&id{
                    ensure!(connection.request(&format!("/stream/{id}"),None,range.clone()).await?.status()==StatusCode::PARTIAL_CONTENT);
                    ensure!(connection.request(&format!("/audio/{id}"),None,range.clone()).await?.status()==StatusCode::FORBIDDEN);
                }
                request(&t,"/api/users",json!({"op":"edit","name":name,"id":uid,"download":true,"upload":true,"jam":true,"revision":added["revision"],"owner":key})).await?;
                let who=identity(&connection).await?;
                ensure!(who.download && who.jam && who.upload);
                if let Some(id)=&id{
                    ensure!(connection.request(&format!("/audio/{id}"),None,range).await?.status()==StatusCode::PARTIAL_CONTENT);
                }
                Ok::<_,anyhow::Error>(connection)
            }.await;
            let latest = request(&t, "/api/users", json!({"op":"list","owner":key})).await?;
            let result = request(
                &t,
                "/api/users",
                json!({"op":"revoke","id":uid,"owner":key,"revision":latest["revision"]}),
            )
            .await?;
            ensure!(
                result["users"].as_array().unwrap().len()
                    == list["users"].as_array().unwrap().len()
            );
            ensure!(identity(&check?).await.is_err());
            println!(
                "{}: invitación personal, permisos y revocación verificados",
                if termux { "Termux" } else { "PC" }
            );
        }
        Ok(())
    }
}
