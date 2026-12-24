use super::*;
use crate::widgets::{self, Icon};
use egui::{Rect, vec2};

pub(super) const REACTIONS: [&str; 4] = ["¡Me encanta!", "¡Temazo!", "Otra vez", "¡A bailar!"];

fn primary(ui: &mut Ui, label: &str) -> bool {
    ui.add(
        egui::Button::new(RichText::new(label).color(BACKGROUND).strong().size(14.))
            .fill(ACCENT)
            .corner_radius(18)
            .min_size(vec2(122., 36.)),
    )
    .clicked()
}

fn card() -> Frame {
    Frame::new()
        .fill(PANEL)
        .inner_margin(Margin::same(17))
        .corner_radius(13)
}

fn person(ui: &mut Ui, name: &str, role: &str) {
    let width = (ui.available_width() * 0.48).min(280.);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 48.), egui::Sense::hover());
    let center = rect.left_center() + vec2(21., 0.);
    ui.painter().circle_filled(center, 20., PURPLE);
    let letter = name
        .chars()
        .next()
        .unwrap_or('?')
        .to_uppercase()
        .to_string();
    widgets::center_text(ui, center, &letter, 18., ACCENT);
    widgets::text(
        ui,
        rect.left_center() + vec2(52., -10.),
        name,
        14.,
        TEXT,
        true,
        width - 54.,
    );
    widgets::text(
        ui,
        rect.left_center() + vec2(52., 11.),
        role,
        12.,
        MUTED,
        false,
        width - 54.,
    );
}

