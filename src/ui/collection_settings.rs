use crate::theme::*;
use crate::ui::modal::{AppModal, ModalSize};
use crate::widgets::{list_row, ListRow, RowLeading};
use crate::{find_folder_by_id, find_folder_by_id_mut, ApiClient};
use eframe::egui;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum CollectionSettingsSection {
    #[default]
    Directory,
    Secrets,
    Git,
    OpenApi,
}

#[derive(Default)]
struct CollectionSettingsActions {
    choose_git_dir: bool,
    choose_openapi_file: bool,
    import_workspace: bool,
    export_workspace: bool,
    pull_remote: bool,
    push_remote: bool,
    refresh_git_status: bool,
    refresh_openapi: bool,
}

impl ApiClient {
    pub(crate) fn render_collection_settings_modal(&mut self, ctx: &egui::Context) {
        if !self.show_collection_settings_modal {
            return;
        }

        let Some(folder_id) = self.collection_settings_folder_id.clone() else {
            self.show_collection_settings_modal = false;
            return;
        };
        let Some(folder) = find_folder_by_id(&self.state.folders, &folder_id).cloned() else {
            self.show_collection_settings_modal = false;
            self.show_toast("Collection not found");
            return;
        };

        let mut sync = folder.sync.clone();
        let mut collection_name = folder.name.clone();
        let mut changed = false;
        let mut name_changed = false;
        let mut actions = CollectionSettingsActions::default();

        let res = AppModal::new("collection_settings_modal", "Collection settings")
            .subtitle(&folder.name)
            .size(ModalSize::Lg)
            .show(ctx, |ui, _first| {
                let git_ready = !sync.git_workspace_dir.trim().is_empty();
                let is_git_repo = git_ready
                    && std::path::Path::new(sync.git_workspace_dir.trim())
                        .join(".git")
                        .is_dir();
                let busy = self.sync_in_flight.is_some();
                let openapi_ready = !sync.openapi_spec_path.trim().is_empty();

                text_field_group(
                    ui,
                    "Name",
                    &mut collection_name,
                    "Collection name",
                    &mut name_changed,
                );
                ui.add_space(8.0);
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(168.0);
                        render_section_picker(
                            ui,
                            &mut self.collection_settings_section,
                            git_ready,
                            is_git_repo,
                            openapi_ready,
                        );
                    });
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());
                        match self.collection_settings_section {
                            CollectionSettingsSection::Directory => {
                                directory_section(
                                    ui,
                                    &mut sync,
                                    git_ready,
                                    is_git_repo,
                                    busy,
                                    &mut changed,
                                    &mut actions,
                                );
                            }
                            CollectionSettingsSection::Secrets => {
                                secrets_section(ui, &mut sync, &mut changed);
                            }
                            CollectionSettingsSection::Git => {
                                git_section(
                                    ui,
                                    &mut sync.git_commit_message,
                                    is_git_repo,
                                    busy,
                                    &self.collection_git_status,
                                    &mut changed,
                                    &mut actions,
                                );
                            }
                            CollectionSettingsSection::OpenApi => {
                                openapi_section(
                                    ui,
                                    &mut sync.openapi_spec_path,
                                    openapi_ready,
                                    busy,
                                    &mut changed,
                                    &mut actions,
                                );
                            }
                        }

