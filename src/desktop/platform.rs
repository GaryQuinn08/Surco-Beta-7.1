use std::{fs, io, path::Path, process::Command};
#[cfg(windows)]
pub const AUDIO_ERROR: &str =
    "No se pudo iniciar el audio. Reinstala el paquete completo de Surco.";
#[cfg(not(windows))]
pub const AUDIO_ERROR: &str = "Instala libmpv2 para habilitar la reproducción.";

pub fn python() -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut command = Command::new(crate::windows::install().join("runtime/python.exe"));
        command.creation_flags(0x08000000).args(["-X", "utf8"]);
        command
    }
    #[cfg(not(windows))]
    Command::new("/usr/bin/python3")
}
pub fn private_dir(path: &Path, recursive: bool) -> io::Result<()> {
    let mut b = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        b.mode(0o700);
    }
    b.recursive(recursive).create(path)
}

// Private state lives in the signed-in user's profile on each platform.
pub fn home() -> std::path::PathBuf {
    #[cfg(windows)] let key = "USERPROFILE";
    #[cfg(not(windows))] let key = "HOME";
    std::env::var_os(key).map(std::path::PathBuf::from).expect("Perfil del usuario")
}
pub trait PrivateOptions { fn private_mode(&mut self, mode:u32)->&mut Self; }
impl PrivateOptions for fs::OpenOptions {
    fn private_mode(&mut self, mode:u32)->&mut Self {
        #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; self.mode(mode); }
        #[cfg(windows)] let _=mode; // Inherit the user's profile ACL, not Unix mode bits.
        self
    }
}

// Keep background helper processes from flashing console windows over the UI.
pub fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)] {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command
}
