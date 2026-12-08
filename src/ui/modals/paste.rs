use super::*;
use crate::ui::modal::{AppModal, ModalSize, FOOTER_BUTTON};

impl ApiClient {
    pub(crate) fn render_paste_modal(&mut self, ctx: &egui::Context) {
        if !self.show_paste_modal {
            return;
        }
        let mut do_import: Option<Request> = None;
        let mut do_cancel = false;
        let mut import_clicked = false;
        let t = tokens();
        let can_import = !self.paste_curl_text.trim().is_empty();
        let res = AppModal::new("paste_modal", "Import from cURL")
            .subtitle("Paste a curl command; it becomes a new request")
            .size(ModalSize::Md)
            .show_with_footer(
                ctx,
                |ui, first| {
                    let editor = ui.add(
                        egui::TextEdit::multiline(&mut self.paste_curl_text)
                            .code_editor()
                            .background_color(t.sunken)
                            .desired_rows(10)
                            .desired_width(f32::INFINITY)
                            .hint_text(hint("curl -X POST 'https://api.example.com' -H 'Content-Type: application/json' -d '{\"k\":\"v\"}'")),
                    );
                    if first {
                        editor.request_focus();
                    }
                    if !self.paste_error.is_empty() {
                        ui.label(
                            egui::RichText::new(&self.paste_error)
                                .size(t.fs_caption)
                                .color(t.danger),
                        );
                    }
                },
                |ui| {
                    if ui
                        .add_enabled(can_import, primary_button("Import").min_size(FOOTER_BUTTON))
                        .clicked()
                    {
                        import_clicked = true;
                    }
                    if ui
                        .add(secondary_button("Cancel").min_size(FOOTER_BUTTON))
                        .clicked()
                    {
                        do_cancel = true;
                    }
                },
            );
        if res.close_requested || do_cancel {
            self.show_paste_modal = false;
        }
        if import_clicked {
            match curl::parse_curl(&self.paste_curl_text) {
                Ok(req) => do_import = Some(req),
                Err(e) => self.paste_error = e,
            }
        }

        if let Some(mut req) = do_import {
            // Ensure we have a folder to put it in
            if self.state.folders.is_empty() {
                self.state.folders.push(Folder {
                    id: Uuid::new_v4().to_string(),
                    name: "Imported".to_string(),
                    requests: vec![],
                    subfolders: vec![],
                    description: String::new(),
                    sync: SyncConfig::default(),
                });
            }

            let target_path = if !self.selected_folder_path.is_empty() {
                self.selected_folder_path.clone()
            } else {
                vec![self.state.folders[0].id.clone()]
            };
            self.selected_folder_path = target_path;

            // Name based on method + host/path
            if req.name == "Imported from cURL" {
                let short = short_name_from_url(&req.url);
                req.name = format!("{} {}", req.method, short);
            }
            let new_id = req.id.clone();
            if let Some(folder) = self.get_current_folder_mut() {
                folder.requests.push(req);
            }
            self.save_state();
            let p = self.selected_folder_path.clone();
            self.open_request(p, new_id);
            self.show_paste_modal = false;
            self.show_toast("Request imported");
        }
    }
}
