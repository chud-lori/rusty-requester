use super::*;
use crate::ui::modal::{AppModal, ModalSize, FOOTER_BUTTON};

impl ApiClient {
    /// Update-instructions modal — surfaced when the user clicks the
    /// "update available" pill. Gives them the exact `curl` one-liner
    /// (same `install.sh` that handles fresh installs — quit running
    /// app, download DMG, copy into /Applications, strip quarantine,
    /// re-register with Launch Services, relaunch). A single click
    /// copies it to the clipboard. Release notes link for the
    /// curious.
    pub(crate) fn render_update_modal(&mut self, ctx: &egui::Context) {
        if !self.show_update_modal {
            return;
        }
        let Some(latest) = self.update_available.clone() else {
            self.show_update_modal = false;
            return;
        };
        let curl_cmd =
            "curl -fsSL https://raw.githubusercontent.com/chud-lori/rusty-requester/main/install.sh | bash";
        let release_url = format!(
            "https://github.com/chud-lori/rusty-requester/releases/tag/{}",
            latest
        );
        let mut copy_curl = false;
        let mut open_releases = false;
        let mut start_in_app_update = false;
        let in_app_ok = in_app_update_supported();

        let t = tokens();
        let subtitle = format!("v{} to {}", env!("CARGO_PKG_VERSION"), latest);
        let res = AppModal::new("update_modal", "Update available")
            .subtitle(&subtitle)
            .size(ModalSize::Md)
            .show_with_footer(
                ctx,
                |ui, _first| {
                    let note = |ui: &mut egui::Ui, s: &str| {
                        ui.label(egui::RichText::new(s).color(t.muted).size(t.fs_caption));
                    };
                    let update_bullet = |ui: &mut egui::Ui, icon: &str, label: &str| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(icon).size(16.0).color(t.muted));
                            ui.label(egui::RichText::new(label).color(t.text).size(t.fs_body));
                        });
                    };
                    let spaced = |ui: &mut egui::Ui, f: &dyn Fn(&mut egui::Ui)| {
                        ui.scope(|ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            f(ui);
                        });
                    };
                    use egui_phosphor::regular as icon;
                    if in_app_ok {
                        // macOS / Linux: "Update now" handles everything, so no curl one-liner.
                        note(ui, "Clicking Update now will:");
                        spaced(ui, &|ui| {
                            update_bullet(
                                ui,
                                icon::DOWNLOAD_SIMPLE,
                                "Download the new build in the background",
                            );
                            update_bullet(
                                ui,
                                icon::ARROWS_CLOCKWISE,
                                "Quit and replace the running app automatically",
                            );
                            update_bullet(
                                ui,
                                icon::SHIELD_CHECK,
                                "Strip Gatekeeper quarantine (macOS) and relaunch",
                            );
                        });
                        note(
                            ui,
                            "Your data (data.json — collections, history, OAuth tokens, env vars) \
                             is untouched. You'll see a live log while it runs.",
                        );
                    } else {
                        // Windows: show the install command so the user can paste it themselves.
                        note(ui, "One-line installer — paste into your terminal to update:");
                        egui::Frame::NONE
                            .fill(t.sunken)
                            .corner_radius(egui::CornerRadius::same(4))
                            .inner_margin(egui::Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::multiline(&mut curl_cmd.to_string())
                                        .font(egui::FontId::monospace(t.fs_mono))
                                        .frame(text_edit_no_frame())
                                        .desired_width(f32::INFINITY)
                                        .desired_rows(2)
                                        .interactive(false),
                                );
                            });
                        note(ui, "The official one-line installer handles everything:");
                        spaced(ui, &|ui| {
                            update_bullet(ui, icon::POWER, "Quits the running app automatically");
                            update_bullet(
                                ui,
                                icon::DOWNLOAD_SIMPLE,
                                "Downloads the new build from GitHub Releases",
                            );
                            update_bullet(ui, icon::SWAP, "Replaces the installed binary");
                        });
                        note(
                            ui,
                            "Your data (data.json) is untouched. After it finishes, relaunch the app.",
                        );
                    }
                },
                |ui| {
                    // macOS / Linux run the install script in-process; Windows only copies the command.
                    if in_app_ok
                        && ui
                            .add(primary_button("Update now").min_size(FOOTER_BUTTON))
                            .on_hover_text(
                                "Runs the install script in the background and \
                                 relaunches the app when done. You can watch the live \
                                 log in the next dialog.",
                            )
                            .clicked()
                    {
                        start_in_app_update = true;
                    }
                    if !in_app_ok
                        && ui
                            .add(primary_button("Copy command").min_size(FOOTER_BUTTON))
                            .clicked()
                    {
                        copy_curl = true;
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        if ui
                            .add(secondary_button("Release notes").min_size(FOOTER_BUTTON))
                            .clicked()
                        {
                            open_releases = true;
                        }
                    });
                },
            );

        if start_in_app_update {
            self.spawn_update();
        }
        if copy_curl {
            ctx.copy_text(curl_cmd.to_string());
            self.show_toast("Update command copied — paste in your terminal");
        }
        if open_releases {
            // Best-effort platform-specific open. Silently ignores
            // errors — worst case the URL string is in the toast for
            // the user to copy manually.
            #[cfg(target_os = "macos")]
            let _ = std::process::Command::new("open").arg(&release_url).spawn();
            #[cfg(target_os = "linux")]
            let _ = std::process::Command::new("xdg-open")
                .arg(&release_url)
                .spawn();
            #[cfg(target_os = "windows")]
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", "", &release_url])
                .spawn();
        }
        if res.close_requested {
            self.show_update_modal = false;
        }
    }

    pub(crate) fn render_export_secret_warning_modal(&mut self, ctx: &egui::Context) {
        let Some(warning) = self.export_secret_warning.clone() else {
            return;
        };

        let label = match warning.format {
            crate::io::Format::Json => "JSON",
            crate::io::Format::Yaml => "YAML",
        };
        let mut decision: Option<ExportDecision> = None;
        let mut cancel = false;

        let t = tokens();
        let res = AppModal::new("export_secret_warning", "Possible secrets in this export")
            .subtitle("Scanned on this device only")
            .size(ModalSize::Md)
            .show_with_footer(
                ctx,
                |ui, _first| {
                    ui.label(
                        egui::RichText::new(format!(
                            "This {} export appears to include {} likely secret{}. \
                             Redacted export replaces likely secret values with [REDACTED].",
                            label,
                            warning.findings.len(),
                            if warning.findings.len() == 1 { "" } else { "s" }
                        ))
                        .color(t.text)
                        .size(t.fs_body),
                    );
                    egui::Frame::NONE
                        .fill(t.sunken)
                        .corner_radius(egui::CornerRadius::same(4))
                        .inner_margin(egui::Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            for finding in warning.findings.iter().take(6) {
                                ui.label(
                                    egui::RichText::new(finding.summary())
                                        .color(t.muted)
                                        .font(egui::FontId::monospace(t.fs_mono)),
                                );
                            }
                            if warning.findings.len() > 6 {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "...and {} more",
                                        warning.findings.len() - 6
                                    ))
                                    .color(t.muted)
                                    .size(t.fs_caption),
                                );
                            }
                        });
                },
                |ui| {
                    if ui
                        .add(primary_button("Export redacted").min_size(FOOTER_BUTTON))
                        .clicked()
                    {
                        decision = Some(ExportDecision {
                            format: warning.format,
                            redacted: true,
                        });
                    }
                    if ui
                        .add(secondary_button("Export original").min_size(FOOTER_BUTTON))
                        .clicked()
                    {
                        decision = Some(ExportDecision {
                            format: warning.format,
                            redacted: false,
                        });
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        if ui
                            .add(secondary_button("Cancel").min_size(FOOTER_BUTTON))
                            .clicked()
                        {
                            cancel = true;
                        }
                    });
                },
            );

        if decision.is_some() || cancel || res.close_requested {
            self.export_secret_warning = None;
        }
        if let Some(decision) = decision {
            self.pending_export_decision = Some(decision);
        }
    }

    /// Live progress modal shown while the one-click in-app updater
    /// is running. Streams the last few KB of `update.log` so users
    /// can see download progress, file copies, gatekeeper prompts,
    /// etc. — same info they'd see if they ran the curl command in a
    /// terminal. `install.sh` will kill us partway through (normal —
    /// it has to swap the binary); the wrapper survives and relaunches
    /// the app. On the next launch the post-update banner shows
    /// success/failure.
    ///
    /// No close button while in progress — closing the modal can't
    /// stop the wrapper anyway, and would just hide useful info.
    pub(crate) fn render_updating_modal(&mut self, ctx: &egui::Context) {
        if !self.updating_in_progress {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
        let log_path = update_log_path();
        let tail = self.update_log_tail.clone();
        let phase = infer_update_phase(&tail);
        let mut view_log = false;

        let t = tokens();
        AppModal::new("updating_modal", "Updating Rusty Requester")
            .size(ModalSize::Md)
            .closable(false)
            .show_with_footer(
                ctx,
                |ui, _first| {
                    render_update_progress_strip(ui, ctx.input(|i| i.time));
                    render_update_steps(ui, phase);
                    ui.label(
                        egui::RichText::new(
                            "The installer is running in the background. The app may close and \
                             relaunch automatically while the binary is replaced.",
                        )
                        .color(t.muted)
                        .size(t.fs_caption),
                    );
                    egui::Frame::NONE
                        .fill(t.sunken)
                        .corner_radius(egui::CornerRadius::same(4))
                        .inner_margin(egui::Margin::symmetric(10, 9))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.spacing_mut().item_spacing.y = 4.0;
                            ui.label(
                                egui::RichText::new(phase.label())
                                    .color(t.text)
                                    .font(font_semibold(t.fs_body)),
                            );
                            let status = latest_update_status(&tail)
                                .unwrap_or_else(|| "Starting installer...".to_string());
                            let status_text = truncate_middle(&status, 92);
                            let status_rect = ui
                                .allocate_ui_with_layout(
                                    egui::vec2(ui.available_width(), 18.0),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.set_clip_rect(ui.max_rect());
                                        ui.label(
                                            egui::RichText::new(status_text)
                                                .color(t.muted)
                                                .font(egui::FontId::monospace(t.fs_caption)),
                                        );
                                    },
                                )
                                .response;
                            status_rect.on_hover_text(status);
                            let log_label =
                                truncate_middle(&format!("Log: {}", log_path.display()), 78);
                            ui.label(
                                egui::RichText::new(log_label)
                                    .color(t.muted)
                                    .font(egui::FontId::monospace(t.fs_caption)),
                            )
                            .on_hover_text(log_path.display().to_string());
                        });
                },
                |ui| {
                    if ui
                        .add(secondary_button("View log file").min_size(FOOTER_BUTTON))
                        .clicked()
                    {
                        view_log = true;
                    }
                },
            );
        if view_log {
            open_update_log_in_os();
        }
    }

    /// Small banner anchored bottom-right after an in-app update
    /// completes, surfaced once on the next launch (or inline if the
    /// installer finished without killing us). Two states:
    ///
    /// - **Success**: green border, "Updated to vX.Y.Z" with a
    ///   "View log" button.
    /// - **Failure**: red border, the wrapper's reason string, and a
    ///   "View log" button so the user can debug.
    ///
    /// Success banner auto-dismisses after ~10 seconds (the update
    /// already worked — user got the confirmation, no action needed).
    /// Failure banner stays until the user clicks Dismiss so they
    /// don't miss the error or the View-log button.
    pub(crate) fn render_post_update_banner(&mut self, ctx: &egui::Context) {
        let Some((success, detail)) = self.post_update_notice.clone() else {
            // Banner gone — reset the timer so a future banner re-arms.
            self.post_update_notice_started_at = None;
            return;
        };
        let now = ctx.input(|i| i.time);
        let started = *self.post_update_notice_started_at.get_or_insert(now);
        const SUCCESS_AUTO_DISMISS_SECS: f64 = 10.0;
        if success && now - started >= SUCCESS_AUTO_DISMISS_SECS {
            self.post_update_notice = None;
            self.post_update_notice_started_at = None;
            return;
        }
        if success {
            // Ensure the auto-dismiss fires even when the app is
            // otherwise idle (no input, no scheduled repaint).
            let remaining = SUCCESS_AUTO_DISMISS_SECS - (now - started);
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(remaining.max(0.0)));
        }
        let mut dismiss = false;
        let mut view_log = false;

        let (border_color, title) = if success {
            (
                egui::Color32::from_rgb(76, 175, 80),
                // Phosphor CHECK — egui's bundled font has no U+2713
                // glyph, so a literal `✓` renders as a tofu square
                // (`sidebar.rs:926` already calls this out).
                format!("{}  Updated to v{}", egui_phosphor::regular::CHECK, detail),
            )
        } else {
            (
                egui::Color32::from_rgb(244, 67, 54),
                "Update failed".to_string(),
            )
        };

        egui::Area::new(egui::Id::unique("post_update_banner"))
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -16.0))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(bg())
                    .stroke(egui::Stroke::new(1.5_f32, border_color))
                    .corner_radius(10)
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_max_width(320.0);
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new(&title)
                                    .color(text())
                                    .size(tokens().fs_body)
                                    .strong(),
                            );
                            if !success {
                                ui.add_space(2.0);
                                ui.label(
                                    egui::RichText::new(&detail)
                                        .color(muted())
                                        .size(tokens().fs_caption),
                                );
                            }
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            egui::RichText::new("View log")
                                                .color(text())
                                                .size(tokens().fs_caption),
                                        )
                                        .fill(elevated())
                                        .min_size(egui::vec2(80.0, 22.0)),
                                    )
                                    .clicked()
                                {
                                    view_log = true;
                                }
                                if ui
                                    .add(
                                        egui::Button::new(
                                            egui::RichText::new("Dismiss")
                                                .color(muted())
                                                .size(tokens().fs_caption),
                                        )
                                        .fill(egui::Color32::TRANSPARENT)
                                        .min_size(egui::vec2(70.0, 22.0)),
                                    )
                                    .clicked()
                                {
                                    dismiss = true;
                                }
                            });
                        });
                    });
            });

        if view_log {
            open_update_log_in_os();
        }
        if dismiss {
            self.post_update_notice = None;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum UpdatePhase {
    Download,
    Install,
    Relaunch,
}

impl UpdatePhase {
    fn label(self) -> &'static str {
        match self {
            UpdatePhase::Download => "Downloading release",
            UpdatePhase::Install => "Installing update",
            UpdatePhase::Relaunch => "Preparing relaunch",
        }
    }
}

