use crate::theme::*;
use crate::ui::modal::{AppModal, ModalSize};
use crate::widgets::{empty_state, section_header};
use crate::ApiClient;
use eframe::egui;

impl ApiClient {
    pub(crate) fn render_sync_modal(&mut self, ctx: &egui::Context) {
        if !self.show_sync_modal {
            return;
        }

        let mut choose_git_dir = false;
        let mut choose_openapi_file = false;
        let mut pull_git_workspace = false;
        let mut push_git_workspace = false;
        let mut pull_github_workspace = false;
        let mut push_github_workspace = false;
        let mut refresh_openapi = false;
        let mut sync_config_changed = false;

        let t = tokens();
        let help = |ui: &mut egui::Ui, s: &str| {
            ui.label(egui::RichText::new(s).size(t.fs_caption).color(t.muted));
        };
        let field_label = |ui: &mut egui::Ui, s: &str| {
            ui.add_sized(
                [64.0, 24.0],
                egui::Label::new(egui::RichText::new(s).size(t.fs_body).color(t.muted)),
            );
        };
        let res = AppModal::new("sync_modal", "Workspace sync")
            .size(ModalSize::Md)
            .show(ctx, |ui, _first| {
                if !self.state.settings.workspace_sync_enabled {
                    empty_state(
                        ui,
                        egui_phosphor::regular::ARROWS_CLOCKWISE,
                        "Workspace sync is off",
                        "Turn it on in Settings to read or write sync files.",
                        None,
                    );
                    return;
                }
                let sync_busy = self.sync_in_flight.is_some();

                section_header(ui, "Git workspace", None);
                help(
                    ui,
                    "Manual pull/push for the deterministic workspace directory. \
                     Exports are masked by default for safer commits.",
                );
                ui.horizontal(|ui| {
                    field_label(ui, "Directory");
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.state.sync.git_workspace_dir)
                            .hint_text(hint("/path/to/api-workspace"))
                            .margin(egui::vec2(8.0, 5.0))
                            .desired_width(ui.available_width() - 92.0),
                    );
                    sync_config_changed |= resp.changed();
                    if ui.add(secondary_button("Choose…")).clicked() {
                        choose_git_dir = true;
                    }
                });
                let git_ready = !self.state.sync.git_workspace_dir.trim().is_empty();
                if ui
                    .checkbox(
                        &mut self.state.sync.include_secrets_in_git_workspace,
                        "Include secrets in Git workspace export",
                    )
                    .changed()
                {
                    sync_config_changed = true;
                }
                help(
                    ui,
                    "Keep unchecked for shared repos. Including secrets is for private/local-only sync.",
                );
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            git_ready && !sync_busy,
                            secondary_button("Pull from Git workspace"),
                        )
                        .clicked()
                    {
                        pull_git_workspace = true;
                    }
                    if ui
                        .add_enabled(git_ready && !sync_busy, secondary_button("Push Git workspace"))
                        .clicked()
                    {
                        push_git_workspace = true;
                    }
                });

                section_header(ui, "GitHub / Git remote", None);
                help(
                    ui,
                    "Uses your local Git setup in this repository. Private repos work through \
                     your existing SSH key or Git credential helper; Rusty Requester stores no GitHub token.",
                );
                ui.horizontal(|ui| {
                    field_label(ui, "Commit");
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.state.sync.git_commit_message)
                            .hint_text(hint("Sync Rusty Requester workspace"))
                            .margin(egui::vec2(8.0, 5.0))
                            .desired_width(ui.available_width()),
                    );
                    sync_config_changed |= resp.changed();
                });
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(git_ready && !sync_busy, secondary_button("Pull from GitHub"))
                        .clicked()
                    {
                        pull_github_workspace = true;
                    }
                    if ui
                        .add_enabled(git_ready && !sync_busy, secondary_button("Push to GitHub"))
                        .clicked()
                    {
                        push_github_workspace = true;
                    }
                });

                section_header(ui, "OpenAPI refresh", None);
                help(
                    ui,
                    "Refresh generated OpenAPI requests from a local JSON/YAML spec while \
                     preserving saved auth, tests, extractors, and user rows where possible.",
                );
                ui.horizontal(|ui| {
                    field_label(ui, "Spec file");
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.state.sync.openapi_spec_path)
                            .hint_text(hint("/path/to/openapi.yaml"))
                            .margin(egui::vec2(8.0, 5.0))
                            .desired_width(ui.available_width() - 92.0),
                    );
                    sync_config_changed |= resp.changed();
                    if ui.add(secondary_button("Choose…")).clicked() {
                        choose_openapi_file = true;
                    }
                });
                let spec_ready = !self.state.sync.openapi_spec_path.trim().is_empty();
                if ui
                    .add_enabled(
                        spec_ready && !sync_busy,
                        secondary_button("Refresh from OpenAPI spec"),
                    )
                    .clicked()
                {
                    refresh_openapi = true;
                }

                if let Some(sync) = &self.sync_in_flight {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            egui::RichText::new(&sync.label)
                                .size(t.fs_caption)
                                .color(t.muted),
                        );
                    });
                }
            });

        if res.close_requested {
            self.show_sync_modal = false;
        }
        if sync_config_changed {
            self.save_state();
        }
        if choose_git_dir {
            self.choose_git_workspace_dir();
        }
        if choose_openapi_file {
            self.choose_openapi_spec_file();
        }
        if pull_git_workspace {
            self.import_git_workspace_from_config();
        }
        if push_git_workspace {
            self.export_git_workspace_from_config();
        }
        if pull_github_workspace {
            self.pull_github_workspace_from_config();
        }
        if push_github_workspace {
            self.push_github_workspace_from_config();
        }
        if refresh_openapi {
            self.refresh_openapi_from_config();
        }
    }
}
