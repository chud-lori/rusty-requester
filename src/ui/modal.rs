//! `AppModal`: the shared dialog shell on `egui::Modal` (backdrop, focus trap, Esc and click-outside close).

use crate::theme::*;
use eframe::egui;

/// Width preset: 400, 560 or 720 logical px, clamped to the viewport.
#[allow(dead_code)] // Lg is used by the windows that wait on the composite widgets
#[derive(Clone, Copy)]
pub enum ModalSize {
    Sm,
    Md,
    Lg,
}

impl ModalSize {
    fn width(self) -> f32 {
        match self {
            ModalSize::Sm => 400.0,
            ModalSize::Md => 560.0,
            ModalSize::Lg => 720.0,
        }
    }
}

pub struct AppModal<'a> {
    id: egui::Id,
    title: &'a str,
    subtitle: Option<&'a str>,
    size: ModalSize,
    closable: bool,
}

pub struct ModalResult<R> {
    #[allow(dead_code)] // read once a migrated body returns a value
    pub inner: R,
    /// X, Esc or a backdrop click; the caller clears its `show_*` flag.
    pub close_requested: bool,
}

const PAD_X: i8 = 16;
// Footer height used before the first measurement: 12 top + 28 button + 16 bottom.
const FOOTER_GUESS: f32 = 56.0;

impl<'a> AppModal<'a> {
    pub fn new(id_salt: impl std::hash::Hash + std::fmt::Debug, title: &'a str) -> Self {
        Self {
            id: egui::Id::unique(id_salt),
            title,
            subtitle: None,
            size: ModalSize::Md,
            closable: true,
        }
    }

    pub fn subtitle(mut self, s: &'a str) -> Self {
        self.subtitle = Some(s);
        self
    }

    pub fn size(mut self, s: ModalSize) -> Self {
        self.size = s;
        self
    }

    /// `false`: no X, and Esc and backdrop clicks are ignored.
    pub fn closable(mut self, c: bool) -> Self {
        self.closable = c;
        self
    }

    /// `body` gets `true` on the frame the modal opened, to focus its first field.
    pub fn show<R>(
        self,
        ctx: &egui::Context,
        body: impl FnOnce(&mut egui::Ui, bool) -> R,
    ) -> ModalResult<R> {
        self.show_inner(ctx, body, None::<fn(&mut egui::Ui)>)
    }

    /// Same as `show`, plus a right-to-left footer: add the primary button first.
    pub fn show_with_footer<R>(
        self,
        ctx: &egui::Context,
        body: impl FnOnce(&mut egui::Ui, bool) -> R,
        footer: impl FnOnce(&mut egui::Ui),
    ) -> ModalResult<R> {
        self.show_inner(ctx, body, Some(footer))
    }

