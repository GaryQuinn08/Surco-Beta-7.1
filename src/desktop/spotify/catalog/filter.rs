use super::*;

#[derive(Default)]
pub(super) struct Filter {
    field: crate::list_filter::ListFilter,
    next: usize,
    pending: Option<Receiver<Result<Page, String>>>,
    error: Option<String>,
}
impl Filter {
    fn append(&mut self, page: &Page) {
        for item in page.rows.iter() {
            self.field.add(item.index, &item.title, &item.search_artist);
        }
        self.next += page.count;
    }
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        source: &Source,
        first: &Page,
        chunks: &BTreeMap<usize, Page>,
        total: usize,
    ) -> (Option<Arc<Vec<usize>>>, bool) {
        self.field.field(ui, *source == Source::Likes);
        if !self.field.active() {
            return (None, false);
        }
        if self.next == 0 {
            self.append(first);
        }
        if let Some(rx) = &self.pending {
            let result = match rx.try_recv() {
                Ok(r) => Some(r),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(_) => Some(Err("Se interrumpió la búsqueda.".into())),
            };
            if let Some(result) = result {
                self.pending = None;
                match result {
                    Ok(page) if page.count > 0 => self.append(&page),
                    Ok(_) => self.error = Some("La lista cambió. Pulsa Actualizar.".into()),
                    Err(e) => self.error = Some(e),
                }
            }
        }
        while self.next < total && self.pending.is_none() && self.error.is_none() {
            if let Some(page) = chunks.get(&self.next).filter(|p| p.count > 0) {
                self.append(page);
                continue;
            }
            let src = source.clone();
            let offset = self.next;
            self.pending = Some(streaming::spawn(ui.ctx(), move || {
                let data = web::get(&src.path(offset))?;
                Page::parse(&src, &data, offset)
            }));
        }
        ui.horizontal_wrapped(|ui| {
            if let Some(reason) = &self.error {
                ui.colored_label(ACCENT, reason);
                if ui.button("Reintentar búsqueda").clicked() {
                    self.error = None;
                    ui.ctx().request_repaint();
                }
            } else if self.next < total {
                ui.spinner();
                ui.label(format!("Buscando en Spotify… {} de {total}", self.next));
            }
        });
        (
            self.field.results(ui, self.next < total),
            self.field.changed,
        )
    }
}
