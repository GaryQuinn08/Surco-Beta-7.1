// User-authorized Web API. Soloist owns a separate audio session.
// curl gets secrets via stdin, never through argv or the environment.
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use url::Url;
use crate::platform::PrivateOptions;

pub const REDIRECT: &str = "http://127.0.0.1:43827/callback";
const LIBRARY_SCOPES: &str = "user-library-read playlist-read-private playlist-read-collaborative user-library-modify playlist-modify-private playlist-modify-public user-read-recently-played user-top-read";
const PLAYER_SCOPES: &str = "user-read-playback-state user-modify-playback-state";
const SESSION: &str = "Vuelve a autorizar la biblioteca en Cuenta.";
const DISK: &str = "No se pudo guardar la sesión privada de esta PC.";
const NETWORK: &str = "No se pudo conectar con Spotify. Revisa tu conexión e inténtalo de nuevo.";
type Result<T> = std::result::Result<T, String>;

fn dir() -> PathBuf {
    super::home().join(".config/surco-beta/spotify-web")
}
fn lock() -> Result<File> {
    super::private(&dir()).map_err(|_| DISK)?;
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .private_mode(0o600)
        .open(dir().join("lock"))
        .map_err(|_| DISK)?;
    file.lock().map_err(|_| DISK)?;
    Ok(file)
}
fn save(path: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = path.with_extension("tmp");
    let mut f = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .private_mode(0o600)
        .open(&tmp)
        .map_err(|_| DISK)?;
    f.write_all(bytes)
        .and_then(|_| f.sync_all())
        .and_then(|_| fs::rename(tmp, path))
        .map_err(|_| DISK.into())
}
fn session() -> PathBuf {
    dir().join("session.json")
}
pub fn connected() -> bool {
    session().is_file()
}
pub fn client_id() -> String {
    fs::read_to_string(dir().join("client-id"))
        .unwrap_or_default()
        .trim()
        .to_owned()
}
pub fn valid(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}
pub fn forget() -> Result<()> {
    let _lock = lock()?;
    match fs::remove_file(session()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        _ => Err("No se pudo borrar la sesión de la biblioteca.".into()),
    }
}
fn nonce() -> Result<String> {
    let mut b = [0; 32];
    getrandom::fill(&mut b).map_err(|_| "No se pudo iniciar una sesión segura.")?;
    Ok(URL_SAFE_NO_PAD.encode(b))
}
fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}
fn form(fields: &[(&str, &str)]) -> String {
    url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(fields.iter().copied())
        .finish()
}

fn callback(path: &str, state: &str) -> Option<Result<String>> {
    let query = path.strip_prefix("/callback?")?;
    let params =
        url::form_urlencoded::parse(query.as_bytes()).collect::<std::collections::HashMap<_, _>>();
    if params.get("state")?.as_ref() != state {
        return None;
    }
    Some(
        params
            .get("code")
            .filter(|c| !c.is_empty() && !params.contains_key("error"))
            .map(|v| v.to_string())
            .ok_or_else(|| "No se autorizó el acceso a la biblioteca.".into()),
    )
}
pub fn authorize(
    id: &str,
    cancel: &AtomicBool,
    link: std::sync::Arc<std::sync::Mutex<String>>,
    ctx: eframe::egui::Context,
) -> Result<()> {
    if !valid(id) {
        return Err("Introduce el Client ID de 32 caracteres.".into());
    }
    let server = TcpListener::bind(("127.0.0.1", 43827)).map_err(
        |_| "El puerto local 43827 está ocupado. Cierra otras solicitudes de autorización.",
    )?;
    server.set_nonblocking(true).map_err(|_| NETWORK)?;
    let state = nonce()?;
    let verifier = nonce()?;
    let mut url = Url::parse("https://accounts.spotify.com/authorize").unwrap();
    url.query_pairs_mut().extend_pairs([
        ("client_id", id),
        ("response_type", "code"),
        ("redirect_uri", REDIRECT),
        ("scope", &format!("{LIBRARY_SCOPES} {PLAYER_SCOPES}")),
        ("state", &state),
        ("code_challenge_method", "S256"),
        ("code_challenge", &challenge(&verifier)),
        ("show_dialog", "true"),
    ]);
    *link.lock().unwrap() = url.to_string();
    ctx.request_repaint();
    super::catalog::open_url(url.to_string());
    let start = Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Autorización cancelada.".into());
        }
        if start.elapsed() > Duration::from_secs(300) {
            return Err("Se agotó el tiempo. Vuelve a autorizar la biblioteca.".into());
        }
        let (mut socket, _) = match server.accept() {
            Ok(v) => v,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(80));
                continue;
            }
            Err(_) => return Err(NETWORK.into()),
        };
        let _ = socket.set_read_timeout(Some(Duration::from_secs(1)));
        let _ = socket.set_write_timeout(Some(Duration::from_secs(1)));
        let mut data = [0; 8192];
        let mut n = 0;
        let deadline = Instant::now() + Duration::from_secs(2);
        while n < data.len()
            && !data[..n].windows(4).any(|w| w == b"\r\n\r\n")
            && Instant::now() < deadline
        {
            match socket.read(&mut data[n..]) {
                Ok(0) | Err(_) => break,
                Ok(read) => n += read,
            }
        }
        let req = String::from_utf8_lossy(&data[..n]);
        let result = req
            .lines()
            .next()
            .and_then(|l| l.strip_prefix("GET "))
            .and_then(|l| l.split_once(' '))
            .and_then(|(path, _)| callback(path, &state));
        let Some(result) = result else {
            let _ = socket.write_all(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n");
            continue;
        };
        let result = result.and_then(|code| {
            let _guard = lock()?;
            let token = exchange(
                id,
                &[
                    ("grant_type", "authorization_code"),
                    ("code", &code),
                    ("redirect_uri", REDIRECT),
                    ("code_verifier", &verifier),
                    ("client_id", id),
                ],
                None,
            )?;
            if cancel.load(Ordering::Relaxed) {
                return Err("Autorización cancelada.".into());
            }
            save(&dir().join("client-id"), id.as_bytes())?;
            save(&session(), token.to_string().as_bytes())
        });
        let msg = if result.is_ok() {
            "Biblioteca conectada. Ya puedes cerrar esta pestaña y volver a Surco Beta."
        } else {
            "No se completó la conexión. Vuelve a Surco Beta para ver los detalles."
        };
        let _ = write!(
            socket,
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'\r\nConnection: close\r\n\r\n<!doctype html><title>Surco Beta</title><h1>Surco Beta</h1><p>{msg}</p>"
        );
        return result;
    }
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

