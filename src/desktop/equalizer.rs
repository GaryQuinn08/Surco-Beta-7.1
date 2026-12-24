use super::*;
use egui::{Rect, Sense, pos2, vec2};
use widgets::{Icon, area, button, center_text, hit, icon, text};

pub(super) const FREQUENCIES: [u16; 10] = [31, 63, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
const LABELS: [&str; 10] = [
    "31", "63", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];

#[derive(Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct Curve {
    bands: [i8; 10],
    preamp: i8,
}

const PRESETS: [(&str, Curve); 7] = [
    (
        "Plano",
        Curve {
            bands: [0; 10],
            preamp: 0,
        },
    ),
    (
        "Graves",
        Curve {
            bands: [6, 5, 4, 2, 0, -1, -1, 0, 0, 0],
            preamp: -4,
        },
    ),
    (
        "Voces",
        Curve {
            bands: [-4, -3, -2, 0, 1, 3, 4, 2, 0, -1],
            preamp: -2,
        },
    ),
    (
        "Rock",
        Curve {
            bands: [4, 3, 2, 0, -2, -1, 1, 3, 4, 3],
            preamp: -3,
        },
    ),
    (
        "Pop",
        Curve {
            bands: [0, 2, 3, 1, 0, 2, 3, 2, 1, 0],
            preamp: -2,
        },
    ),
    (
        "Electrónica",
        Curve {
            bands: [5, 4, 2, 0, -2, 0, 1, 3, 4, 4],
            preamp: -3,
        },
    ),
    (
        "Acústica",
        Curve {
            bands: [1, 2, 1, 0, 1, 2, 1, 0, 2, 3],
            preamp: -2,
        },
    ),
];
const PERSONAL: usize = PRESETS.len();

#[derive(Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Equalizer {
    pub(super) enabled: bool,
    selected: usize,
    personal: Curve,
}

impl Equalizer {
    pub(super) fn sanitize(&mut self) {
        self.selected = self.selected.min(PERSONAL);
        for gain in &mut self.personal.bands {
            *gain = (*gain).clamp(-12, 12);
        }
        self.personal.preamp = self.personal.preamp.clamp(-12, 6);
    }

    fn curve(&self) -> Curve {
        PRESETS
            .get(self.selected)
            .map_or(self.personal, |(_, curve)| *curve)
    }

    pub(super) fn select(&mut self, index: usize) {
        self.selected = index;
        self.enabled = true;
    }

    fn edit(&mut self, curve: Curve) {
        self.personal = curve;
        self.select(PERSONAL);
    }

    pub(super) fn spotify_gains(&self) -> (i8, [i8; 10]) {
        let curve = if self.enabled {
            self.curve()
        } else {
            Curve::default()
        };
        (curve.preamp, curve.bands)
    }
    pub(super) fn filters(&self) -> String {
        let curve = self.curve();
        if !self.enabled || curve == Curve::default() {
            return String::new();
        }
        let mut chain = Vec::new();
        if curve.preamp != 0 {
            chain.push(format!("volume={}dB", curve.preamp));
        }
        for (hz, db) in FREQUENCIES.into_iter().zip(curve.bands) {
            if db != 0 {
                chain.push(format!("equalizer=f={hz}:t=q:w=1.41:g={db}:r=f32"));
            }
        }
        // Leave quiet passages unchanged and avoid digital clipping on boosts.
        if curve.preamp > 0 || curve.bands.iter().any(|&db| db > 0) {
            chain.push("alimiter=limit=0.98:level=false:latency=true".into());
        }
        format!("lavfi=[{}]", chain.join(","))
    }
}

impl Desktop {
    pub(super) fn update_equalizer(&mut self, ctx: &egui::Context) {
        let spotify_ready = if self.spotify.running() && self.eq_pending.is_none() {
            self.spotify.apply_eq(self.config.equalizer)
        } else {
            true
        };
        if self.eq_open {
            let eq = &mut self.config.equalizer;
            let before = *eq;
            let response = egui::Modal::new("surco_equalizer".into())
                .backdrop_color(Color32::from_black_alpha(158))
                .frame(
                    Frame::new()
                        .fill(PANEL)
                        .corner_radius(18)
                        .inner_margin(Margin::same(22))
                        .stroke(Stroke::new(1.0_f32, LINE)),
                )
                .show(ctx, |ui| {
                    if !spotify_ready {
                        ui.colored_label(
                            ACCENT,
                            if cfg!(windows) { "Spotify usa la salida directa. Su ecualizador todavía no está disponible en Windows." } else { "Spotify usa la salida directa. Revisa PipeWire y reinicia Spotify." },
                        );
                    }
                    panel(ui, eq)
                });
            if response.should_close() || response.inner {
                self.eq_open = false;
            }
            if before != *eq {
                self.eq_pending = Some(Instant::now());
            }
        }
        if let Some(since) = self.eq_pending {
            // Coalesce continuous drags so mpv doesn't rebuild its filters on every frame.
            let delay = Duration::from_millis(65).saturating_sub(since.elapsed());
            if !delay.is_zero() && ctx.input(|i| i.pointer.primary_down()) && self.eq_open {
                ctx.request_repaint_after(delay);
                return;
            }
            self.eq_pending = None;
            self.spotify.apply_eq(self.config.equalizer);
            if let Some(audio) = &self.audio
                && audio.equalize(&self.config.equalizer).is_err()
            {
                self.config.equalizer.enabled = false;
                let _ = audio.equalize(&self.config.equalizer);
                self.eq_open = false;
                self.notice(
                    "No se pudo aplicar el ecualizador. Comprueba la instalación de libmpv.",
                );
            }
        }
    }
}

