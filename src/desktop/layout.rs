use super::*;
use egui::{Rect, vec2};
use widgets::*;

fn collections(songs: &[Song], artists: bool) -> Vec<Group> {
    let mut map = BTreeMap::new();
    for (index, song) in songs.iter().enumerate() {
        let (title, subtitle) = if artists {
            (song.artist.as_str(), "")
        } else {
            (
                song.album.as_str(),
                song.album_artist.as_deref().unwrap_or(&song.artist),
            )
        };
        let key = (normalize(title), normalize(subtitle));
        map.entry(key)
            .or_insert_with(|| Group {
                title: title.to_owned(),
                subtitle: subtitle.to_owned(),
                tracks: Vec::new(),
            })
            .tracks
            .push(index);
    }
    let mut groups = map.into_values().collect::<Vec<_>>();
    if !artists {
        for group in &mut groups {
            group
                .tracks
                .sort_by_key(|&index| (songs[index].disc, songs[index].number));
        }
    }
    groups
}

impl Desktop {
    pub(super) fn index_groups(&mut self) {
        self.albums = collections(&self.library, false);
        self.artists = collections(&self.library, true);
        self.featured = (0..self.albums.len())
            .filter(|&i| self.albums[i].title != "Sin álbum")
            .collect();
        self.featured
            .sort_by_key(|&i| std::cmp::Reverse(self.albums[i].tracks.len()));
    }

