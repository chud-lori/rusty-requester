use super::delete_folder::confirm_delete_dialog;
use super::*;
use crate::ui::modal::{AppModal, ModalSize};

impl ApiClient {
    pub(crate) fn render_env_modal(&mut self, ctx: &egui::Context) {
        if !self.show_env_modal {
            return;
        }
        let mut delete_id: Option<String> = None;
        let mut add_missing_key: Option<(String, KvRow)> = None;
        let mut copy_summary: Option<String> = None;

        self.normalize_env_compare_selection();

        let t = tokens();
        let tab_id = egui::Id::unique("env_modal_tab");
        let focus_name_id = egui::Id::unique("env_modal_focus_name");
        let mut tab = ctx
            .data(|d| d.get_temp::<EnvTab>(tab_id))
            .unwrap_or_default();
        if self.state.environments.len() < 2 {
            tab = EnvTab::Variables;
        }
        let empty = self.state.environments.is_empty();
        let res = AppModal::new("env_modal", "Environments")
            .subtitle("Reference a variable as {{name}} in a request")
            .size(if empty { ModalSize::Md } else { ModalSize::Lg })
            .show(ctx, |ui, _first| {
                if empty {
                    return empty_state(
                        ui,
                        egui_phosphor::regular::GLOBE_SIMPLE,
                        "No environments yet",
                        "An environment holds variables such as a base URL or a token. \
                         Switch environments to send the same request to different servers.",
                        Some("New environment"),
                    );
                }
                let mut create = false;
                ui.horizontal_top(|ui| {
                    // Left column: env list, then a ghost row that creates one.
                    egui::Frame::NONE
                        .fill(t.sunken)
                        .corner_radius(egui::CornerRadius::same(4))
                        .inner_margin(egui::Margin::same(4))
                        .show(ui, |ui| {
                            ui.set_width(176.0 - 8.0);
                            egui::ScrollArea::vertical()
                                .id_salt("env_modal_list")
                                .max_height(360.0)
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 0.0;
                                    for env in &self.state.environments {
                                        let selected = self.selected_env_for_edit.as_deref()
                                            == Some(env.id.as_str());
                                        let row = ListRow {
                                            label: &env.name,
                                            leading: RowLeading::None,
                                            trailing: None,
                                            selected,
                                            indent: 0.0,
                                        };
                                        if list_row(ui, row, egui::Sense::click()).clicked() {
                                            self.selected_env_for_edit = Some(env.id.clone());
                                        }
                                    }
                                    let new_row = ListRow {
                                        label: "New environment",
                                        leading: RowLeading::Icon(egui_phosphor::regular::PLUS),
                                        trailing: None,
                                        selected: false,
                                        indent: 0.0,
                                    };
                                    create = list_row(ui, new_row, egui::Sense::click()).clicked();
                                });
                        });

                    // Right column: name + delete, then the Variables / Compare tabs.
                    ui.vertical(|ui| {
                        let id = self.selected_env_for_edit.clone();
                        let env_idx = id.as_ref().and_then(|id| {
                            self.state.environments.iter().position(|e| &e.id == id)
                        });
                        let Some(idx) = env_idx else {
                            ui.label(
                                egui::RichText::new(
                                    "Select an environment on the left, or create a new one.",
                                )
                                .color(t.muted),
                            );
                            return;
                        };
                        let mut name = self.state.environments[idx].name.clone();
                        ui.horizontal(|ui| {
                            let field = ui.add(
                                egui::TextEdit::singleline(&mut name)
                                    .margin(egui::vec2(8.0, 5.0))
                                    .desired_width(ui.available_width() - 36.0),
                            );
                            if ui.ctx().data_mut(|d| d.remove_temp::<bool>(focus_name_id))
                                == Some(true)
                            {
                                field.request_focus();
                            }
                            if field.changed() {
                                self.state.environments[idx].name = name.clone();
                                self.save_state();
                            }
                            if trash_button(ui).clicked() {
                                delete_id = Some(self.state.environments[idx].id.clone());
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            tab_button(ui, &mut tab, EnvTab::Variables, "Variables");
                            ui.add_enabled_ui(self.state.environments.len() >= 2, |ui| {
                                tab_button(ui, &mut tab, EnvTab::Compare, "Compare");
                            })
                            .response
                            .on_disabled_hover_text("Create a second environment to compare");
                        });
                        match tab {
                            EnvTab::Variables => {
                                let mut vars = self.state.environments[idx].variables.clone();
                                if render_kv_table(ui, "", &mut vars, false, true) {
                                    self.state.environments[idx].variables = vars;
                                    self.save_state();
                                }
                            }
                            EnvTab::Compare => {
                                self.render_env_compare(ui, &mut add_missing_key, &mut copy_summary)
                            }
                        }
                    });
                });
                create
            });
        let create_env = res.inner;
        ctx.data_mut(|d| d.insert_temp(tab_id, tab));
        if res.close_requested {
            self.show_env_modal = false;
            self.confirm_delete_env_id = None;
        }
        if delete_id.is_some() {
            self.confirm_delete_env_id = delete_id.take();
        }
        if let Some(id) = self.confirm_delete_env_id.clone() {
            match self.state.environments.iter().find(|e| e.id == id) {
                Some(env) => {
                    let message = env_delete_message(env);
                    let name = env.name.clone();
                    match confirm_delete_dialog(ctx, "confirm_delete_env", &name, &message) {
                        Some(true) => {
                            self.confirm_delete_env_id = None;
                            delete_id = Some(id);
                        }
                        Some(false) => self.confirm_delete_env_id = None,
                        None => {}
                    }
                }
                None => self.confirm_delete_env_id = None,
            }
        }

