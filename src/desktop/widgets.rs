#[cfg(target_os = "linux")]
mod international;
use super::{ACCENT, BACKGROUND, LINE, MUTED, PANEL, TEXT, egui};
use egui::{
    Align2, Color32, FontFamily, FontId, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2,
    pos2, vec2,
};

pub fn fonts(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::default();
    let mut bold = defs.families[&FontFamily::Proportional].clone();
    #[cfg(not(windows))]
    let paths = [
        ("regular", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
        (
            "bold",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        ),
    ];
    #[cfg(windows)]
    let paths = {
        let fonts = std::path::PathBuf::from(
            std::env::var_os("WINDIR").unwrap_or_else(|| r"C:\Windows".into()),
        )
        .join("Fonts");
        [
            ("regular", fonts.join("segoeui.ttf")),
            ("bold", fonts.join("segoeuib.ttf")),
        ]
    };
    for (name, path) in paths {
        if let Ok(bytes) = std::fs::read(path) {
            defs.font_data
                .insert(name.into(), egui::FontData::from_owned(bytes).into());
            if name == "regular" {
                defs.families
                    .get_mut(&FontFamily::Proportional)
                    .unwrap()
                    .insert(0, name.into());
            } else {
                bold.insert(0, name.into());
            }
        }
    }
    defs.families.insert(FontFamily::Name("bold".into()), bold);
    ctx.set_fonts(defs);
}

pub fn text(ui: &Ui, at: Pos2, label: &str, size: f32, color: Color32, bold: bool, width: f32) {
    #[cfg(target_os = "linux")]
    if international::paint(ui, at, label, size, color, bold, width, false) {
        return;
    }
    use egui::text::{LayoutJob, TextWrapping};
    let family = if bold {
        FontFamily::Name("bold".into())
    } else {
        FontFamily::Proportional
    };
    let mut job = LayoutJob::simple_singleline(
        label.replace(['\n', '\r'], " "),
        FontId::new(size, family),
        color,
    );
    job.wrap = TextWrapping::truncate_at_width(width.max(1.0));
    let galley = ui.painter().layout_job(job);
    ui.painter()
        .galley(at - vec2(0.0, galley.size().y / 2.0), galley, color);
}

pub fn center_text(ui: &Ui, at: Pos2, label: &str, size: f32, color: Color32) {
    #[cfg(target_os = "linux")]
    if international::paint(
        ui,
        at,
        label,
        size,
        color,
        false,
        ui.available_width().max(180.),
        true,
    ) {
        return;
    }
    ui.painter().text(
        at,
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(size),
        color,
    );
}

pub fn hit(ui: &Ui, rect: Rect, id: impl std::hash::Hash, hint: &str) -> Response {
    let response = ui
        .interact(rect, ui.id().with(id), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if hint.is_empty() {
        response
    } else {
        response.on_hover_text(hint)
    }
}

pub fn area(ui: &mut Ui, height: f32) -> Rect {
    ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover())
        .0
}

#[derive(Clone, Copy)]
pub enum Icon {
    Download,
    Saved,
    Server,
    Wave,
    Equalizer,
    Jam,
    Library,
    Album,
    Artist,
    Heart,
    Bookmark,
    Queue,
    Folder,
    Search,
    Refresh,
    Play,
    Pause,
    Prev,
    Next,
    Shuffle,
    Repeat,
    Volume,
    Add,
    Back,
    Close,
    Clock,
    Chevron,
    Mute,
}

pub fn icon(ui: &Ui, center: Pos2, size: f32, glyph: Icon, color: Color32) {
    let p = ui.painter();
    let scale = size / 24.0;
    let pt = |x: f32, y: f32| center + vec2(x - 12.0, y - 12.0) * scale;
    let stroke = Stroke::new((1.85 * scale).max(1.25), color);
    let line = |points: &[(f32, f32)]| {
        p.add(Shape::line(
            points.iter().map(|&(x, y)| pt(x, y)).collect(),
            stroke,
        ));
    };
    let solid = |points: &[(f32, f32)]| {
        p.add(Shape::convex_polygon(
            points.iter().map(|&(x, y)| pt(x, y)).collect(),
            color,
            Stroke::NONE,
        ));
    };
    let ring = |x, y, r: f32| {
        p.circle_stroke(pt(x, y), r * scale, stroke);
    };
    match glyph {
        Icon::Download => {
            line(&[(12., 3.), (12., 15.)]);
            line(&[(6.5, 10.), (12., 15.5), (17.5, 10.)]);
            line(&[(3.5, 16.), (3.5, 20.5), (20.5, 20.5), (20.5, 16.)]);
        }
        Icon::Saved => {
            ring(12., 12., 9.5);
            line(&[(7., 12.), (10.5, 15.5), (17., 8.5)]);
        }
        Icon::Equalizer => {
            for (x, y) in [(4.5, 8.), (12., 16.), (19.5, 10.)] {
                line(&[(x, 2.), (x, y - 2.5)]);
                line(&[(x, y + 2.5), (x, 22.)]);
                ring(x, y, 2.25);
            }
        }
        Icon::Wave => {
            for (x, h) in [(3., 3.), (7.5, 6.), (12., 10.), (16.5, 5.), (21., 2.)] {
                line(&[(x, 12. - h), (x, 12. + h)]);
            }
        }
        Icon::Server => {
            for y in [3., 13.] {
                p.rect_stroke(
                    Rect::from_min_max(pt(2., y), pt(22., y + 8.)),
                    2.,
                    stroke,
                    egui::StrokeKind::Middle,
                );
                p.circle_filled(pt(6., y + 4.), 1.2 * scale, color);
                line(&[(14., y + 4.), (18., y + 4.)]);
            }
        }
        Icon::Jam => {
            for (x, h) in [(3., 3.), (7.5, 7.), (12., 10.), (16.5, 5.), (21., 3.)] {
                line(&[(x, 12. - h), (x, 12. + h)]);
            }
        }
        Icon::Library => {
            for x in [3., 8., 13.] {
                line(&[(x, 3.), (x, 21.)]);
            }
            line(&[(17., 4.), (21., 20.)]);
        }
        Icon::Album => {
            ring(12., 12., 9.);
            ring(12., 12., 2.);
        }
        Icon::Artist => {
            ring(12., 7., 4.);
            line(&[
                (4., 21.),
                (4., 18.),
                (6., 15.),
                (10., 14.),
                (14., 14.),
                (18., 15.),
                (20., 18.),
                (20., 21.),
            ]);
        }
        Icon::Bookmark => line(&[
            (5., 3.),
            (19., 3.),
            (19., 21.),
            (12., 16.),
            (5., 21.),
            (5., 3.),
        ]),
        Icon::Heart => {
            let points = (0..=44)
                .map(|i| {
                    let t = i as f32 * std::f32::consts::TAU / 44.;
                    let x = 16.0 * t.sin().powi(3);
                    let y = 13.0 * t.cos()
                        - 5.0 * (2. * t).cos()
                        - 2.0 * (3. * t).cos()
                        - (4. * t).cos();
                    pt(12. + 0.59 * x, 10.6 - 0.59 * y)
                })
                .collect();
            p.add(Shape::line(points, stroke));
        }
        Icon::Queue => {
            for y in [5., 11., 17.] {
                line(&[(3., y), (if y == 17. { 12. } else { 21. }, y)]);
            }
            solid(&[(16., 14.), (22., 18.), (16., 22.)]);
        }
        Icon::Folder => line(&[
            (2., 6.),
            (2., 19.),
            (22., 19.),
            (22., 7.),
            (12., 7.),
            (10., 4.),
            (2., 4.),
            (2., 7.),
        ]),
        Icon::Search => {
            ring(10., 10., 7.);
            line(&[(15., 15.), (21., 21.)]);
        }
        Icon::Refresh => {
            let arc = (0..=28)
                .map(|i| {
                    let a = 0.3 + i as f32 * 5.35 / 28.;
                    pt(12. + 8. * a.cos(), 12. + 8. * a.sin())
                })
                .collect();
            p.add(Shape::line(arc, stroke));
            line(&[(19., 2.), (19., 8.), (13., 8.)]);
        }
        Icon::Play => solid(&[(6., 3.), (21., 12.), (6., 21.)]),
        Icon::Pause => {
            for x in [5., 14.] {
                p.rect_filled(Rect::from_min_max(pt(x, 3.), pt(x + 5., 21.)), 1, color);
            }
        }
        Icon::Prev | Icon::Next => {
            let flip = |x| {
                if matches!(glyph, Icon::Prev) {
                    24. - x
                } else {
                    x
                }
            };
            solid(&[(flip(4.), 4.), (flip(17.), 12.), (flip(4.), 20.)]);
            line(&[(flip(19.), 4.), (flip(19.), 20.)]);
        }
        Icon::Shuffle => {
            line(&[(2., 6.), (7., 6.), (16., 18.), (22., 18.)]);
            line(&[(2., 18.), (7., 18.), (10., 14.)]);
            line(&[(13., 10.), (16., 6.), (22., 6.)]);
            for y in [6., 18.] {
                line(&[(18., y - 3.5), (22., y), (18., y + 3.5)]);
            }
        }
        Icon::Repeat => {
            line(&[(3., 12.), (3., 8.), (5., 6.), (20., 6.), (16., 2.)]);
            line(&[(20., 6.), (16., 10.)]);
            line(&[(21., 12.), (21., 16.), (19., 18.), (4., 18.), (8., 22.)]);
            line(&[(4., 18.), (8., 14.)]);
        }
        Icon::Volume | Icon::Mute => {
            line(&[
                (2., 9.),
                (6., 9.),
                (11., 5.),
                (11., 19.),
                (6., 15.),
                (2., 15.),
                (2., 9.),
            ]);
            if matches!(glyph, Icon::Volume) {
                line(&[(15., 8.), (17., 12.), (15., 16.)]);
                line(&[(18., 5.), (21., 9.), (21., 15.), (18., 19.)]);
            } else {
                line(&[(15., 9.), (21., 15.)]);
                line(&[(15., 15.), (21., 9.)]);
            }
        }
        Icon::Add => {
            ring(12., 12., 9.);
            line(&[(7., 12.), (17., 12.)]);
            line(&[(12., 7.), (12., 17.)]);
        }
        Icon::Back => {
            line(&[(10., 5.), (3., 12.), (10., 19.)]);
            line(&[(3., 12.), (21., 12.)]);
        }
        Icon::Close => {
            line(&[(5., 5.), (19., 19.)]);
            line(&[(19., 5.), (5., 19.)]);
        }
        Icon::Clock => {
            ring(12., 12., 9.);
            line(&[(12., 6.), (12., 12.), (16., 14.)]);
        }
        Icon::Chevron => line(&[(9., 5.), (16., 12.), (9., 19.)]),
    }
}

pub fn button(ui: &Ui, at: Pos2, glyph: Icon, label: &str, on: bool) -> bool {
    let response = hit(
        ui,
        Rect::from_center_size(at, Vec2::splat(32.)),
        label,
        label,
    );
    if response.hovered() || response.has_focus() {
        ui.painter().circle_filled(at, 16., LINE);
    }
    let color = if on {
        ACCENT
    } else if response.hovered() {
        TEXT
    } else {
        MUTED
    };
    icon(ui, at, 19., glyph, color);
    response.clicked()
}

pub fn play_button(ui: &Ui, at: Pos2, paused: bool) -> bool {
    let label = if paused { "Reproducir" } else { "Pausar" };
    let response = hit(
        ui,
        Rect::from_center_size(at, Vec2::splat(40.)),
        "play",
        label,
    );
    ui.painter()
        .circle_filled(at, if response.hovered() { 21. } else { 19. }, ACCENT);
    icon(
        ui,
        at,
        22.,
        if paused { Icon::Play } else { Icon::Pause },
        BACKGROUND,
    );
    response.clicked()
}

pub fn slider(ui: &Ui, rect: Rect, name: &str, fraction: f32, enabled: bool) -> Option<f32> {
    let sense = if enabled {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let response = ui
        .interact(rect, ui.id().with(name), sense)
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let new = response
        .interact_pointer_pos()
        .filter(|_| enabled)
        .map(|point| ((point.x - rect.left()) / rect.width()).clamp(0., 1.));
    let rail = Rect::from_center_size(rect.center(), vec2(rect.width(), 4.));
    let x = rail.left() + rail.width() * new.unwrap_or(fraction).clamp(0., 1.);
    ui.painter()
        .rect_filled(rail, 2, Color32::from_rgb(71, 65, 86));
    ui.painter().rect_filled(
        Rect::from_min_max(rail.min, pos2(x, rail.bottom())),
        2,
        ACCENT,
    );
    if enabled && (response.hovered() || response.dragged()) {
        ui.painter()
            .circle_filled(pos2(x, rect.center().y), 5., TEXT);
    }
    new
}

pub fn play_all(ui: &Ui, rect: Rect) -> bool {
    let response = hit(ui, rect, "play_all", "");
    ui.painter()
        .rect_filled(rect, 24, if response.hovered() { TEXT } else { ACCENT });
    icon(
        ui,
        rect.left_center() + vec2(21., 0.),
        17.,
        Icon::Play,
        PANEL,
    );
    text(
        ui,
        rect.left_center() + vec2(38., 0.),
        "Reproducir todo",
        13.,
        PANEL,
        true,
        128.,
    );
    response.clicked()
}

pub fn player_heart(ui: &Ui, at: Pos2, on: bool, color: Color32, service: &str) -> bool {
    let tip = if on {
        format!("Ya está en {service}")
    } else {
        format!("Añadir a {service}")
    };
    let response = hit(
        ui,
        Rect::from_center_size(at, Vec2::splat(34.)),
        ("player-heart", service),
        &tip,
    );
    if response.hovered() {
        ui.painter().circle_filled(at, 17., LINE);
    }
    icon(
        ui,
        at,
        21.,
        Icon::Heart,
        if on || response.hovered() {
            color
        } else {
            MUTED
        },
    );
    if on {
        ui.painter().circle_filled(at + vec2(0., 12.), 2., color);
    }
    response.clicked()
}
