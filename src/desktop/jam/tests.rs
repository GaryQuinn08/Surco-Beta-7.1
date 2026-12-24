use super::*;
use std::{fs, thread};

struct Pair {
    host: Desktop,
    guest: Desktop,
    ctx: egui::Context,
    folder: PathBuf,
}

impl Drop for Pair {
    fn drop(&mut self) {
        for name in ["uno.wav", "dos.wav"] {
            let _ = fs::remove_file(self.folder.join(name));
        }
        let _ = fs::remove_dir(&self.folder);
    }
}

fn silent_wav() -> Vec<u8> {
    let rate = 44100_u32;
    let size = rate * 2 * 24;
    let mut wav = Vec::new();
    wav.extend(b"RIFF");
    wav.extend((36 + size).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    wav.extend(1_u16.to_le_bytes());
    wav.extend(1_u16.to_le_bytes());
    wav.extend(rate.to_le_bytes());
    wav.extend((2 * rate).to_le_bytes());
    wav.extend(2_u16.to_le_bytes());
    wav.extend(16_u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(size.to_le_bytes());
    wav.resize(44 + size as usize, 0);
    wav
}

impl Pair {
    fn new() -> Self {
        let folder = std::env::temp_dir().join(format!("surco-jam-{}", random_id().unwrap()));
        fs::create_dir(&folder).unwrap();
        for file in ["uno.wav", "dos.wav"] {
            fs::write(folder.join(file), silent_wav()).unwrap();
        }
        let ctx = egui::Context::default();
        let make = |name: &str| {
            let cc = eframe::CreationContext::_new_kittest(ctx.clone());
            let mut app = Desktop::new(&cc, Some(folder.clone()));
            app.scan = None;
            app.audio = Some(Audio::new(Some(c"null")).unwrap());
            app.jam_name = name.to_owned();
            app
        };
        let mut host = make("Ana");
        let mut guest = make("Luis");
        let mut songs = scan(&folder).unwrap().songs;
        host.library.push(songs.pop().unwrap());
        guest.library.push(songs.pop().unwrap());
        Self {
            host,
            guest,
            ctx,
            folder,
        }
    }

    fn wait(&mut self, description: &str, check: impl Fn(&Desktop, &Desktop) -> bool) {
        let started = Instant::now();
        let deadline = started
            + Duration::from_secs(if description.starts_with("audio") {
                8
            } else {
                28
            });
        loop {
            for client in [&mut self.host, &mut self.guest] {
                client.poll_audio(&self.ctx);
                client.update_jam(&self.ctx);
            }
            if check(&self.host, &self.guest) {
                eprintln!("{description} en {:?}", started.elapsed());
                return;
            }
            assert!(
                Instant::now() < deadline,
                "{description}: host={:?} guest={:?} times={:?}",
                self.host.message,
                self.guest.message,
                (self.host.elapsed, self.guest.elapsed)
            );
            thread::sleep(Duration::from_millis(20));
        }
    }
}

fn exercise(remote: bool) {
    let mut pair = Pair::new();
    pair.host.queue = pair.host.library.clone();
    pair.host.position = Some(0);
    pair.host.start_jam(&pair.ctx, Start::Host { remote });
    pair.wait("crear sala", |host, _| {
        host.jam.as_ref().is_some_and(|r| r.code.is_some())
    });
    let code = pair.host.jam.as_ref().unwrap().code.clone().unwrap();
    pair.guest.start_jam(&pair.ctx, Start::Join(code));
    pair.wait("enlace", |h, g| {
        [h, g]
            .iter()
            .all(|app| app.jam.as_ref().is_some_and(|r| r.connected()))
    });
    assert!(
        pair.host
            .jam
            .as_ref()
            .unwrap()
            .network
            .shares
            .read()
            .unwrap()
            .is_empty()
    );
    pair.host.add_to_jam(0);
    pair.guest.add_to_jam(0);
    pair.wait("dos bibliotecas", |h, g| {
        h.queue.len() == 2 && g.queue.len() == 2
    });
    assert_eq!(pair.host.queue[0].title, pair.guest.queue[0].title);
    assert_eq!(pair.host.queue[1].title, pair.guest.queue[1].title);
    assert_ne!(pair.host.queue[0].title, pair.host.queue[1].title);
    assert!(
        pair.guest.queue[0].path.starts_with("http:")
            && pair.host.queue[1].path.starts_with("http:")
    );
    // Only the guest applies an EQ. The shared clock and source must remain independent.
    pair.guest.config.equalizer.select(1);
    pair.guest
        .audio
        .as_ref()
        .unwrap()
        .equalize(&pair.guest.config.equalizer)
        .unwrap();
    assert!(!pair.host.config.equalizer.enabled);
    pair.host.control(Control::Toggle);
    pair.wait("audio del anfitrión", |h, g| {
        h.position == Some(0)
            && g.position == Some(0)
            && h.playing
            && g.playing
            && !h.paused
            && !g.paused
            && h.elapsed > 1.
            && g.elapsed > 1.
            && h.elapsed < 6.
            && g.elapsed < 6.
            && (h.elapsed - g.elapsed).abs() < 0.45
    });
    pair.guest.control(Control::Toggle);
    pair.wait("pausa", |h, g| h.paused && g.paused);
    pair.host.control(Control::Seek(10.0));
    pair.wait("salto", |h, g| {
        h.elapsed > 9.4 && g.elapsed > 9.4 && (h.elapsed - g.elapsed).abs() < 0.45
    });
    pair.guest.control(Control::Toggle);
    pair.wait("reanudar", |h, g| {
        !h.paused && !g.paused && g.elapsed > 10.5
    });
    pair.host.jam.as_mut().unwrap().permitted = false;
    pair.wait("permisos", |_, g| !g.jam.as_ref().unwrap().permitted);
    pair.guest.add_to_jam(0);
    pair.wait("aporte sin permiso de control", |h, g| {
        h.queue.len() == 3 && g.queue.len() == 3
    });
    pair.host.jam_queue_action(2, true);
    pair.wait("quitar duplicado", |h, g| {
        h.queue.len() == 2 && g.queue.len() == 2
    });
    pair.guest
        .jam
        .as_ref()
        .unwrap()
        .network
        .send(Packet::Control(Control::Next));
    pair.guest.vote(true);
    pair.wait("voto del invitado", |h, _| h.jam.as_ref().unwrap().votes[1]);
    assert_eq!(pair.host.position, Some(0));
    pair.host.vote(false);
    pair.wait("audio del invitado", |h, g| {
        h.position == Some(1)
            && g.position == Some(1)
            && h.playing
            && g.playing
            && !h.paused
            && !g.paused
            && h.elapsed > 1.
            && g.elapsed > 1.
            && h.elapsed < 6.
            && g.elapsed < 6.
            && (h.elapsed - g.elapsed).abs() < 0.45
    });
    pair.guest
        .jam
        .as_ref()
        .unwrap()
        .network
        .send(Packet::Reaction(1));
    pair.wait("reacción", |h, _| {
        h.jam.as_ref().unwrap().reaction.is_some()
    });
    pair.host.jam_queue_action(0, true);
    pair.wait("quitar", |h, g| h.queue.len() == 1 && g.queue.len() == 1);
    assert!(
        pair.host
            .jam
            .as_ref()
            .unwrap()
            .network
            .shares
            .read()
            .unwrap()
            .is_empty()
    );
    pair.host.leave_jam("Fin");
    pair.wait("salida", |_, g| g.jam.is_none());
    assert_eq!(pair.host.queue[0].id, pair.host.library[0].id);
    assert_eq!(pair.host.position, Some(0));
    assert!(!pair.host.playing && pair.guest.queue.is_empty());
}

#[test]
fn local_two_players() {
    exercise(false);
}

#[test]
#[ignore = "uses the public iroh relay network with generated silent audio"]
fn remote_two_players() {
    exercise(true);
}