fn db_label(value: i8) -> String {
    if value > 0 {
        format!("+{value}")
    } else {
        value.to_string()
    }
}

fn panel(ui: &mut Ui, eq: &mut Equalizer) -> bool {
    ui.set_width(626.);
    ui.spacing_mut().item_spacing.y = 8.;
    let top = area(ui, 34.);
    icon(
        ui,
        top.left_center() + vec2(13., 0.),
        23.,
        Icon::Equalizer,
        ACCENT,
    );
    text(
        ui,
        top.left_center() + vec2(38., 0.),
        "Ecualizador",
        22.,
        TEXT,
        true,
        260.,
    );
    let close = button(
        ui,
        top.right_center() - vec2(13., 0.),
        Icon::Close,
        "Cerrar",
        false,
    );
    let switch = Rect::from_center_size(top.right_center() - vec2(68., 0.), vec2(42., 24.));
    let toggle = hit(
        ui,
        switch.expand2(vec2(5., 4.)),
        "eq_toggle",
        "Activar o desactivar el ecualizador",
    );
    if toggle.clicked() {
        eq.enabled = !eq.enabled;
    }
    let p = ui.painter();
    p.rect_filled(
        switch,
        12,
        if eq.enabled {
            ACCENT
        } else {
            Color32::from_rgb(76, 69, 91)
        },
    );
    p.circle_filled(
        switch.center() + vec2(if eq.enabled { 9. } else { -9. }, 0.),
        9.,
        if eq.enabled { BACKGROUND } else { TEXT },
    );
    p.text(
        switch.left_center() - vec2(10., 0.),
        egui::Align2::RIGHT_CENTER,
        if eq.enabled {
            "Activado"
        } else {
            "Desactivado"
        },
        egui::FontId::proportional(13.),
        if eq.enabled { ACCENT } else { MUTED },
    );
    let row = area(ui, 32.);
    let widths = [58., 68., 61., 54., 49., 102., 82., 96.];
    let gap = (row.width() - widths.iter().sum::<f32>()) / PERSONAL as f32;
    let mut x = row.left();
    for (index, width) in widths.into_iter().enumerate() {
        let rect = Rect::from_min_size(pos2(x, row.top()), vec2(width, 31.));
        let label = PRESETS.get(index).map_or("Personal", |p| p.0);
        let response = hit(
            ui,
            rect,
            ("eq_preset", index),
            if index == PERSONAL {
                "Recuperar tu último ajuste manual"
            } else {
                ""
            },
        );
        if response.clicked() {
            eq.select(index);
        }
        let active = eq.selected == index;
        ui.painter().rect_filled(
            rect,
            16,
            if active {
                PURPLE
            } else if response.hovered() || response.has_focus() {
                LINE
            } else {
                BACKGROUND
            },
        );
        center_text(
            ui,
            rect.center(),
            label,
            12.5,
            if active { ACCENT } else { TEXT },
        );
        x += width + gap;
    }
    let mut curve = eq.curve();
    let before = curve;
    bands(ui, &mut curve);
    let preamp = area(ui, 32.);
    text(
        ui,
        preamp.left_center(),
        "Preamplificación",
        13.,
        TEXT,
        true,
        155.,
    );
    let rail = Rect::from_min_max(preamp.min + vec2(160., 6.), preamp.max - vec2(75., 6.));
    let value = adjust(
        ui,
        rail.expand2(vec2(5., 3.)),
        "preamp",
        curve.preamp,
        -12,
        6,
        false,
    );
    curve.preamp = value;
    let y = rail.center().y;
    let px = |v: i8| rail.left() + (v as f32 + 12.) / 18. * rail.width();
    let p = ui.painter();
    p.line_segment(
        [rail.left_center(), rail.right_center()],
        Stroke::new(4.0_f32, LINE),
    );
    p.line_segment(
        [pos2(px(0), y), pos2(px(value), y)],
        Stroke::new(4.0_f32, ACCENT),
    );
    p.vline(px(0), (y - 6.)..=(y + 6.), Stroke::new(1.0_f32, MUTED));
    p.circle_filled(pos2(px(value), y), 6.5, ACCENT);
    p.text(
        preamp.right_center(),
        egui::Align2::RIGHT_CENTER,
        format!("{} dB", db_label(value)),
        egui::FontId::proportional(14.),
        ACCENT,
    );
    if curve != before {
        eq.edit(curve);
    }
    let bottom = area(ui, 32.);
    text(
        ui,
        bottom.left_center(),
        "Solo en este equipo. Doble clic para volver a 0 dB.",
        12.,
        MUTED,
        false,
        440.,
    );
    let reset = Rect::from_center_size(bottom.right_center() - vec2(62., 0.), vec2(124., 32.));
    let response = hit(
        ui,
        reset,
        "eq_reset",
        "Volver al sonido plano y conservar tu ajuste personal",
    );
    ui.painter()
        .rect_filled(reset, 16, if response.hovered() { PURPLE } else { LINE });
    center_text(ui, reset.center(), "Restablecer", 13., TEXT);
    if response.clicked() {
        eq.select(0);
    }
    close
}

