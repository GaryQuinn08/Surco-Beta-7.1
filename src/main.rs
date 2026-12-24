use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Path, Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use clap::Parser;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    net::Ipv4Addr,
    path::PathBuf,
    sync::{Arc, RwLock},
    time::Duration,
};
use subtle::ConstantTimeEq;
use surco::{Library, Song, hex, read_cover, scan};
use tower::ServiceExt;
use tower_http::services::ServeFile;

#[derive(Parser)]
#[command(version, about = "Reproductor de música local y servidor personal")]
struct Options {
    /// Carpeta de música. Surco incluye sus subcarpetas.
    #[arg(value_name = "CARPETA")]
    music: PathBuf,
    /// Activa el inicio de sesión. Usa un proxy HTTPS en este equipo para el teléfono.
    #[arg(long)]
    server: bool,
    #[arg(long, default_value_t = 8787)]
    port: u16,
    /// Abre el reproductor local en el navegador predeterminado.
    #[arg(long, conflicts_with = "server")]
    open: bool,
}

struct Login {
    password: [u8; 32],
    session: String,
}

struct App {
    root: PathBuf,
    library: RwLock<Library>,
    login: Option<Login>,
}

type Shared = Arc<App>;

#[derive(Serialize)]
struct Catalog {
    songs: Vec<Song>,
    server: bool,
}

#[derive(Deserialize)]
struct Credentials {
    password: String,
}

const COOKIE_NAME: &str = "__Host-surco";
const INDEX: &[u8] = include_bytes!("../ui/index.html");
const ASSETS: &[(&str, &str, &[u8])] = &[
    (
        "app.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../ui/app.js"),
    ),
    (
        "style.css",
        "text/css; charset=utf-8",
        include_bytes!("../ui/style.css"),
    ),
    (
        "sw.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../ui/sw.js"),
    ),
    (
        "app.webmanifest",
        "application/manifest+json",
        include_bytes!("../ui/app.webmanifest"),
    ),
    (
        "icon-192.png",
        "image/png",
        include_bytes!("../ui/icon-192.png"),
    ),
    (
        "icon-512.png",
        "image/png",
        include_bytes!("../ui/icon-512.png"),
    ),
];

fn session_matches(app: &App, headers: &HeaderMap) -> bool {
    let Some(login) = &app.login else { return true };
    headers.get_all(header::COOKIE).iter().any(|value| {
        value.to_str().is_ok_and(|cookies| {
            cookies.split(';').any(|cookie| {
                cookie.trim().split_once('=').is_some_and(|(name, value)| {
                    name == COOKIE_NAME
                        && bool::from(login.session.as_bytes().ct_eq(value.as_bytes()))
                })
            })
        })
    })
}

async fn access(State(app): State<Shared>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    // The local player must never answer a hostname supplied by another site.
    if app.login.is_none() {
        let host = headers
            .get(header::HOST)
            .and_then(|value| value.to_str().ok());
        if !host
            .is_some_and(|host| matches!(host.split(':').next(), Some("localhost" | "127.0.0.1")))
        {
            return StatusCode::FORBIDDEN.into_response();
        }
    }
    if request.method() == axum::http::Method::POST
        && (headers
            .get("sec-fetch-site")
            .is_some_and(|value| value != "same-origin")
            || headers.get(header::ORIGIN).is_some_and(|value| {
                value
                    .to_str()
                    .ok()
                    .and_then(|origin| origin.parse::<axum::http::Uri>().ok())
                    .and_then(|origin| origin.authority().cloned())
                    .is_none_or(|authority| {
                        headers
                            .get(header::HOST)
                            .is_none_or(|host| host != authority.as_str())
                    })
            }))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let path = request.uri().path();
    if (path.starts_with("/api/") || path.starts_with("/audio/") || path.starts_with("/cover/"))
        && path != "/api/login"
        && !session_matches(&app, headers)
    {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        header::HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        header::HeaderValue::from_static("no-referrer"),
    );
    headers.insert(header::CONTENT_SECURITY_POLICY, header::HeaderValue::from_static(
        "default-src 'self'; img-src 'self' blob:; media-src 'self' blob:; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'"
    ));
    response
}

fn static_file(mime: &'static str, data: &'static [u8]) -> Response {
    (
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        data,
    )
        .into_response()
}

async fn asset(Path(name): Path<String>) -> Response {
    ASSETS
        .iter()
        .find(|(file, _, _)| *file == name)
        .map_or_else(
            || StatusCode::NOT_FOUND.into_response(),
            |(_, mime, bytes)| static_file(mime, bytes),
        )
}

fn json_catalog(app: &App) -> Response {
    let songs = app.library.read().expect("library lock").songs.clone();
    (
        [(header::CACHE_CONTROL, "no-store")],
        Json(Catalog {
            songs,
            server: app.login.is_some(),
        }),
    )
        .into_response()
}

async fn catalog(State(app): State<Shared>) -> Response {
    json_catalog(&app)
}

async fn rescan(State(app): State<Shared>) -> Response {
    let root = app.root.clone();
    match tokio::task::spawn_blocking(move || scan(&root)).await {
        Ok(Ok(library)) => {
            *app.library.write().expect("library lock") = library;
            json_catalog(&app)
        }
        _ => (
            StatusCode::INTERNAL_SERVER_ERROR,
            "No se pudo abrir la carpeta de música.",
        )
            .into_response(),
    }
}

