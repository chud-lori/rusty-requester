use super::*;
use crate::ui::modal::{AppModal, ModalSize, FOOTER_BUTTON};

impl ApiClient {
    /// First-launch offer to load the sample workspace. Either answer saves, so the offer never returns.
    pub(crate) fn render_sample_offer(&mut self, ctx: &egui::Context) {
        if !self.show_sample_offer {
            return;
        }
        match sample_offer_dialog(ctx) {
            Some(true) => {
                self.show_sample_offer = false;
                self.load_sample_workspace();
            }
            Some(false) => {
                self.show_sample_offer = false;
                self.save_state();
            }
            None => {}
        }
    }
}

/// `Some(true)` = load the sample, `Some(false)` = start empty, `None` = still open.
fn sample_offer_dialog(ctx: &egui::Context) -> Option<bool> {
    let t = tokens();
    let mut choice = None;
    let res = AppModal::new("sample_offer", "Welcome to Rusty Requester")
        .size(ModalSize::Sm)
        .dismiss_on_backdrop(true)
        .show_with_footer(
            ctx,
            |ui, _first| {
                ui.label(
                    egui::RichText::new(
                        "Load a sample workspace to see variables, tests, extractors, \
                         code snippets and the Collection Runner in action. Its requests \
                         go to httpbin.org, a public echo service, and hold no secrets.",
                    )
                    .color(t.text)
                    .size(t.fs_body),
                );
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(
                        "You can load, reset or remove it later from the actions palette.",
                    )
                    .color(t.muted)
                    .size(t.fs_caption),
                );
            },
            |ui| {
                if ui
                    .add(primary_button("Load sample").min_size(FOOTER_BUTTON))
                    .clicked()
                {
                    choice = Some(true);
                }
                if ui
                    .add(secondary_button("Start empty").min_size(FOOTER_BUTTON))
                    .clicked()
                {
                    choice = Some(false);
                }
            },
        );
    if res.close_requested {
        choice = Some(false);
    }
    choice
}

#[cfg(test)]
mod tests {
    use super::*;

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
            choice = sample_offer_dialog(ui.ctx());
        })
        .textures_delta
        .clear();
        choice
    }

    #[test]
    fn offer_stays_open_until_answered() {
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            assert_eq!(sample_offer_dialog(ui.ctx()), None);
        })
        .textures_delta
        .clear();
        assert_eq!(press(&ctx, egui::Key::Enter), None);
    }

    #[test]
    fn escape_starts_empty() {
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            sample_offer_dialog(ui.ctx());
        })
        .textures_delta
        .clear();
        assert_eq!(press(&ctx, egui::Key::Escape), Some(false));
    }
}