                        if let Some(sync) = &self.sync_in_flight {
                            sync_status(ui, &sync.label);
                        }
                    });
                });
            });

        if res.close_requested {
            self.show_collection_settings_modal = false;
        }

        if changed || name_changed {
            if let Some(folder) = find_folder_by_id_mut(&mut self.state.folders, &folder_id) {
                if changed {
                    folder.sync = sync;
                }
                if name_changed {
                    let trimmed = collection_name.trim();
                    if !trimmed.is_empty() {
                        folder.name = trimmed.to_string();
                    }
                }
                self.save_state();
            }
        }
        if actions.choose_git_dir {
            self.choose_collection_git_workspace_dir(&folder_id);
        }
        if actions.choose_openapi_file {
            self.choose_collection_openapi_spec_file(&folder_id);
        }
        if actions.import_workspace {
            self.import_collection_workspace_from_config(&folder_id);
        }
        if actions.export_workspace {
            self.export_collection_workspace_from_config(&folder_id);
        }
        if actions.pull_remote {
            self.pull_collection_workspace_from_config(&folder_id);
        }
        if actions.push_remote {
            self.push_collection_workspace_from_config(&folder_id);
        }
        if actions.refresh_git_status {
            self.refresh_collection_git_status_from_config(&folder_id);
        }
        if actions.refresh_openapi {
            self.refresh_collection_openapi_from_config(&folder_id);
        }
    }
}

fn render_section_picker(
    ui: &mut egui::Ui,
    selected: &mut CollectionSettingsSection,
    git_ready: bool,
    is_git_repo: bool,
    openapi_ready: bool,
) {
    use egui_phosphor::regular as icon;
    ui.spacing_mut().item_spacing.y = 0.0;
    let sections = [
        (
            CollectionSettingsSection::Directory,
            icon::FOLDER_SIMPLE,
            "Directory",
            if git_ready {
                "Folder selected"
            } else {
                "Not linked"
            },
            git_ready,
        ),
        (
            CollectionSettingsSection::Secrets,
            icon::KEY,
            "Secrets",
            "Masked by default",
            true,
        ),
        (
            CollectionSettingsSection::Git,
            icon::GIT_BRANCH,
            "Git remote",
            if is_git_repo {
                "Repository ready"
            } else {
                "Needs .git folder"
            },
            is_git_repo,
        ),
        (
            CollectionSettingsSection::OpenApi,
            icon::FILE_CODE,
            "OpenAPI",
            if openapi_ready {
                "Spec selected"
            } else {
                "No spec selected"
            },
            openapi_ready,
        ),
    ];
    for (section, glyph, title, status, ready) in sections {
        // 168px leaves no room for the status words, so a check marks ready and hover says why.
        let row = ListRow {
            label: title,
            leading: RowLeading::Icon(glyph),
            trailing: ready.then_some(icon::CHECK),
            selected: *selected == section,
            indent: 0.0,
        };
        if list_row(ui, row, egui::Sense::click())
            .on_hover_text(status)
            .clicked()
        {
            *selected = section;
        }
    }
}

fn directory_section(
    ui: &mut egui::Ui,
    sync: &mut crate::model::SyncConfig,
    git_ready: bool,
    is_git_repo: bool,
    busy: bool,
    changed: &mut bool,
    actions: &mut CollectionSettingsActions,
) {
    pane_header(
        ui,
        "Collection directory",
        "Store this collection as reviewable .rr files. Use a Git repository root if you want pull and push actions.",
    );
    path_field_group(
        ui,
        "Directory",
        &mut sync.git_workspace_dir,
        "/path/to/collection-repo",
        changed,
        || actions.choose_git_dir = true,
    );
    ui.add_space(10.0);
    if ui
        .checkbox(
            &mut sync.file_backed,
            "Keep linked directory in sync after app edits",
        )
        .changed()
    {
        *changed = true;
        if sync.file_backed && git_ready {
            actions.export_workspace = true;
        }
    }
    ui.label(
        egui::RichText::new(
            "When enabled, normal saves rewrite workspace.json, requests/, and environments/ so Git status reflects the current collection.",
        )
        .size(tokens().fs_caption)
        .color(muted()),
    );
    if git_ready && !is_git_repo {
        ui.add_space(8.0);
        status_note(
            ui,
            "Remote pull/push needs the repository root containing .git.",
            warning(),
        );
    } else if git_ready {
        ui.add_space(8.0);
        let message = if sync.file_backed {
            "File-backed collection is active. Edits are written to the linked directory on save."
        } else {
            "Directory linked for manual import/export. Enable file-backed sync or click Export now to write files."
        };
        status_note(ui, message, success_green());
    }
    ui.add_space(12.0);
    action_buttons(ui, |ui| {
        if fixed_button(ui, git_ready && !busy, "Import from folder", 142.0).clicked() {
            actions.import_workspace = true;
        }
        if fixed_button(ui, git_ready && !busy, "Export now", 112.0).clicked() {
            actions.export_workspace = true;
        }
    });
}