fn infer_update_phase(tail: &str) -> UpdatePhase {
    let lower = tail.to_ascii_lowercase();
    if lower.contains("relaunch")
        || lower.contains("launch services")
        || lower.contains("register")
        || lower.contains("starting")
    {
        UpdatePhase::Relaunch
    } else if lower.contains("copy")
        || lower.contains("install")
        || lower.contains("quarantine")
        || lower.contains("chmod")
    {
        UpdatePhase::Install
    } else {
        UpdatePhase::Download
    }
}

fn render_update_steps(ui: &mut egui::Ui, phase: UpdatePhase) {
    ui.horizontal(|ui| {
        for (index, (step, label)) in [
            (UpdatePhase::Download, "Download"),
            (UpdatePhase::Install, "Install"),
            (UpdatePhase::Relaunch, "Relaunch"),
        ]
        .iter()
        .enumerate()
        {
            let active = *step <= phase;
            let color = if active { accent() } else { muted() };
            ui.label(
                egui::RichText::new(format!("{} {}", egui_phosphor::regular::CIRCLE, label))
                    .color(color)
                    .size(tokens().fs_caption),
            );
            if index < 2 {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(44.0, 1.0), egui::Sense::hover());
                ui.painter().rect_filled(
                    rect,
                    egui::CornerRadius::same(1),
                    if active {
                        with_alpha(accent(), 140)
                    } else {
                        with_alpha(border(), 120)
                    },
                );
            }
        }
    });
}

