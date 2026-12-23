use super::*;
use crate::sample::SampleAction;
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

    /// "Reset/Remove the sample workspace?" before existing sample items are replaced or deleted.
    pub(crate) fn render_confirm_sample_action(&mut self, ctx: &egui::Context) {
        let Some(action) = self.confirm_sample_action else {
            return;
        };
        match confirm_sample_action_dialog(ctx, action) {
            Some(true) => {
                self.confirm_sample_action = None;
                match action {
                    SampleAction::Load => self.load_sample_workspace(),
                    SampleAction::Remove => self.remove_sample_workspace(),
                }
            }
            Some(false) => self.confirm_sample_action = None,
            None => {}
        }
    }
}

/// `Some(true)` = confirmed, `Some(false)` = cancelled, `None` = still open.
fn confirm_sample_action_dialog(ctx: &egui::Context, action: SampleAction) -> Option<bool> {
    let t = tokens();
    let mut choice = None;
    let (title, body, button) = match action {
        SampleAction::Load => (
            "Reset the sample workspace?",
            "This replaces the Sample workspace collection, both sample environments and the \
             sample runner preset with fresh copies. Everything in them is lost, including \
             requests you added to the collection and edited variables or data rows. \
             This can't be undone.",
            "Reset",
        ),
        SampleAction::Remove => (
            "Remove the sample workspace?",
            "This deletes the Sample workspace collection, both sample environments and the \
             sample runner preset, including requests you added to the collection and edited \
             variables or data rows. This can't be undone.",
            "Remove",
        ),
    };
    let res = AppModal::new("confirm_sample_action", title)
        .size(ModalSize::Sm)
        .dismiss_on_backdrop(true)
        .show_with_footer(
            ctx,
            |ui, _first| {
                ui.label(egui::RichText::new(body).color(t.text).size(t.fs_body));
            },
            |ui| {
                if ui
                    .add(danger_button(button).min_size(FOOTER_BUTTON))
                    .clicked()
                {
                    choice = Some(true);
                }
                if ui
                    .add(secondary_button("Cancel").min_size(FOOTER_BUTTON))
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

/// `Some(true)` = load the sample, `Some(false)` = start empty, `None` = still open.
fn sample_offer_dialog(ctx: &egui::Context) -> Option<bool> {
    let t = tokens();
    let mut choice = None;
    let res = AppModal::new("sample_offer", "Welcome to Rusty Requester")
        .size(ModalSize::Sm)
        .dismiss_on_backdrop(false)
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

    fn press_confirm(ctx: &egui::Context, key: egui::Key, action: SampleAction) -> Option<bool> {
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
            choice = confirm_sample_action_dialog(ui.ctx(), action);
        })
        .textures_delta
        .clear();
        choice
    }

    #[test]
    fn offer_ignores_a_backdrop_click() {
        let ctx = egui::Context::default();
        let click = |pressed| egui::Event::PointerButton {
            pos: egui::pos2(2.0, 2.0),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        for events in [
            vec![],
            vec![egui::Event::PointerMoved(egui::pos2(2.0, 2.0))],
            vec![click(true)],
            vec![click(false)],
        ] {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                assert_eq!(sample_offer_dialog(ui.ctx()), None);
            })
            .textures_delta
            .clear();
        }
    }

    #[test]
    fn confirm_waits_for_an_answer_and_escape_cancels() {
        for action in [SampleAction::Load, SampleAction::Remove] {
            let ctx = egui::Context::default();
            ctx.run_ui(egui::RawInput::default(), |ui| {
                assert_eq!(confirm_sample_action_dialog(ui.ctx(), action), None);
            })
            .textures_delta
            .clear();
            assert_eq!(press_confirm(&ctx, egui::Key::Enter, action), None);
            assert_eq!(press_confirm(&ctx, egui::Key::Escape, action), Some(false));
        }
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
