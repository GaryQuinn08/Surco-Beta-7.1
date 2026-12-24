use libloading::Library;
use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    path::Path,
    ptr::{self, NonNull},
};

const EVENT_NONE: c_int = 0;
const EVENT_END_FILE: c_int = 7;
const FORMAT_FLAG: c_int = 3;
const FORMAT_DOUBLE: c_int = 5;
const END_EOF: c_int = 0;
const END_ERROR: c_int = 4;

#[repr(C)]
struct Event {
    kind: c_int,
    error: c_int,
    reply: u64,
    data: *const c_void,
}

#[repr(C)]
struct EndFile {
    reason: c_int,
}

type Handle = *mut c_void;
type SetString = unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int;

struct Api {
    create: unsafe extern "C" fn() -> Handle,
    initialize: unsafe extern "C" fn(Handle) -> c_int,
    destroy: unsafe extern "C" fn(Handle),
    option: SetString,
    property: SetString,
    get: unsafe extern "C" fn(Handle, *const c_char, c_int, *mut c_void) -> c_int,
    command: unsafe extern "C" fn(Handle, *const *const c_char) -> c_int,
    wait: unsafe extern "C" fn(Handle, f64) -> *const Event,
    _library: Library,
}

impl Api {
    fn load() -> Result<Self, String> {
        // Both desktop packages use the libmpv v2 client ABI.
        unsafe {
            #[cfg(windows)]
            let lib = std::env::current_exe()
                .map_err(|_| "No se encontró Surco.")?
                .with_file_name("libmpv-2.dll");
            #[cfg(not(windows))]
            let lib = "libmpv.so.2";
            let library = Library::new(lib).map_err(|_| crate::platform::AUDIO_ERROR.to_owned())?;
            fn find<T: Copy>(library: &Library, name: &[u8]) -> Result<T, String> {
                // The caller declares each exported symbol using its client.h signature.
                unsafe { library.get::<T>(name).map(|symbol| *symbol) }
                    .map_err(|error| format!("No se pudo abrir el motor de audio: {error}"))
            }
            Ok(Self {
                create: find(&library, b"mpv_create")?,
                initialize: find(&library, b"mpv_initialize")?,
                destroy: find(&library, b"mpv_terminate_destroy")?,
                option: find(&library, b"mpv_set_option_string")?,
                property: find(&library, b"mpv_set_property_string")?,
                get: find(&library, b"mpv_get_property")?,
                command: find(&library, b"mpv_command")?,
                wait: find(&library, b"mpv_wait_event")?,
                _library: library,
            })
        }
    }
}

pub enum PlaybackEvent {
    Finished,
    Error,
}

pub struct Audio {
    api: Api,
    handle: NonNull<c_void>,
}

impl Audio {
    pub fn new(device: Option<&CStr>) -> Result<Self, String> {
        Self::configured(device, |_| Ok(()))
    }

    fn configured(
        device: Option<&CStr>,
        configure: impl FnOnce(&Audio) -> Result<(), String>,
    ) -> Result<Self, String> {
        let api = Api::load()?;
        // mpv_create returns an owned handle. Drop terminates it before unloading the library.
        let handle = NonNull::new(unsafe { (api.create)() })
            .ok_or_else(|| "No se pudo crear el reproductor de audio.".to_owned())?;
        let audio = Self { api, handle };
        for (name, value) in [
            (c"vid", c"no"),
            (c"audio-display", c"no"),
            (c"network-timeout", c"7"),
            (c"demuxer-max-bytes", c"2097152"),
            (c"demuxer-max-back-bytes", c"262144"),
            (c"cache-secs", c"5"),
            (c"ytdl", c"no"),
            (c"tls-verify", c"yes"),
        ] {
            audio.option(name, value)?;
        }
        if let Some(device) = device {
            audio.option(c"ao", device)?;
        }
        configure(&audio)?;
        // Options have been applied to the live, uninitialized handle.
        status(unsafe { (audio.api.initialize)(handle.as_ptr()) })?;
        Ok(audio)
    }

    #[cfg(test)]
    pub fn capture(path: &Path) -> Self {
        let path = CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
        Self::configured(Some(c"pcm"), |audio| {
            audio.option(c"ao-pcm-file", &path)?;
            audio.option(c"audio-format", c"s16")
        })
        .unwrap()
    }

    fn option(&self, name: &CStr, value: &CStr) -> Result<(), String> {
        // Both C strings and the handle remain valid through this synchronous call.
        status(unsafe { (self.api.option)(self.handle.as_ptr(), name.as_ptr(), value.as_ptr()) })
    }

    fn set(&self, name: &CStr, value: &CStr) -> Result<(), String> {
        // Both C strings and the handle remain valid through this synchronous call.
        status(unsafe { (self.api.property)(self.handle.as_ptr(), name.as_ptr(), value.as_ptr()) })
    }

    fn command(&self, arguments: &[&CStr]) -> Result<(), String> {
        let arguments = arguments
            .iter()
            .map(|value| value.as_ptr())
            .chain(std::iter::once(ptr::null()))
            .collect::<Vec<_>>();
        // The string pointers are borrowed and the argument vector ends with a null pointer.
        status(unsafe { (self.api.command)(self.handle.as_ptr(), arguments.as_ptr()) })
    }

    fn load_file(&self, path: &Path) -> Result<(), String> {
        #[cfg(windows)]
        let clean = crate::windows::plain_path(path);
        #[cfg(windows)]
        let path = clean.as_path();
        let path = CString::new(path.as_os_str().as_encoded_bytes())
            .map_err(|_| "La ruta de la canción no es válida.".to_owned())?;
        self.command(&[c"loadfile", &path, c"replace"])?;
        self.set_paused(false)
    }

