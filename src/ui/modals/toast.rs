use super::*;

impl ApiClient {
    /// "Request deleted" toast with an Undo button that puts `req` back at `index`.
    pub(crate) fn offer_undo_delete(&mut self, path: Vec<String>, index: usize, req: Request) {
        self.toast = Some(("Request deleted".to_string(), 6.0));
        self.deleted_request = Some((path, index, req));
    }

    pub(crate) fn undo_delete_request(&mut self) {
        let Some((path, index, req)) = self.deleted_request.take() else {
            return;
        };
        let Some(folder) = self.folder_at_path_mut(&path) else {
            self.show_toast("Could not restore: its folder was deleted");
            return;
        };
        restore_request(folder, index, req);
        self.save_state();
        self.show_toast("Request restored");
    }

    pub(crate) fn render_toast(&mut self, ctx: &egui::Context) {
        let Some((msg, ttl)) = self.toast.clone() else {
            return;
        };
        let dt = ctx.input(|i| i.unstable_dt);
        let new_ttl = ttl - dt;
        if new_ttl <= 0.0 {
            self.toast = None;
            self.deleted_request = None;
            return;
        }
        self.toast = Some((msg.clone(), new_ttl));
        ctx.request_repaint();
        let can_undo = self.deleted_request.is_some();
        let mut undo = false;
        egui::Area::new(egui::Id::unique("toast"))
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -16.0))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(bg())
                    .stroke(egui::Stroke::new(1.0_f32, accent()))
                    .corner_radius(10)
                    .inner_margin(10.0)
                    .show(ui, |ui| {
                        ui.set_min_width(160.0);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Label::new(egui::RichText::new(msg).color(text()).size(13.0))
                                    .extend(),
                            );
                            if can_undo {
                                undo = ui.add(secondary_button("Undo")).clicked();
                            }
                        });
                    });
            });
        if undo {
            self.undo_delete_request();
        }
    }
}

/// Put a deleted request back at its old position, or last if the folder shrank.
fn restore_request(folder: &mut Folder, index: usize, req: Request) {
    let index = index.min(folder.requests.len());
    folder.requests.insert(index, req);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(name: &str) -> Request {
        Request {
            id: name.to_string(),
            name: name.to_string(),
            description: String::new(),
            method: HttpMethod::GET,
            url: String::new(),
            query_params: vec![],
            path_params: vec![],
            headers: vec![],
            cookies: vec![],
            body: String::new(),
            body_ext: None,
            auth: Auth::default(),
            extractors: vec![],
            assertions: vec![],
            source: None,
        }
    }

    fn names(f: &Folder) -> Vec<&str> {
        f.requests.iter().map(|r| r.name.as_str()).collect()
    }

    #[test]
    fn undo_puts_the_request_back_where_it_was() {
        let mut f = Folder {
            id: "f".to_string(),
            name: "f".to_string(),
            requests: vec![req("a"), req("b"), req("c")],
            subfolders: vec![],
            description: String::new(),
            sync: SyncConfig::default(),
        };
        let b = f.requests.remove(1);
        restore_request(&mut f, 1, b);
        assert_eq!(names(&f), ["a", "b", "c"]);

        let c = f.requests.remove(2);
        f.requests.clear();
        restore_request(&mut f, 2, c);
        assert_eq!(names(&f), ["c"]);
    }
}
