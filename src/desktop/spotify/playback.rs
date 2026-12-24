//! Preserve the selected library context. Soloist's `play uri` alone starts a
//! track radio, so context/offset starts use Spotify's official Player Web API.
use super::*;
use catalog::{Playback, Source};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

#[derive(Default, Clone)]
pub(super) struct Cache(Arc<std::sync::Mutex<Option<(Instant,Vec<String>)>>>);
impl Cache {
    pub fn clear(&self) { *self.0.lock().unwrap() = None; }
}
pub struct Selection {
    cache: Cache,
    source: Source,
    track: String,
    index: usize,
}
impl Selection {
    pub fn is_likes(&self)->bool { self.source==Source::Likes }
    pub(super) fn from_row(source: &Source, item: &Item, cache: &Cache) -> Playback {
        if matches!(source, Source::Likes | Source::Playlist(..) | Source::Album(..)) {
            Playback::Selection(Self {cache:cache.clone(),source: source.clone(), track: item.url.clone(), index: item.index})
        } else { Playback::Play(item.url.clone()) }
    }
    fn prepare(&self, cancel: &AtomicBool, mut fetch: impl FnMut(&str) -> Result<Value,String>) -> Result<Value,String> {
        if let Source::Playlist(context, _) | Source::Album(context, _) = &self.source {
            return Ok(json!({"context_uri":context,"offset":{"position":self.index},"position_ms":0}));
        }
        if let Some((at, tracks)) = &*self.cache.0.lock().unwrap()
            && at.elapsed() < Duration::from_secs(120)
            && let Some(start) = tracks.iter().position(|s| s == &self.track) {
            check(cancel)?;
            return Ok(json!({"uris":tracks,"offset":{"position":start},"position_ms":0}));
        }
        let mut tracks = Vec::new();
        let mut offset = 0;
        loop {
            check(cancel)?;
            let page = fetch(&format!("me/tracks?limit=50&offset={offset}"))?;
            let rows = page["items"].as_array().ok_or("Spotify no devolvió Me gusta. Actualiza la biblioteca.")?;
            for row in rows {
                let track = &row["track"];
                if track["is_local"] == true || track["is_playable"] == false { continue; }
                if let Some(link) = track["uri"].as_str().and_then(uri).filter(|s|s.starts_with("spotify:track:")) {
                    tracks.push(link);
                }
            }
            offset += rows.len();
            if page["next"].is_null() { break; }
            if rows.is_empty() || offset >= 50_000 {
                return Err("No se pudo cargar Me gusta por completo. No se iniciará una cola incompleta.".into());
            }
        }
        // Find by URI because unavailable entries or likes edited meanwhile can
        // shift the visible index. No covers or full metadata are retained.
        let start = tracks.iter().position(|s| s == &self.track)
            .ok_or("La canción ya no está disponible en Me gusta. Actualiza la lista.")?;
        let body = json!({"uris": tracks,"offset":{"position": start},"position_ms":0});
        check(cancel)?;
        *self.cache.0.lock().unwrap() = Some((Instant::now(),tracks));
        Ok(body)
    }
}
fn check(cancel: &AtomicBool) -> Result<(),String> {
    if cancel.load(Ordering::Relaxed) { Err("Inicio de lista cancelado.".into()) } else { Ok(()) }
}
fn active_device(data: &Value) -> Option<&str> {
    data["devices"].as_array()?.iter().find(|d|
        d["name"] == "Surco Beta" && d["is_active"] == true && d["is_restricted"] != true
    )?["id"].as_str().filter(|s| !s.is_empty())
}
pub(super) struct Request {
    pub result: Receiver<Result<(),String>>,
    cancel: Arc<AtomicBool>,
}
impl Drop for Request {
    fn drop(&mut self) { self.cancel.store(true, Ordering::Relaxed); }
}
impl Request {
    pub fn start(ctx: &egui::Context, selection: Selection) -> Self {
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let result = streaming::spawn(ctx, move || {
            let body = selection.prepare(&flag, web::get)?;
            // The library and Soloist must belong to the same Spotify account.
            // Never send a context to whichever unrelated device is active.
            for _ in 0..10 {
                check(&flag)?;
                let devices = web::get("me/player/devices")?;
                if let Some(id) = active_device(&devices) {
                    let query = url::form_urlencoded::Serializer::new(String::new())
                        .append_pair("device_id",id).finish();
                    check(&flag)?;
                    let body=super::mirror::prepare(body,&flag)?;
                    check(&flag)?;
                    web::api("PUT", &format!("me/player/play?{query}"), Some(&body))?;
                    return Ok(());
                }
                thread::sleep(Duration::from_millis(200));
            }
            Err("No se encontró Surco Beta activo en esta cuenta. Vincula Soloist y la biblioteca con la misma cuenta de Spotify.".into())
        });
        Self {result,cancel}
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn track(i:usize) -> String {format!("spotify:track:{i:022}")}
    #[test]
    fn full_likes_keeps_order_and_selected_track_beyond_first_page() {
        let selected = Selection {cache:Cache::default(),source:Source::Likes,track:track(2501),index:2501};
        let mut page = 0;
        let body = selected.prepare(&AtomicBool::new(false), |path| {
            let offset = page * 50;
            assert_eq!(path,format!("me/tracks?limit=50&offset={offset}"));
            page += 1;
            let rows:Vec<_>=(offset..(offset+50).min(2751)).map(|i|json!({"track":{"uri":track(i),"is_playable":i!=7}})).collect();
            Ok(json!({"items":rows,"next":if offset+50<2751 {Some("ignored-untrusted-url")} else {None}}))
        }).unwrap();
        assert_eq!(page,56);
        assert_eq!(body["uris"].as_array().unwrap().len(),2750);
        assert_eq!(body["offset"]["position"],2500);
        assert_eq!(body["uris"][2500],track(2501));
        assert_eq!(body["uris"][2749],track(2750));
        assert!(body.to_string().len()<120_000);
        assert_eq!(selected.prepare(&AtomicBool::new(false), |_|panic!("Use compact cache")).unwrap(),body);
        selected.cache.clear();
        assert!(selected.prepare(&AtomicBool::new(false), |_|Err("Cache invalidated".into())).is_err());
    }
    #[test]
    fn playlists_keep_original_position_even_when_filtered() {
        let selected = Selection{cache:Cache::default(),source:Source::Playlist("spotify:playlist:1234567890123456789012".into(),"List".into()),track:track(82),index:82};
        let body=selected.prepare(&AtomicBool::new(false), |_| panic!("No need to fetch playlist metadata")).unwrap();
        assert_eq!(body["offset"]["position"],82);
        assert_eq!(body["context_uri"],"spotify:playlist:1234567890123456789012");
        assert!(body["uris"].is_null());
    }
    #[test]
    fn failed_or_cancelled_pages_never_start_a_partial_list() {
        let selected=Selection{cache:Cache::default(),source:Source::Likes,track:track(0),index:0};
        assert!(selected.prepare(&AtomicBool::new(true), |_|panic!("Cancelled")).is_err());
        assert!(selected.prepare(&AtomicBool::new(false), |_|Err("Network error".into())).is_err());
        assert!(selected.prepare(&AtomicBool::new(false), |_|Ok(json!({"items":[],"next":null}))).is_err());
    }
    #[test]
    #[ignore = "requires an isolated home and mock curl; never uses a real account"]
    fn mocked_player_api_sends_the_entire_likes_context() {
        assert_eq!(std::env::var("SURCO_TEST_PLAYER_MOCK").as_deref(),Ok("1"));
        assert!(web::playback_allowed());
        let selected=Selection{cache:Cache::default(),source:Source::Likes,track:track(103),index:103};
        let r=Request::start(&egui::Context::default(),selected);
        r.result.recv_timeout(Duration::from_secs(12)).unwrap().unwrap();
        let sent:Value=serde_json::from_slice(&fs::read(home().join("sent.json")).unwrap()).unwrap();
        assert_eq!(sent["context_uri"],"spotify:playlist:0123456789012345678901");
        assert!(sent["uris"].is_null());
        assert_eq!(sent["offset"]["position"],103);

    }
    #[test]
    fn never_control_a_phone_or_a_different_account() {
        assert!(active_device(&json!({"devices":[{"id":"phone","name":"Phone","is_active":true}]})).is_none());
        assert!(active_device(&json!({"devices":[{"id":"beta","name":"Surco Beta","is_active":false}]})).is_none());
        assert_eq!(active_device(&json!({"devices":[{"id":"beta","name":"Surco Beta","is_active":true}]})),Some("beta"));
    }
}