fn adjust(
    ui: &Ui,
    rect: Rect,
    id: impl std::hash::Hash,
    value: i8,
    min: i8,
    max: i8,
    vertical: bool,
) -> i8 {
    let response = ui
        .interact(rect, ui.id().with(id), Sense::click_and_drag())
        .on_hover_cursor(if vertical {
            egui::CursorIcon::ResizeVertical
        } else {
            egui::CursorIcon::ResizeHorizontal
        });
    if response.double_clicked() {
        return 0;
    }
    // A release and a move to another band may arrive in the same frame.
    // Keep the actual release coordinate instead of the pointer's later position.
    let pointer = if response.drag_stopped() {
        ui.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    ..
                } => Some(*pos),
                _ => None,
            })
        })
    } else {
        response.interact_pointer_pos()
    };
    if let Some(point) = pointer {
        response.request_focus();
        let fraction = if vertical {
            (rect.bottom() - 9. - point.y) / (rect.height() - 18.)
        } else {
            (point.x - rect.left() - 5.) / (rect.width() - 10.)
        };
        return (min as f32 + fraction.clamp(0., 1.) * (max - min) as f32).round() as i8;
    }
    if response.has_focus() {
        return ui.input(|input| {
            if input.key_pressed(egui::Key::ArrowUp) || input.key_pressed(egui::Key::ArrowRight) {
                (value + 1).min(max)
            } else if input.key_pressed(egui::Key::ArrowDown)
                || input.key_pressed(egui::Key::ArrowLeft)
            {
                (value - 1).max(min)
            } else {
                value
            }
        });
    }
    value
}

