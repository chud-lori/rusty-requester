use crate::model::Theme;
use crate::theme::*;
use crate::ui::modal::{AppModal, ModalSize, FOOTER_BUTTON};
use crate::widgets::section_header;
use crate::{in_app_update_supported, spawn_update_check, ApiClient, UpdateCheckOutcome};
use eframe::egui;

impl ApiClient {
    /// App-wide settings modal. Edits are staged in `editing_settings`
    /// and only persisted when Save is pressed.
    pub(crate) fn render_settings_modal(&mut self, ctx: &egui::Context) {
        if !self.show_settings_modal {
            return;
        }
        let mut do_save = false;
        let mut do_cancel = false;
        let mut do_check_updates = false;
        let mut do_inline_update_now = false;
        let mut do_open_releases_url: Option<String> = None;

        let t = tokens();
        let label = |ui: &mut egui::Ui, s: &str| {
            ui.label(egui::RichText::new(s).size(t.fs_body).color(t.text));
        };
        let help = |ui: &mut egui::Ui, s: &str| {
            ui.label(egui::RichText::new(s).size(t.fs_caption).color(t.muted));
        };

        let res = AppModal::new("settings_modal", "Settings")
            .size(ModalSize::Md)
            .show_with_footer(
                ctx,
                |ui, _first| {
                    section_header(ui, "Requests", None);
                    label(ui, "Request timeout (seconds)");
                    ui.add(
                        egui::DragValue::new(&mut self.editing_settings.timeout_sec)
                            .range(0..=3600)
                            .speed(1.0)
                            .suffix(" s"),
                    );
                    help(ui, "0 disables the timeout (requests can hang forever).");
                    ui.add_space(4.0);

                    label(ui, "Max response body (MB)");
                    ui.add(
                        egui::DragValue::new(&mut self.editing_settings.max_body_mb)
                            .range(0..=2048)
                            .speed(1.0)
                            .suffix(" MB"),
                    );
                    help(
                        ui,
                        "Responses larger than this are truncated with a banner. \
                         0 disables the cap (huge payloads may OOM the app).",
                    );
                    ui.add_space(4.0);

                    label(ui, "Proxy URL");
                    settings_text_field(
                        ui,
                        &mut self.editing_settings.proxy_url,
                        "http://proxy:8080 (leave empty for direct)",
                    );
                    ui.add_space(4.0);

                    ui.checkbox(
                        &mut self.editing_settings.verify_tls,
                        "Verify TLS certificates",
                    );
                    help(
                        ui,
                        "Unchecked = accept self-signed / expired certs. \
                         Dangerous on the public internet; useful for internal dev APIs.",
                    );

                    section_header(ui, "Appearance", None);
                    label(ui, "Theme");
                    ui.horizontal(|ui| {
                        let mut th = self.editing_settings.theme;
                        ui.selectable_value(&mut th, Theme::Dark, "Dark");
                        ui.selectable_value(&mut th, Theme::Light, "Light");
                        ui.selectable_value(&mut th, Theme::Postman, "Postman");
                        self.editing_settings.theme = th;
                    });
                    help(
                        ui,
                        "Light theme flips egui's chrome (panels, text, borders). \
                         HTTP method colors and status pills are tuned per theme.",
                    );

                    section_header(ui, "Updates", None);
                    ui.checkbox(
                        &mut self.editing_settings.check_updates_on_launch,
                        "Check for updates on launch",
                    );
                    help(
                        ui,
                        "Silent GET to the public latest.json metadata once per launch. \
                         No account, no telemetry. Turn it off for zero outbound traffic.",
                    );
                    if ui
                        .add(secondary_button("Check for updates now").min_size(FOOTER_BUTTON))
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        do_check_updates = true;
                    }

                    let available = self.update_available.clone();
                    let inline_state = if available.is_some() {
                        "available"
                    } else if matches!(self.manual_update_check, UpdateCheckOutcome::Checking) {
                        "checking"
                    } else if matches!(self.manual_update_check, UpdateCheckOutcome::Failed(_)) {
                        "failed"
                    } else if matches!(self.manual_update_check, UpdateCheckOutcome::NoUpdate) {
                        "uptodate"
                    } else {
                        "idle"
                    };
                    match inline_state {
                        "checking" => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(
                                    egui::RichText::new("Checking GitHub…")
                                        .size(t.fs_caption)
                                        .color(t.muted),
                                );
                            });
                        }
                        "uptodate" => {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{}  You're on the latest version (v{})",
                                    egui_phosphor::regular::CHECK,
                                    env!("CARGO_PKG_VERSION"),
                                ))
                                .size(t.fs_caption)
                                .color(t.muted),
                            );
                        }
                        "failed" => {
                            let reason = match &self.manual_update_check {
                                UpdateCheckOutcome::Failed(reason) => reason.as_str(),
                                _ => "Update check failed",
                            };
                            ui.label(
                                egui::RichText::new(format!(
                                    "{}  Could not check for updates: {}",
                                    egui_phosphor::regular::WARNING,
                                    reason
                                ))
                                .size(t.fs_caption)
                                .color(t.warning),
                            );
                        }
                        "available" => {
                            let tag = available.unwrap_or_default();
                            let version = tag.trim_start_matches('v');
                            let release_url = format!(
                                "https://github.com/chud-lori/rusty-requester/releases/tag/{}",
                                tag,
                            );
                            let in_app_ok = in_app_update_supported();
                            egui::Frame::NONE
                                .fill(t.sunken)
                                .corner_radius(egui::CornerRadius::same(4))
                                .inner_margin(egui::Margin::symmetric(10, 8))
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "Update available: v{}  (you're on v{})",
                                            version,
                                            env!("CARGO_PKG_VERSION"),
                                        ))
                                        .font(font_medium(t.fs_body))
                                        .color(t.success),
                                    );
                                    ui.add_space(6.0);
                                    ui.horizontal(|ui| {
                                        if in_app_ok
                                            && ui
                                                .add(
                                                    primary_button("Update now")
                                                        .min_size(FOOTER_BUTTON),
                                                )
                                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                .clicked()
                                        {
                                            do_inline_update_now = true;
                                        }
                                        if ui
                                            .add(
                                                secondary_button("Release notes")
                                                    .min_size(FOOTER_BUTTON),
                                            )
                                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            do_open_releases_url = Some(release_url);
                                        }
                                    });
                                });
                        }
                        _ => {}
                    }

                    section_header(ui, "Data", None);
                    ui.checkbox(
                        &mut self.editing_settings.workspace_sync_enabled,
                        "Enable Workspace Sync",
                    );
                    help(
                        ui,
                        "Optional local workflow for Git workspace import/export and \
                         OpenAPI refresh. Off by default; no background Git or \
                         network sync runs automatically.",
                    );
                },
                |ui| {
                    if ui
                        .add(primary_button("Save").min_size(FOOTER_BUTTON))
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
            self.show_settings_modal = false;
        }

        if do_save {
            self.state.settings = self.editing_settings.clone();
            self.http_client = crate::net::build_client(&self.state.settings);
            self.save_state();
            self.show_toast("Settings saved");
            self.show_settings_modal = false;
        }
        if do_cancel || !self.show_settings_modal {
            self.show_settings_modal = false;
            self.editing_settings = self.state.settings.clone();
        }
        if do_check_updates {
            self.update_check_rx = Some(spawn_update_check(&self.http_runtime));
            self.state.settings.dismissed_update_version = None;
            self.editing_settings.dismissed_update_version = None;
            self.manual_update_check = UpdateCheckOutcome::Checking;
            self.save_state();
            self.show_toast("Checking for updates…");
        }
        if do_inline_update_now {
            self.state.settings = self.editing_settings.clone();
            self.http_client = crate::net::build_client(&self.state.settings);
            self.save_state();
            self.show_settings_modal = false;
            self.spawn_update();
        }
        if let Some(url) = do_open_releases_url {
            #[cfg(target_os = "macos")]
            let _ = std::process::Command::new("open").arg(&url).spawn();
            #[cfg(target_os = "linux")]
            let _ = std::process::Command::new("xdg-open").arg(&url).spawn();
            #[cfg(target_os = "windows")]
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", "", &url])
                .spawn();
        }
    }
}

fn settings_text_field(ui: &mut egui::Ui, value: &mut String, placeholder: &str) -> egui::Response {
    ui.add(
        egui::TextEdit::singleline(value)
            .hint_text(hint(placeholder))
            .margin(egui::vec2(8.0, 5.0))
            .desired_width(f32::INFINITY),
    )
}