        if create_env {
            let new = Environment {
                id: Uuid::new_v4().to_string(),
                name: format!("Environment {}", self.state.environments.len() + 1),
                variables: vec![],
                cookies: vec![],
            };
            let new_id = new.id.clone();
            self.state.environments.push(new);
            self.selected_env_for_edit = Some(new_id);
            ctx.data_mut(|d| d.insert_temp(focus_name_id, true));
            self.normalize_env_compare_selection();
            self.save_state();
        }
        if let Some(id) = delete_id {
            self.state.environments.retain(|e| e.id != id);
            if self.state.active_env_id.as_deref() == Some(&id) {
                self.state.active_env_id = None;
            }
            if self.selected_env_for_edit.as_deref() == Some(&id) {
                self.selected_env_for_edit = self.state.environments.first().map(|e| e.id.clone());
            }
            if self.env_compare_source_id.as_deref() == Some(&id) {
                self.env_compare_source_id = None;
            }
            if self.env_compare_target_id.as_deref() == Some(&id) {
                self.env_compare_target_id = None;
            }
            self.normalize_env_compare_selection();
            self.save_state();
        }
        if let Some((target_id, row)) = add_missing_key {
            if let Some(env) = self
                .state
                .environments
                .iter_mut()
                .find(|env| env.id == target_id)
            {
                env.variables.push(row);
                self.save_state();
                self.show_toast("Missing environment key added");
            }
        }
        if let Some(summary) = copy_summary {
            ctx.copy_text(summary);
            self.show_toast("Environment diff summary copied");
        }
    }

    fn render_env_compare(
        &mut self,
        ui: &mut egui::Ui,
        add_missing_key: &mut Option<(String, KvRow)>,
        copy_summary: &mut Option<String>,
    ) {
        let t = tokens();
        ui.horizontal(|ui| {
            env_combo(
                ui,
                "env_compare_source",
                "Source",
                &self.state.environments,
                &mut self.env_compare_source_id,
            );
            if icon_btn(ui, egui_phosphor::regular::ARROWS_LEFT_RIGHT, "Swap").clicked() {
                std::mem::swap(
                    &mut self.env_compare_source_id,
                    &mut self.env_compare_target_id,
                );
            }
            env_combo(
                ui,
                "env_compare_target",
                "Target",
                &self.state.environments,
                &mut self.env_compare_target_id,
            );
        });

        let find = |id: &Option<String>| {
            id.as_ref()
                .and_then(|id| self.state.environments.iter().find(|e| &e.id == id))
                .cloned()
        };
        let (Some(source), Some(target)) = (
            find(&self.env_compare_source_id),
            find(&self.env_compare_target_id),
        ) else {
            return;
        };
        let diff = compare_environments(&source, &target);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let parts = [
                (diff.missing.len(), "missing", t.danger),
                (diff.added.len(), "added", t.success),
                (diff.changed.len(), "changed", t.warning),
                (diff.unchanged.len(), "unchanged", t.muted),
            ];
            for (i, (n, word, color)) in parts.into_iter().enumerate() {
                if i > 0 {
                    diff_caption(ui, "·", t.muted);
                }
                diff_caption(ui, &n.to_string(), color);
                diff_caption(ui, word, t.muted);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(secondary_button("Copy safe summary")).clicked() {
                    *copy_summary = Some(safe_summary(&source.name, &target.name, &diff));
                }
            });
        });

        if source.id == target.id {
            ui.label(
                egui::RichText::new("Pick two different environments for a useful diff.")
                    .color(t.muted),
            );
        } else if diff.is_empty() {
            ui.label(egui::RichText::new("No variable keys in either environment.").color(t.muted));
        } else {
            render_env_diff_group(
                ui,
                "Missing from target",
                &diff.missing,
                t.danger,
                Some((&target.id, &source.name)),
                add_missing_key,
            );
            render_env_diff_group(
                ui,
                "Added in target",
                &diff.added,
                t.success,
                None,
                add_missing_key,
            );
            render_env_diff_group(
                ui,
                "Changed",
                &diff.changed,
                t.warning,
                None,
                add_missing_key,
            );
            render_env_diff_group(
                ui,
                "Unchanged",
                &diff.unchanged,
                t.muted,
                None,
                add_missing_key,
            );
        }
    }

    fn normalize_env_compare_selection(&mut self) {
        let ids: Vec<String> = self
            .state
            .environments
            .iter()
            .map(|env| env.id.clone())
            .collect();
        if ids.is_empty() {
            self.env_compare_source_id = None;
            self.env_compare_target_id = None;
            return;
        }

        let preferred_source = self
            .env_compare_source_id
            .clone()
            .filter(|id| ids.contains(id))
            .or_else(|| {
                self.state
                    .active_env_id
                    .clone()
                    .filter(|id| ids.contains(id))
            })
            .or_else(|| {
                self.selected_env_for_edit
                    .clone()
                    .filter(|id| ids.contains(id))
            })
            .unwrap_or_else(|| ids[0].clone());

        let preferred_target = self
            .env_compare_target_id
            .clone()
            .filter(|id| ids.contains(id) && id != &preferred_source)
            .or_else(|| ids.iter().find(|id| *id != &preferred_source).cloned())
            .unwrap_or_else(|| preferred_source.clone());

        self.env_compare_source_id = Some(preferred_source);
        self.env_compare_target_id = Some(preferred_target);
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
enum EnvTab {
    #[default]
    Variables,
    Compare,
}

/// Body of the "Delete environment?" confirm: what the delete takes with it.
fn env_delete_message(env: &Environment) -> String {
    let n = env.variables.len();
    let vars = if n == 1 { "variable" } else { "variables" };
    let cookies = if env.cookies.is_empty() {
        String::new()
    } else {
        let c = env.cookies.len();
        format!(
            " and {c} stored {}",
            if c == 1 { "cookie" } else { "cookies" }
        )
    };
    format!("This deletes {n} {vars}{cookies}. This can't be undone.")
}

/// Danger colour on hover only; the delete it triggers asks to confirm first.
fn trash_button(ui: &mut egui::Ui) -> egui::Response {
    let t = tokens();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        if hovered {
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::same(4), t.hover);
        }
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            egui_phosphor::regular::TRASH,
            egui::FontId::proportional(16.0),
            if hovered { t.danger } else { t.muted },
        );
    }
    paint_focus_ring(ui, &resp);
    name_control(&resp, "Delete environment");
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Delete environment")
}

