// The same Markdown ships in the source archive, the package and the offline guide.
use super::*;
use egui::{Button, Rect, UiBuilder, vec2};
use widgets::{Icon, center_text, hit, icon, text};
const MANUAL: &str = include_str!("../../docs/GUIA.md");

struct Topic {
    label: &'static str,
    title: &'static str,
    why: &'static str,
    steps: Vec<(&'static str, &'static str)>,
    tip: &'static str,
    keywords: String,
}
impl Topic {
    fn parse(section: &'static str) -> Option<Self> {
        let mut lines = section.lines();
        let label = lines.next()?;
        let title = lines.next()?.strip_prefix("### ")?;
        let why = lines.next()?;
        let mut steps = Vec::new();
        let mut tip = "";
        for line in lines {
            if let Some((_, step)) = line.split_once(". **")
                && let Some(parts) = step.split_once("** ")
            {
                steps.push(parts);
            }
            if let Some(s) = line.strip_prefix("> ") {
                tip = s;
            }
        }
        Some(Self {
            label,
            title,
            why,
            steps,
            tip,
            keywords: normalize(section),
        })
    }
    fn matches(&self, query: &str) -> bool {
        query.split_whitespace().all(|w| self.keywords.contains(w))
    }
    fn shortcut(&self) -> Option<(&'static str, Destination)> {
        use Destination::*;
        Some(match self.label {
            "Música local" => ("Elegir carpeta", Folder),
            "Reproductor y cola" => ("Ver la cola", Go(Section::Queue)),
            "Ecualizador" => ("Abrir ecualizador", Equalizer),
            "Servidores" | "Permisos y acceso" => ("Abrir servidores", Servers),
            "Sin conexión" => ("Ver biblioteca", Go(Section::Library)),
            "Explorar" => ("Explorar música", Go(Section::Explore)),
            "YouTube Music" => ("Abrir YouTube Music", Youtube),
            "Spotify · requisitos" | "Spotify · audio" | "Spotify · controles" => {
                ("Abrir Spotify", Go(Section::Spotify))
            }
            "Spotify · biblioteca" => ("Ir a Cuenta", Account),
            "Jam · archivos" => ("Abrir Jam", Go(Section::Jam)),
            "Jam · Spotify" => ("Ver Jam de Spotify", Jam),
            _ => return None,
        })
    }
    fn glyph(&self) -> Icon {
        match self.label {
            "Inicio" => Icon::Library,
            "Música local" => Icon::Folder,
            "Reproductor y cola" => Icon::Queue,
            "Ecualizador" => Icon::Equalizer,
            "Servidores" => Icon::Server,
            "Permisos y acceso" => Icon::Artist,
            "Sin conexión" => Icon::Download,
            "Explorar" => Icon::Search,
            "YouTube Music" => Icon::Wave,
            "Spotify · requisitos" => Icon::Album,
            "Spotify · audio" => Icon::Volume,
            "Spotify · biblioteca" => Icon::Library,
            "Spotify · controles" => Icon::Play,
            "Privacidad y ayuda" => Icon::Saved,
            _ => Icon::Jam,
        }
    }
}
#[derive(Clone, Copy)]
enum Destination {
    Youtube,
    Folder,
    Servers,
    Equalizer,
    Go(Section),
    Account,
    Jam,
    Close,
}
pub(super) struct Guide {
    topics: Vec<Topic>,
    index: usize,
    query: String,
    follow: bool,
}
impl Guide {
    pub fn new() -> Self {
        Self {
            topics: MANUAL
                .split("\n## ")
                .skip(1)
                .filter_map(Topic::parse)
                .collect(),
            index: 0,
            query: String::new(),
            follow: true,
        }
    }
    fn results(&self, query: &str) -> Vec<(usize, &Topic)> {
        let mut hits: Vec<_> = self
            .topics
            .iter()
            .enumerate()
            .filter(|(_, t)| t.matches(query))
            .collect();
        if !query.is_empty() {
            hits.sort_by_cached_key(|(_, t)| {
                let label = normalize(t.label);
                if label == query {
                    0
                } else if label.contains(query) || normalize(t.title).contains(query) {
                    1
                } else if t
                    .steps
                    .iter()
                    .any(|(title, _)| normalize(title).contains(query))
                {
                    2
                } else if t.keywords.contains(query) {
                    3
                } else {
                    4
                }
            });
        }
        hits
    }
    fn open(&mut self, n: usize) {
        self.index = n.min(self.topics.len() - 1);
        self.query.clear();
        self.follow = true;
    }
    pub fn at(label: &str) -> Self {
        let mut g = Self::new();
        g.open(g.topics.iter().position(|t| t.label == label).unwrap_or(0));
        g
    }
    fn show(&mut self, ctx: &egui::Context) -> Option<Destination> {
        let mut result = None;
        let mut next = None;
        let bounds = ctx.content_rect();
        let w = (bounds.width() - 36.).clamp(630., 900.);
        let h = (bounds.height() - 34.).clamp(410., 585.);
        let rail = if w >= 800. { 222. } else { 186. };
        let frame = Frame::new()
            .fill(PANEL)
            .corner_radius(18)
            .stroke(Stroke::new(1_f32, LINE));
        let modal = egui::Modal::new("surco-guide".into())
            .frame(frame)
            .backdrop_color(Color32::from_black_alpha(184))
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(w, h), egui::Sense::hover());
                let (menu, main) = rect.split_left_right_at_x(rect.left() + rail);
                ui.painter().rect_filled(
                    menu,
                    egui::CornerRadius {
                        nw: 18,
                        sw: 18,
                        ne: 0,
                        se: 0,
                    },
                    Color32::from_rgb(33, 29, 46),
                );
                let origin = menu.left_top() + vec2(30., 32.);
                draw_record(ui.painter(), origin, 16.);
                text(
                    ui,
                    origin + vec2(26., 0.),
                    "Guía de uso",
                    17.,
                    TEXT,
                    true,
                    rail - 62.,
                );
                let search =
                    Rect::from_min_size(menu.left_top() + vec2(12., 61.), vec2(rail - 24., 36.));
                let input = ui.put(
                    search,
                    egui::TextEdit::singleline(&mut self.query)
                        .id_salt("manual-query")
                        .char_limit(72)
                        .margin(Margin::symmetric(9, 8))
                        .hint_text("Buscar en la guía"),
                );
                let query = normalize(self.query.trim());
                let jump = input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let list = Rect::from_min_max(
                    menu.left_top() + vec2(9., 109.),
                    menu.right_bottom() - vec2(9., 13.),
                );
                ui.spacing_mut().scroll.dormant_handle_opacity = 0.62;
                ui.spacing_mut().scroll.floating_width = 4.;
                let mut nav = ui.new_child(UiBuilder::new().max_rect(list));
                nav.set_clip_rect(list);
                nav.spacing_mut().item_spacing.y = 3.;
                let follow = std::mem::take(&mut self.follow);
                let mut rail_scroll = egui::ScrollArea::vertical().id_salt("guide-nav");
                if input.changed() || (follow && self.index == 0) {
                    rail_scroll = rail_scroll.vertical_scroll_offset(0.);
                }
                rail_scroll
                    .auto_shrink([false, false])
                    .show(&mut nav, |ui| {
                        let mut found = 0;
                        for (i, t) in self.results(&query) {
                            let r = widgets::area(ui, 34.);
                            let resp = hit(ui, r, ("guide-chapter", i), t.title);
                            let active = i == self.index;
                            if follow && active {
                                ui.scroll_to_rect(r, Some(egui::Align::Center));
                            }
                            if active || resp.hovered() {
                                ui.painter()
                                    .rect_filled(r, 8, if active { PURPLE } else { LINE });
                            }
                            let c = if active { ACCENT } else { TEXT };
                            icon(
                                ui,
                                r.left_center() + vec2(17., 0.),
                                16.,
                                t.glyph(),
                                if active { ACCENT } else { MUTED },
                            );
                            text(
                                ui,
                                r.left_center() + vec2(33., 0.),
                                t.label,
                                if w < 800. { 12. } else { 13. },
                                c,
                                false,
                                r.width() - 35.,
                            );
                            if resp.clicked() || (jump && found == 0) {
                                next = Some(i);
                            }
                            found += 1;
                        }
                        if found == 0 {
                            ui.colored_label(
                                MUTED,
                                "Sin coincidencias. Prueba con «clave» o «descargas».",
                            );
                            if ui.link("Borrar búsqueda").clicked() {
                                self.query.clear();
                            }
                        }
                    });
                let topic = &self.topics[self.index];
                let inside = main.shrink2(vec2(if w < 800. { 18. } else { 26. }, 0.));
                let top = inside.left_top() + vec2(0., 30.);
                let count = self.topics.len();
                let category = if self.index == 0 {
                    "SURCO BETA"
                } else {
                    topic.label
                };
                text(
                    ui,
                    top,
                    &format!("{}   ·   {} de {count}", category, self.index + 1),
                    13.,
                    ACCENT,
                    true,
                    inside.width() - 125.,
                );
                let dismiss =
                    Rect::from_center_size(inside.right_top() + vec2(-51., 30.), vec2(102., 31.));
                if ui
                    .put(
                        dismiss,
                        Button::new(if self.index == 0 {
                            "Omitir guía"
                        } else {
                            "Cerrar guía"
                        })
                        .fill(LINE)
                        .corner_radius(16),
                    )
                    .clicked()
                {
                    result = Some(Destination::Close);
                }
                let track = Rect::from_min_size(
                    inside.left_top() + vec2(0., 55.),
                    vec2(inside.width(), 3.),
                );
                ui.painter().rect_filled(track, 2, LINE);
                ui.painter().rect_filled(
                    Rect::from_min_size(
                        track.min,
                        vec2(track.width() * (self.index + 1) as f32 / count as f32, 3.),
                    ),
                    2,
                    ACCENT,
                );
                let body = Rect::from_min_max(
                    inside.left_top() + vec2(0., 74.),
                    inside.right_bottom() - vec2(0., 70.),
                );
                let mut article = ui.new_child(UiBuilder::new().max_rect(body));
                article.set_clip_rect(body);
                let mut page_scroll = egui::ScrollArea::vertical().id_salt("guide-page");
                if follow {
                    page_scroll = page_scroll.vertical_scroll_offset(0.);
                }
                page_scroll
                    .auto_shrink([false, false])
                    .show(&mut article, |ui| {
                        ui.set_width((body.width() - 12.).max(300.));
                        ui.label(
                            RichText::new(topic.title)
                                .size(if w < 800. { 22. } else { 25. })
                                .strong()
                                .color(TEXT),
                        );
                        ui.label(RichText::new(topic.why).color(MUTED).size(14.));
                        ui.add_space(3.);
                        for (n, (title, explanation)) in topic.steps.iter().enumerate() {
                            if self.index == 0 {
                                let dest = [
                                    "Música local",
                                    "Servidores",
                                    "Spotify · requisitos",
                                    "YouTube Music",
                                ][n];
                                let r = widgets::area(ui, if w < 800. { 70. } else { 60. });
                                let resp = hit(ui, r, ("intro", n), "");
                                ui.painter().rect_filled(
                                    r,
                                    10,
                                    if resp.hovered() {
                                        PURPLE
                                    } else {
                                        Color32::from_rgb(36, 34, 48)
                                    },
                                );
                                if let Some(i) = self.topics.iter().position(|t| t.label == dest) {
                                    icon(
                                        ui,
                                        r.left_center() + vec2(21., 0.),
                                        21.,
                                        self.topics[i].glyph(),
                                        ACCENT,
                                    );
                                    if resp.clicked() {
                                        next = Some(i);
                                    }
                                }
                                icon(
                                    ui,
                                    r.right_center() - vec2(16., 0.),
                                    16.,
                                    Icon::Chevron,
                                    MUTED,
                                );
                                let mut group =
                                    ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(
                                        r.min + vec2(43., 6.),
                                        r.max - vec2(32., 2.),
                                    )));
                                group.spacing_mut().item_spacing.y = 2.;
                                group.add(
                                    egui::Label::new(
                                        RichText::new(*title).strong().size(14.).color(TEXT),
                                    )
                                    .selectable(false)
                                    .sense(egui::Sense::hover()),
                                );
                                group.add(
                                    egui::Label::new(
                                        RichText::new(*explanation).size(12.).color(MUTED),
                                    )
                                    .selectable(false)
                                    .sense(egui::Sense::hover()),
                                );
                            } else {
                                ui.horizontal_top(|ui| {
                                    let (dot, _) = ui.allocate_exact_size(
                                        Vec2::splat(25.),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().circle_filled(dot.center(), 12., PURPLE);
                                    center_text(
                                        ui,
                                        dot.center(),
                                        &(n + 1).to_string(),
                                        13.,
                                        ACCENT,
                                    );
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 3.;
                                        ui.label(
                                            RichText::new(*title).strong().size(14.).color(ACCENT),
                                        );
                                        ui.label(
                                            RichText::new(*explanation).size(13.5).color(TEXT),
                                        );
                                    });
                                });
                            }
                        }
                        ui.add_space(3.);
                        Frame::new()
                            .fill(BACKGROUND)
                            .inner_margin(Margin::same(11))
                            .corner_radius(9)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(RichText::new(topic.tip).size(13.).color(MUTED));
                            });
                        if topic.label == "Spotify · biblioteca"
                            && ui.button("Copiar dirección de retorno").clicked()
                        {
                            ui.ctx().copy_text(spotify::RETURN_URL.into());
                        }
                        ui.add_space(6.);
                    });
                ui.painter().hline(
                    inside.x_range(),
                    inside.bottom() - 60.,
                    Stroke::new(1_f32, LINE),
                );
                let end = inside.right_bottom() - vec2(0., 30.);
                let forward = self.index + 1 < count;
                let advance = Rect::from_center_size(end - vec2(54., 0.), vec2(108., 34.));
                if ui
                    .put(
                        advance,
                        Button::new(
                            RichText::new(if forward {
                                "Siguiente  ›"
                            } else {
                                "Finalizar"
                            })
                            .size(14.)
                            .color(BACKGROUND)
                            .strong(),
                        )
                        .fill(ACCENT)
                        .corner_radius(18),
                    )
                    .clicked()
                {
                    if forward {
                        next = Some(self.index + 1);
                    } else {
                        result = Some(Destination::Close);
                    }
                }
                if self.index > 0 {
                    let back = Rect::from_center_size(end - vec2(164., 0.), vec2(94., 34.));
                    if ui
                        .put(
                            back,
                            Button::new("‹  Anterior").corner_radius(17).fill(LINE),
                        )
                        .clicked()
                    {
                        next = Some(self.index - 1);
                    }
                }
                if let Some((name, destination)) = topic.shortcut() {
                    let link =
                        Rect::from_min_size(inside.left_bottom() - vec2(0., 47.), vec2(162., 34.));
                    if ui
                        .put(
                            link,
                            Button::new(RichText::new(name).color(ACCENT).size(13.).strong())
                                .fill(PURPLE)
                                .corner_radius(17),
                        )
                        .clicked()
                    {
                        result = Some(destination);
                    }
                } else {
                    text(
                        ui,
                        inside.left_bottom() - vec2(0., 30.),
                        "F1   ·   Abrir la guía",
                        12.,
                        MUTED,
                        false,
                        195.,
                    );
                }
                if !input.has_focus() {
                    if ui.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
                        next = Some(self.index.saturating_sub(1));
                    }
                    if forward && ui.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
                        next = Some(self.index + 1);
                    }
                }
            });
        if modal.should_close() {
            return Some(Destination::Close);
        }
        if let Some(n) = next {
            self.open(n);
            ctx.request_repaint();
        }
        result
    }
}