fn secrets_section(ui: &mut egui::Ui, sync: &mut crate::model::SyncConfig, changed: &mut bool) {
    pane_header(
        ui,
        "Secrets and review rules",
        "Control which values stay readable in exported .rr files and which values are masked before sharing.",
    );
    ui.add_space(12.0);
    if ui
        .checkbox(
            &mut sync.include_secrets_in_git_workspace,
            "Include secrets in collection exports",
        )
        .changed()
    {
        *changed = true;
    }
    ui.label(
        egui::RichText::new(
            "Keep this off for shared repos. A private repo is access control, not encryption.",
        )
        .size(tokens().fs_caption)
        .color(muted()),
    );
    ui.add_space(14.0);
    text_field_group(
        ui,
        "Always mask",
        &mut sync.mask_key_patterns,
        "x-api-key, token, authorization",
        changed,
    );
    ui.add_space(8.0);
    text_field_group(
        ui,
        "Keep readable",
        &mut sync.allow_key_patterns,
        "platform, env, app-version",
        changed,
    );
}

fn git_section(
    ui: &mut egui::Ui,
    git_commit_message: &mut String,
    is_git_repo: bool,
    busy: bool,
    git_status: &str,
    changed: &mut bool,
    actions: &mut CollectionSettingsActions,
) {
    pane_header(
        ui,
        "Git remote",
        "Pull, review, commit, and push through your existing local Git credentials. Rusty Requester does not store provider tokens.",
    );
    ui.add_space(8.0);
    info_note(
        ui,
        "Private remotes use your local Git credentials. No provider tokens are stored.",
    );
    ui.add_space(12.0);
    text_field_group(
        ui,
        "Commit",
        git_commit_message,
        "Sync Rusty Requester collection",
        changed,
    );
    ui.add_space(14.0);
    action_buttons(ui, |ui| {
        if fixed_button(ui, is_git_repo && !busy, "Refresh changes", 130.0).clicked() {
            actions.refresh_git_status = true;
        }
        if fixed_button(ui, is_git_repo && !busy, "Pull from remote", 130.0).clicked() {
            actions.pull_remote = true;
        }
        if fixed_button(ui, is_git_repo && !busy, "Commit and push", 130.0).clicked() {
            actions.push_remote = true;
        }
    });
    if !is_git_repo {
        ui.add_space(10.0);
        status_note(
            ui,
            "Choose a collection directory that contains a .git folder to enable remote actions.",
            warning(),
        );
    }
    if !git_status.is_empty() {
        ui.add_space(12.0);
        egui::Frame::NONE
            .fill(sunken())
            .corner_radius(egui::CornerRadius::same(4))
            .inner_margin(egui::Margin::symmetric(10, 8))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(180.0)
                    .show(ui, |ui| {
                        ui.monospace(git_status);
                    });
            });
    }
}

fn openapi_section(
    ui: &mut egui::Ui,
    openapi_spec_path: &mut String,
    openapi_ready: bool,
    busy: bool,
    changed: &mut bool,
    actions: &mut CollectionSettingsActions,
) {
    pane_header(
        ui,
        "OpenAPI refresh",
        "Regenerate requests from a local OpenAPI JSON or YAML file without replacing your whole app workspace.",
    );
    ui.add_space(12.0);
    path_field_group(
        ui,
        "Spec file",
        openapi_spec_path,
        "/path/to/openapi.yaml",
        changed,
        || actions.choose_openapi_file = true,
    );
    ui.add_space(14.0);
    action_buttons(ui, |ui| {
        if fixed_button(
            ui,
            openapi_ready && !busy,
            "Refresh collection from OpenAPI",
            230.0,
        )
        .clicked()
        {
            actions.refresh_openapi = true;
        }
    });
}