async fn sign_in(State(app): State<Shared>, Json(body): Json<Credentials>) -> Response {
    let Some(login) = &app.login else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let submitted = Sha256::digest(body.password.as_bytes());
    if !bool::from(login.password.ct_eq(submitted.as_slice())) {
        tokio::time::sleep(Duration::from_millis(400)).await;
        return StatusCode::UNAUTHORIZED.into_response();
    }
    (
        [(
            header::SET_COOKIE,
            format!(
                "{COOKIE_NAME}={}; Path=/; HttpOnly; Secure; SameSite=Strict; Max-Age=2592000",
                login.session
            ),
        )],
        StatusCode::NO_CONTENT,
    )
        .into_response()
}

async fn logout() -> Response {
    (
        [(
            header::SET_COOKIE,
            concat!("__Host-surco=; Path=/; HttpOnly; Secure; SameSite=Strict; Max-Age=0"),
        )],
        StatusCode::NO_CONTENT,
    )
        .into_response()
}

fn song_path(app: &App, id: &str) -> Option<(PathBuf, &'static str)> {
    let (path, format) = {
        let library = app.library.read().expect("library lock");
        let song = &library.songs[*library.by_id.get(id)?];
        (song.path.clone(), song.format)
    };
    let path = path.canonicalize().ok()?;
    path.starts_with(&app.root).then_some((path, format))
}

async fn audio(State(app): State<Shared>, Path(id): Path<String>, request: Request) -> Response {
    let Some((path, format)) = song_path(&app, &id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mime = match format {
        "MP3" => "audio/mpeg",
        "FLAC" => "audio/flac",
        "AAC" => "audio/mp4",
        "OGG" | "OPUS" => "audio/ogg",
        "WAV" => "audio/wav",
        _ => "application/octet-stream",
    };
    let (parts, _) = request.into_parts();
    let request = axum::http::Request::from_parts(parts, ());
    let mut response = ServeFile::new(path)
        .oneshot(request)
        .await
        .expect("infallible file response")
        .map(Body::new);
    let headers = response.headers_mut();
    headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("private, no-store"),
    );
    if response.status().is_success() {
        response
            .headers_mut()
            .insert(header::CONTENT_TYPE, header::HeaderValue::from_static(mime));
    }
    response
}

async fn cover(State(app): State<Shared>, Path(id): Path<String>) -> Response {
    let Some((path, _)) = song_path(&app, &id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let image = tokio::task::spawn_blocking(move || read_cover(&path))
        .await
        .ok()
        .flatten();
    image.map_or_else(
        || StatusCode::NOT_FOUND.into_response(),
        |(mime, data)| {
            (
                [
                    (header::CONTENT_TYPE, mime),
                    (header::CACHE_CONTROL, "private, max-age=3600"),
                ],
                data,
            )
                .into_response()
        },
    )
}

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let options = Options::parse();
    let root = options.music.canonicalize()?;
    let library = scan(&root)?;
    let count = library.songs.len();
    let login = if options.server {
        let password = match std::env::var("SURCO_PASSWORD") {
            Ok(password) if password.len() >= 24 => password,
            Ok(_) => return Err("SURCO_PASSWORD requiere al menos 24 caracteres".into()),
            Err(std::env::VarError::NotPresent) => {
                let mut bytes = [0; 24];
                getrandom::fill(&mut bytes)
                    .map_err(|error| std::io::Error::other(error.to_string()))?;
                let password = hex(bytes);
                eprintln!("Clave de esta sesión: {password}");
                password
            }
            Err(error) => return Err(error.into()),
        };
        let mut session = Sha256::new();
        session.update(b"surco-session-v1\0");
        session.update(password.as_bytes());
        Some(Login {
            password: Sha256::digest(password.as_bytes()).into(),
            session: hex(session.finalize()),
        })
    } else {
        None
    };

    let app = Arc::new(App {
        root,
        library: RwLock::new(library),
        login,
    });
    let router = Router::new()
        .route(
            "/",
            get(|| async { static_file("text/html; charset=utf-8", INDEX) }),
        )
        .route("/{name}", get(asset))
        .route("/api/library", get(catalog))
        .route("/api/rescan", post(rescan))
        .route("/api/login", post(sign_in))
        .route("/api/logout", post(logout))
        .route("/audio/{id}", get(audio))
        .route("/cover/{id}", get(cover))
        .layer(DefaultBodyLimit::max(4096))
        .layer(middleware::from_fn_with_state(app.clone(), access))
        .with_state(app);

    let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, options.port)).await?;
    let address = listener.local_addr()?;
    eprintln!("Surco · {count} pistas · http://{address}");
    if options.server {
        eprintln!(
            "Para acceder desde el teléfono, publica esta dirección mediante un proxy HTTPS."
        );
    }
    if options.open {
        match std::process::Command::new("xdg-open")
            .arg(format!("http://{address}"))
            .spawn()
        {
            Ok(mut child) => {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
            }
            Err(error) => eprintln!("Abre http://{address} en tu navegador ({error})."),
        }
    }
    axum::serve(listener, router).await?;
    Ok(())
}
