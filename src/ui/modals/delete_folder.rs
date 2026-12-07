use super::*;

impl ApiClient {
    /// "Delete '<name>'?" confirmation before a collection or folder is removed.
    pub(crate) fn render_confirm_delete_folder(&mut self, ctx: &egui::Context) {
        let Some(folder_id) = self.confirm_delete_folder_id.clone() else {
            return;
        };
        let Some(folder) = crate::find_folder_by_id(&self.state.folders, &folder_id) else {
            self.confirm_delete_folder_id = None;
            return;
        };
        let name = folder.name.clone();
        let count = folder_request_count(folder);
        match confirm_delete_folder_dialog(ctx, &name, count) {
            Some(true) => {
                self.confirm_delete_folder_id = None;
                self.delete_folder(&folder_id);
            }
            Some(false) => self.confirm_delete_folder_id = None,
            None => {}
        }
    }
}

/// Requests in `folder` and all of its subfolders.
pub(crate) fn folder_request_count(folder: &Folder) -> usize {
    folder.requests.len()
        + folder
            .subfolders
            .iter()
            .map(folder_request_count)
            .sum::<usize>()
}

/// `Some(true)` = Delete clicked, `Some(false)` = cancelled, `None` = still open.
fn confirm_delete_folder_dialog(ctx: &egui::Context, name: &str, count: usize) -> Option<bool> {
    let mut choice = None;
    let mut open = true;
    egui::Window::new(format!("Delete '{}'?", name))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .fixed_size([380.0, 0.0])
        .show(ctx, |ui| {
            ui.add_space(4.0);
            let requests = if count == 1 { "request" } else { "requests" };
            ui.label(
                egui::RichText::new(format!(
                    "This deletes {} {}, including those in subfolders. This can't be undone.",
                    count, requests
                ))
                .color(text())
                .size(13.0),
            );
            ui.add_space(16.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let delete_btn = ui.add(
                    egui::Button::new(egui::RichText::new("Delete").color(C_RED))
                        .fill(egui::Color32::TRANSPARENT)
                        .stroke(egui::Stroke::new(1.0_f32, C_RED)),
                );
                if delete_btn.clicked() {
                    choice = Some(true);
                }
                if ui.button("Cancel").clicked() {
                    choice = Some(false);
                }
            });
        });
    if !open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        choice = Some(false);
    }
    choice
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(requests: usize, subfolders: Vec<Folder>) -> Folder {
        Folder {
            id: Uuid::new_v4().to_string(),
            name: "f".to_string(),
            requests: (0..requests)
                .map(|_| Request {
                    id: Uuid::new_v4().to_string(),
                    name: "r".to_string(),
                    description: String::new(),
                    method: HttpMethod::GET,
                    url: "http://example.test".to_string(),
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
                })
                .collect(),
            subfolders,
            description: String::new(),
            sync: SyncConfig::default(),
        }
    }

    fn press(ctx: &egui::Context, key: egui::Key) -> Option<bool> {
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        let mut choice = None;
        ctx.run_ui(input, |ui| {
            choice = confirm_delete_folder_dialog(ui.ctx(), "c", 3);
        })
        .textures_delta
        .clear();
        choice
    }

    #[test]
    fn request_count_includes_nested_subfolders() {
        let tree = folder(
            2,
            vec![folder(1, vec![folder(3, vec![])]), folder(0, vec![])],
        );
        assert_eq!(folder_request_count(&tree), 6);
        assert_eq!(folder_request_count(&folder(0, vec![])), 0);
    }

    #[test]
    fn dialog_stays_open_without_a_choice_and_enter_does_not_delete() {
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            assert_eq!(confirm_delete_folder_dialog(ui.ctx(), "c", 3), None);
        })
        .textures_delta
        .clear();
        assert_eq!(press(&ctx, egui::Key::Enter), None);
    }

    #[test]
    fn escape_cancels() {
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            confirm_delete_folder_dialog(ui.ctx(), "c", 3);
        })
        .textures_delta
        .clear();
        assert_eq!(press(&ctx, egui::Key::Escape), Some(false));
    }
}
