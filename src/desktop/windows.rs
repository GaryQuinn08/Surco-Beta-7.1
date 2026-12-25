// Windows integration. The controller runs in a separate process so that a
// shared library can stay online after the player window has closed.
use super::*;
use serde_json::Value;
use std::{fs, path::Path, process::Command};

pub fn install() -> PathBuf {
    std::env::current_exe()
        .expect("Ubicación de Surco")
        .parent()
        .unwrap()
        .to_owned()
}
pub fn data() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("Perfil de Windows")).join("SurcoBeta")
}
pub fn plain_path(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(unc) = text.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{unc}").into();
    }
    if let Some(local) = text.strip_prefix(r"\\?\") {
        return local.into();
    }
    path.to_owned()
}
fn tool(action: &str) -> Command {
    let mut cmd = platform::python();
    cmd.arg("-I")
        .arg(install().join("server/win_server.py"))
        .arg(action);
    cmd
}
pub fn choose(which: &str) -> Option<PathBuf> {
    choose_at(which, None)
}
fn choose_at(which: &str, initial: Option<&Path>) -> Option<PathBuf> {
    let mut command = tool(which);
    if let Some(path) = initial {
        command.arg(plain_path(path));
    }
    let out = command.output().ok()?;
    let path = PathBuf::from(
        String::from_utf8(out.stdout)
            .ok()?
            .trim_end_matches(['\r', '\n']),
    );
    (out.status.success() && path.is_absolute() && path.exists()).then_some(path)
}
pub fn music_folder() -> Option<PathBuf> {
    choose("music").or_else(|| {
        let home = PathBuf::from(std::env::var_os("USERPROFILE")?);
        ["Music", "Música"]
            .map(|s| home.join(s))
            .into_iter()
            .find(|p| p.is_dir())
    })
}
pub fn open_url(url: &str) {
    if url.starts_with("https://") {
        let mut cmd = tool("open");
        cmd.arg(url);
        std::thread::spawn(move || {
            let _ = cmd.output();
        });
    }
}
fn control(op: &str, folder: Option<&Path>) -> Result<Value, String> {
    let mut cmd = tool(op);
    if let Some(p) = folder {
        cmd.arg(plain_path(p));
    }
    let out = cmd
        .output()
        .map_err(|_| "Falta el componente del servidor. Reinstala Surco.")?;
    let response: Value = serde_json::from_slice(&out.stdout)
        .map_err(|_| "El servidor no respondió. Revisa la instalación.")?;
    if let Some(error) = response["error"].as_str() {
        return Err(error.into());
    }
    if !out.status.success() {
        return Err("No se completó la operación.".into());
    }
    Ok(response)
}
pub fn service(mode: Option<bool>) -> (bool, bool, bool) {
    match control(
        match mode {
            None => "status",
            Some(true) => "enable",
            Some(false) => "disable",
        },
        None,
    ) {
        Ok(v) => (v["running"] == true, v["enabled"] == true, true),
        Err(_) => (false, false, false),
    }
}
#[derive(Default)]
pub struct ServerPanel {
    open: bool,
    folder: Option<PathBuf>,
    shared: Option<PathBuf>,
    message: String,
    rx: Option<Receiver<Result<Value, String>>>,
    picker: Option<Receiver<Option<PathBuf>>>,
    code: Option<String>,
    qr: Option<egui::TextureHandle>,
    revoke: bool,
    running: bool,
    ready: bool,
    retry: Option<Instant>,
}
impl ServerPanel {
    fn run(&mut self, ctx: &egui::Context, op: &'static str) {
        let folder = self.folder.clone();
        let ctx = ctx.clone();
        let (send, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.message.clear();
        if op != "status" {
            self.qr = None;
            self.code = None;
        }
        std::thread::spawn(move || {
            let result = control(
                op,
                if op == "setup" {
                    folder.as_deref()
                } else {
                    None
                },
            );
            let _ = send.send(result);
            ctx.request_repaint();
        });
    }
}
fn pick_at(ctx: &egui::Context, initial: Option<PathBuf>) -> Receiver<Option<PathBuf>> {
    let (send, rx) = mpsc::channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let initial = initial.or_else(music_folder);
        let _ = send.send(choose_at("folder", initial.as_deref()));
        ctx.request_repaint();
    });
    rx
}
impl Desktop {
    pub(super) fn open_chooser(&mut self, ctx: &egui::Context) {
        if self.chooser.is_none() {
            let attempted = PathBuf::from(&self.folder_input);
            let initial = attempted.is_dir().then_some(attempted)
                .or_else(|| self.config.folder.clone());
            self.chooser = Some(pick_at(ctx, initial));
        }
    }
    pub(super) fn open_server(&mut self, ctx: &egui::Context) {
        let shared = fs::read(data().join("servidor/profile.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .and_then(|v| v["folder"].as_str().map(PathBuf::from));
        self.windows_server = ServerPanel {
            open: true,
            folder: shared
                .clone()
                .or_else(|| self.config.folder.as_deref().map(plain_path)),
            shared,
            ..Default::default()
        };
        self.windows_server.run(ctx, "status");
    }
    pub(super) fn windows_server_window(&mut self, ctx: &egui::Context) {
        let p = &mut self.windows_server;
        if !p.open {
            return;
        }
        if let Some(result) = p.rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            p.rx = None;
            match result {
                Ok(v) => {
                    p.running = v["running"] == true;
                    p.ready = v["ready"] == true;
                    p.shared = v["folder"].as_str().map(PathBuf::from);
                    p.code = if p.ready {
                        fs::read(data().join("servidor/state.json"))
                            .ok()
                            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                            .and_then(|v| v["code"].as_str().map(str::to_owned))
                    } else {
                        None
                    };
                    p.retry = if p.running && !p.ready {
                        Some(Instant::now() + Duration::from_secs(3))
                    } else {
                        None
                    };
                }
                Err(e) => p.message = e,
            }
        }
        if let Some(folder) = p.picker.as_ref().and_then(|r| r.try_recv().ok()) {
            p.picker = None;
            if let Some(folder) = folder {
                p.folder = Some(folder);
            }
        }
        if let Some(t) = p.retry
            && p.rx.is_none()
        {
            if Instant::now() >= t {
                p.retry = None;
                p.run(ctx, "status");
            } else {
                ctx.request_repaint_after(t.saturating_duration_since(Instant::now()));
            }
        }
        let mut open = true;
        let mut users = false;
        let busy = p.rx.is_some() || p.picker.is_some();
        egui::Window::new("Servidor de esta PC").open(&mut open).resizable(false).collapsible(false)
        .anchor(egui::Align2::CENTER_CENTER,[0.,0.]).show(ctx,|ui|{
            ui.set_width(463.);
            ui.spacing_mut().item_spacing.y=9.;
            ui.add_enabled_ui(!busy,|ui|{
                if let Some(qr)=&p.qr{
                    ui.label("Acceso general para tus dispositivos. Incluye descargas.");
                    ui.vertical_centered(|ui|{ui.image((qr.id(),qr.size_vec2()));});
                    if ui.button("Ocultar QR").clicked(){p.qr=None;}
                }else if p.revoke{
                    ui.label("¿Revocar todos los accesos a esta PC? Tendrás que vincular otra vez tus dispositivos y renovar las invitaciones de tus usuarios.");
                    ui.horizontal(|ui|{
                        if ui.button("Revocar todos").clicked(){p.revoke=false;p.run(ctx,"rotate");}
                        if ui.button("Cancelar").clicked(){p.revoke=false;}
                    });
                }else{
                    ui.colored_label(ACCENT,if p.ready{"Servidor disponible por Internet"}else if p.running{"Conectando el servidor…"}else{"Solo recibir"});
                    ui.label(RichText::new("Carpeta que quieres compartir").strong().size(16.));
                    ui.label(p.folder.as_ref().map(|s|s.display().to_string()).unwrap_or_else(||"Elige una carpeta de música".into()));
                    if ui.button("Elegir carpeta").clicked(){p.picker=Some(pick_at(ctx, p.folder.clone()));}
                    ui.label(RichText::new("Se comparte solo la música de esta carpeta y sus subcarpetas. El servidor se inicia al entrar en Windows y sigue activo al cerrar el reproductor.").color(MUTED).size(12.));
                    ui.horizontal_wrapped(|ui|{
                        if (p.folder!=p.shared || !p.running) && ui.add_enabled(p.folder.is_some(),egui::Button::new(RichText::new(if p.running{"Cambiar carpeta compartida"}else{"Recibir y compartir"}).strong().color(PANEL)).fill(ACCENT)).clicked(){p.run(ctx,"setup");}
                        if p.running && ui.button("Solo recibir").clicked(){p.run(ctx,"disable");}
                        if p.ready && ui.add(egui::Button::new("Usuarios y permisos").fill(PURPLE)).clicked(){users=true;}
                    });
                    if let Some(code)=p.code.as_ref(){
                        ui.separator();
                        ui.label(RichText::new("Tus dispositivos").strong());
                        ui.label(RichText::new("Para tus amigos, crea invitaciones individuales en Usuarios y permisos.").color(MUTED).size(12.));
                        ui.horizontal_wrapped(|ui|{
                            if ui.button("Mostrar QR").clicked(){p.qr=receiver::users::qr(ctx,code);if p.qr.is_none(){p.message="Usa el código completo.".into();}}
                            if ui.button("Copiar código completo").clicked(){ctx.copy_text(code.clone());p.message="Código privado copiado.".into();}
                            if ui.button("Revocar accesos").clicked(){p.revoke=true;}
                        });
                    }
                    if ui.button("Volver a Servidores").clicked(){p.open=false;}
                }
            });
            if busy{ui.spinner();}
            if !p.message.is_empty(){ui.colored_label(ACCENT,&p.message);}
        });
        if users || (!busy && (!open || !p.open)) {
            self.windows_server = ServerPanel::default();
            if users {
                self.users.show(0, ctx);
            } else {
                self.receiver.show(ctx);
            }
        }
    }
}
