use super::*;
use crate::ui::modal::{AppModal, ModalSize, FOOTER_BUTTON};

impl ApiClient {
    pub(crate) fn begin_save_draft(&mut self, idx: usize) {
        let Some(tab) = self.state.open_tabs.get(idx).cloned() else {
            return;
        };
        if !tab.folder_path.is_empty() {
            return; // not actually a draft
        }
        let Some(draft) = self
            .state
            .drafts
            .iter()
            .find(|d| d.id == tab.request_id)
            .cloned()
        else {
            return;
        };
        self.save_draft_open = true;
        self.save_draft_tab_id = Some(tab.request_id);
        self.save_draft_name = if draft.name.is_empty() || draft.name == "Untitled" {
            "New Request".to_string()
        } else {
            draft.name
        };
        // Default to the first top-level collection if any.
        self.save_draft_target_path = self
            .state
            .folders
            .first()
            .map(|f| vec![f.id.clone()])
            .unwrap_or_default();
        self.save_draft_search.clear();
        self.save_draft_new_folder_name = None;
        self.save_draft_name_focus_pending = true;
    }

    pub(crate) fn begin_move_request(&mut self, request_id: String, from_path: Vec<String>) {
        self.save_draft_open = true;
        self.save_draft_tab_id = None;
        self.move_request_id = Some(request_id);
        self.save_draft_target_path = from_path;
        self.save_draft_search.clear();
        self.save_draft_new_folder_name = None;
    }

