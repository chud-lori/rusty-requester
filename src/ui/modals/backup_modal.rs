use super::*;
use crate::ui::modal::{AppModal, ModalSize};

impl ApiClient {
    pub(crate) fn render_backup_modal(&mut self, ctx: &egui::Context) {
        if !self.show_backup_modal {
            return;
        }

        let backup_dir = backup::backup_dir_for(&self.storage_path);
        let backups = backup::list_backups(&self.storage_path);
        let mut create_backup = false;
        let mut restore_path: Option<PathBuf> = None;
        let mut cancel_restore = false;

        let t = tokens();
        let dir = backup_dir.display().to_string();
        let subtitle = super::update::truncate_middle(&dir, 72);
        let res = AppModal::new("backup_modal", "Workspace backups")
            .subtitle(&subtitle)
            .size(ModalSize::Md)
            .show(ctx, |ui, _first| match backups {
                Ok(backups) if backups.is_empty() => {
                    create_backup = empty_state(
                        ui,
                        egui_phosphor::regular::CLOCK_COUNTER_CLOCKWISE,
                        "No backups yet",
                        "Backups are created before each restore and when you create one here.",
                        Some("Create backup now"),
                    );
                }
                Ok(backups) => {
                    ui.horizontal(|ui| {
                        if ui.add(secondary_button("Create backup now")).clicked() {
                            create_backup = true;
                        }
                        ui.label(
                            egui::RichText::new(
                                "Restore makes a backup of the current state first",
                            )
                            .size(t.fs_caption)
                            .color(t.muted),
                        );
                    });
                    egui::ScrollArea::vertical()
                        .id_salt("backup_list")
                        .max_height(360.0)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            for entry in backups {
                                let size = format_file_size(entry.size_bytes);
                                let selected =
                                    self.confirm_restore_backup_path.as_ref() == Some(&entry.path);
                                let row = list_row(
                                    ui,
                                    ListRow {
                                        label: &entry.file_name,
                                        leading: RowLeading::Icon(egui_phosphor::regular::ARCHIVE),
                                        trailing: Some(&size),
                                        selected,
                                        indent: 0.0,
                                    },
                                    egui::Sense::hover(),
                                )
                                .on_hover_text(format_backup_time(entry.created_at));
                                // Restore shows over the size caption on hover or selection.
                                if selected || ui.rect_contains_pointer(row.rect) {
                                    let btn = egui::Rect::from_min_max(
                                        egui::pos2(row.rect.right() - 76.0, row.rect.top() + 2.0),
                                        egui::pos2(row.rect.right() - 4.0, row.rect.bottom() - 2.0),
                                    );
                                    ui.painter().rect_filled(
                                        btn,
                                        egui::CornerRadius::same(4),
                                        if selected { t.selected } else { t.hover },
                                    );
                                    if ui.put(btn, egui::Button::new("Restore")).clicked() {
                                        self.confirm_restore_backup_path = Some(entry.path.clone());
                                    }
                                }
                            }
                        });

                    if let Some(path) = self.confirm_restore_backup_path.clone() {
                        egui::Frame::NONE
                            .fill(t.sunken)
                            .corner_radius(egui::CornerRadius::same(4))
                            .inner_margin(egui::Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    egui::RichText::new("Restore this backup?")
                                        .font(font_semibold(t.fs_body))
                                        .color(t.text),
                                );
                                ui.label(
                                    egui::RichText::new(
                                        path.file_name()
                                            .and_then(|s| s.to_str())
                                            .unwrap_or("selected backup"),
                                    )
                                    .size(t.fs_caption)
                                    .color(t.muted),
                                );
                                ui.horizontal(|ui| {
                                    if ui.add(danger_button("Restore workspace")).clicked() {
                                        restore_path = Some(path.clone());
                                    }
                                    if ui.add(secondary_button("Cancel")).clicked() {
                                        cancel_restore = true;
                                    }
                                });
                            });
                    }
                }
                Err(e) => {
                    ui.label(
                        egui::RichText::new(format!("Could not read backups: {}", e))
                            .color(t.danger),
                    );
                }
            });

        if res.close_requested {
            self.show_backup_modal = false;
        }
        if res.close_requested || cancel_restore {
            self.confirm_restore_backup_path = None;
        }
        if create_backup {
            self.create_workspace_backup_now();
        }
        if let Some(path) = restore_path {
            self.restore_workspace_backup_now(&path);
        }
    }
}

fn format_backup_time(time: Option<SystemTime>) -> String {
    let Some(time) = time else {
        return "Unknown time".to_string();
    };
    let Ok(duration) = time.duration_since(UNIX_EPOCH) else {
        return "Before Unix epoch".to_string();
    };
    format!("{} seconds since epoch", duration.as_secs())
}

fn format_file_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / KB)
    } else {
        format!("{:.1} MB", bytes as f64 / MB)
    }
}