// Keep status and Retry-After separate from the untrusted JSON body. No redirects.
#[cfg(not(windows))]
fn request(url: &str, method: &str, input: &str, body: Option<&Value>) -> Result<(u16, Value)> {
    let mut cmd = Command::new("curl");
    cmd.args([
        "-q",
        "-s",
        "--proto",
        "=https",
        "--connect-timeout",
        "7",
        "--max-time",
        "18",
        "--max-filesize",
        "4194304",
        "--write-out",
        "\n%{response_code}\n%header{retry-after}",
    ]);
    let mut payload = input.to_owned();
    if method == "TOKEN" {
        cmd.args(["--data-binary", "@-"]);
    } else {
        // Write the request configuration over a pipe so names, tokens and searches stay private.
        cmd.args(["--request", method, "--config", "-"]);
        payload = format!("url = {}\nheader = {}\n", json!(url), json!(input));
        if let Some(value) = body {
            payload.push_str(&format!(
                "header = \"Content-Type: application/json\"\ndata-raw = {}\n",
                json!(value.to_string())
            ));
        }
    }
    if method == "TOKEN" {
        cmd.arg(url);
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| NETWORK)?;
    let wrote = child.stdin.take().unwrap().write_all(payload.as_bytes());
    let output = child.wait_with_output().map_err(|_| NETWORK)?;
    if !output.status.success() || wrote.is_err() {
        return Err(NETWORK.into());
    }
    let raw = std::str::from_utf8(&output.stdout).map_err(|_| NETWORK)?;
    let (body, wait) = raw.rsplit_once('\n').ok_or(NETWORK)?;
    let (body, status) = body.rsplit_once('\n').ok_or(NETWORK)?;
    let status = status.parse::<u16>().map_err(|_| NETWORK)?;
    if status == 429 {
        return Err(format!(
            "Spotify limitó las consultas. Espera {} segundos.",
            wait.trim().parse::<u32>().unwrap_or(60)
        ));
    }
    if status >= 500 {
        return Err("Spotify no está disponible por el momento. Vuelve a intentarlo.".into());
    }
    Ok((status, serde_json::from_str(body).unwrap_or_default()))
}
#[cfg(windows)]
fn request(url: &str, method: &str, input: &str, body: Option<&Value>) -> Result<(u16, Value)> {
    let mut child = crate::platform::python().args(["-I", "-c", include_str!("../../../windows/spotify_request.py")])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())
        .spawn().map_err(|_| NETWORK)?;
    let payload = json!({"url":url,"method":method,"input":input,"body":body});
    let wrote = child.stdin.take().unwrap().write_all(payload.to_string().as_bytes());
    let output = child.wait_with_output().map_err(|_| NETWORK)?;
    if !output.status.success() || wrote.is_err() { return Err(NETWORK.into()); }
    let response:Value = serde_json::from_slice(&output.stdout).map_err(|_| NETWORK)?;
    let status=response["status"].as_u64().filter(|v| (100..600).contains(v)).ok_or(NETWORK)? as u16;
    if status == 429 { return Err(format!("Spotify limitó las consultas. Espera {} segundos.",response["wait"].as_str().unwrap_or("").parse::<u32>().unwrap_or(60))); }
    if status >= 500 { return Err("Spotify no está disponible por el momento. Vuelve a intentarlo.".into()); }
    Ok((status,serde_json::from_str(response["body"].as_str().ok_or(NETWORK)?).unwrap_or_default()))
}
fn exchange(id: &str, fields: &[(&str, &str)], old: Option<&str>) -> Result<Value> {
    let (status, v) = request(
        "https://accounts.spotify.com/api/token",
        "TOKEN",
        &form(fields),
        None,
    )?;
    if status != 200 {
        return Err(if old.is_some() {
            SESSION
        } else {
            "Spotify no aceptó el registro. Comprueba el Client ID y la dirección de retorno."
        }
        .into());
    }
    let access = v["access_token"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or(SESSION)?;
    let refresh = v["refresh_token"]
        .as_str()
        .or(old)
        .filter(|s| !s.is_empty())
        .ok_or(SESSION)?;
    Ok(
        json!({"scope":v["scope"],"id":id,"access":access,"refresh":refresh,"expires":now()+v["expires_in"].as_u64().unwrap_or(3600).min(86400)}),
    )
}
fn access(rejected: Option<&str>) -> Result<String> {
    let _guard = lock()?;
    let mut v: Value =
        serde_json::from_slice(&fs::read(session()).map_err(|_| SESSION)?).map_err(|_| SESSION)?;
    let current = v["access"].as_str().ok_or(SESSION)?;
    if rejected == Some(current) || now() + 60 >= v["expires"].as_u64().unwrap_or(0) {
        let id = v["id"].as_str().filter(|id| valid(id)).ok_or(SESSION)?;
        let refresh = v["refresh"].as_str().ok_or(SESSION)?;
        let previous = v["scope"].clone();
        v = exchange(
            id,
            &[
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh),
                ("client_id", id),
            ],
            Some(refresh),
        )?;
        if v["scope"].is_null() {
            v["scope"] = previous;
        }
        save(&session(), v.to_string().as_bytes())?;
    }
    v["access"]
        .as_str()
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_graphic()))
        .map(str::to_owned)
        .ok_or_else(|| SESSION.into())
}
pub fn extended() -> bool {
    has_scopes(LIBRARY_SCOPES)
}
pub fn playback_allowed() -> bool {
    has_scopes(PLAYER_SCOPES)
}
fn has_scopes(required: &str) -> bool {
    fs::read(session())
        .ok()
        .and_then(|data| serde_json::from_slice::<Value>(&data).ok())
        .is_some_and(|v| {
            let granted = v["scope"].as_str().unwrap_or_default();
            required
                .split_whitespace()
                .all(|s| granted.split_whitespace().any(|g| g == s))
        })
}
pub fn get(path: &str) -> Result<Value> {
    api("GET", path, None)
}
pub fn api(method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
    if !matches!(method, "GET" | "PUT" | "POST" | "DELETE")
        || path.chars().any(|c| c.is_control())
        || path.contains("..")
    {
        return Err("Solicitud no válida.".into());
    }
    let url = format!("https://api.spotify.com/v1/{path}");
    let mut token = access(None)?;
    for attempt in 0..2 {
        let (status, data) = request(
            &url,
            method,
            &format!("Authorization: Bearer {token}"),
            body,
        )?;
        match status {
            200..=204=>return Ok(data),
            403 if path.starts_with("me/player")=>return Err("Spotify no permitió controlar la reproducción. En Spotify → Cuenta, vuelve a autorizar con la misma cuenta Premium que Soloist.".into()),
            400 if path.starts_with("me/player")=>return Err("Spotify no aceptó esta cola. La reproducción anterior se conserva. Actualiza la lista e inténtalo de nuevo.".into()),
            404 if path.starts_with("me/player")=>return Err("Spotify no encontró Surco Beta como dispositivo activo. Vincula Soloist con la misma cuenta de la biblioteca.".into()),
            403 if method!="GET"=>return Err("Spotify no permitió el cambio. Revisa que puedas editar esta lista y los permisos en Cuenta.".into()),
            400 if method!="GET"=>return Err("Spotify no aceptó el cambio. Actualiza la lista e inténtalo de nuevo.".into()),
            401 if attempt==0=>token=access(Some(&token))?,
            401=>return Err(SESSION.into()),
            403|404 if path.starts_with("playlists/")=>return Err("Spotify no permite ver las canciones de esta playlist. Puedes intentar reproducirla completa.".into()),
            403=>return Err("Spotify denegó el acceso. Autoriza la biblioteca con la cuenta Premium que registró la app.".into()),
            _=>return Err("Spotify no pudo completar la consulta. Inténtalo de nuevo.".into())
        }
    }
    Err(SESSION.into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pkce_rfc7636() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }
    #[test]
    fn only_accept_matching_callback() {
        assert_eq!(
            callback("/callback?state=ok&code=a%2Bb", "ok")
                .unwrap()
                .unwrap(),
            "a+b"
        );
        assert!(callback("/callback?state=other&code=a", "ok").is_none());
        assert!(callback("/callback?code=a", "ok").is_none());
        assert!(
            callback("/callback?error=access_denied&state=ok", "ok")
                .unwrap()
                .is_err()
        );
        assert!(callback("/other?state=ok&code=a", "ok").is_none());
    }
}