    pub(crate) fn render_save_draft_modal(&mut self, ctx: &egui::Context) {
        if !self.save_draft_open {
            return;
        }
        let mut do_save = false;
        let mut do_cancel = false;
        let mut create_folder: Option<(Vec<String>, String)> = None;
        let t = tokens();
        let moving = self.move_request_id.is_some();
        let can_save = !self.save_draft_target_path.is_empty()
            && (moving || !self.save_draft_name.trim().is_empty());

        let res = AppModal::new(
            "save_request_modal",
            if moving {
                "Move request"
            } else {
                "Save request"
            },
        )
        .subtitle("Choose a collection or folder")
        .size(ModalSize::Lg)
        .show_with_footer(
            ctx,
            |ui, _first| {
                let name_resp = (!moving).then(|| {
                    ui.label(
                        egui::RichText::new("Request name")
                            .size(t.fs_body)
                            .color(t.muted),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.save_draft_name)
                            .margin(egui::vec2(8.0, 5.0))
                            .desired_width(f32::INFINITY),
                    )
                });

                let breadcrumb = self.save_draft_breadcrumb();
                let verb = if moving { "Move to" } else { "Save to" };
                ui.label(
                    egui::RichText::new(format!("{verb}  {breadcrumb}"))
                        .size(t.fs_body)
                        .color(t.text),
                );

                ui.add(
                    egui::TextEdit::singleline(&mut self.save_draft_search)
                        .hint_text(hint("Search for collection or folder"))
                        .margin(egui::vec2(8.0, 5.0))
                        .desired_width(f32::INFINITY),
                );

                egui::Frame::NONE
                    .fill(t.sunken)
                    .corner_radius(egui::CornerRadius::same(4))
                    .inner_margin(4.0)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::vertical()
                            .id_salt("save_draft_tree")
                            .max_height(340.0)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.spacing_mut().item_spacing.y = 0.0;
                                let folders = self.state.folders.clone();
                                let query = self.save_draft_search.to_lowercase();
                                for f in &folders {
                                    Self::render_save_tree_row(
                                        ui,
                                        f,
                                        &mut vec![],
                                        &mut self.save_draft_target_path,
                                        &query,
                                    );
                                }
                                // Ghost row, or the inline creator once clicked.
                                if self.save_draft_new_folder_name.is_none() {
                                    let row = ListRow {
                                        label: "New folder",
                                        leading: RowLeading::Icon(egui_phosphor::regular::PLUS),
                                        trailing: None,
                                        selected: false,
                                        indent: 0.0,
                                    };
                                    if list_row(ui, row, egui::Sense::click()).clicked() {
                                        self.save_draft_new_folder_name = Some(String::new());
                                    }
                                }
                            });
                    });

                let mut cancel_new_folder = false;
                if let Some(name) = self.save_draft_new_folder_name.as_mut() {
                    let target_path_snapshot = self.save_draft_target_path.clone();
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(name)
                                .hint_text(hint("New folder name"))
                                .margin(egui::vec2(8.0, 5.0))
                                .desired_width(260.0),
                        );
                        let enabled = !name.trim().is_empty();
                        if ui
                            .add_enabled(enabled, primary_button("Create").min_size(FOOTER_BUTTON))
                            .clicked()
                        {
                            create_folder =
                                Some((target_path_snapshot.clone(), name.trim().to_string()));
                        }
                        if ui
                            .add(secondary_button("Cancel").min_size(FOOTER_BUTTON))
                            .clicked()
                        {
                            cancel_new_folder = true;
                        }
                    });
                }
                if cancel_new_folder {
                    self.save_draft_new_folder_name = None;
                }

                if self.save_draft_name_focus_pending {
                    if let Some(name_resp) = name_resp {
                        name_resp.request_focus();
                    }
                    self.save_draft_name_focus_pending = false;
                }
            },
            |ui| {
                if ui
                    .add_enabled(
                        can_save,
                        primary_button(if moving { "Move" } else { "Save" })
                            .min_size(FOOTER_BUTTON),
                    )
                    .clicked()
                {
                    do_save = true;
                }
                if ui
                    .add(secondary_button("Cancel").min_size(FOOTER_BUTTON))
                    .clicked()
                {
                    do_cancel = true;
                }
            },
        );
        if res.close_requested {
            self.save_draft_open = false;
        }

        // Create the new folder outside the UI closure to avoid borrow
        // conflicts (we were holding `&self.state.folders` immutably while
        // iterating the tree).
        if let Some((parent_path, folder_name)) = create_folder {
            let new_id = Uuid::new_v4().to_string();
            let new_folder = Folder {
                id: new_id.clone(),
                name: folder_name,
                requests: vec![],
                subfolders: vec![],
                description: String::new(),
                sync: SyncConfig::default(),
            };
            let inserted = if parent_path.is_empty() {
                self.state.folders.push(new_folder);
                true
            } else if let Some(parent) = self.folder_at_path_mut(&parent_path) {
                parent.subfolders.push(new_folder);
                true
            } else {
                false
            };
            if inserted {
                let mut new_path = parent_path.clone();
                new_path.push(new_id);
                self.save_draft_target_path = new_path;
                self.save_draft_new_folder_name = None;
                self.save_state();
            }
        }

        if do_save {
            match self.move_request_id.take() {
                Some(id) => {
                    let to = self.save_draft_target_path.clone();
                    self.move_request(&id, to);
                    self.save_draft_open = false;
                }
                None => self.commit_save_draft(),
            }
        }
        if do_cancel || !self.save_draft_open {
            self.save_draft_open = false;
            self.save_draft_tab_id = None;
            self.move_request_id = None;
            self.save_draft_target_path.clear();
            self.save_draft_name.clear();
            self.save_draft_search.clear();
            self.save_draft_new_folder_name = None;
        }
    }

    /// Human-readable breadcrumb of the currently-selected destination
    /// folder path, e.g. "Personal / API v2 / Search".
    fn save_draft_breadcrumb(&self) -> String {
        if self.save_draft_target_path.is_empty() {
            return "(select a folder)".to_string();
        }
        let mut parts: Vec<String> = Vec::new();
        let mut current: Option<&Folder> = None;
        for (depth, id) in self.save_draft_target_path.iter().enumerate() {
            let found = if depth == 0 {
                self.state.folders.iter().find(|f| &f.id == id)
            } else {
                current.and_then(|c| c.subfolders.iter().find(|f| &f.id == id))
            };
            match found {
                Some(f) => {
                    parts.push(f.name.clone());
                    current = Some(f);
                }
                None => break,
            }
        }
        parts.join(" / ")
    }

    /// Recursively render one row of the save-draft folder tree. `path`
    /// is the running path from root down to (not including) `folder`;
    /// `target` is the currently-selected destination that this row will
    /// update when clicked.
    fn render_save_tree_row(
        ui: &mut egui::Ui,
        folder: &Folder,
        path: &mut Vec<String>,
        target: &mut Vec<String>,
        query: &str,
    ) {
        let mut this_path = path.clone();
        this_path.push(folder.id.clone());

        // Filter: show row if self or any descendant matches the query.
        let matches_self = query.is_empty() || folder.name.to_lowercase().contains(query);
        let matches_descendant = !query.is_empty()
            && folder
                .subfolders
                .iter()
                .any(|f| Self::subtree_has_match(f, query));
        if !matches_self && !matches_descendant {
            return;
        }

        let row = ListRow {
            label: &folder.name,
            leading: RowLeading::Icon(egui_phosphor::regular::FOLDER_SIMPLE),
            trailing: None,
            selected: *target == this_path,
            indent: 14.0 * path.len() as f32,
        };
        if list_row(ui, row, egui::Sense::click()).clicked() {
            *target = this_path.clone();
        }

        // Recurse into subfolders.
        if !folder.subfolders.is_empty() {
            path.push(folder.id.clone());
            for sub in &folder.subfolders {
                Self::render_save_tree_row(ui, sub, path, target, query);
            }
            path.pop();
        }
    }

    fn subtree_has_match(folder: &Folder, query: &str) -> bool {
        if folder.name.to_lowercase().contains(query) {
            return true;
        }
        folder
            .subfolders
            .iter()
            .any(|f| Self::subtree_has_match(f, query))
    }

    /// Mutable lookup of a folder at an arbitrary path (top-level collection
    /// at path[0], nested subfolders after). Returns None if the path
    /// doesn't resolve.
    pub(crate) fn folder_at_path_mut(&mut self, path: &[String]) -> Option<&mut Folder> {
        if path.is_empty() {
            return None;
        }
        let mut cur = self.state.folders.iter_mut().find(|f| f.id == path[0])?;
        for id in &path[1..] {
            cur = cur.subfolders.iter_mut().find(|f| &f.id == id)?;
        }
        Some(cur)
    }

    /// Move the draft referenced by the modal into the selected folder path.
    fn commit_save_draft(&mut self) {
        let Some(tab_id) = self.save_draft_tab_id.clone() else {
            return;
        };
        let target_path = self.save_draft_target_path.clone();
        if target_path.is_empty() {
            return;
        }
        let Some(idx) = crate::tab_index_of(&self.state.open_tabs, &tab_id) else {
            return;
        };
        let tab = self.state.open_tabs[idx].clone();
        if !tab.folder_path.is_empty() {
            return;
        }
        let draft_id = tab.request_id.clone();
        let draft_pos = self.state.drafts.iter().position(|d| d.id == draft_id);
        let Some(pos) = draft_pos else {
            return;
        };
        let mut req = self.state.drafts.remove(pos);
        req.name = self.save_draft_name.trim().to_string();

        let inserted = if let Some(folder) = self.folder_at_path_mut(&target_path) {
            folder.requests.push(req);
            true
        } else {
            false
        };
        if inserted {
            self.state.open_tabs[idx].folder_path = target_path.clone();
            self.selected_folder_path = target_path;
            self.selected_request_id = Some(draft_id);
            self.load_request_for_editing();
            self.save_state();
            self.show_toast("Request saved");
        }

        self.save_draft_open = false;
        self.save_draft_tab_id = None;
        self.save_draft_target_path.clear();
        self.save_draft_name.clear();
        self.save_draft_search.clear();
        self.save_draft_new_folder_name = None;
    }

    /// Create an "Untitled" draft request, add it as a tab, and activate it.
    /// The draft lives in `state.drafts` (persisted) until the user either
    /// closes the tab or explicitly saves it to a folder via the tab's
    /// right-click menu.
    pub(crate) fn new_draft_request(&mut self) {
        self.new_draft_request_with(HttpMethod::GET, String::new());
    }

    /// `new_draft_request` with the method and URL bar pre-filled.
    pub(crate) fn new_draft_request_with(&mut self, method: HttpMethod, url: String) {
        let draft = Request {
            id: Uuid::new_v4().to_string(),
            name: "Untitled".to_string(),
            description: String::new(),
            method,
            url,
            query_params: vec![],
            path_params: vec![],
            headers: vec![],
            cookies: vec![],
            body: String::new(),
            body_ext: None,
            auth: Auth::None,
            extractors: vec![],
            assertions: vec![],
            source: None,
        };
        let id = draft.id.clone();
        self.state.drafts.push(draft);
        self.open_request(vec![], id);
        self.save_state();
    }

    /// "Save changes?" confirmation when closing a draft (unsaved) tab.
    pub(crate) fn render_confirm_close_draft(&mut self, ctx: &egui::Context) {
        let Some(tab_id) = self.confirm_close_draft_id.clone() else {
            return;
        };
        let Some(idx) = crate::tab_index_of(&self.state.open_tabs, &tab_id) else {
            self.confirm_close_draft_id = None;
            return;
        };
        // Gather info about the draft for the message.
        let draft_url = self
            .state
            .open_tabs
            .get(idx)
            .and_then(|tab| self.state.drafts.iter().find(|d| d.id == tab.request_id))
            .map(|d| d.url.clone())
            .unwrap_or_default();

        let display_url = if draft_url.is_empty() {
            "Untitled request".to_string()
        } else if draft_url.chars().count() > 45 {
            let cut: String = draft_url.chars().take(45).collect();
            format!("{}...", cut)
        } else {
            draft_url
        };

        let t = tokens();
        let (mut dont_save, mut save, mut cancel) = (false, false, false);
        let res = AppModal::new("confirm_close_draft", "Save changes?")
            .size(ModalSize::Sm)
            .dismiss_on_backdrop(true)
            .show_with_footer(
                ctx,
                |ui, _first| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} has unsaved changes. Save these changes to avoid losing your work.",
                            display_url
                        ))
                        .color(t.text)
                        .size(t.fs_body),
                    );
                },
                |ui| {
                    save = ui
                        .add(primary_button("Save changes").min_size(FOOTER_BUTTON))
                        .clicked();
                    cancel = ui
                        .add(secondary_button("Cancel").min_size(FOOTER_BUTTON))
                        .clicked();
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        dont_save = ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("Don't save")
                                        .font(font_medium(t.fs_body))
                                        .color(t.danger),
                                )
                                .min_size(FOOTER_BUTTON),
                            )
                            .clicked();
                    });
                },
            );
        if dont_save {
            self.close_tab_force(idx);
            self.confirm_close_draft_id = None;
        }
        if save {
            self.confirm_close_draft_id = None;
            self.begin_save_draft(idx);
        }
        // Esc and the backdrop count as Cancel: keep the draft, save nothing.
        if cancel || res.close_requested {
            self.confirm_close_draft_id = None;
        }
    }
}
