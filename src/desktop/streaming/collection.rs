// The helper emits small batches. Only offsets and two recently displayed
// batches stay resident. The temporary file has no directory entry on Linux.
use super::*;
use std::{
    cell::RefCell,
    collections::VecDeque,
    fs::{File, OpenOptions},
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    sync::Arc,
};
const DISK: &str = "No se pudo abrir la lista temporal. Comprueba el espacio disponible.";
#[derive(Default)]
pub(super) struct Collection {
    file: Option<File>,
    blocks: Vec<(usize, u64, usize)>,
    cached: RefCell<VecDeque<(usize, Arc<[Track]>)>>,
    pub len: usize,
}
fn temporary() -> Result<File> {
    let mut nonce = [0; 16];
    getrandom::fill(&mut nonce).map_err(|_| DISK)?;
    let path = std::env::temp_dir().join(format!("surco-{}", surco::hex(nonce)));
    let mut open = OpenOptions::new();
    open.read(true).write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        open.mode(0o600);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        open.custom_flags(0x04000000);
    }
    let file = open.open(&path).map_err(|_| DISK)?;
    #[cfg(unix)]
    std::fs::remove_file(path).map_err(|_| DISK)?;
    Ok(file)
}
impl Collection {
    fn append(&mut self, tracks: &[Track]) -> Result<()> {
        if tracks.is_empty() {
            return Ok(());
        }
        if self.file.is_none() {
            self.file = Some(temporary()?);
        }
        let file = self.file.as_mut().unwrap();
        let bytes = serde_json::to_vec(tracks).map_err(|_| DISK)?;
        let pos = file.seek(SeekFrom::End(0)).map_err(|_| DISK)?;
        file.write_all(&bytes).map_err(|_| DISK)?;
        self.blocks.push((self.len, pos, bytes.len()));
        self.len += tracks.len();
        Ok(())
    }
    fn block(&self, n: usize) -> Result<Arc<[Track]>> {
        let mut cache = self.cached.borrow_mut();
        if let Some((_, items)) = cache.iter().find(|(k, _)| *k == n) {
            return Ok(items.clone());
        }
        let (_, pos, size) = self.blocks[n];
        let mut f = self.file.as_ref().ok_or(DISK)?;
        let mut buf = vec![0u8; size];
        f.seek(SeekFrom::Start(pos))
            .and_then(|_| f.read_exact(&mut buf))
            .map_err(|_| DISK)?;
        let items: Arc<[Track]> = serde_json::from_slice::<Vec<Track>>(&buf)
            .map_err(|_| DISK)?
            .into();
        if cache.len() >= 2 {
            cache.pop_front();
        }
        cache.push_back((n, items.clone()));
        Ok(items)
    }
    pub fn get(&self, i: usize) -> Option<Track> {
        if i >= self.len {
            return None;
        }
        let n = self.blocks.partition_point(|b| b.0 <= i).checked_sub(1)?;
        self.block(n).ok()?.get(i - self.blocks[n].0).cloned()
    }
    pub fn queue(&self) -> Result<Vec<Song>> {
        let mut songs = Vec::with_capacity(self.len);
        for n in 0..self.blocks.len() {
            songs.extend(self.block(n)?.iter().map(Track::song));
        }
        Ok(songs)
    }
}
pub(super) fn read(pipe: impl Read) -> Result<Library> {
    let mut reader = BufReader::new(pipe);
    let mut collection = Collection::default();
    let mut filter = crate::list_filter::ListFilter::default();
    let mut line = Vec::new();
    loop {
        line.clear();
        let n = reader
            .by_ref()
            .take(1024000)
            .read_until(b'\n', &mut line)
            .map_err(|_| NETWORK)?;
        if n == 0 || n >= 1024000 {
            return Err(NETWORK);
        }
        let mut lib: Library = serde_json::from_slice(&line).map_err(|_| NETWORK)?;
        if let Some(mut batch) = lib.batch.take() {
            if batch.len() > 50 {
                return Err(NETWORK);
            }
            batch.retain(|t| t.music && safe(&t.id) && !t.title.is_empty());
            for (i, t) in batch.iter().enumerate() {
                filter.add(collection.len + i, &t.title, &t.artist);
            }
            collection.append(&batch)?;
            continue;
        }
        if lib.mode.is_empty() && lib.error.is_empty() {
            return Err(NETWORK);
        }
        lib.total = collection.len;
        lib.rows = collection;
        lib.filter = filter;
        return Ok(lib);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn large_playlist_has_bounded_cache_and_complete_queue() {
        let mut input = Vec::new();
        for start in (0..2751).step_by(50) {
            let rows: Vec<_> = (start..(start + 50).min(2751))
                .map(|i| Track {
                    id: format!("{i:011}"),
                    title: format!("東京 {i}"),
                    music: true,
                    ..Default::default()
                })
                .collect();
            writeln!(input, "{}", serde_json::json!({"batch":rows})).unwrap();
        }
        writeln!(
            input,
            "{}",
            serde_json::json!({"mode":"tracks","key":"list"})
        )
        .unwrap();
        let lib = read(&input[..]).unwrap();
        assert_eq!(lib.total, 2751);
        for i in [2750, 0, 49, 50, 999, 1000, 2501, 1] {
            assert_eq!(lib.rows.get(i).unwrap().title, format!("東京 {i}"));
            assert!(lib.rows.cached.borrow().len() <= 2);
        }
        assert!(lib.rows.get(2751).is_none());
        let queue = lib.rows.queue().unwrap();
        assert_eq!(queue.len(), 2751);
        assert_eq!(queue[50].title, "東京 50");
        assert_eq!(queue[2750].title, "東京 2750");
    }
    #[test]
    fn filtered_batches_and_incomplete_response() {
        let input = concat!(
            r#"{"batch":[{"id":"12345678901","music":false,"title":"Vlog"}]}"#,
            "\n",
            r#"{"batch":[]}"#,
            "\n"
        );
        assert!(read(input.as_bytes()).is_err());
        let complete = format!("{input}{{\"mode\":\"tracks\"}}\n");
        assert_eq!(read(complete.as_bytes()).unwrap().total, 0);
    }
}