fn pane_header(ui: &mut egui::Ui, title: &str, description: &str) {
    let t = tokens();
    ui.label(
        egui::RichText::new(title)
            .font(font_semibold(t.fs_body))
            .color(t.text),
    );
    ui.add(
        egui::Label::new(
            egui::RichText::new(description)
                .size(t.fs_caption)
                .color(t.muted),
        )
        .wrap(),
    );
}

fn path_field_group(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut String,
    placeholder: &str,
    changed: &mut bool,
    mut choose: impl FnMut(),
) {
    ui.label(
        egui::RichText::new(label)
            .size(tokens().fs_body)
            .color(muted()),
    );
    ui.horizontal(|ui| {
        let button_w = 96.0;
        let input_w = (ui.available_width() - button_w - 10.0).max(0.0);
        let response = framed_text_field(ui, input_w, value, placeholder);
        *changed |= response.changed();
        if ui
            .add(secondary_button("Choose…").min_size(egui::vec2(button_w, 28.0)))
            .clicked()
        {
            choose();
        }
    });
}

fn text_field_group(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut String,
    placeholder: &str,
    changed: &mut bool,
) {
    ui.label(
        egui::RichText::new(label)
            .size(tokens().fs_body)
            .color(muted()),
    );
    let response = framed_text_field(ui, ui.available_width(), value, placeholder);
    *changed |= response.changed();
}

fn framed_text_field(
    ui: &mut egui::Ui,
    width: f32,
    value: &mut String,
    placeholder: &str,
) -> egui::Response {
    ui.add(
        egui::TextEdit::singleline(value)
            .hint_text(hint(placeholder))
            .margin(egui::vec2(8.0, 5.0))
            .desired_width(width.min(ui.available_width())),
    )
}

fn action_buttons(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.set_min_height(32.0);
        add_contents(ui);
    });
}

fn fixed_button(ui: &mut egui::Ui, enabled: bool, label: &str, width: f32) -> egui::Response {
    ui.add_enabled(
        enabled,
        secondary_button(label).min_size(egui::vec2(width, 28.0)),
    )
}

fn sync_status(ui: &mut egui::Ui, label: &str) {
    egui::Frame::NONE
        .fill(sunken())
        .corner_radius(egui::CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    egui::RichText::new(label)
                        .size(tokens().fs_caption)
                        .color(muted()),
                );
            });
        });
}

fn info_note(ui: &mut egui::Ui, text_value: &str) {
    egui::Frame::NONE
        .fill(sunken())
        .corner_radius(egui::CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(9, 7))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(text_value)
                    .size(tokens().fs_caption)
                    .color(muted()),
            );
        });
}

fn status_note(ui: &mut egui::Ui, text_value: &str, color: egui::Color32) {
    ui.label(
        egui::RichText::new(text_value)
            .size(tokens().fs_caption)
            .color(color),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Width a path row and a text row use in a column `width` wide.
    fn used_width(width: f32) -> f32 {
        let ctx = egui::Context::default();
        crate::theme::apply_style(&ctx, crate::model::Theme::Dark);
        let mut used = 0.0;
        let mut value = String::new();
        let mut changed = false;
        for _ in 0..2 {
            ctx.run_ui(egui::RawInput::default(), |ui| {
                used = ui
                    .vertical(|ui| {
                        ui.set_max_width(width);
                        path_field_group(ui, "Path", &mut value, "dir", &mut changed, || {});
                        text_field_group(ui, "Name", &mut value, "name", &mut changed);
                        ui.min_rect().width()
                    })
                    .inner;
            })
            .textures_delta
            .clear();
        }
        used
    }

    #[test]
    fn fields_stay_inside_a_narrow_column() {
        for width in [200.0, 160.0] {
            assert!(used_width(width) <= width, "{width}: {}", used_width(width));
        }
    }
}