fn render_update_progress_strip(ui: &mut egui::Ui, time: f64) {
    let width = ui.available_width().max(220.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 8.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(4), elevated());
    ui.painter().rect_stroke(
        rect,
        egui::CornerRadius::same(4),
        egui::Stroke::new(1.0_f32, border()),
        egui::StrokeKind::Middle,
    );

    let segment_width = rect.width() * 0.32;
    let travel = rect.width() + segment_width;
    let x = rect.left() - segment_width + ((time * 150.0) as f32 % travel);
    let segment = egui::Rect::from_min_size(
        egui::pos2(x, rect.top()),
        egui::vec2(segment_width, rect.height()),
    )
    .intersect(rect);
    ui.painter().rect_filled(
        segment,
        egui::CornerRadius::same(4),
        with_alpha(accent(), 210),
    );
}

fn latest_update_status(tail: &str) -> Option<String> {
    tail.split(['\n', '\r'])
        .rev()
        .map(strip_terminal_noise)
        .map(|line| line.trim().to_string())
        .find(|line| !line.is_empty() && !is_noisy_progress_line(line))
}

fn strip_terminal_noise(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' {
            if matches!(chars.peek(), Some('[')) {
                chars.next();
                for next in chars.by_ref() {
                    if next.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        if ch.is_control() && ch != '\t' {
            continue;
        }
        out.push(ch);
    }
    out
}

fn is_noisy_progress_line(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return true;
    }
    if trimmed.starts_with("binary SHA256:") {
        return true;
    }
    let progress_chars = trimmed
        .chars()
        .filter(|ch| matches!(ch, '#' | '=' | '-' | 'O' | ' ' | '.' | '%') || ch.is_ascii_digit())
        .count();
    progress_chars * 100 / trimmed.chars().count().max(1) > 80
}

pub(super) fn truncate_middle(value: &str, max_chars: usize) -> String {
    let count = value.chars().count();
    if count <= max_chars {
        return value.to_string();
    }
    let keep_each_side = max_chars.saturating_sub(1) / 2;
    let start: String = value.chars().take(keep_each_side).collect();
    let end: String = value
        .chars()
        .rev()
        .take(keep_each_side)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("{start}…{end}")
}
