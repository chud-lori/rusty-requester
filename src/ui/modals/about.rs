use super::*;
use crate::ui::modal::{AppModal, ModalSize};

impl ApiClient {
    /// About dialog — minimal Postman-style layout: icon, name,
    /// version lines, one-line tagline, three stacked plain links,
    /// copyright. Used by both the macOS app/Help menu and the
    /// in-window Linux menu bar.
    pub(crate) fn render_about_modal(&mut self, ctx: &egui::Context) {
        if !self.show_about_modal {
            return;
        }
        let t = tokens();
        let res = AppModal::new("about_modal", "About Rusty Requester")
            .size(ModalSize::Sm)
            .dismiss_on_backdrop(true)
            .show(ctx, |ui, _first| {
                let link_row = |ui: &mut egui::Ui, label: &str, url: &str| {
                    let row = ListRow {
                        label,
                        leading: RowLeading::None,
                        trailing: Some(egui_phosphor::regular::ARROW_UP_RIGHT),
                        selected: false,
                        indent: 0.0,
                    };
                    if list_row(ui, row, egui::Sense::click()).clicked() {
                        ui.ctx().open_url(egui::OpenUrl {
                            url: url.to_string(),
                            new_tab: true,
                        });
                    }
                };

                ui.horizontal(|ui| {
                    if let Some(tex) = &self.app_icon {
                        ui.add(
                            egui::Image::from_texture(tex)
                                .fit_to_exact_size(egui::vec2(48.0, 48.0))
                                .corner_radius(egui::CornerRadius::same(10)),
                        );
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(
                            egui::RichText::new("Rusty Requester")
                                .font(font_semibold(t.fs_heading))
                                .color(t.text),
                        );
                        ui.label(
                            egui::RichText::new(concat!("Version ", env!("CARGO_PKG_VERSION")))
                                .size(t.fs_caption)
                                .color(t.muted),
                        );
                    });
                });
                ui.label(
                    egui::RichText::new("A native, offline, lightweight API client.")
                        .size(t.fs_body)
                        .color(t.text),
                );
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    link_row(
                        ui,
                        "GitHub repository",
                        "https://github.com/chud-lori/rusty-requester",
                    );
                    link_row(
                        ui,
                        "Report an issue",
                        "https://github.com/chud-lori/rusty-requester/issues",
                    );
                    link_row(
                        ui,
                        "Creator: Lori (@chud-lori)",
                        "https://github.com/chud-lori",
                    );
                });
                ui.label(
                    egui::RichText::new("MIT Licensed · © Lori (@chud-lori)")
                        .size(t.fs_caption)
                        .color(t.muted),
                );
            });
        if res.close_requested {
            self.show_about_modal = false;
        }
    }
}