fn env_combo(
    ui: &mut egui::Ui,
    id_salt: &str,
    label: &str,
    envs: &[Environment],
    selected_id: &mut Option<String>,
) {
    let selected_name = selected_id
        .as_ref()
        .and_then(|id| envs.iter().find(|env| &env.id == id))
        .map(|env| env.name.as_str())
        .unwrap_or("Select");

    let t = tokens();
    ui.label(egui::RichText::new(label).size(t.fs_caption).color(t.muted));
    egui::ComboBox::from_id_salt(id_salt)
        .selected_text(selected_name)
        .width(170.0)
        .show_ui(ui, |ui| {
            for env in envs {
                let selected = selected_id.as_deref() == Some(env.id.as_str());
                if ui.selectable_label(selected, &env.name).clicked() {
                    *selected_id = Some(env.id.clone());
                }
            }
        });
}

fn diff_caption(ui: &mut egui::Ui, s: &str, color: egui::Color32) {
    ui.label(
        egui::RichText::new(s)
            .size(tokens().fs_caption)
            .color(color),
    );
}

fn render_env_diff_group(
    ui: &mut egui::Ui,
    title: &str,
    entries: &[EnvDiffEntry],
    color: egui::Color32,
    add_target: Option<(&str, &str)>,
    add_missing_key: &mut Option<(String, KvRow)>,
) {
    if entries.is_empty() {
        return;
    }

    let t = tokens();
    egui::CollapsingHeader::new(section_text(title, Some(entries.len())).color(color))
        .id_salt(("env_diff_group", title))
        .icon(paint_folder_chevron)
        .default_open(!matches!(title, "Unchanged"))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for entry in entries {
                ui.horizontal(|ui| {
                    ui.set_min_height(24.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let (Some((target_id, source_name)), Some(source)) =
                            (add_target, entry.source.as_ref())
                        {
                            if ui.button("Add to target").clicked() {
                                *add_missing_key = Some((
                                    target_id.to_string(),
                                    KvRow {
                                        enabled: source.enabled,
                                        key: entry.key.clone(),
                                        value: source.value.clone(),
                                        description: format!("Added from {}", source_name),
                                        secret: false,
                                        secret_ref: String::new(),
                                    },
                                ));
                            }
                        }
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.add_sized(
                                [150.0, 24.0],
                                egui::Label::new(
                                    egui::RichText::new(&entry.key)
                                        .font(egui::FontId::monospace(t.fs_mono))
                                        .color(t.text),
                                )
                                .truncate(),
                            );
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(env_entry_value(entry))
                                        .size(t.fs_body)
                                        .color(t.muted),
                                )
                                .truncate(),
                            );
                        });
                    });
                });
            }
        });
}

