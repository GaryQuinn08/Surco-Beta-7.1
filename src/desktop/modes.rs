use super::*;
use std::path::Path;

#[derive(Default)]
pub struct Modes {
    pub open: bool,
    pub mode: String,
    choice: &'static str,
    operation: &'static str,
    folder: String,
    username: String,
    password: String,
    confirm: String,
    configured: bool,
    change: bool,
    status: String,
    pending: Option<Receiver<Result<String, String>>>,
}

fn root() -> PathBuf {
    #[cfg(windows)] { return windows::data().join("servidor"); }
    #[cfg(not(windows))] platform::home().join(".config/surco-beta")
}
fn controller() -> PathBuf {
    #[cfg(windows)] { return windows::install().join("server/win_server.py"); }
    let base = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent()?.parent().map(Path::to_owned))
        .unwrap_or_default();
    base.join("lib/surco-beta/server/surco-servidor")
}
impl Modes {
    pub fn load() -> Self {
        let mut m = Self::default();
        m.refresh();
        m.open = m.mode.is_empty() || m.mode == "servidor";
        m.choice = match m.mode.as_str() {
            "mixto" => "mixto",
            "servidor" => "servidor",
            "receptor" => "receptor",
            _ => "",
        };
        m
    }
    fn refresh(&mut self) {
        self.configured = root().join("access.json").is_file();
        self.mode = std::fs::read_to_string(root().join("mode"))
            .unwrap_or_default()
            .trim()
            .to_owned();
        self.folder = std::fs::read(root().join("profile.json"))
            .ok()
            .and_then(|v| serde_json::from_slice::<serde_json::Value>(&v).ok())
            .and_then(|v| v["folder"].as_str().map(str::to_owned))
            .unwrap_or_default();
    }
    pub fn label(&self) -> &'static str {
        match self.mode.as_str() {
            "mixto" => "Mixto",
            "servidor" => "Servidor dedicado",
            "receptor" => "Solo receptor",
            _ => "Elegir modo",
        }
    }
    fn launch(&mut self, op: &'static str, ctx: &egui::Context) {
        if self.pending.is_some() {
            return;
        }
        let folder = self.folder.trim().to_owned();
        let credentials = if matches!(op, "mixto" | "servidor") && (!self.configured || self.change)
        {
            if self.username.trim().is_empty()
                || self.password.chars().count() < 12
                || self.password != self.confirm
            {
                self.status =
                    "Escribe un usuario y dos contraseñas iguales de al menos 12 caracteres."
                        .into();
                return;
            }
            Some(serde_json::json!([self.username.trim(), self.password, self.confirm]).to_string())
        } else {
            None
        };
        let ctx = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.operation = op;
        self.pending = Some(rx);
        self.status.clear();
        std::thread::spawn(move || {
            let result = (|| {
                let mut cmd = platform::python();
                cmd.arg("-I").arg(controller()).arg(op);
                if matches!(op, "mixto" | "servidor") {
                    cmd.arg(folder);
                }
                use std::{io::Write, process::Stdio};
                let mut child = cmd
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn()
                    .map_err(|_| "No se pudo iniciar Python 3.")?;
                if let Some(mut pipe) = child.stdin.take()
                    && let Some(data) = credentials
                {
                    pipe.write_all(data.as_bytes())
                        .map_err(|_| "No se pudo configurar el acceso.")?;
                }
                let output = child.wait_with_output().map_err(|_| "Falló el servidor.")?;
                if !output.status.success() {
                    let err = String::from_utf8_lossy(&output.stderr);
                    return Err(if err.starts_with("Surco:") {
                        err.trim().to_string()
                    } else {
                        "No se pudo aplicar el modo. Comprueba la carpeta y la instalación de Surco Beta.".into()
                    });
                }
                Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
            })();
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }
    pub fn show(&mut self, ctx: &egui::Context) {
        if let Some(result) = self.pending.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.pending = None;
            self.refresh();
            match result {
                Ok(msg) => {
                    if self.operation=="https" && msg.starts_with("https://") {
                        let base=msg.split("/#").next().unwrap_or_default();
                        self.status=format!("HTTPS local · {base} · Enlace completo copiado. Úsalo solo en la misma red.");
                        ctx.copy_text(msg);
                    } else if self.operation == "address" {
                        ctx.copy_text(msg);
                        self.status =
                            "Dirección copiada. Para entrar necesitas tu usuario y contraseña."
                                .into();
                    } else {
                        self.status = msg;
                    }
                    if matches!(self.operation, "mixto" | "servidor") {
                        self.change = false;
                        self.password.clear();
                        self.confirm.clear();
                    }
                    if self.operation == "servidor" && self.mode == "servidor" {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        return;
                    }
                    if matches!(self.operation, "mixto" | "receptor") {
                        self.open = false;
                    }
                }
                Err(msg) => self.status = msg,
            }
        }
        if !self.open {
            return;
        }
        let modal=egui::Modal::new(egui::Id::new("modo-servidor")).show(ctx,|ui|{
            ui.set_width(480.);
            let height=(ctx.content_rect().height()-80.).min(560.);
            ui.set_height(height);
            egui::ScrollArea::vertical().max_height(height).show(ui,|ui|{
            ui.heading("¿Cómo quieres usar Surco Beta?");
            ui.small("Elige un modo y confirma abajo. Solo se comparte la carpeta que selecciones.");
            if !self.mode.is_empty(){ui.colored_label(ACCENT,format!("Modo actual · {}",self.label()));}
            ui.add_space(8.);
            ui.add_enabled_ui(self.pending.is_none(),|ui|{
                for (key,title,desc) in [
                    ("servidor","Solo servidor","Comparte una carpeta sin mantener abierto el reproductor."),
                    ("mixto","Mixto","Comparte música y escucha tus servidores, Spotify y YouTube Music."),
                    ("receptor","Solo receptor","Escucha sin compartir. Se desactiva el servidor de la Beta.")
                ] {
                    if ui.add_sized([465.,30.],egui::Button::new(RichText::new(title).strong()).selected(self.choice==key)).clicked(){
                        self.choice=key; self.status.clear();
                    }
                    ui.small(desc);
                    ui.add_space(3.);
                }
                if matches!(self.choice,"servidor"|"mixto"){
                    ui.horizontal(|ui|{
                        ui.add(egui::TextEdit::singleline(&mut self.folder).hint_text("/ruta/a/Música").desired_width(335.));
                        #[cfg(windows)]
                        if ui.button("Examinar…").clicked() && let Some(folder)=windows::choose("folder") { self.folder=folder.to_string_lossy().into_owned(); }
                        #[cfg(not(windows))]
                        if ui.button("Examinar…").clicked() && let Ok(out)=Command::new("zenity").args(["--file-selection","--directory","--title=Carpeta que compartirás"]).output()
                            && out.status.success(){self.folder=String::from_utf8_lossy(&out.stdout).trim_end().into();}
                    });
                    ui.small("Los invitados actuales tendrán acceso a esta carpeta.");
                    if self.configured{ui.checkbox(&mut self.change,"Cambiar usuario y contraseña de acceso");}
                    if !self.configured||self.change {
                        ui.add(egui::TextEdit::singleline(&mut self.username).hint_text("Usuario del servidor").char_limit(32).desired_width(445.));
                        ui.horizontal(|ui|{
                            ui.add(egui::TextEdit::singleline(&mut self.password).password(true).hint_text("Contraseña · 12 o más").char_limit(128).desired_width(212.));
                            ui.add(egui::TextEdit::singleline(&mut self.confirm).password(true).hint_text("Repite la contraseña").char_limit(128).desired_width(212.));
                        });
                        ui.colored_label(ACCENT,"Guarda bien tu usuario y contraseña. No podrás consultar la contraseña después. Usa invitaciones para tus amigos.");
                    }
                    if self.choice=="servidor"{ui.label("Al activar se cerrará el reproductor. Abre Surco Beta de nuevo para cambiar de modo.");}
                }
                if matches!(self.mode.as_str(),"mixto"|"servidor"){
                    ui.horizontal(|ui|{
                        if self.configured && ui.button("Copiar dirección de Internet").clicked(){self.launch("address",ctx);}
                        if ui.button("Estado").clicked(){self.launch("status",ctx);}
                        if ui.button("Detener").clicked(){self.launch("pause",ctx);}
                        if ui.button("Iniciar").clicked(){self.launch("resume",ctx);}
                    });
                    if self.configured{
                        ui.horizontal_wrapped(|ui|{
                            let active=root().join("lan.enabled").is_file();
                            if ui.button(if active{"Copiar HTTPS local"}else{"Activar y copiar HTTPS local"}).clicked(){self.launch("https",ctx);}
                            if active && ui.button("Desactivar HTTPS local").clicked(){self.launch("https-off",ctx);}
                        });
                        ui.small("Actívalo solo en una red privada de confianza. Fuera de casa usa la dirección de Internet.");
                    }
                }
                if !self.status.is_empty(){ui.colored_label(ACCENT,&self.status);}
                ui.separator();
                ui.horizontal(|ui|{
                    let label=match self.choice{"servidor"=>"Activar solo servidor y cerrar","mixto"=>"Activar modo mixto","receptor"=>"Usar como receptor",_=>"Elige un modo"};
                    let ready=self.choice=="receptor" || (!self.choice.is_empty() && Path::new(self.folder.trim()).is_absolute());
                    if ui.add_enabled(ready,egui::Button::new(label).fill(PURPLE)).clicked(){self.launch(self.choice,ctx);}
                    if ui.button(if self.mode.is_empty(){"Ahora no"}else{"Cerrar"}).clicked(){self.open=false;}
                });
            });
            if self.pending.is_some(){ui.spinner();}
            });
        });
        if modal.should_close() && self.pending.is_none() {
            self.open = false;
        }
        if !self.open {
            self.password.clear();
            self.confirm.clear();
            self.change = false;
        }
    }
}
