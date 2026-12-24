pub(crate) mod downloads;
pub(crate) mod explore;
pub(crate) mod users;
pub(crate) use panel::{Filter, Manager};
mod panel;
mod transport;
use crate::{Song, egui};
use anyhow::{Context, Result, ensure};
use axum::{
    Router,
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::Response,
    routing::get,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    sync::{Arc, RwLock, mpsc},
    time::Duration,
};
use tokio::{net::TcpListener, sync::mpsc as channel};
use transport::Transport;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Profile {
    name: String,
    code: String,
    url: String,
    user: String,
    password: String,
    subsonic: bool,
    library_key: String,
}
#[cfg(windows)]
fn root() -> PathBuf {
    crate::windows::data().join("servidor")
}
#[cfg(not(windows))]
fn root() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/surco-beta")
}
fn random() -> Result<String> {
    let mut bytes = [0u8; 20];
    getrandom::fill(&mut bytes).map_err(|_| anyhow::anyhow!("Sin aleatoriedad"))?;
    Ok(surco::hex(bytes))
}
impl Profile {
    fn parse_address(code: &str)->Option<String> {
        if let Some((base, fragment))=code.split_once("/#surco=") {
            let (pin,salt)=fragment.split_once('.')?;
            let normalized=format!("surco-pc1|{base}|{pin}|cuenta-{salt}");
            return Self::access_address(&normalized).then_some(normalized);
        }
        (code.starts_with("surco-pc2|") && Self::access_address(code)).then(||code.to_owned())
    }
    fn access_address(code: &str) -> bool {
        if code.len()>1024 || code.chars().any(char::is_whitespace) {return false;}
        let fields: Vec<_> = code.split('|').collect();
        let hex=|s:&str,n|s.len()==n && s.bytes().all(|c|c.is_ascii_hexdigit());
        let account=|s:&str|s.strip_prefix("cuenta-").is_some_and(|salt|hex(salt,32));
        match fields.as_slice(){
            ["surco-pc2",node,relay,key,pin,access] => hex(node,64) && relay.starts_with("https://") && hex(key,48) && hex(pin,64) && account(access),
            ["surco-pc1",base,pin,access] => hex(pin,64) && account(access) && base.strip_prefix("https://")
                .and_then(|s|s.parse::<std::net::SocketAddrV4>().ok()).is_some_and(|a|a.ip().is_private() && a.port()>0),
            _=>false
        }
    }
    fn ready_for_login(&self)->bool {
        Self::access_address(&self.code) && !self.user.trim().is_empty()
            && !self.password.trim().is_empty() && self.url.is_empty() && !self.subsonic
    }
    fn apply_access(&mut self)->bool {
        if !self.ready_for_login(){return false;}
        let Some((prefix,salt))=self.code.rsplit_once("|cuenta-") else{return false};
        if salt.len()!=32 || !salt.bytes().all(|b|b.is_ascii_hexdigit()) || self.user.trim().is_empty() || self.password.is_empty(){return false;}
        let mut token=[0u8;24];
        let scope=format!("surco-access-v1|{salt}|{}",self.user.trim());
        ring::pbkdf2::derive(ring::pbkdf2::PBKDF2_HMAC_SHA256,std::num::NonZeroU32::new(600_000).unwrap(),scope.as_bytes(),self.password.as_bytes(),&mut token);
        self.code=format!("{prefix}|{}",surco::hex(token));
        self.password.clear();
        self.user.clear();
        true
    }
    fn load(file: &str) -> Option<Self> {
        let mut p: Self = serde_json::from_slice(&fs::read(root().join(file)).ok()?).ok()?;
        if file == "termux.json" {
            p.name = "Termux".into();
        }
        Some(p)
    }
    // Keep the original namespace for favorites and offline copies when an invitation changes.
    fn key(&self) -> String {
        if !self.library_key.is_empty() {
            return self.library_key.clone();
        }
        surco::hex(Sha256::digest(format!(
            "{}|{}|{}",
            self.code.split('|').nth(1).unwrap_or(&self.code),
            self.url,
            self.user
        )))
    }
    fn identity(&self) -> String {
        let expanded = transport::expand(self.code.trim()).unwrap_or_default();
        let parts: Vec<_> = expanded.split('|').collect();
        match parts.as_slice() {
            ["surco-pc2", _, _, _, pin, _] | ["surco-pc1", _, pin, _] => format!("pin:{pin}"),
            _ if self.code.is_empty() => format!(
                "{}|{}|{}",
                self.subsonic,
                self.url.trim().trim_end_matches('/'),
                self.user
            ),
            _ => self.key(),
        }
    }
}
fn save_profiles(profiles: &[panel::Saved]) -> Result<()> {
    use std::io::Write;
    crate::platform::private_dir(&root(), true)?;
    let tmp = root().join(random()?);
    let mut options = fs::OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut f = options.create_new(true).write(true).open(&tmp)?;
    f.write_all(&serde_json::to_vec(profiles)?)?;
    f.sync_all()?;
    drop(f);
    fs::rename(tmp, root().join("receivers.json"))?;
    Ok(())
}
struct Track {
    audio: String,
    art: Option<String>,
}
struct Source {
    transport: Transport,
    base: String,
    key: String,
    sonic: bool,
    tracks: RwLock<HashMap<String, Track>>,
}
const LIMIT: usize = 24 * 1024 * 1024;
fn strval<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}
fn format(value: &str) -> Option<&'static str> {
    Some(match value.to_ascii_lowercase().as_str() {
        "mp3" => "MP3",
        "flac" => "FLAC",
        "wav" => "WAV",
        "m4a" | "mp4" | "aac" => "AAC",
        "ogg" | "oga" => "OGG",
        "opus" => "OPUS",
        _ => return None,
    })
}
impl Source {
    async fn catalog(&self, refresh: bool) -> Result<Vec<Song>> {
        let mut songs = Vec::new();
        let mut tracks = HashMap::new();
        let mut offset = 0;
        loop {
            let path = if self.sonic {
                self.transport.sonic(
                    "search3",
                    &[
                        ("query", ""),
                        ("artistCount", "0"),
                        ("albumCount", "0"),
                        ("songCount", "500"),
                        ("songOffset", &offset.to_string()),
                    ],
                )?
            } else if refresh {
                "/api/rescan".into()
            } else {
                "/api/library".into()
            };
            let bytes = self
                .transport
                .bytes(&path, refresh && !self.sonic, LIMIT)
                .await?;
            let data: Value = serde_json::from_slice(&bytes)?;
            let items = if self.sonic {
                let response = &data["subsonic-response"];
                ensure!(response["status"] == "ok");
                let Some(items) = response["searchResult3"]["song"].as_array() else {
                    break;
                };
                items
            } else {
                data["songs"].as_array().context("Catálogo")?
            };
            let mut seen_audio = false;
            let before = tracks.len();
            for item in items {
                let id = strval(item, "id");
                if id.is_empty() || id.len() > 512 || item["isVideo"] == true {
                    continue;
                }
                if !self.sonic {
                    ensure!(id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()));
                }
                let Some(format) =
                    format(strval(item, if self.sonic { "suffix" } else { "format" }))
                else {
                    continue;
                };
                seen_audio = true;
                let stable = surco::hex(Sha256::digest(format!("{}:{id}", self.key)));
                if tracks.contains_key(&stable) {
                    continue;
                }
                let art = strval(item, "coverArt");
                tracks.insert(
                    stable.clone(),
                    Track {
                        audio: id.into(),
                        art: if self.sonic {
                            (!art.is_empty()).then(|| art.to_owned())
                        } else {
                            Some(id.into())
                        },
                    },
                );
                let number = |k: &str| item[k].as_u64().and_then(|v| u32::try_from(v).ok());
                let text = |k: &str, fallback: &str| {
                    let s = strval(item, k);
                    if s.is_empty() {
                        fallback.to_owned()
                    } else {
                        s.chars().take(1024).collect()
                    }
                };
                songs.push(Song {
                    path: format!("{}/{}", self.base, stable).into(),
                    id: format!("remote:{stable}"),
                    title: text("title", "Sin título"),
                    artist: text("artist", "Artista desconocido"),
                    album: text("album", "Sin álbum"),
                    album_artist: item[if self.sonic {
                        "albumArtist"
                    } else {
                        "album_artist"
                    }]
                    .as_str()
                    .map(str::to_owned),
                    number: number(if self.sonic { "track" } else { "number" }),
                    disc: number(if self.sonic { "discNumber" } else { "disc" }),
                    seconds: item[if self.sonic { "duration" } else { "seconds" }]
                        .as_u64()
                        .unwrap_or(0),
                    bytes: item[if self.sonic { "size" } else { "bytes" }]
                        .as_u64()
                        .unwrap_or(0),
                    version: 0,
                    format,
                });
            }
            offset += items.len();
            if !self.sonic
                || items.is_empty()
                || (seen_audio && tracks.len() == before)
                || offset >= 100_000
            {
                break;
            }
        }
        *self.tracks.write().unwrap() = tracks;
        Ok(songs)
    }
    async fn art(&self, id: &str) -> Option<Vec<u8>> {
        let art = self.tracks.read().ok()?.get(id)?.art.clone()?;
        let path = if self.sonic {
            self.transport
                .sonic("getCoverArt", &[("id", &art), ("size", "640")])
                .ok()?
        } else {
            format!("/cover/{art}")
        };
        self.transport
            .bytes(&path, false, 8 * 1024 * 1024)
            .await
            .ok()
    }
}
async fn audio(
    State(src): State<Arc<Source>>,
    Path(key): Path<String>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    media(src, key, headers, false).await
}
async fn media(
    src: Arc<Source>,
    key: String,
    headers: HeaderMap,
    download: bool,
) -> Result<Response, StatusCode> {
    let audio = src
        .tracks
        .read()
        .unwrap()
        .get(&key)
        .map(|v| v.audio.clone())
        .ok_or(StatusCode::NOT_FOUND)?;
    let path = if src.sonic {
        src.transport
            .sonic("stream", &[("id", &audio), ("format", "raw")])
            .map_err(|_| StatusCode::BAD_GATEWAY)?
    } else {
        if src.transport.guest && !download {
            format!("/stream/{audio}")
        } else {
            format!("/audio/{audio}")
        }
    };
    let range = headers.get(header::RANGE).cloned();
    let resp = src
        .transport
        .request(&path, None, range)
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    if !matches!(resp.status(), StatusCode::OK | StatusCode::PARTIAL_CONTENT) {
        return Err(StatusCode::BAD_GATEWAY);
    }
    let mut out = Response::builder().status(resp.status());
    for key in [
        header::CONTENT_TYPE,
        header::CONTENT_LENGTH,
        header::CONTENT_RANGE,
        header::ACCEPT_RANGES,
    ] {
        if let Some(val) = resp.headers().get(&key) {
            out = out.header(key, val);
        }
    }
    out.body(Body::new(resp.into_body()))
        .map_err(|_| StatusCode::BAD_GATEWAY)
}