impl Desktop {
    pub(super) fn guide_window(&mut self, ctx: &egui::Context) {
        let Some(dest) = self.guide.as_mut().and_then(|g| g.show(ctx)) else {
            return;
        };
        self.guide = None;
        self.config.guide_pending = false;
        ctx.request_repaint();
        match dest {
            Destination::Close => (),
            Destination::Youtube => {
                self.select(Section::Platforms);
                self.streams.open = true;
            }
            Destination::Go(Section::Spotify) => self.enter_spotify(ctx),
            Destination::Go(section) => self.select(section),
            Destination::Servers => self.receiver.show(ctx),
            Destination::Folder => {
                self.folder_input = self
                    .config
                    .folder
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default();
                self.folder_dialog = true;
            }
            Destination::Equalizer => self.eq_open = true,
            Destination::Account => {
                self.enter_spotify(ctx);
                self.spotify.show_account();
            }
            Destination::Jam => {
                self.enter_spotify(ctx);
                self.spotify.jam_tab();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_offline_manual() {
        let guide = Guide::new();
        assert_eq!(guide.topics.len(), 16);
        let mut names = HashSet::new();
        for page in &guide.topics {
            assert!(names.insert(page.label));
            assert_eq!(page.steps.len(), 4, "{}", page.label);
            assert!(!page.why.is_empty() && !page.tip.is_empty());
        }
        for q in [
            "client id",
            "soloist",
            "sin conexion",
            "no se escucha",
            "pegar direccion",
            "termux",
            "duo1-",
            "ecualizador",
        ] {
            assert!(guide.topics.iter().any(|t| t.matches(q)), "{q}");
        }
        assert_eq!(guide.results("sin conexion")[0].1.label, "Sin conexión");
        assert_eq!(
            guide.results("no se escucha")[0].1.label,
            "Privacidad y ayuda"
        );
        assert!(guide.results("zzzzzz").is_empty());
        assert!(MANUAL.contains(spotify::RETURN_URL));
    }
    #[test]
    fn shortcuts_and_bounds() {
        let mut guide = Guide::at("Spotify · requisitos");
        assert_eq!(guide.topics[guide.index].label, "Spotify · requisitos");
        guide.open(usize::MAX);
        assert_eq!(guide.index + 1, guide.topics.len());
    }
}
