//! A user-approved, private playlist gives Likes a full native Spotify context.
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
use sha2::{Digest,Sha256};
const DESCRIPTION: &str = "Copia privada de Me gusta administrada por Surco. Se actualiza al reproducir desde Surco; tus favoritos originales no se modifican.";
fn record_path() -> PathBuf { home().join(".config/surco-beta/spotify-web/likes-playlist.json") }
fn lock_file() -> Result<fs::File,String> {
    let path=record_path().with_extension("lock");
    private(path.parent().unwrap()).map_err(|_|"No se pudo abrir la copia privada.")?;
    use crate::platform::PrivateOptions;
    fs::OpenOptions::new().create(true).append(true).private_mode(0o600).open(path).map_err(|_|"No se pudo abrir la copia privada.".into())
}
fn save(value: &Value) -> Result<(),String> {
    let path=record_path();
    private(path.parent().unwrap()).map_err(|_|"No se pudo guardar la referencia de la copia privada.")?;
    use std::io::Write;
    use crate::platform::PrivateOptions;
    let temp=path.with_extension("tmp");
    let mut file=fs::OpenOptions::new().create(true).truncate(true).write(true).private_mode(0o600).open(&temp).map_err(|_|"No se pudo guardar la copia privada.")?;
    file.write_all(value.to_string().as_bytes()).and_then(|_|file.sync_all()).and_then(|_|fs::rename(temp,path)).map_err(|_|"No se pudo guardar la copia privada.".into())
}
pub fn forget() -> Result<(),String> {
    let lock=lock_file()?;
    lock.try_lock().map_err(|_|"Espera a que termine la actualización de la copia privada.")?;
    match fs::remove_file(record_path()) { Ok(())=>Ok(()),Err(e) if e.kind()==ErrorKind::NotFound=>Ok(()),Err(_)=>Err("No se pudo desvincular la copia.".into()) }
}
pub fn prepare(body: Value, cancel: &AtomicBool) -> Result<Value,String> {
    if body["uris"].is_null() { return Ok(body); }
    let lock=lock_file()?;
    lock.lock().map_err(|_|"No se pudo bloquear la copia privada para actualizarla.")?;
    let mut record=fs::read(record_path()).ok().and_then(|b|serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    sync(body,&mut record,cancel,web::api,save)
}
fn sync(body:Value,record:&mut Value,cancel:&AtomicBool,mut api:impl FnMut(&str,&str,Option<&Value>)->Result<Value,String>,mut persist:impl FnMut(&Value)->Result<(),String>) -> Result<Value,String> {
    let check=|| if cancel.load(Ordering::Relaxed) {Err("Preparación cancelada. La copia puede estar incompleta; vuelve a reproducir para actualizarla.".to_owned())}else{Ok(())};
    check()?;
    let tracks=body["uris"].as_array().ok_or("No se encontró la lista de favoritos.")?;
    if tracks.is_empty() || tracks.len()>10_000 { return Err("La copia privada admite de 1 a 10,000 canciones. No se ha iniciado una lista incompleta.".into()); }
    let profile=api("GET","me",None)?;
    let owner=profile["id"].as_str().filter(|s|!s.is_empty()).ok_or("No se pudo identificar la cuenta de Spotify.")?;
    let previous=record["owner"]==owner;
    let id=record["id"].as_str().filter(|s|s.len()==22 && s.bytes().all(|b|b.is_ascii_alphanumeric()));
    let mut snapshot=String::new();
    let id=if previous && id.is_some() {
        let id=id.unwrap().to_owned();
        let info=api("GET",&format!("playlists/{id}?fields=owner(id),public,description,snapshot_id"),None)
            .map_err(|_|"No se pudo comprobar la copia privada. Si la eliminaste, abre Cuenta → Desvincular copia de Me gusta; si no, revisa la conexión.")?;
        if info["owner"]["id"]!=owner || info["public"]!=false || info["description"]!=DESCRIPTION {
            return Err("La copia cambió de propietario, privacidad o descripción. No se modificó. Desvincúlala en Cuenta para preparar otra copia privada.".into());
        }
        snapshot=info["snapshot_id"].as_str().unwrap_or_default().into();
        id
    } else {
        check()?;
        let created=api("POST","me/playlists",Some(&json!({"name":"Surco · Me gusta","public":false,"collaborative":false,"description":DESCRIPTION})))?;
        let id=created["id"].as_str().filter(|s|s.len()==22&&s.bytes().all(|b|b.is_ascii_alphanumeric())).ok_or("Spotify no confirmó la creación de la copia privada.")?.to_owned();
        *record=json!({"owner":owner,"id":id,"complete":false});
        persist(record)?;
        id
    };
    let fingerprint=format!("{:x}",Sha256::digest(body["uris"].to_string().as_bytes()));
    if record["fingerprint"]!=fingerprint || record["complete"]!=true || snapshot.is_empty() || record["snapshot"]!=snapshot {
        record["complete"]=json!(false);
        persist(record)?;
        for (i,chunk) in tracks.chunks(100).enumerate() {
            check()?;
            let result=api(if i==0{"PUT"}else{"POST"},&format!("playlists/{id}/items"),Some(&json!({"uris":chunk})))
                .map_err(|e|format!("La copia no terminó de actualizarse. No se inició la reproducción. {e}"))?;
            snapshot=result["snapshot_id"].as_str().unwrap_or_default().into();
        }
        record["complete"]=json!(true);
        record["fingerprint"]=json!(fingerprint);
        record["snapshot"]=json!(snapshot);
        persist(record)?;
    }
    check()?;
    Ok(json!({"context_uri":format!("spotify:playlist:{id}"),"offset":body["offset"],"position_ms":0}))
}
#[cfg(test)]
mod tests {
    use super::*;
    const ID:&str="0123456789012345678901";
    fn body()->Value {json!({"uris":(0..2751).map(|i|format!("spotify:track:{i:022}")).collect::<Vec<_>>(),"offset":{"position":2501}})}
    #[test]
    fn full_private_context_is_written_in_order_and_reused() {
        let mut state=Value::Null;
        let mut actual=Vec::new();
        let mut writes=0;
        let out=sync(body(),&mut state,&AtomicBool::new(false),|method,path,b| {
            match (method,path) {
                ("GET","me")=>Ok(json!({"id":"fixture"})),
                ("POST","me/playlists")=>{assert_eq!(b.unwrap()["public"],false);Ok(json!({"id":ID}))},
                (_,p) if p.ends_with("/items")=>{
                    let a=b.unwrap()["uris"].as_array().unwrap();assert!(a.len()<=100);
                    assert_eq!(method,if writes==0{"PUT"}else{"POST"});writes+=1;actual.extend(a.clone());Ok(json!({"snapshot_id":"complete"}))
                },
                _=>panic!("Unexpected request")
            }
        },|_|Ok(())).unwrap();
        assert_eq!(actual,body()["uris"].as_array().unwrap().clone());
        assert_eq!(writes,28);
        assert_eq!(out["context_uri"],format!("spotify:playlist:{ID}"));
        assert_eq!(out["offset"]["position"],2501);
        assert!(out["uris"].is_null());
        assert_eq!(sync(body(),&mut state,&AtomicBool::new(false),|m,p,_| {
            assert_eq!(m,"GET");
            Ok(if p=="me" {json!({"id":"fixture"})}else{json!({"owner":{"id":"fixture"},"public":false,"description":DESCRIPTION,"snapshot_id":"complete"})})
        },|_|panic!("Unchanged copy should not be written")).unwrap(),out);
    }
    #[test]
    fn incomplete_copy_is_not_played_and_other_playlists_are_not_modified() {
        let mut state=json!({"owner":"fixture","id":ID,"complete":true});
        assert!(sync(body(),&mut state,&AtomicBool::new(false),|m,p,_| {
            assert_eq!(m,"GET");
            Ok(if p=="me"{json!({"id":"fixture"})}else{json!({"owner":{"id":"someone-else"},"public":false,"description":DESCRIPTION})})
        },|_|panic!("Must not save")).is_err());
        let mut state=Value::Null;let mut writes=0;
        assert!(sync(body(),&mut state,&AtomicBool::new(false),|m,p,_| {
            if p=="me" {return Ok(json!({"id":"fixture"}));}
            if p=="me/playlists" {return Ok(json!({"id":ID}));}
            writes+=1;if m=="POST" {Err("Connection lost".into())}else{Ok(json!({"snapshot_id":"partial"}))}
        },|_|Ok(())).is_err());
        assert_eq!(writes,2);assert_eq!(state["complete"],false);
    }
}