type Cover = (String, mpsc::Sender<Option<Vec<u8>>>);
#[derive(Clone)]
pub(crate) struct Artwork(HashMap<PathBuf, channel::Sender<Cover>>);
impl Artwork {
    pub fn get(&self, path: &std::path::Path) -> Option<Vec<u8>> {
        let (tx, rx) = mpsc::channel();
        self.0
            .get(path.parent()?)?
            .try_send((path.file_name()?.to_str()?.into(), tx))
            .ok()?;
        rx.recv_timeout(Duration::from_secs(12)).ok()?
    }
}
pub(super) struct Feed {
    guest: Arc<RwLock<Option<users::Member>>>,
    results: mpsc::Receiver<Result<Vec<Song>, ()>>,
    refresh: channel::Sender<()>,
    art: channel::Sender<Cover>,
    download: channel::Sender<downloads::Job>,
    _shutdown: tokio::sync::oneshot::Sender<()>,
}
impl Feed {
    fn start(ctx: &egui::Context, p: Profile) -> Self {
        let (tx, results) = mpsc::channel();
        let (refresh, mut commands) = channel::channel(1);
        let (download, mut jobs) = channel::channel::<downloads::Job>(1);
        let (art, mut covers) = channel::channel::<Cover>(8);
        let (stop, done) = tokio::sync::oneshot::channel();
        let ctx = ctx.clone();

        let guest = Arc::new(RwLock::new(None));
        let access = guest.clone();
        std::thread::spawn(move || {
            let send = |result| {
                let _ = tx.send(result);
                ctx.request_repaint();
            };
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                send(Err(()));
                return;
            };
            let run = async {
                let transport = Transport::open(&p).await?;
                let listener = TcpListener::bind("127.0.0.1:0").await?;
                let token = random()?;
                let base = format!("http://{}/{token}", listener.local_addr()?);
                let key = p.key();
                let src = Arc::new(Source {
                    transport,
                    base,
                    key,
                    sonic: p.subsonic,
                    tracks: Default::default(),
                });
                let router = Router::new()
                    .route(&format!("/{token}/{{id}}"), get(audio))
                    .with_state(src.clone());
                tokio::spawn(async move {
                    let _ = axum::serve(listener, router).await;
                });
                if src.transport.guest {
                    *access.write().unwrap() = Some(users::identity(&src.transport).await?);
                    let shared = src.clone();
                    let notify = ctx.clone();
                    let revoked = tx.clone();
                    tokio::spawn(async move {
                        loop {
                            tokio::time::sleep(Duration::from_secs(25)).await;
                            match users::identity(&shared.transport).await {
                                Ok(member) => {
                                    *access.write().unwrap() = Some(member);
                                }
                                Err(error) if error.to_string() == "revoked" => {
                                    *access.write().unwrap() = Some(users::Member::default());
                                    let _ = revoked.send(Err(()));
                                    notify.request_repaint();
                                    break;
                                }
                                Err(_) => continue,
                            }
                            notify.request_repaint();
                        }
                    });
                }
                send(Ok(src.catalog(false).await?));
                loop {
                    tokio::select! {
                        Some(())=commands.recv()=>send(src.catalog(true).await.map_err(|_|())),
                        Some(job)=jobs.recv()=>{tokio::spawn(job.run(src.clone()));}
                        Some((id,answer))=covers.recv()=>{
                            let s=src.clone();
                            tokio::spawn(async move{let _=answer.send(s.art(&id).await);});
                        }
                        else=>break,
                    }
                }
                Ok::<_, anyhow::Error>(())
            };
            rt.block_on(async {
                tokio::select! {r=run=>if r.is_err(){send(Err(()));},_=done=>{}}
            });
        });
        Self {
            guest,
            results,
            refresh,
            art,
            download,
            _shutdown: stop,
        }
    }
}
pub(crate) fn is_remote(song: &Song) -> bool {
    song.id.starts_with("remote:")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires a paired Termux server with music"]
    fn termux_playback() {
        let profile = Profile::load("termux.json").expect("Termux");
        let feed = Feed::start(&egui::Context::default(), profile);
        let tracks = feed
            .results
            .recv_timeout(Duration::from_secs(50))
            .unwrap()
            .expect("catalog");
        assert!(!tracks.is_empty());
        println!("catalog {}", tracks.len());
        let track = tracks
            .iter()
            .find(|s| s.seconds > 30 && s.format == "MP3")
            .or_else(|| tracks.iter().find(|s| s.seconds > 30))
            .unwrap();
        let mut audio = crate::Audio::new(Some(c"null")).unwrap();
        audio.load(&track.path, track.format).unwrap();
        let mut seek = false;
        for _ in 0..240 {
            assert!(
                !matches!(audio.poll(), Some(crate::PlaybackEvent::Error)),
                "playback"
            );
            if let Some(seconds) = audio.seconds(c"time-pos") {
                if seek && seconds >= 12.0 {
                    println!("play + seek OK");
                    break;
                }
                if !seek && seconds > 0.25 {
                    audio.seek(13.).unwrap();
                    seek = true;
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(seek && audio.seconds(c"time-pos").is_some_and(|s| s >= 12.));
        audio.stop().unwrap();
        let image = tracks.iter().step_by(9).take(16).any(|s| {
            Artwork(HashMap::from([(
                s.path.parent().unwrap().to_owned(),
                feed.art.clone(),
            )]))
            .get(&s.path)
            .is_some_and(|b| image::load_from_memory(&b).is_ok())
        });
        println!("cover {image}");
        feed.refresh.try_send(()).unwrap();
        let updated = feed
            .results
            .recv_timeout(Duration::from_secs(50))
            .unwrap()
            .expect("refresh");
        assert_eq!(tracks.len(), updated.len());
        assert_eq!(
            track.path,
            updated.iter().find(|s| s.id == track.id).unwrap().path
        );
    }
}

#[cfg(test)]
mod login_tests {
    use super::*;
    fn address()->String {
        format!("surco-pc2|{}|https://example.org/|{}|{}|cuenta-1234567890abcdef1234567890abcdef","a".repeat(64),"b".repeat(48),"c".repeat(64))
    }
    #[test]
    fn derives_server_access_without_saving_password(){
        let mut profile=Profile{code:address(),user:"José".into(),password:"Clave de prueba".into(),..Default::default()};
        assert!(profile.apply_access());
        assert!(profile.code.ends_with("|2dd41a4734412520cc8b5ac9adffe91085388da9ebfc3ec5"));
        assert!(profile.user.is_empty() && profile.password.is_empty());
        assert!(!profile.apply_access());
    }
    #[test]
    fn local_https_requires_a_private_address_pin_and_credentials(){
        let suffix=format!("/#surco={}.{}","1".repeat(64),"a".repeat(32));
        let code=Profile::parse_address(&format!("https://192.168.1.45:8912{suffix}")).unwrap();
        let mut p=Profile{code,..Default::default()};
        assert!(!p.apply_access());
        p.user="Luna".into();p.password="Clave de prueba".into();
        assert!(p.apply_access());
        assert!(p.code.starts_with("surco-pc1|https://192.168.1.45:8912|"));
        for base in ["http://192.168.1.45:8912","https://127.0.0.1:8912","https://example.com","https://192.168.1.45:0"]{
            assert!(Profile::parse_address(&format!("{base}{suffix}")).is_none());
        }
    }
    #[test]
    fn require_account_and_reject_direct_access(){
        let mut p=Profile{code:address(),..Default::default()};
        assert!(!p.apply_access());
        p.user="Luna".into();
        assert!(!p.apply_access());
        p.password="Clave de prueba".into();
        p.user="  ".into();
        assert!(!p.apply_access());
        p.user="Luna".into();
        assert!(p.ready_for_login());
        p.subsonic=true;
        assert!(!p.apply_access());
        p.subsonic=false;
        let invitation=format!("{}|{}",address().rsplit_once('|').unwrap().0,"1".repeat(48));
        for code in ["https://example.org", "SURCO3:TEST", &invitation,"", "wrong|cuenta-1234567890abcdef1234567890abcdef"]{
            p.code=code.into();
            assert!(!p.apply_access());
        }
    }
}