    pub(super) fn side(&mut self, ctx: &egui::Context) {
        let width = if ctx.content_rect().width() < 930. {
            170.
        } else {
            205.
        };
        egui::SidePanel::left("navigation")
            .resizable(false)
            .exact_width(width)
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(13, 18)),
            )
            .show(ctx, |ui| {
                let logo = area(ui, 43.);
                draw_record(ui.painter(), logo.left_center() + vec2(26., 0.), 18.);
                text(
                    ui,
                    logo.left_center() + vec2(if width < 190. { 49. } else { 54. }, 0.),
                    "Surco Beta",
                    if width < 190. { 15. } else { 18. },
                    TEXT,
                    true,
                    110.,
                );
                ui.add_space(if ctx.content_rect().height() < 580. {
                    3.
                } else {
                    20.
                });
                // Leave room for the folder picker even at the minimum window height.
                let row_height = ((ui.available_height() - 69.) / 10.
                    - ui.spacing().item_spacing.y)
                    .clamp(18., 43.);
                for (section, glyph) in [
                    (Section::Library, Icon::Library),
                    (Section::Platforms, Icon::Wave),
                    (Section::Explore, Icon::Search),
                    (Section::Albums, Icon::Album),
                    (Section::Artists, Icon::Artist),
                    (Section::Favorites, Icon::Heart),
                    (Section::Queue, Icon::Queue),
                    (Section::Jam, Icon::Jam),
                ] {
                    let rect = area(ui, row_height);
                    let active = self.section == section
                        || (self.section == Section::Spotify && section == Section::Platforms);
                    let response = hit(ui, rect, section.name(), "");
                    if active || response.hovered() {
                        ui.painter()
                            .rect_filled(rect, 9, if active { PURPLE } else { LINE });
                    }
                    let color = if active {
                        ACCENT
                    } else if response.hovered() {
                        TEXT
                    } else {
                        MUTED
                    };
                    icon(ui, rect.left_center() + vec2(23., 0.), 21., glyph, color);
                    text(
                        ui,
                        rect.left_center() + vec2(44., 0.),
                        section.name(),
                        14.,
                        color,
                        active,
                        rect.width() - 45.,
                    );
                    if response.clicked() {
                        self.select(section);
                    }
                }
                let server = area(ui, row_height);
                let response = hit(ui, server, "phone-server", "Conectar un servidor a la beta");
                if response.hovered() {
                    ui.painter().rect_filled(server, 9, LINE);
                }
                let color = if response.hovered() { TEXT } else { ACCENT };
                icon(
                    ui,
                    server.left_center() + vec2(23., 0.),
                    21.,
                    Icon::Server,
                    color,
                );
                text(
                    ui,
                    server.left_center() + vec2(44., 0.),
                    "Servidores",
                    14.,
                    color,
                    false,
                    server.width() - 45.,
                );
                if response.clicked() {
                    self.receiver.show(ctx);
                }
                let rect = area(ui, row_height);
                let response = hit(ui, rect, "guide", "Abrir la guía de uso · F1");
                if response.hovered() {
                    ui.painter().rect_filled(rect, 9, LINE);
                }
                let c = if response.hovered() { TEXT } else { ACCENT };
                let at = rect.left_center() + vec2(23., 0.);
                ui.painter().circle_stroke(at, 8.5, Stroke::new(1.5_f32, c));
                center_text(ui, at, "?", 13., c);
                text(
                    ui,
                    rect.left_center() + vec2(44., 0.),
                    "Guía de uso",
                    14.,
                    c,
                    false,
                    rect.width() - 45.,
                );
                if response.clicked() {
                    self.guide = Some(guide::Guide::new());
                }
                let folder = Rect::from_min_size(
                    ui.max_rect().left_bottom() - vec2(0., 55.),
                    vec2(ui.available_width(), 55.),
                );
                let path = self.config.folder.as_deref();
                let hint = path
                    .map(|path| path.display().to_string())
                    .unwrap_or_default();
                let response = hit(ui, folder, "folder", &hint);
                ui.painter().hline(
                    folder.x_range(),
                    folder.top() - 8.,
                    Stroke::new(1.0_f32, LINE),
                );
                icon(
                    ui,
                    folder.left_center() + vec2(20., 0.),
                    20.,
                    Icon::Folder,
                    ACCENT,
                );
                let name = path
                    .and_then(|path| path.file_name())
                    .and_then(|s| s.to_str())
                    .unwrap_or("Carpeta local");
                text(
                    ui,
                    folder.left_center() + vec2(41., -10.),
                    name,
                    13.,
                    TEXT,
                    true,
                    folder.width() - 43.,
                );
                text(
                    ui,
                    folder.left_center() + vec2(41., 10.),
                    "Cambiar carpeta",
                    12.,
                    if response.hovered() { ACCENT } else { MUTED },
                    false,
                    folder.width() - 43.,
                );
                if response.clicked() {
                    self.show_folder_dialog();
                }
            });
    }

    pub(super) fn footer(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("player")
            .exact_height(88.)
            .frame(Frame::new().fill(PANEL))
            .show(ctx, |ui| {
                if self.spotify.running() {
                    if self
                        .spotify
                        .bar(ui, &mut self.eq_open, self.config.equalizer.enabled)
                    {
                        self.select(Section::Spotify);
                    }
                    return;
                }
                let r = ui.max_rect();
                let p = ui.painter();
                p.hline(r.x_range(), r.top(), Stroke::new(1.0_f32, LINE));
                let artwork =
                    Rect::from_center_size(r.left_center() + vec2(47., 0.), Vec2::splat(54.));
                let span = (r.width() * 0.40).min(510.);
                let now_width = r.width() * 0.5 - span * 0.5 - 102.;
                if let Some(song) = self.position.and_then(|i| self.queue.get(i)) {
                    let heart = artwork.right_center() + vec2(now_width - 2., 0.);
                    let now_width = (now_width - 36.).max(32.);
                    if let Some(id) = song.id.strip_prefix("yt:") {
                        self.streams.love(ui, heart, id);
                    } else {
                        let on = self.config.favorites.contains(&song.id);
                        if player_heart(ui, heart, on, ACCENT, "Favoritas de Surco") {
                            if on {
                                self.config.favorites.remove(&song.id);
                            } else {
                                self.config.favorites.insert(song.id.clone());
                            }
                        }
                    }
                    self.covers.draw(ui, song, artwork, 6);
                    text(
                        ui,
                        artwork.right_center() + vec2(12., -10.),
                        &song.title,
                        14.,
                        TEXT,
                        true,
                        now_width,
                    );
                    text(
                        ui,
                        artwork.right_center() + vec2(12., 11.),
                        &song.artist,
                        12.,
                        MUTED,
                        false,
                        now_width,
                    );
                } else {
                    draw_record(p, artwork.center(), 23.);
                    text(
                        ui,
                        artwork.right_center() + vec2(10., 0.),
                        "Elige una canción",
                        13.,
                        MUTED,
                        false,
                        now_width + 6.,
                    );
                }
                let center = r.center_top() + vec2(0., 30.);
                if button(
                    ui,
                    center - vec2(91., 0.),
                    Icon::Shuffle,
                    "Aleatorio",
                    self.shuffle,
                ) {
                    self.control(Control::Shuffle);
                }
                if button(ui, center - vec2(48., 0.), Icon::Prev, "Anterior", false) {
                    self.control(Control::Previous);
                }
                if play_button(ui, center, !self.playing || self.paused) {
                    self.control(Control::Toggle);
                }
                if button(ui, center + vec2(48., 0.), Icon::Next, "Siguiente", false) {
                    self.control(Control::Next);
                }
                if button(
                    ui,
                    center + vec2(91., 0.),
                    Icon::Repeat,
                    "Repetir cola",
                    self.repeat,
                ) {
                    self.control(Control::Repeat);
                }
                let rail = Rect::from_center_size(
                    r.center_bottom() - vec2(0., 21.),
                    vec2(span - 84., 18.),
                );
                center_text(
                    ui,
                    rail.left_center() - vec2(29., 0.),
                    &time_label(self.elapsed),
                    11.,
                    MUTED,
                );
                center_text(
                    ui,
                    rail.right_center() + vec2(29., 0.),
                    &if self.streams.loading() {
                        "···".into()
                    } else {
                        time_label(self.duration)
                    },
                    11.,
                    MUTED,
                );
                if let Some(value) = slider(
                    ui,
                    rail,
                    "seek",
                    if self.streams.loading() {
                        0.
                    } else {
                        (self.elapsed / self.duration.max(1.)) as f32
                    },
                    self.playing && !self.streams.loading() && self.duration > 0.,
                ) {
                    self.control(Control::Seek(value as f64 * self.duration));
                }
                let volume = Rect::from_min_max(
                    r.right_center() - vec2(if r.width() < 880. { 98. } else { 126. }, 10.),
                    r.right_center() - vec2(24., -10.),
                );
                let mut next_volume =
                    slider(ui, volume, "volume", self.volume / 100., true).map(|v| v * 100.);
                let mute = self.volume <= 0.;
                if button(
                    ui,
                    volume.left_center() - vec2(22., 0.),
                    if mute { Icon::Mute } else { Icon::Volume },
                    "Silenciar o activar sonido",
                    false,
                ) {
                    next_volume = Some(if mute {
                        self.before_mute
                    } else {
                        self.before_mute = self.volume;
                        0.
                    });
                }
                if let Some(volume) = next_volume {
                    self.volume = volume;
                    if let Some(audio) = &self.audio {
                        let _ = audio.volume(volume);
                    }
                }
                let eq = volume.left_center() - vec2(104., 0.);
                if button(
                    ui,
                    eq,
                    Icon::Equalizer,
                    "Ecualizador",
                    self.config.equalizer.enabled || self.eq_open,
                ) {
                    self.eq_open = true;
                }
                if self.config.equalizer.enabled {
                    ui.painter().circle_filled(eq + vec2(0., 15.), 2., ACCENT);
                }
                if button(
                    ui,
                    volume.left_center() - vec2(63., 0.),
                    Icon::Queue,
                    "Ver cola",
                    self.section == Section::Queue,
                ) {
                    self.select(Section::Queue);
                }
            });
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        let bar = area(ui, 40.);
        self.jam_shortcut(ui, bar);
        let reserved = if self.jam.is_some() { 190. } else { 80. };
        let search = Rect::from_min_size(bar.min, vec2((bar.width() - reserved).min(412.), 39.));
        let focused = ui.memory(|mem| mem.has_focus(ui.id().with("query")));
        ui.painter()
            .rect_filled(search, 20, if focused { LINE } else { PANEL });
        icon(
            ui,
            search.left_center() + vec2(21., 0.),
            19.,
            Icon::Search,
            MUTED,
        );
        let edit = Rect::from_min_max(search.min + vec2(39., 10.), search.max - vec2(36., 6.));
        let input = ui.put(
            edit,
            egui::TextEdit::singleline(&mut self.search)
                .id(ui.id().with("query"))
                .frame(false)
                .hint_text("Buscar canción, artista o álbum")
                .desired_width(edit.width())
                .font(egui::FontId::proportional(14.)),
        );
        if input.changed() {
            self.query_dirty = true;
        }
        if !self.search.is_empty()
            && button(
                ui,
                search.right_center() - vec2(20., 0.),
                Icon::Close,
                "Borrar búsqueda",
                false,
            )
        {
            self.search.clear();
            self.query_dirty = true;
        }
        let refresh = bar.right_center() - vec2(17., 0.);
        if self.scan.is_some() || self.receiver.busy() {
            ui.put(
                Rect::from_center_size(refresh, Vec2::splat(22.)),
                egui::Spinner::new().color(ACCENT),
            );
        } else if button(ui, refresh, Icon::Refresh, "Actualizar biblioteca", false) {
            self.receiver.refresh(ui.ctx());
            if let Some(path) = self.config.folder.clone() {
                self.load_folder(path, ui.ctx());
            }
        }
    }

    pub(super) fn main_panel(&mut self, ctx: &egui::Context) {
        let pad = if ctx.content_rect().width() > 1000. {
            28
        } else {
            20
        };
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(BACKGROUND)
                    .inner_margin(Margin::symmetric(pad, 16)),
            )
            .show(ctx, |ui| {
                let canvas = ui.max_rect().expand2(vec2(pad as f32, 16.));
                let mut gradient = egui::Mesh::default();
                let top = Color32::from_rgb(43, 32, 61);
                gradient.colored_vertex(canvas.left_top(), top);
                gradient.colored_vertex(canvas.right_top(), Color32::from_rgb(33, 26, 47));
                gradient.colored_vertex(canvas.left_top() + vec2(0., 300.), BACKGROUND);
                gradient.colored_vertex(canvas.right_top() + vec2(0., 300.), BACKGROUND);
                gradient.add_triangle(0, 1, 2);
                gradient.add_triangle(2, 1, 3);
                ui.painter().add(gradient);
                if self.section == Section::Spotify {
                    self.spotify_panel(ui);
                    return;
                }
                if self.section == Section::Platforms {
                    self.platforms_panel(ui);
                    return;
                }
                if self.section == Section::Explore {
                    self.explore_panel(ui);
                    return;
                }
                self.toolbar(ui);
                self.download_bar(ui);
                self.rebuild_visible();
                ui.add_space(7.);
                if let Some((message, time)) = &self.message {
                    let age = time.elapsed();
                    if age < Duration::from_secs(4) {
                        ui.label(RichText::new(message).color(ACCENT));
                        {
                            ctx.request_repaint_after(Duration::from_secs(4).saturating_sub(age));
                        }
                    }
                }
                let searching = !self.search.trim().is_empty();
                let key = (
                    self.section.name(),
                    self.group.as_ref().map(|group| &group.title),
                    self.search.as_str(),
                );
                let id = ui.id().with(key);
                egui::ScrollArea::vertical()
                    .id_salt(id)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.;
                        let queue = !searching && self.section == Section::Queue;
                        let browsing = !searching
                            && self.group.is_none()
                            && matches!(self.section, Section::Albums | Section::Artists);
                        if !searching && self.group.is_some() {
                            if self.detail(ui) {
                                return;
                            }
                        } else {
                            let title = if searching {
                                "Resultados"
                            } else if self.section == Section::Library
                                && self.receiver.filter == receiver::Filter::Downloads
                            {
                                "Descargas"
                            } else if self.section == Section::Library {
                                "Tu biblioteca"
                            } else {
                                self.section.name()
                            };
                            let header = area(ui, 52.);
                            text(
                                ui,
                                header.left_center(),
                                title,
                                29.,
                                TEXT,
                                true,
                                header.width() - 178.,
                            );
                            if self.jam.is_none()
                                && self.section != Section::Jam
                                && !browsing
                                && !queue
                                && !self.visible.is_empty()
                                && play_all(
                                    ui,
                                    Rect::from_center_size(
                                        header.right_center() - vec2(84., 0.),
                                        vec2(167., 38.),
                                    ),
                                )
                            {
                                self.play_visible(None);
                            }
                            ui.add_space(10.);
                        }
                        if self.group.is_none()
                            && (searching
                                || matches!(
                                    self.section,
                                    Section::Library
                                        | Section::Albums
                                        | Section::Artists
                                        | Section::Favorites
                                ))
                        {
                            self.sources_row(ui);
                        }
                        if self.section == Section::Jam && !searching {
                            self.jam_panel(ui);
                            return;
                        }
                        if browsing {
                            self.grid(ui, false);
                            return;
                        }
                        if !searching
                            && self.section == Section::Library
                            && self.receiver.filter != receiver::Filter::Downloads
                            && !self.featured.is_empty()
                        {
                            let row = area(ui, 32.);
                            text(
                                ui,
                                row.left_center(),
                                "Álbumes destacados",
                                18.,
                                TEXT,
                                true,
                                260.,
                            );
                            let link = Rect::from_min_max(
                                row.right_top() - vec2(94., 0.),
                                row.right_bottom(),
                            );
                            let response = hit(ui, link, "all_albums", "");
                            text(
                                ui,
                                link.left_center() + vec2(8., 0.),
                                "Ver todos",
                                13.,
                                if response.hovered() { TEXT } else { ACCENT },
                                true,
                                74.,
                            );
                            icon(
                                ui,
                                link.right_center() - vec2(7., 0.),
                                15.,
                                Icon::Chevron,
                                ACCENT,
                            );
                            if response.clicked() {
                                self.select(Section::Albums);
                                return;
                            }
                            ui.add_space(8.);
                            self.grid(ui, true);
                            ui.add_space(15.);
                        }
                        self.track_list(ui, queue);
                    });
            });
    }

    fn detail(&mut self, ui: &mut Ui) -> bool {
        let group = self.group.as_ref().unwrap();
        let header = area(ui, 135.);
        let art = Rect::from_min_size(header.min + vec2(0., 6.), Vec2::splat(116.));
        self.covers.draw(ui, &self.library[group.tracks[0]], art, 9);
        let left = art.right_top() + vec2(22., 0.);
        if button(ui, left + vec2(9., 10.), Icon::Back, "Volver", false) {
            self.group = None;
            self.query_dirty = true;
            return true;
        }
        text(
            ui,
            left + vec2(31., 10.),
            self.section.name(),
            12.,
            MUTED,
            true,
            150.,
        );
        let width = header.width() - 145.;
        text(
            ui,
            left + vec2(0., 45.),
            &group.title,
            23.,
            TEXT,
            true,
            width,
        );
        let caption = if group.subtitle.is_empty() {
            count_text(group.tracks.len())
        } else {
            format!("{}  ·  {}", group.subtitle, count_text(group.tracks.len()))
        };
        text(ui, left + vec2(0., 68.), &caption, 13., MUTED, false, width);
        if self.jam.is_none()
            && play_all(
                ui,
                Rect::from_min_size(left + vec2(0., 84.), vec2(167., 34.)),
            )
        {
            self.play_visible(None);
        }
        false
    }

    fn grid(&mut self, ui: &mut Ui, shelf: bool) {
        let artists = !shelf && self.section == Section::Artists;
        let groups = if artists { &self.artists } else { &self.albums };
        let gap = 18.;
        let columns = (((ui.available_width() + gap) / 167.).round() as usize).clamp(3, 9);
        let side = ((ui.available_width() - gap * (columns - 1) as f32) / columns as f32)
            .floor()
            .min(210.);
        let count = if shelf {
            self.featured.len().min(columns)
        } else {
            groups.len()
        };
        if count == 0 && self.scan.is_none() {
            ui.label("Agrega música para ver tu colección.");
        }
        let stride = side + if shelf { 54. } else { 67. };
        let region = area(ui, count.div_ceil(columns) as f32 * stride);
        let rows = visible_rows(ui, region, stride, count.div_ceil(columns));
        let mut open = None;
        for i in rows.start * columns..(rows.end * columns).min(count) {
            let index = if shelf { self.featured[i] } else { i };
            let group = &groups[index];
            let origin = region.min
                + vec2(
                    (i % columns) as f32 * (side + gap),
                    (i / columns) as f32 * stride,
                );
            let card = Rect::from_min_size(origin, vec2(side, side + 48.));
            let hover = hit(ui, card, ("group", index), &group.title);
            let cover = Rect::from_min_size(origin, Vec2::splat(side));
            self.covers.draw(
                ui,
                &self.library[group.tracks[0]],
                cover,
                if artists { (side / 2.) as u8 } else { 9 },
            );
            if hover.hovered() {
                ui.painter()
                    .rect_filled(cover, 9, Color32::from_white_alpha(18));
            }
            text(
                ui,
                cover.left_bottom() + vec2(0., 18.),
                &group.title,
                14.,
                if hover.hovered() { ACCENT } else { TEXT },
                true,
                side,
            );
            let subtitle = if artists {
                count_text(group.tracks.len())
            } else {
                group.subtitle.clone()
            };
            text(
                ui,
                cover.left_bottom() + vec2(0., 38.),
                &subtitle,
                12.5,
                MUTED,
                false,
                side,
            );
            if hover.clicked() {
                open = Some(group.clone());
            }
        }
        if let Some(group) = open {
            self.section = if artists {
                Section::Artists
            } else {
                Section::Albums
            };
            self.group = Some(group);
            self.query_dirty = true;
        }
    }

    pub(crate) fn track_list(&mut self, ui: &mut Ui, queue: bool) {
        let count = if queue {
            self.queue.len()
        } else {
            self.visible.len()
        };
        let shared = queue && self.jam.is_some();
        let header = area(ui, 35.);
        text(
            ui,
            header.left_center(),
            if shared { "Cola de Jam" } else { "Canciones" },
            18.,
            TEXT,
            true,
            150.,
        );
        text(
            ui,
            header.left_center() + vec2(124., 1.),
            &count.to_string(),
            13.,
            MUTED,
            false,
            70.,
        );
        if !queue && count > 0 {
            self.download_list(
                ui,
                Rect::from_center_size(header.right_center() - vec2(73., 0.), vec2(145., 30.)),
            );
        }
        if count == 0 {
            let empty = if self.receiver.filter == receiver::Filter::Downloads
                && !queue
                && self.search.is_empty()
                && self.section != Section::Favorites
            {
                "Usa la flecha de descarga junto a una canción del servidor para escucharla aquí sin conexión."
            } else if self.receiver.busy()
                && self.receiver.filter != receiver::Filter::Local
                && !queue
            {
                "Conectando con tus servidores…"
            } else if matches!(self.receiver.filter, receiver::Filter::Server(_))
                && !queue
                && self.search.is_empty()
                && self.section != Section::Favorites
            {
                "El servidor no tiene canciones disponibles. Pulsa Actualizar para buscar de nuevo."
            } else if self.scan.is_some() {
                "Leyendo tu carpeta de música…"
            } else if !self.search.is_empty() {
                "No hay coincidencias."
            } else if queue {
                "La cola está vacía."
            } else if self.section == Section::Favorites {
                "Marca una canción con el corazón para verla aquí."
            } else {
                "Elige una carpeta que contenga tu música."
            };
            ui.add_space(15.);
            ui.label(RichText::new(empty).color(MUTED));
            if self.receiver.local.is_empty()
                && self.scan.is_none()
                && !queue
                && self.search.is_empty()
                && self.section == Section::Library
                && matches!(self.receiver.filter, receiver::Filter::All | receiver::Filter::Local)
                && ui.button("Elegir carpeta de música…").clicked()
            {
                self.show_folder_dialog();
            }
            return;
        }
        let columns = area(ui, 33.);
        let album_x = columns.width() * 0.53;
        let show_album = columns.width() > 580.;
        center_text(ui, columns.left_center() + vec2(18., 0.), "#", 12., MUTED);
        text(
            ui,
            columns.left_center() + vec2(43., 0.),
            "Título",
            12.,
            MUTED,
            false,
            100.,
        );
        if show_album {
            text(
                ui,
                columns.left_center() + vec2(album_x, 0.),
                if shared { "Añadida por" } else { "Álbum" },
                12.,
                MUTED,
                false,
                100.,
            );
        }
        icon(
            ui,
            columns.right_center() - vec2(71., 0.),
            16.,
            Icon::Clock,
            MUTED,
        );
        ui.painter().hline(
            columns.x_range(),
            columns.bottom(),
            Stroke::new(1.0_f32, LINE),
        );
        let stride = 57.;
        let region = area(ui, count as f32 * stride);
        let current = self.position.and_then(|i| self.queue.get(i));
        let mut action = None;
        for row in visible_rows(ui, region, stride, count) {
            let (index, song) = if queue {
                (row, &self.queue[row])
            } else {
                let i = self.visible[row];
                (i, &self.library[i])
            };
            let rect = Rect::from_min_size(
                region.min + vec2(0., row as f32 * stride),
                vec2(region.width(), stride),
            );
            let current = if queue {
                self.position == Some(row)
            } else {
                current.is_some_and(|s| s.id == song.id)
            };
            let response = hit(
                ui,
                Rect::from_min_max(rect.min, rect.max - vec2(182., 0.)),
                ("track", row),
                "",
            );
            if response.hovered() || current {
                ui.painter().rect_filled(
                    rect.shrink2(vec2(0., 1.)),
                    7,
                    if current { PURPLE } else { PANEL },
                );
            }
            let left = rect.left_center();
            let right = rect.right_center();
            let number = left + vec2(18., 0.);
            if response.hovered() || current {
                icon(
                    ui,
                    number,
                    17.,
                    if current && self.playing && !self.paused {
                        Icon::Pause
                    } else {
                        Icon::Play
                    },
                    ACCENT,
                );
            } else {
                center_text(ui, number, &(row + 1).to_string(), 12., MUTED);
            }
            self.covers.draw(
                ui,
                song,
                Rect::from_center_size(left + vec2(62., 0.), Vec2::splat(40.)),
                5,
            );
            let width = if show_album {
                album_x - 110.
            } else {
                rect.width() - 284.
            };
            text(
                ui,
                left + vec2(95., -10.),
                &song.title,
                13.5,
                if current { ACCENT } else { TEXT },
                true,
                width,
            );
            let source_label;
            let artist = if self.downloads.contains(song) {
                source_label = if self.receiver.track(&song.id).is_some() {
                    format!(
                        "{}  ·  Sin conexión  ·  {}",
                        self.receiver.name(song),
                        song.artist
                    )
                } else {
                    format!("Sin conexión  ·  {}", song.artist)
                };
                &source_label
            } else if receiver::is_remote(song) {
                source_label = format!("{}  ·  {}", self.receiver.name(song), song.artist);
                &source_label
            } else {
                &song.artist
            };
            text(ui, left + vec2(95., 10.), artist, 12., MUTED, false, width);
            if show_album {
                text(
                    ui,
                    left + vec2(album_x, 0.),
                    if shared {
                        self.jam.as_ref().unwrap().owner(index)
                    } else {
                        &song.album
                    },
                    13.,
                    MUTED,
                    false,
                    rect.width() - album_x - 187.,
                );
            }
            center_text(
                ui,
                right - vec2(71., 0.),
                &time_label(song.seconds as f64),
                12.,
                MUTED,
            );
            if response.clicked() {
                action = Some((
                    index,
                    if current {
                        TrackAction::Toggle
                    } else {
                        TrackAction::Play
                    },
                ));
            }
            ui.push_id(("actions", row), |ui| {
                let fav = if song.id.starts_with("yt:") {
                    self.config.yt_saved.iter().any(|t| t.id == &song.id[3..])
                } else {
                    self.config.favorites.contains(&song.id)
                };
                if !shared {
                    if receiver::is_remote(song)
                        && (self.receiver.may_download(song) || self.downloads.contains(song))
                        && self.downloads.button(ui, song, right - vec2(160., 0.))
                    {
                        action = Some((index, TrackAction::Download));
                    }
                    let heart = right - vec2(121., 0.);
                    if button(
                        ui,
                        heart,
                        if song.id.starts_with("yt:") {
                            Icon::Bookmark
                        } else {
                            Icon::Heart
                        },
                        if fav {
                            "Quitar de favoritas"
                        } else {
                            "Marcar favorita"
                        },
                        fav,
                    ) {
                        action = Some((index, TrackAction::Favorite));
                    }
                    if fav {
                        ui.painter()
                            .circle_filled(heart + vec2(0., 12.), 2., ACCENT);
                    }
                }
                let add = right - vec2(21., 0.);
                if queue {
                    if !current && button(ui, add, Icon::Close, "Quitar de la cola", false) {
                        action = Some((index, TrackAction::Remove));
                    }
                } else if button(
                    ui,
                    add,
                    Icon::Add,
                    if self.jam.is_some() {
                        "Compartir en la Jam"
                    } else {
                        "Añadir a la cola"
                    },
                    false,
                ) {
                    action = Some((index, TrackAction::Enqueue));
                }
            });
        }
        if let Some((index, action)) = action {
            match action {
                TrackAction::Download => {
                    let song = if queue {
                        &self.queue[index]
                    } else {
                        &self.library[index]
                    };
                    self.downloads.action(song.clone());
                    ui.ctx().request_repaint();
                }
                TrackAction::Toggle => self.control(Control::Toggle),
                TrackAction::Play if shared => self.jam_queue_action(index, false),
                TrackAction::Remove if shared => self.jam_queue_action(index, true),
                TrackAction::Enqueue if self.jam.is_some() => self.add_to_jam(index),
                TrackAction::Play if queue => self.play(index),
                TrackAction::Play => self.play_visible(Some(index)),
                TrackAction::Favorite => {
                    let song = if queue {
                        &self.queue[index]
                    } else {
                        &self.library[index]
                    };
                    if song.id.starts_with("yt:") {
                        self.config.yt_favorite(&streaming::Track::from_song(song));
                        return;
                    }
                    if !self.config.favorites.remove(&song.id) {
                        self.config.favorites.insert(song.id.clone());
                    }
                    self.query_dirty = true;
                }
                TrackAction::Enqueue => {
                    self.queue.push(self.library[index].clone());
                    self.notice("Canción añadida a la cola.");
                }
                TrackAction::Remove => {
                    self.queue.remove(index);
                    if let Some(position) = self.position
                        && index < position
                    {
                        self.position = Some(position - 1);
                    }
                }
            }
        }
    }
}

fn visible_rows(ui: &Ui, region: Rect, stride: f32, count: usize) -> std::ops::Range<usize> {
    let clip = ui.clip_rect();
    let first = ((clip.top() - region.top()) / stride).floor() as usize;
    let last = ((clip.bottom() - region.top()) / stride).ceil() as usize;
    first.min(count)..last.min(count)
}
