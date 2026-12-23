//! `AppModal`: the shared dialog shell on `egui::Modal` (backdrop, focus trap, Esc close).

use crate::theme::*;
use eframe::egui;

/// Width preset: 400, 560 or 720 logical px, clamped to the viewport.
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
    dismiss_on_backdrop: bool,
}

pub struct ModalResult<R> {
    pub inner: R,
    /// X, Esc, or a backdrop click when `dismiss_on_backdrop` is set; the caller clears its `show_*` flag.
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
            dismiss_on_backdrop: false,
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

    /// `true`: a backdrop click closes it. Only for dialogs with no edits to lose.
    pub fn dismiss_on_backdrop(mut self, d: bool) -> Self {
        self.dismiss_on_backdrop = d;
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
        // egui::Modal leaves focus behind it, so a field under the backdrop would keep taking keystrokes.
        if first_frame {
            ctx.memory_mut(|m| m.stop_text_input());
        }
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
                            let mut title_w = ui.available_width();
                            if self.closable {
                                title_w -= CLOSE_SIZE + ui.spacing().item_spacing.x;
                            }
                            ui.scope(|ui| {
                                ui.set_max_width(title_w);
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(self.title)
                                            .font(font_semibold(t.fs_title))
                                            .color(t.text),
                                    )
                                    .truncate(),
                                );
                            });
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

        // Not `should_close()`: that closes on any backdrop click, even one dismissing a popup.
        let close_requested = self.closable
            && (x_clicked
                || resp.response.should_close()
                || (self.dismiss_on_backdrop
                    && resp.backdrop_response.clicked()
                    && !resp.any_popup_open)
                || (resp.is_top_modal
                    && !resp.any_popup_open
                    && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))));
        ModalResult {
            inner: resp.inner,
            close_requested,
        }
    }
}

/// Footer button size, shared so every modal's buttons line up.
pub const FOOTER_BUTTON: egui::Vec2 = egui::vec2(72.0, 28.0);

const CLOSE_SIZE: f32 = 28.0;