fn env_entry_value(entry: &EnvDiffEntry) -> String {
    match (&entry.source, &entry.target) {
        (Some(source), Some(target)) => format!(
            "{}{} -> {}{}",
            display_value(&entry.key, &source.value),
            enabled_suffix(source.enabled),
            display_value(&entry.key, &target.value),
            enabled_suffix(target.enabled)
        ),
        (Some(source), None) => format!(
            "{}{}",
            display_value(&entry.key, &source.value),
            enabled_suffix(source.enabled)
        ),
        (None, Some(target)) => format!(
            "{}{}",
            display_value(&entry.key, &target.value),
            enabled_suffix(target.enabled)
        ),
        (None, None) => String::new(),
    }
}

fn enabled_suffix(enabled: bool) -> &'static str {
    if enabled {
        ""
    } else {
        " (disabled)"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(vars: usize, cookies: usize) -> Environment {
        let row = KvRow {
            enabled: true,
            key: "k".to_string(),
            value: "v".to_string(),
            description: String::new(),
            secret: false,
            secret_ref: String::new(),
        };
        Environment {
            id: "e".to_string(),
            name: "Staging".to_string(),
            variables: vec![row; vars],
            cookies: vec![
                serde_json::from_value(serde_json::json!({"name": "s", "value": "v"}))
                    .unwrap();
                cookies
            ],
        }
    }

    #[test]
    fn delete_confirm_states_what_is_lost() {
        assert_eq!(
            env_delete_message(&env(20, 0)),
            "This deletes 20 variables. This can't be undone."
        );
        assert_eq!(
            env_delete_message(&env(1, 1)),
            "This deletes 1 variable and 1 stored cookie. This can't be undone."
        );
    }
}