    fn show_inner<R>(
        self,
        ctx: &egui::Context,
        body: impl FnOnce(&mut egui::Ui, bool) -> R,
        footer: Option<impl FnOnce(&mut egui::Ui)>,
    ) -> ModalResult<R> {
        let t = tokens();
        let pass = ctx.cumulative_pass_nr();
        let seen_id = self.id.with("last_pass");
        let first_frame = ctx.data_mut(|d| {
            let last = d.get_temp::<u64>(seen_id);
            d.insert_temp(seen_id, pass);
            last.is_none_or(|l| l + 1 != pass)
        });
        let footer_h_id = self.id.with("footer_h");
        let footer_h = if footer.is_some() {
            ctx.data(|d| d.get_temp::<f32>(footer_h_id))
                .unwrap_or(FOOTER_GUESS)
        } else {
            0.0
        };

        let screen = ctx.content_rect();
        let width = self.size.width().min(screen.width() - 48.0).max(200.0);
        let max_h = screen.height() * 0.8;
        let frame = egui::Frame::new()
            .fill(t.panel)
            .corner_radius(egui::CornerRadius::same(6))
            .shadow(t.shadow)
            .inner_margin(egui::Margin::ZERO);

        let mut x_clicked = false;
        let resp = egui::Modal::new(self.id)
            .frame(frame)
            .backdrop_color(t.backdrop)
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = 0.0;
                let header = egui::Frame::new()
                    .inner_margin(egui::Margin {
                        left: PAD_X,
                        right: 10,
                        top: 14,
                        bottom: 10,
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.set_min_height(28.0);
                            ui.label(
                                egui::RichText::new(self.title)
                                    .font(font_semibold(t.fs_title))
                                    .color(t.text),
                            );
                            if self.closable {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| x_clicked = close_button(ui).clicked(),
                                );
                            }
                        });
                        if let Some(sub) = self.subtitle {
                            ui.label(egui::RichText::new(sub).size(t.fs_caption).color(t.muted));
                        }
                    })
                    .response;

                let body_max = (max_h - header.rect.height() - footer_h).max(80.0);
                let inner = egui::ScrollArea::vertical()
                    .id_salt(self.id.with("body"))
                    .max_height(body_max)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        egui::Frame::new()
                            .inner_margin(egui::Margin {
                                left: PAD_X,
                                right: PAD_X,
                                top: 0,
                                bottom: if footer.is_some() { 0 } else { 16 },
                            })
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 8.0;
                                body(ui, first_frame)
                            })
                            .inner
                    })
                    .inner;

                if let Some(footer) = footer {
                    let f = egui::Frame::new()
                        .inner_margin(egui::Margin {
                            left: PAD_X,
                            right: PAD_X,
                            top: 12,
                            bottom: 16,
                        })
                        .show(ui, |ui| {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    footer(ui);
                                },
                            );
                        })
                        .response;
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(footer_h_id, f.rect.height()));
                }
                inner
            });

        let close_requested = self.closable && (x_clicked || resp.should_close());
        ModalResult {
            inner: resp.inner,
            close_requested,
        }
    }
}

/// Footer button size, shared so every modal's buttons line up.
pub const FOOTER_BUTTON: egui::Vec2 = egui::vec2(72.0, 28.0);

/// Neutral 28x28 X: muted at rest, text on a hover fill. Not red, it is not destructive.
fn close_button(ui: &mut egui::Ui) -> egui::Response {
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
            egui_phosphor::regular::X,
            egui::FontId::proportional(16.0),
            if hovered { t.text } else { t.muted },
        );
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Close (Esc)")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(
        ctx: &egui::Context,
        input: egui::RawInput,
        modal: impl FnOnce() -> AppModal<'static>,
    ) -> (bool, bool) {
        let mut closed = false;
        let mut rendered = false;
        let mut modal = Some(modal);
        ctx.run_ui(input, |ui| {
            if let Some(m) = modal.take() {
                let res = m().show(ui.ctx(), |ui, _first| {
                    ui.label("body text");
                    true
                });
                closed = res.close_requested;
                rendered = res.inner;
            }
        })
        .textures_delta
        .clear();
        (closed, rendered)
    }

    fn esc() -> egui::RawInput {
        egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        }
    }

    #[test]
    fn body_renders() {
        let ctx = egui::Context::default();
        let (closed, rendered) = frame(&ctx, egui::RawInput::default(), || {
            AppModal::new("t", "Title").subtitle("sub")
        });
        assert!(rendered);
        assert!(!closed);
    }

    #[test]
    fn escape_closes() {
        let ctx = egui::Context::default();
        frame(&ctx, egui::RawInput::default(), || {
            AppModal::new("t", "Title")
        });
        let (closed, _) = frame(&ctx, esc(), || AppModal::new("t", "Title"));
        assert!(closed);
    }

    #[test]
    fn unclosable_ignores_escape() {
        let ctx = egui::Context::default();
        let m = || AppModal::new("t", "Title").closable(false);
        frame(&ctx, egui::RawInput::default(), m);
        let (closed, rendered) = frame(&ctx, esc(), m);
        assert!(!closed);
        assert!(rendered);
    }

    #[test]
    fn first_frame_only_once() {
        let ctx = egui::Context::default();
        let mut firsts = vec![];
        for _ in 0..3 {
            ctx.run_ui(egui::RawInput::default(), |ui| {
                AppModal::new("f", "Title").show(ui.ctx(), |_, first| firsts.push(first));
            })
            .textures_delta
            .clear();
        }
        assert_eq!(firsts, vec![true, false, false]);
    }
}
