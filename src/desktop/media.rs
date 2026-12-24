// Keep the session bus connection alive only while the player has an active source.
use super::*;
use serde_json::json;
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, Stdio},
};
#[derive(Default)]
pub(super) struct Keys {
    bridge: Option<Bridge>,
    retry: Option<Instant>,
}
struct Bridge {
    child: Child,
    commands: Receiver<String>,
    last: String,
    sent: Instant,
}
impl Drop for Bridge {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Bridge {
    fn start(ctx: &egui::Context) -> Option<Self> {
        let mut child = Command::new("/usr/bin/python3")
            .args(["-IB", "-c", include_str!("../../linux/media_keys.py")])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let output = child.stdout.take()?;
        let (tx, commands) = mpsc::sync_channel(32);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            for row in BufReader::new(output)
                .lines()
                .map_while(std::result::Result::ok)
            {
                if tx.send(row).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Some(Self {
            child,
            commands,
            last: String::new(),
            sent: Instant::now(),
        })
    }
}
impl Desktop {
    pub(super) fn media_keys(&mut self, ctx: &egui::Context) {
        let spotify = self.spotify.running();
        if (!spotify && !self.playing && !self.streams.loading())
            || std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none()
        {
            self.keys.bridge = None;
            return;
        }
        if self.keys.bridge.is_none() {
            if self.keys.retry.is_some_and(|at| at > Instant::now()) {
                return;
            }
            self.keys.retry = None;
            self.keys.bridge = Bridge::start(ctx);
            if self.keys.bridge.is_none() {
                self.keys.retry = Some(Instant::now() + Duration::from_secs(30));
                return;
            }
        }
        for _ in 0..32 {
            let Some(message) = self
                .keys
                .bridge
                .as_ref()
                .and_then(|b| b.commands.try_recv().ok())
            else {
                break;
            };
            let Some((action, arg)) = message.split_once(' ') else {
                continue;
            };
            let Ok(v) = arg.parse::<f64>() else {
                continue;
            };
            if !v.is_finite() {
                continue;
            }
            if spotify {
                self.spotify.media_action(action, v);
                continue;
            }
            match action {
                "next" => self.control(Control::Next),
                "previous" => self.control(Control::Previous),
                "toggle" => self.control(Control::Toggle),
                "play" if self.paused || (!self.playing && !self.streams.loading()) => {
                    self.control(Control::Toggle)
                }
                "pause" if self.playing && !self.paused => self.control(Control::Toggle),
                "stop" if self.jam.is_none() => self.stop_track(),
                "seek" | "relative" if self.duration > 0. => {
                    let dest = if action == "relative" {
                        self.elapsed + v
                    } else {
                        v
                    };
                    self.control(Control::Seek(dest.clamp(0., self.duration)));
                }
                "volume" => {
                    self.volume = (v.clamp(0., 1.) * 100.) as f32;
                    if let Some(audio) = &self.audio {
                        let _ = audio.volume(self.volume);
                    }
                }
                _ => {}
            }
        }
        let Some(bridge) = self.keys.bridge.as_mut() else {
            return;
        };
        if bridge.sent.elapsed() < Duration::from_millis(160) && !bridge.last.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(165));
            return;
        }
        bridge.sent = Instant::now();
        let info = if spotify {
            self.spotify.media_state()
        } else {
            let Some(i) = self.position else {
                return;
            };
            let Some(song) = self.queue.get(i) else {
                return;
            };
            json!({"track":i,"title":song.title,"artist":song.artist,
                "duration":self.duration,"position":(self.elapsed*2.).floor()/2.,
                "volume":self.volume/100.,"status":if self.paused{"Paused"}else if self.playing{"Playing"}else{"Stopped"},
                "next":i+1<self.queue.len()||self.repeat||(!self.config.yt_autoplay_off&&self.jam.is_none()&&song.id.starts_with("yt:"))})
        };
        let row = info.to_string();
        if row != bridge.last {
            if !bridge
                .child
                .stdin
                .as_mut()
                .is_some_and(|input| writeln!(input, "{row}").is_ok())
            {
                self.keys.bridge = None;
                self.keys.retry = Some(Instant::now() + Duration::from_secs(30));
                return;
            }
            bridge.last = row;
        }
    }
}
