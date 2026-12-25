use std::{fs, path::PathBuf, time::{SystemTime, UNIX_EPOCH}};
use surco::scan;

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("surco-folder-{}-{stamp}", std::process::id()));
        fs::create_dir(&root).unwrap();
        Self(root)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

#[test]
fn scans_nested_folders_with_spaces_and_accents_without_modifying_files() {
    let fixture = Fixture::new();
    let folder = fixture.0.join("Música de prueba").join("Álbum uno");
    fs::create_dir_all(&folder).unwrap();
    let audio = folder.join("Canción de prueba.WAV");
    // Minimal valid mono PCM WAV containing one silent sample, not user audio.
    let wav = b"RIFF\x26\x00\x00\x00WAVEfmt \x10\x00\x00\x00\x01\x00\x01\x00\x40\x1f\x00\x00\x80\x3e\x00\x00\x02\x00\x10\x00data\x02\x00\x00\x00\x00\x00";
    fs::write(&audio, wav).unwrap();
    fs::write(folder.join("ignorar.txt"), b"no audio").unwrap();
    let root = fixture.0.canonicalize().unwrap();
    let actual = scan(&root).unwrap();
    assert_eq!(actual.songs.len(), 1);
    assert_eq!(actual.songs[0].title, "Canción de prueba");
    assert_eq!(actual.songs[0].format, "WAV");
    assert_eq!(actual.by_id.get(&actual.songs[0].id), Some(&0));
    assert_eq!(fs::read(audio).unwrap(), wav);
    assert_eq!(scan(&root).unwrap().songs[0].id, actual.songs[0].id);
}

#[test]
fn distinguishes_empty_folder_from_invalid_path() {
    let fixture = Fixture::new();
    assert!(scan(&fixture.0).unwrap().songs.is_empty());
    assert!(scan(&fixture.0.join("no existe")).is_err());
    let file = fixture.0.join("archivo.txt");
    fs::write(&file, b"not a directory").unwrap();
    assert!(scan(&file).is_err());
}