fn bands(ui: &mut Ui, curve: &mut Curve) {
    let panel = area(ui, 221.);
    let chart = Rect::from_min_max(panel.min + vec2(52., 37.), panel.max - vec2(12., 38.));
    let pitch = chart.width() / 10.;
    let x = |i: usize| chart.left() + (i as f32 + 0.5) * pitch;
    let y = |db: i8| chart.center().y - db as f32 * chart.height() / 24.;
    let p = ui.painter();
    p.rect_filled(panel, 13, BACKGROUND);
    center_text(
        ui,
        pos2(panel.left() + 26., panel.top() + 16.),
        "dB",
        11.,
        MUTED,
    );
    center_text(
        ui,
        pos2(panel.left() + 26., panel.bottom() - 16.),
        "Hz",
        11.,
        MUTED,
    );
    for gain in [-12, -6, 0, 6, 12] {
        let color = if gain == 0 {
            Color32::from_rgb(82, 70, 103)
        } else {
            LINE
        };
        p.hline(chart.x_range(), y(gain), Stroke::new(1.0_f32, color));
        center_text(
            ui,
            pos2(panel.left() + 26., y(gain)),
            &db_label(gain),
            11.,
            MUTED,
        );
    }
    for (i, gain) in curve.bands.iter_mut().enumerate() {
        let target =
            Rect::from_center_size(pos2(x(i), y(0)), vec2(pitch - 5., chart.height() + 18.));
        *gain = adjust(ui, target, ("eq_band", i), *gain, -12, 12, true);
        let px = x(i);
        p.vline(
            px,
            chart.y_range(),
            Stroke::new(4.0_f32, Color32::from_rgb(54, 50, 66)),
        );
        p.line_segment(
            [pos2(px, y(0)), pos2(px, y(*gain))],
            Stroke::new(4.0_f32, ACCENT),
        );
        center_text(
            ui,
            pos2(px, panel.top() + 16.),
            &db_label(*gain),
            12.,
            if *gain == 0 { MUTED } else { ACCENT },
        );
        center_text(ui, pos2(px, panel.bottom() - 16.), LABELS[i], 12., TEXT);
    }
    for i in 0..9 {
        let from = pos2(x(i), y(curve.bands[i]));
        let to = pos2(x(i + 1), y(curve.bands[i + 1]));
        p.add(egui::epaint::CubicBezierShape::from_points_stroke(
            [
                from,
                from + vec2(pitch * 0.46, 0.),
                to - vec2(pitch * 0.46, 0.),
                to,
            ],
            false,
            Color32::TRANSPARENT,
            Stroke::new(2.0_f32, ACCENT.gamma_multiply(0.74)),
        ));
    }
    for (i, gain) in curve.bands.iter().enumerate() {
        let at = pos2(x(i), y(*gain));
        p.circle_filled(at, 9., PURPLE);
        p.circle_filled(at, 6., ACCENT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, thread};

    #[test]
    fn presets_preserve_personal_settings_and_bypass() {
        let mut eq = Equalizer::default();
        assert_eq!(eq.filters(), "");
        let mut custom = Curve::default();
        custom.bands[1] = 6;
        custom.preamp = -4;
        eq.edit(custom);
        let configured = eq.filters();
        assert!(configured.contains("f=63:") && configured.contains("volume=-4dB"));
        for index in 0..PRESETS.len() {
            eq.select(index);
            assert_eq!(eq.filters().is_empty(), index == 0);
        }
        eq.enabled = false;
        assert!(eq.filters().is_empty());
        let mut restored: Equalizer =
            serde_json::from_str(&serde_json::to_string(&eq).unwrap()).unwrap();
        assert!(!restored.enabled);
        restored.select(PERSONAL);
        assert_eq!(restored.filters(), configured);
        let previous: Preferences =
            serde_json::from_str(r#"{"volume":63,"jam_name":"Sol"}"#).unwrap();
        assert!(previous.equalizer.filters().is_empty());
        assert_eq!(previous.jam_name, "Sol");
    }

    #[test]
    fn measured_gain_at_one_kilohertz() {
        let folder =
            std::env::temp_dir().join(format!("surco-eq-{:016x}", getrandom::u64().unwrap()));
        fs::create_dir(&folder).unwrap();
        let input = folder.join("tone.wav");
        let output = folder.join("render.wav");
        let rate = 48000u32;
        let samples = rate / 3;
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend((36 + samples * 2).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(rate.to_le_bytes());
        wav.extend((rate * 2).to_le_bytes());
        wav.extend(2u16.to_le_bytes());
        wav.extend(16u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend((samples * 2).to_le_bytes());
        for i in 0..samples {
            let value = 3000. * (std::f64::consts::TAU * (i % 48) as f64 / 48.).sin();
            wav.extend((value as i16).to_le_bytes());
        }
        fs::write(&input, wav).unwrap();
        let measure = |eq: &Equalizer| {
            let mut audio = Audio::capture(&output);
            audio.equalize(eq).unwrap();
            audio.load(&input, "WAV").unwrap();
            let deadline = Instant::now() + Duration::from_secs(4);
            loop {
                match audio.poll() {
                    Some(PlaybackEvent::Finished) => break,
                    Some(PlaybackEvent::Error) => panic!("mpv could not render the test signal"),
                    None => assert!(Instant::now() < deadline),
                }
                thread::sleep(Duration::from_millis(10));
            }
            drop(audio);
            let bytes = fs::read(&output).unwrap();
            let start = bytes.windows(4).position(|x| x == b"data").unwrap() + 8;
            let pcm = &bytes[start + 9600..start + 19200];
            let sum = pcm
                .chunks_exact(2)
                .map(|s| (i16::from_le_bytes([s[0], s[1]]) as f64).powi(2))
                .sum::<f64>();
            (sum / 4800.).sqrt()
        };
        let mut eq = Equalizer::default();
        let reference = measure(&eq);
        assert!(reference > 100.);
        for (band, gain, preamp, expected) in [
            (5, 6, 0, 6.),
            (5, -8, 0, -8.),
            (1, 6, 0, 0.),
            (5, 0, -4, -4.),
        ] {
            let mut curve = Curve {
                preamp,
                ..Curve::default()
            };
            curve.bands[band] = gain;
            eq.edit(curve);
            let result = 20. * (measure(&eq) / reference).log10();
            eprintln!("1 kHz, expected {expected} dB, measured {result:.2} dB");
            assert!((result - expected).abs() < 0.25);
        }
        eq.enabled = false;
        assert!((measure(&eq) - reference).abs() < 2.);
        fs::remove_file(input).unwrap();
        fs::remove_file(output).unwrap();
        fs::remove_dir(folder).unwrap();
    }
}