/// Neutral X, not red: closing is not destructive.
fn close_button(ui: &mut egui::Ui) -> egui::Response {
    let t = tokens();
    let (rect, resp) = ui.allocate_exact_size(egui::Vec2::splat(CLOSE_SIZE), egui::Sense::click());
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
    crate::widgets::paint_focus_ring(ui, &resp);
    crate::widgets::name_control(&resp, "Close");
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

    fn press(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// One frame of a modal holding a ComboBox; returns (close_requested, combo rect).
    fn combo_frame(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        dismiss: bool,
    ) -> (bool, egui::Rect) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            events,
            ..Default::default()
        };
        let mut closed = false;
        let mut rect = egui::Rect::NOTHING;
        ctx.run_ui(input, |ui| {
            let res = AppModal::new("c", "Title")
                .dismiss_on_backdrop(dismiss)
                .show(ui.ctx(), |ui, _first| {
                    let mut v = 0;
                    egui::ComboBox::from_id_salt("combo")
                        .selected_text("pick")
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut v, 1, "one");
                            ui.selectable_value(&mut v, 2, "two");
                        })
                        .response
                        .rect
                });
            closed = res.close_requested;
            rect = res.inner;
        })
        .textures_delta
        .clear();
        (closed, rect)
    }

    /// Press then release on `pos` over two frames; true if either frame asked to close.
    fn click(ctx: &egui::Context, pos: egui::Pos2, dismiss: bool) -> bool {
        let (a, _) = combo_frame(
            ctx,
            vec![egui::Event::PointerMoved(pos), press(pos, true)],
            dismiss,
        );
        let (b, _) = combo_frame(ctx, vec![press(pos, false)], dismiss);
        a || b
    }

    /// The modal's area is invisible on its first frame, so it takes clicks from the third.
    fn warm_up(ctx: &egui::Context, dismiss: bool) -> egui::Rect {
        combo_frame(ctx, vec![], dismiss);
        combo_frame(ctx, vec![], dismiss).1
    }

    fn open_combo(ctx: &egui::Context, dismiss: bool) {
        let rect = warm_up(ctx, dismiss);
        assert!(!click(ctx, rect.center(), dismiss));
        combo_frame(ctx, vec![], dismiss);
        assert!(egui::Popup::is_any_open(ctx), "combo popup should be open");
    }

    const BACKDROP: egui::Pos2 = egui::pos2(5.0, 5.0);

    #[test]
    fn backdrop_click_ignored_by_default() {
        let ctx = egui::Context::default();
        warm_up(&ctx, false);
        assert!(!click(&ctx, BACKDROP, false));
    }

    #[test]
    fn backdrop_click_closes_when_dismissable() {
        let ctx = egui::Context::default();
        warm_up(&ctx, true);
        assert!(click(&ctx, BACKDROP, true));
    }

    #[test]
    fn backdrop_click_with_popup_open_closes_only_popup() {
        let ctx = egui::Context::default();
        open_combo(&ctx, true);
        assert!(!click(&ctx, BACKDROP, true));
        combo_frame(&ctx, vec![], true);
        assert!(!egui::Popup::is_any_open(&ctx));
        assert!(click(&ctx, BACKDROP, true));
    }

    #[test]
    fn escape_with_popup_open_closes_only_popup() {
        let ctx = egui::Context::default();
        open_combo(&ctx, false);
        let (closed, _) = combo_frame(&ctx, esc().events, false);
        assert!(!closed);
        combo_frame(&ctx, vec![], false);
        assert!(!egui::Popup::is_any_open(&ctx));
        let (closed, _) = combo_frame(&ctx, esc().events, false);
        assert!(closed);
    }

    #[test]
    fn unclosable_ignores_backdrop() {
        let ctx = egui::Context::default();
        let m = || {
            AppModal::new("t", "Title")
                .closable(false)
                .dismiss_on_backdrop(true)
        };
        frame(&ctx, egui::RawInput::default(), m);
        frame(&ctx, egui::RawInput::default(), m);
        let input = |events| egui::RawInput {
            events,
            ..Default::default()
        };
        let (a, _) = frame(
            &ctx,
            input(vec![
                egui::Event::PointerMoved(BACKDROP),
                press(BACKDROP, true),
            ]),
            m,
        );
        let (b, _) = frame(&ctx, input(vec![press(BACKDROP, false)]), m);
        assert!(!a && !b);
    }

    /// Horizontal ink extent of the painted text shapes whose text starts with `prefix`.
    fn ink_x(
        ctx: &egui::Context,
        shapes: Vec<egui::epaint::ClippedShape>,
        prefix: &str,
    ) -> (f32, f32) {
        let text: Vec<_> = shapes
            .into_iter()
            .filter(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text.starts_with(prefix)))
            .collect();
        assert!(!text.is_empty(), "no text shape starting with {prefix:?}");
        let mut range = (f32::INFINITY, f32::NEG_INFINITY);
        for prim in ctx.tessellate(text, 1.0) {
            if let egui::epaint::Primitive::Mesh(mesh) = prim.primitive {
                for v in mesh.vertices {
                    range = (range.0.min(v.pos.x), range.1.max(v.pos.x));
                }
            }
        }
        range
    }

    #[test]
    fn long_title_truncates_before_close_button() {
        let ctx = egui::Context::default();
        let title: &'static str = "A".repeat(200).leak();
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1200.0, 800.0),
            )),
            ..Default::default()
        };
        let mut shapes = vec![];
        for _ in 0..3 {
            let mut out = ctx.run_ui(input(), |ui| {
                AppModal::new("long", title)
                    .size(ModalSize::Sm)
                    .show(ui.ctx(), |ui, _| ui.label("body"));
            });
            out.textures_delta.clear();
            shapes = out.shapes;
        }
        let modal = ctx
            .memory(|m| m.area_rect(egui::Id::unique("long")))
            .expect("modal area");
        assert_eq!(modal.width(), 400.0);
        let (_, title_right) = ink_x(&ctx, shapes.clone(), "AAAA");
        let (x_left, _) = ink_x(&ctx, shapes, egui_phosphor::regular::X);
        assert!(
            title_right < x_left,
            "title ink ends at {title_right}, close X starts at {x_left}"
        );
    }

    /// One frame with a text field behind the backdrop; `Some(focus_own)` adds a modal with its own field.
    fn behind_frame(
        ctx: &egui::Context,
        behind: &mut String,
        open: Option<bool>,
        events: Vec<egui::Event>,
    ) {
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        ctx.run_ui(input, |ui| {
            ui.add(egui::TextEdit::singleline(behind).id(egui::Id::unique("behind")));
            if let Some(focus_own) = open {
                AppModal::new("focus", "Title").show(ui.ctx(), |ui, first| {
                    let mut own = String::new();
                    let field =
                        ui.add(egui::TextEdit::singleline(&mut own).id(egui::Id::unique("own")));
                    if first && focus_own {
                        field.request_focus();
                    }
                });
            }
        })
        .textures_delta
        .clear();
    }

    fn type_behind_open_modal(focus_own: bool) -> (String, Option<egui::Id>) {
        let ctx = egui::Context::default();
        let mut behind = String::new();
        ctx.memory_mut(|m| m.request_focus(egui::Id::unique("behind")));
        behind_frame(&ctx, &mut behind, None, vec![]);
        behind_frame(&ctx, &mut behind, None, vec![]);
        assert_eq!(
            ctx.memory(|m| m.focused()),
            Some(egui::Id::unique("behind"))
        );
        behind_frame(&ctx, &mut behind, Some(focus_own), vec![]);
        let typed = vec![egui::Event::Text("x".into())];
        behind_frame(&ctx, &mut behind, Some(focus_own), typed);
        (behind, ctx.memory(|m| m.focused()))
    }

    #[test]
    fn opening_takes_focus_from_the_field_behind() {
        assert_eq!(type_behind_open_modal(false), (String::new(), None));
        let own = Some(egui::Id::unique("own"));
        assert_eq!(type_behind_open_modal(true), (String::new(), own));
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