    pub fn stop(&self) -> Result<(), String> {
        self.command(&[c"stop"])
    }

    pub fn load(&self, path: &Path, format: &str) -> Result<(), String> {
        // Restrict peer data to media demuxers and always select the next format.
        // libmpv treats a reset to "" as an unknown format after an explicit selection.
        let kind = match format {
            "MP3" => "mp3",
            "FLAC" => "flac",
            "WAV" => "wav",
            "OGG" | "OPUS" => "ogg",
            "AAC" => "mov",
            "ADTS" => "aac",
            "YTM-WEBM" => "matroska",
            _ => return Err("Formato de audio no admitido.".to_owned()),
        };
        self.set(c"demuxer", c"lavf")?;
        self.set(c"demuxer-lavf-format", &CString::new(kind).unwrap())?;
        self.load_file(path)
    }

    pub fn set_paused(&self, paused: bool) -> Result<(), String> {
        self.set(c"pause", if paused { c"yes" } else { c"no" })
    }

    pub fn paused(&self) -> bool {
        let mut value: c_int = 0;
        // FORMAT_FLAG writes a C int into the supplied output pointer.
        let result = unsafe {
            (self.api.get)(
                self.handle.as_ptr(),
                c"pause".as_ptr(),
                FORMAT_FLAG,
                (&mut value as *mut c_int).cast(),
            )
        };
        result >= 0 && value != 0
    }

    pub fn seconds(&self, name: &CStr) -> Option<f64> {
        let mut value: f64 = 0.0;
        // FORMAT_DOUBLE writes a C double into the supplied output pointer.
        let result = unsafe {
            (self.api.get)(
                self.handle.as_ptr(),
                name.as_ptr(),
                FORMAT_DOUBLE,
                (&mut value as *mut f64).cast(),
            )
        };
        (result >= 0 && value.is_finite()).then_some(value)
    }

    pub fn seek(&self, seconds: f64) -> Result<(), String> {
        let seconds = CString::new(format!("{seconds:.3}")).expect("numeric value");
        self.command(&[c"seek", &seconds, c"absolute+exact"])
    }

    pub fn equalize(&self, eq: &super::equalizer::Equalizer) -> Result<(), String> {
        let filters = CString::new(eq.filters()).expect("numeric filter settings");
        self.set(c"af", &filters)
    }

    pub fn volume(&self, value: f32) -> Result<(), String> {
        let value = CString::new(format!("{:.0}", value.clamp(0.0, 100.0))).expect("numeric value");
        self.set(c"volume", &value)
    }

    pub fn poll(&mut self) -> Option<PlaybackEvent> {
        let mut result = None;
        // This handle has only one event reader. Event data are read before polling again.
        unsafe {
            loop {
                let event = &*(self.api.wait)(self.handle.as_ptr(), 0.0);
                if event.kind == EVENT_NONE {
                    return result;
                }
                if event.kind != EVENT_END_FILE || event.data.is_null() {
                    continue;
                }
                let end = &*event.data.cast::<EndFile>();
                match end.reason {
                    END_EOF => result = Some(PlaybackEvent::Finished),
                    END_ERROR => result = Some(PlaybackEvent::Error),
                    _ => {}
                }
            }
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        // Exactly one Audio owns this handle, and the library is still loaded.
        unsafe { (self.api.destroy)(self.handle.as_ptr()) };
    }
}

fn status(code: c_int) -> Result<(), String> {
    if code < 0 {
        Err(format!("El motor de audio devolvió un error ({code})."))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs, thread,
        time::{Duration, Instant},
    };

    #[test]
    fn plays_seeks_and_pauses_a_local_wav() {
        let path = std::env::temp_dir().join(format!("surco-test-{}.wav", std::process::id()));
        let sample_rate = 8_000_u32;
        let bytes = 4 * sample_rate * 2;
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend((36 + bytes).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16_u32.to_le_bytes());
        wav.extend(1_u16.to_le_bytes());
        wav.extend(1_u16.to_le_bytes());
        wav.extend(sample_rate.to_le_bytes());
        wav.extend((sample_rate * 2).to_le_bytes());
        wav.extend(2_u16.to_le_bytes());
        wav.extend(16_u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend(bytes.to_le_bytes());
        wav.resize(wav.len() + bytes as usize, 0);
        fs::write(&path, wav).unwrap();
        let mut audio = Audio::new(Some(c"null")).unwrap();
        audio.load(&path, "WAV").unwrap();

        fn wait_for(state: &str, mut satisfied: impl FnMut() -> bool) {
            let deadline = Instant::now() + Duration::from_secs(4);
            while !satisfied() {
                assert!(
                    Instant::now() < deadline,
                    "audio did not reach the expected state: {state}"
                );
                thread::sleep(Duration::from_millis(20));
            }
        }

        wait_for("playing", || {
            audio
                .seconds(c"time-pos")
                .is_some_and(|seconds| seconds > 0.0)
        });
        assert_eq!(audio.seconds(c"duration"), Some(4.0));
        audio.set_paused(true).unwrap();
        wait_for("paused", || audio.paused());
        audio.seek(3.0).unwrap();
        wait_for("seek", || {
            audio
                .seconds(c"time-pos")
                .is_some_and(|seconds| (seconds - 3.0).abs() < 0.3)
        });
        audio.set_paused(false).unwrap();
        wait_for("finished", || {
            matches!(audio.poll(), Some(PlaybackEvent::Finished))
        });
        drop(audio);
        fs::remove_file(path).unwrap();
    }
}