impl Desktop {
    pub(in crate::jam) fn jam_lobby(&mut self, ui: &mut Ui) {
        let mut mode = None;
        if ui.link("Jam con Spotify Premium  ›").clicked() {
            self.enter_spotify(ui.ctx());
            self.spotify.jam_tab();
            return;
        }
        ui.label(
            RichText::new("Escucha en pareja y añade canciones desde las dos bibliotecas.")
                .color(MUTED)
                .size(14.),
        );
        ui.add_space(12.);
        ui.horizontal(|ui| {
            ui.label("Tu nombre");
            ui.add(
                egui::TextEdit::singleline(&mut self.jam_name)
                    .char_limit(24)
                    .desired_width(210.)
                    .hint_text("Nombre en la Jam"),
            );
        });
        ui.add_space(12.);
        card().show(ui,|ui|{
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("Crear una Jam").strong().size(18.));
            ui.label(RichText::new("Tu PC será el servidor mientras Surco esté abierto. Comparte la invitación con una persona.").color(MUTED));
            ui.horizontal(|ui|{
                if primary(ui,"Por Internet") {mode=Some(Start::Host{remote:true});}
                if ui.add(egui::Button::new("En red local").min_size(vec2(126.,35.)).corner_radius(18).fill(PURPLE)).clicked(){
                    mode=Some(Start::Host{remote:false});
                }
            });
            ui.label(RichText::new("Por Internet, iroh conecta ambos equipos y puede retransmitir el audio cifrado. En red local basta con la misma Wi-Fi.").color(MUTED).size(12.));
        });
        ui.add_space(14.);
        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("Unirme a una Jam").strong().size(18.));
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 145.).max(140.);
                ui.add(
                    egui::TextEdit::singleline(&mut self.invitation)
                        .desired_width(width)
                        .password(true)
                        .char_limit(4100)
                        .hint_text("Pega la invitación de Surco"),
                );
                if primary(ui, "Unirme") {
                    mode = Some(Start::Join(self.invitation.trim().to_owned()));
                }
            });
        });
        if let Some(mode) = mode {
            self.start_jam(ui.ctx(), mode);
        }
    }

    pub(crate) fn jam_panel(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 9.;
        let Some(room) = &mut self.jam else {
            self.jam_lobby(ui);
            return;
        };
        let mut end = false;
        let mut vote = false;
        let mut library = false;
        let connected = room.connected();
        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                let title = if connected {
                    "Jam en vivo"
                } else if room.code.is_some() {
                    "Esperando a la otra persona"
                } else {
                    "Conectando…"
                };
                ui.label(RichText::new(title).size(18.).strong().color(ACCENT));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let label = if !connected {
                        "Cancelar"
                    } else if room.host {
                        "Terminar Jam"
                    } else {
                        "Salir de la Jam"
                    };
                    end = ui
                        .add(egui::Button::new(label).fill(PURPLE).corner_radius(14))
                        .clicked();
                });
            });
            ui.horizontal(|ui| {
                person(
                    ui,
                    &room.name,
                    if room.host {
                        "Anfitrión · Tú"
                    } else {
                        "Invitado · Tú"
                    },
                );
                if let Some(peer) = &room.peer {
                    person(ui, peer, if room.host { "Invitado" } else { "Anfitrión" });
                }
            });
            if let Some(code) = &room.code {
                ui.label(
                    RichText::new(if room.remote {
                        "Por Internet · Invitación para una persona"
                    } else {
                        "Red local · Invitación para una persona"
                    })
                    .color(MUTED),
                );
                ui.horizontal(|ui| {
                    let mut value = code.as_str();
                    let width = (ui.available_width() - 200.).max(130.);
                    ui.add(
                        egui::TextEdit::singleline(&mut value)
                            .desired_width(width)
                            .password(true),
                    );
                    if primary(ui, "Copiar invitación") {
                        ui.ctx().copy_text(code.clone());
                        room.reaction = Some(("Invitación copiada".into(), Instant::now()));
                    }
                });
            } else if !connected {
                ui.spinner();
            }
            if room.host {
                if ui
                    .checkbox(
                        &mut room.permitted,
                        "Permitir que ambos controlen la reproducción y la cola",
                    )
                    .changed()
                {
                    room.next_sync = Instant::now();
                }
            } else if connected {
                ui.label(
                    RichText::new(if room.permitted {
                        "Ambos pueden controlar la reproducción."
                    } else {
                        "El anfitrión controla la reproducción. Puedes añadir canciones y votar."
                    })
                    .color(MUTED),
                );
            }
            if connected {
                ui.horizontal_wrapped(|ui| {
                    for (index, label) in REACTIONS.iter().enumerate() {
                        if ui
                            .add(egui::Button::new(*label).fill(LINE).corner_radius(15))
                            .clicked()
                        {
                            room.network.send(Packet::Reaction(index as u8));
                            room.reaction = Some((format!("Tú · {label}"), Instant::now()));
                        }
                    }
                });
            }
            if let Some((message, time)) = &room.reaction
                && time.elapsed() < Duration::from_secs(4)
            {
                ui.label(RichText::new(message).color(ACCENT));
            }
        });
        if end {
            self.leave_jam("Jam finalizada. Tu cola personal está disponible.");
            return;
        }
        if !room.host && !connected {
            return;
        }
        ui.add_space(3.);
        ui.horizontal_wrapped(|ui| {
            library = primary(ui, "Añadir música");
            if connected && self.position.is_some() && self.position.unwrap() + 1 < self.queue.len()
            {
                let count = room.votes.iter().filter(|&&v| v).count();
                vote = ui
                    .add_enabled(
                        !room.votes[usize::from(!room.host)],
                        egui::Button::new(format!("Votar para saltar · {count}/2")),
                    )
                    .clicked();
            }
        });
        ui.label(RichText::new("Usa + en tu biblioteca para compartir una pista. Mantén Surco abierto mientras dure la Jam.").color(MUTED));
        if library {
            self.select(Section::Library);
            return;
        }
        if vote {
            self.vote(!self.jam.as_ref().unwrap().host);
        }
        ui.spacing_mut().item_spacing.y = 0.;
        self.track_list(ui, true);
    }

    pub(crate) fn jam_shortcut(&mut self, ui: &Ui, bar: Rect) {
        let Some(room) = &self.jam else {
            return;
        };
        let rect = Rect::from_center_size(bar.right_center() - vec2(110., 0.), vec2(120., 33.));
        ui.painter().rect_filled(rect, 16, PURPLE);
        widgets::icon(
            ui,
            rect.left_center() + vec2(17., 0.),
            17.,
            Icon::Jam,
            ACCENT,
        );
        widgets::text(
            ui,
            rect.left_center() + vec2(33., 0.),
            if room.connected() {
                "Jam · 2"
            } else {
                "Mi Jam"
            },
            13.,
            ACCENT,
            true,
            86.,
        );
        if widgets::hit(ui, rect, "return_jam", "Volver a la Jam").clicked() {
            self.select(Section::Jam);
        }
    }
}
