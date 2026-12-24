// Dedicated PipeWire client. Only the Soloist process launched by this Beta
// targets the virtual sink. Never change the user's default device.
use super::*;
pub(super) struct Output {
    child: Child,
    pub name: String,
    id: u64,
    applied: Option<equalizer::Equalizer>,
    failed:bool,
}
impl Drop for Output {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Output {
    pub fn open(dir: &Path) -> Option<Self> {
        let tag = format!("surco.beta.{:016x}", getrandom::u64().ok()?);
        let name = format!("{tag}.in");
        let mut nodes = vec![
            json!({"type":"builtin","name":"gain","label":"linear","control":{"Mult":1.0,"Add":0.0}}),
        ];
        let mut links = Vec::new();
        for (i, freq) in equalizer::FREQUENCIES.iter().enumerate() {
            let prev = nodes.last()?["name"].as_str()?;
            links.push(json!({"output":format!("{prev}:Out"),"input":format!("band{i}:In")}));
            nodes.push(json!({"type":"builtin","name":format!("band{i}"),"label":"bq_peaking","control":{"Freq":*freq as f64,"Q":1.41,"Gain":0.0}}));
        }
        let config = json!({
            "context.properties":{"log.level":0},
            "context.spa-libs":{"audio.convert.*":"audioconvert/libspa-audioconvert","support.*":"support/libspa-support"},
            "context.modules":[
                {"name":"libpipewire-module-protocol-native"},
                {"name":"libpipewire-module-client-node"},
                {"name":"libpipewire-module-adapter"},
                {"name":"libpipewire-module-filter-chain","args":{
                    "node.description":"Surco Beta · Spotify","media.name":"Surco Beta · Spotify",
                    "filter.graph":{"nodes":nodes,"links":links},"audio.channels":2,"audio.position":["FL","FR"],
                    "capture.props":{"node.name":name,"media.class":"Audio/Sink","priority.session":1,"node.virtual":true},
                    "playback.props":{"node.name":format!("{tag}.out"),"node.passive":true}
                }}
            ]
        });
        if !Path::new("/usr/bin/pw-cli").exists() || !Path::new("/usr/bin/pw-dump").exists() {
            return None;
        }
        let path = dir.join(format!("{tag}.conf"));
        fs::write(&path, config.to_string()).ok()?;
        let result = Self::launch(&path, name);
        let _ = fs::remove_file(path);
        result
    }
    fn launch(path: &Path, name: String) -> Option<Self> {
        let child = Command::new("/usr/bin/pipewire")
            .arg("-c")
            .arg(path)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .ok()?;
        let mut out = Self {
            child,
            name,
            id: 0,
            applied: None,failed:false,
        };
        for _ in 0..8 {
            thread::sleep(Duration::from_millis(35));
            if out.child.try_wait().ok()?.is_some() {
                return None;
            }
            let dump = Command::new("timeout")
                .args(["1", "/usr/bin/pw-dump"])
                .output()
                .ok()?;
            if !dump.status.success() {
                return None;
            }
            let data: Value = serde_json::from_slice(&dump.stdout).ok()?;
            if let Some(id) = data
                .as_array()?
                .iter()
                .find(|n| n["info"]["props"]["node.name"] == out.name)
                .and_then(|n| n["id"].as_u64())
            {
                out.id = id;
                return Some(out);
            }
        }
        None
    }
    pub fn apply(&mut self, eq: equalizer::Equalizer) -> bool {
        if self.applied == Some(eq) {
            return !self.failed;
        }
        if !matches!(self.child.try_wait(), Ok(None)) {
            return false;
        }
        let (preamp, bands) = eq.spotify_gains();
        let mut params = format!(
            "{{ params = [ \"gain:Mult\" {:.6}",
            10f32.powf(preamp as f32 / 20.)
        );
        for (i, db) in bands.iter().enumerate() {
            params.push_str(&format!(" \"band{i}:Gain\" {db}.0"));
        }
        params.push_str(" ] }");
        let ok = Command::new("timeout")
            .args([
                "1",
                "/usr/bin/pw-cli",
                "set-param",
                &self.id.to_string(),
                "Props",
                &params,
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        self.applied = Some(eq);
        self.failed=!ok;
        ok
    }
}
