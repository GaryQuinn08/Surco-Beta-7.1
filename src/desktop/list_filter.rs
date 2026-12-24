// Only searchable text and the original position. Never store artwork or audio here.
use super::*;
use std::sync::Arc;

#[derive(Default)]
pub(super) struct ListFilter {
    input: String,
    terms: Vec<String>,
    keys: Vec<(usize, Box<str>)>,
    hits: Arc<Vec<usize>>,
    pub changed: bool,
}
impl ListFilter {
    fn matches(&self, key: &str) -> bool {
        self.terms.iter().all(|word| key.contains(word))
    }
    pub fn add(&mut self, pos: usize, title: &str, artist: &str) {
        let key = normalize(&format!("{title} {artist}")).into_boxed_str();
        if self.active() && self.matches(&key) {
            Arc::make_mut(&mut self.hits).push(pos);
        }
        self.keys.push((pos, key));
    }
    fn update(&mut self) {
        self.terms = normalize(&self.input)
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        self.hits = Arc::new(if self.active() {
            self.keys
                .iter()
                .filter(|(_, key)| self.matches(key))
                .map(|(pos, _)| *pos)
                .collect()
        } else {
            Vec::new()
        });
    }
    pub fn active(&self) -> bool {
        !self.terms.is_empty()
    }
    pub fn field(&mut self, ui: &mut egui::Ui, likes: bool) {
        self.changed = false;
        ui.horizontal(|ui| {
            let hint = if likes {
                "Buscar en Me gusta por canción o artista"
            } else {
                "Buscar en esta playlist por canción o artista"
            };
            let edit = ui.add(
                egui::TextEdit::singleline(&mut self.input)
                    .hint_text(hint)
                    .desired_width((ui.available_width() - 100.).clamp(120., 520.))
                    .char_limit(150)
                    .margin(egui::Margin::symmetric(9, 6)),
            );
            self.changed = edit.changed();
            if !self.input.is_empty() && ui.button("Borrar").clicked() {
                self.input.clear();
                self.changed = true;
                edit.request_focus();
            }
        });
        if self.changed {
            self.update();
        }
    }
    pub fn results(&self, ui: &mut egui::Ui, pending: bool) -> Option<Arc<Vec<usize>>> {
        if !self.active() {
            return None;
        }
        let n = self.hits.len();
        if n == 0 && !pending {
            ui.colored_label(
                MUTED,
                "Sin coincidencias. Prueba con otro título o artista.",
            );
        } else {
            ui.colored_label(
                MUTED,
                format!("{} {}", n, if n == 1 { "resultado" } else { "resultados" }),
            );
        }
        Some(self.hits.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_positions_and_partial_accent_insensitive_search() {
        let mut f = ListFilter::default();
        f.add(0, "Sol", "Luna");
        f.add(49, "Corazón", "Ángela");
        f.add(50, "Noche", "ÁNGELA");
        f.input = "  ANGE   cora ".into();
        f.update();
        assert_eq!(*f.hits, [49]);
        f.add(2750, "Corazón", "Ángela");
        assert_eq!(*f.hits, [49, 2750]);
        f.input = "noche".into();
        f.update();
        assert_eq!(*f.hits, [50]);
        f.input = "不存在".into();
        f.update();
        assert!(f.hits.is_empty());
        f.add(3001, "不存在", "星");
        assert_eq!(*f.hits, [3001]);
        f.input.clear();
        f.update();
        assert!(!f.active());
    }
}
