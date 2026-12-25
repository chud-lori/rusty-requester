use crate::model::{Auth, Environment, Folder, HttpMethod, KvRow, Request, Theme};
use crate::privacy::{is_sensitive_key, mask_secret_value};
use crate::theme::*;
use eframe::egui;
use serde_json::Value;

/// Replace `{{var}}` tokens in `text` with values from the active environment.
pub fn substitute_vars(text: &str, env: Option<&Environment>) -> String {
    let Some(env) = env else {
        return text.to_string();
    };
    let mut out = text.to_string();
    for v in &env.variables {
        if v.enabled && !v.key.is_empty() {
            let pat = format!("{{{{{}}}}}", v.key);
            out = out.replace(&pat, &v.value);
        }
    }
    out
}

/// Warning for `{{name}}` tokens that would go out as literal text because `env`
/// has no value for them, or `None` when every token resolves.
pub fn unresolved_vars_warning(request: &Request, env: Option<&Environment>) -> Option<String> {
    let mut fields: Vec<&str> = vec![&request.url, &request.body];
    for r in request
        .query_params
        .iter()
        .chain(&request.headers)
        .chain(&request.cookies)
        .filter(|r| r.enabled)
    {
        fields.push(&r.key);
        fields.push(&r.value);
    }
    match &request.auth {
        Auth::Bearer { token } => fields.push(token),
        Auth::Basic { username, password } => {
            fields.push(username);
            fields.push(password);
        }
        Auth::None | Auth::OAuth2(_) => {}
    }
    let mut names: Vec<String> = vec![];
    for field in fields {
        let sent = substitute_vars(field, env);
        let mut rest = sent.as_str();
        while let Some(start) = rest.find("{{") {
            rest = &rest[start + 2..];
            let Some(end) = rest.find("}}") else { break };
            let name = &rest[..end];
            if !name.is_empty() && !name.contains(char::is_whitespace) && !name.contains('{') {
                let token = format!("{{{{{name}}}}}");
                if !names.contains(&token) {
                    names.push(token);
                }
            }
            rest = &rest[end + 2..];
        }
    }
    if names.is_empty() {
        return None;
    }
    let list = names.join(", ");
    Some(match env {
        Some(env) => format!("No value for {} in {}", list, env.name),
        None => format!("No environment selected: {} sent as text", list),
    })
}

/// Apply `{{var}}` substitution to every key/value in a list (returns a new vec).
pub fn substitute_kvs(rows: &[KvRow], env: Option<&Environment>) -> Vec<KvRow> {
    rows.iter()
        .map(|r| KvRow {
            enabled: r.enabled,
            key: substitute_vars(&r.key, env),
            value: substitute_vars(&r.value, env),
            description: r.description.clone(),
            secret: r.secret,
            secret_ref: r.secret_ref.clone(),
        })
        .collect()
}

/// Borderless `TextEdit` frame. A custom frame replaces the text margin, so this
/// keeps egui's default `Margin::symmetric(4, 2)`.
pub fn text_edit_no_frame() -> egui::Frame {
    egui::Frame::NONE.inner_margin(egui::Margin::symmetric(4, 2))
}

/// Keyboard focus ring for controls that paint themselves or override the button stroke.
pub fn paint_focus_ring(ui: &egui::Ui, resp: &egui::Response) {
    if resp.has_focus() {
        ui.painter().rect_stroke(
            resp.rect.shrink(0.5),
            egui::CornerRadius::same(4),
            egui::Stroke::new(1.0, accent()),
            egui::StrokeKind::Middle,
        );
    }
}

/// Screen-reader name for an icon-only control, which egui would read as its glyph or nothing.
pub fn name_control(resp: &egui::Response, label: &str) {
    resp.ctx.accesskit_node_builder(resp.id, |node| {
        if node.role() == egui::Role::Unknown {
            node.set_role(egui::Role::Button);
        }
        node.set_label(label);
    });
}

/// Square X/close button; neutral on hover, since closing is not destructive.
pub fn close_x_button(ui: &mut egui::Ui, hover_text: &str) -> egui::Response {
    let size = egui::vec2(20.0, 20.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    name_control(&resp, hover_text);
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        if hovered {
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::same(4), hover());
        }
        let color = if hovered { text() } else { muted() };
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            egui_phosphor::regular::X,
            egui::FontId::proportional(13.0),
            color,
        );
    }
    paint_focus_ring(ui, &resp);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(hover_text)
}

/// Adds a button with no fill at rest and the theme's hover and pressed fills.
/// `Button::fill` would override every state, so the fills go through visuals.
pub fn add_ghost_button(ui: &mut egui::Ui, btn: egui::Button<'_>) -> egui::Response {
    ui.scope(|ui| {
        let w = &mut ui.visuals_mut().widgets;
        w.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
        w.hovered.weak_bg_fill = hover();
        w.active.weak_bg_fill = tokens().pressed;
        ui.add(btn)
    })
    .inner
}

pub fn tab_button<T: PartialEq + Copy>(ui: &mut egui::Ui, current: &mut T, value: T, label: &str) {
    tab_button_with_dot(ui, current, value, label, false);
}

pub fn tab_button_with_dot<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    current: &mut T,
    value: T,
    label: &str,
    show_dot: bool,
) {
    let selected = *current == value;
    // Active tab: brighter text (theme-aware) — not the accent. The
    // accent goes on the underline only. Tinting text AND underline
    // with the accent was at ~4:1 contrast on dark bg (below WCAG AA)
    // and consistently felt cramped to users. VS Code / GitHub / Linear
    // all leave active-tab text plain + colored indicator.
    let size = tokens().fs_body;
    let rich = if selected {
        egui::RichText::new(label).color(text()).strong().size(size)
    } else {
        egui::RichText::new(label).color(muted()).size(size)
    };
    let btn = egui::Button::new(rich)
        .stroke(egui::Stroke::NONE)
        .corner_radius(egui::CornerRadius::same(4))
        .min_size(egui::vec2(90.0, 30.0));
    let resp = add_ghost_button(ui, btn).on_hover_cursor(egui::CursorIcon::PointingHand);
    paint_focus_ring(ui, &resp);
    if show_dot && ui.is_rect_visible(resp.rect) {
        let font = egui::FontId::new(size, egui::FontFamily::Proportional);
        let label_w = ui
            .fonts_mut(|f| f.layout_no_wrap(label.to_string(), font, egui::Color32::WHITE))
            .size()
            .x;
        let dot_x = resp.rect.center().x + (label_w / 2.0) + 8.0;
        ui.painter()
            .circle_filled(egui::pos2(dot_x, resp.rect.center().y), 2.5, accent());
    }
    if selected {
        let rect = resp.rect;
        let y = rect.bottom() - 1.0;
        let pad = 10.0;
        ui.painter().line_segment(
            [
                egui::pos2(rect.left() + pad, y),
                egui::pos2(rect.right() - pad, y),
            ],
            egui::Stroke::new(2.75_f32, accent()),
        );
    }
    if resp.clicked() {
        *current = value;
    }
}

pub fn elide(text: &str, max_width: f32, font: &egui::FontId, ui: &egui::Ui) -> String {
    if max_width <= 0.0 {
        return String::new();
    }
    let measure = |s: &str| {
        ui.fonts_mut(|f| f.layout_no_wrap(s.to_string(), font.clone(), egui::Color32::WHITE))
            .size()
            .x
    };
    if measure(text) <= max_width {
        return text.to_string();
    }
    let ellipsis = "…";
    let mut lo = 0usize;
    let mut hi = text.chars().count();
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let candidate: String = text.chars().take(mid).collect::<String>() + ellipsis;
        if measure(&candidate) <= max_width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    text.chars().take(lo).collect::<String>() + ellipsis
}

/// Returns `(method, name, url)` for the request referenced by
/// `folder_path` + `request_id`. Empty `folder_path` means "look in drafts".
pub fn find_request_info(
    folders: &[Folder],
    drafts: &[Request],
    folder_path: &[String],
    request_id: &str,
) -> Option<(HttpMethod, String, String)> {
    if folder_path.is_empty() {
        return drafts
            .iter()
            .find(|r| r.id == request_id)
            .map(|r| (r.method.clone(), r.name.clone(), r.url.clone()));
    }
    let mut folder = folders.iter().find(|f| f.id == folder_path[0])?;
    for id in &folder_path[1..] {
        folder = folder.subfolders.iter().find(|f| &f.id == id)?;
    }
    folder
        .requests
        .iter()
        .find(|r| r.id == request_id)
        .map(|r| (r.method.clone(), r.name.clone(), r.url.clone()))
}

/// Strip invisible / non-printable Unicode characters that sneak in
/// from rich sources like Chrome DevTools' Network tab (e.g. zero-width
/// spaces, bidi marks, ASCII control bytes). egui's bundled font
/// doesn't have glyphs for most of these, so they render as "tofu"
/// rectangles — and they'd also break URLs silently if sent.
///
/// Kept: all printable characters + normal space. Dropped: controls
/// (< 0x20 except none — none are useful in a KV value), DEL (0x7F),
/// BOM/ZWSP family (U+200B–U+200F, U+202A–U+202E, U+2060, U+FEFF).
fn sanitize_pasted(s: &mut String) {
    if s.chars()
        .all(|c| c >= ' ' && c != '\u{007F}' && !is_invisible_unicode(c))
    {
        return; // fast path — already clean
    }
    let cleaned: String = s
        .chars()
        .filter(|&c| c >= ' ' && c != '\u{007F}' && !is_invisible_unicode(c))
        .collect();
    *s = cleaned;
}

fn is_invisible_unicode(c: char) -> bool {
    matches!(c as u32,
        0x200B..=0x200F    // zero-width / LTR / RTL marks
        | 0x202A..=0x202E  // bidi overrides
        | 0x2060           // word joiner
        | 0xFEFF           // BOM / ZWNBSP
    )
}

/// Move `items[from_index]` so it ends up at `to_index` (final position).
pub fn reorder_move<T>(items: &mut Vec<T>, from_index: usize, to_index: usize) {
    let item = items.remove(from_index);
    items.insert(to_index, item);
}

/// Final index for a dragged row: how many of the other real rows have
/// their centre above the pointer.
fn kv_preview_target(centers: &[f32], pointer_y: f32) -> usize {
    centers.iter().filter(|&&c| c < pointer_y).count()
}

/// Drag payload for reordering rows within one kv table, with a snapshot of
/// the row for the floating card.
struct KvRowDrag {
    table: egui::Id,
    from: usize,
    grab: egui::Vec2,
    key: String,
    value: String,
    enabled: bool,
}

/// Where a rendered row put its cells, so the lifted card can match it.
#[derive(Clone, Copy)]
struct KvRowRects {
    row: egui::Rect,
    handle: egui::Rect,
    toggle: egui::Rect,
    key: egui::Rect,
    value: egui::Rect,
}

/// The lifted row, drawn above everything. Follows the pointer vertically
/// and stays pinned to the table's left edge, like the row it came from.
fn paint_kv_drag_card(ui: &egui::Ui, d: &KvRowDrag, pointer: egui::Pos2, r: &KvRowRects) {
    let top = pointer.y - d.grab.y - (r.handle.top() - r.row.top());
    let rect = egui::Rect::from_min_size(egui::pos2(r.row.left(), top), r.row.size());
    let painter = ui.ctx().layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::unique("kv_drag_card"),
    ));
    let rounding = egui::CornerRadius::same(5);
    painter.add(ui.visuals().popup_shadow.as_shape(rect, rounding));
    painter.rect(
        rect,
        rounding,
        elevated(),
        egui::Stroke::new(1.0_f32, with_alpha(accent(), 140)),
        egui::StrokeKind::Middle,
    );
    let y = rect.center().y;
    painter.text(
        egui::pos2(r.handle.center().x, y),
        egui::Align2::CENTER_CENTER,
        egui_phosphor::regular::DOTS_SIX_VERTICAL,
        egui::FontId::proportional(13.0),
        text(),
    );
    if d.enabled {
        painter.text(
            egui::pos2(r.toggle.center().x, y),
            egui::Align2::CENTER_CENTER,
            egui_phosphor::regular::CHECK,
            egui::FontId::proportional(9.0),
            accent(),
        );
    }
    let inset = f32::from(text_edit_no_frame().inner_margin.left);
    let font = egui::FontId::proportional(13.0);
    for (cell, s, color) in [(r.key, &d.key, text()), (r.value, &d.value, muted())] {
        painter.text(
            egui::pos2(cell.left() + inset, y),
            egui::Align2::LEFT_CENTER,
            elide(s, (cell.width() - inset * 2.0).max(0.0), &font, ui),
            font.clone(),
            color,
        );
    }
}

pub fn render_kv_table(
    ui: &mut egui::Ui,
    title: &str,
    rows: &mut Vec<KvRow>,
    show_description: bool,
    show_secret: bool,
) -> bool {
    let mut changed = false;

    // An empty title skips the label, for callers whose tab already names the table.
    if !title.is_empty() {
        ui.label(
            egui::RichText::new(title)
                .size(11.0)
                .strong()
                .color(muted()),
        );
        ui.add_space(4.0);
    }

    if rows.last().map(|r| !r.is_blank()).unwrap_or(true) {
        rows.push(KvRow::empty());
    }

    let avail = ui.available_width();
    let handle_w = 14.0;
    let toggle_size = 16.0;
    let del_w = 28.0;
    // Lock toggle column, present only for tables that back values with the
    // OS credential store (environment variables).
    let secret_w = if show_secret { 22.0 } else { 0.0 };
    let key_w = avail.mul_add(0.28, 0.0).clamp(150.0, 240.0);
    let row_h = 26.0;
    let cell_pad = 8.0;
    let row_margin_x = 5;
    // Trailing gap so the × delete button doesn't sit flush against
    // the panel's right border / scroll bar. Matches the 16 px edge
    // rule used in the response chips row.
    let right_margin = 20.0;
    let usable = avail - right_margin;
    // Every cell after the handle also pays item_spacing, and the row frame margin sits on both sides.
    let gap = ui.spacing().item_spacing.x;
    let secret_cell = if show_secret {
        secret_w + cell_pad + gap
    } else {
        0.0
    };
    let cells = usable
        - handle_w
        - toggle_size
        - key_w
        - del_w
        - secret_cell
        - f32::from(row_margin_x) * 2.0
        - gap;
    let (val_w, desc_w) = if show_description {
        let total = (cells - (cell_pad + gap) * 4.0).max(200.0);
        (total * 0.55, total * 0.45)
    } else {
        let val = cells - (cell_pad + gap) * 3.0;
        (val.max(150.0), 0.0)
    };

    // Mirrors the handle and toggle slots so the header and ghost row line up with real rows.
    let lead_slots = |ui: &mut egui::Ui, h: f32| {
        let (handle, _) = ui.allocate_exact_size(egui::vec2(handle_w, h), egui::Sense::hover());
        let (toggle, _) = ui.allocate_exact_size(egui::vec2(toggle_size, h), egui::Sense::hover());
        (handle, toggle)
    };
    let text_inset = f32::from(text_edit_no_frame().inner_margin.left);
    let header_cell = |ui: &mut egui::Ui, width: f32, label: &str| {
        let t = tokens();
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 16.0), egui::Sense::hover());
        ui.painter().text(
            rect.left_center() + egui::vec2(text_inset, 0.0),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(t.fs_caption),
            t.muted,
        );
    };

    ui.horizontal(|ui| {
        ui.add_space(f32::from(row_margin_x));
        lead_slots(ui, 16.0);
        ui.add_space(cell_pad);
        header_cell(ui, key_w, "Key");
        ui.add_space(cell_pad);
        header_cell(ui, val_w, "Value");
        if show_description {
            ui.add_space(cell_pad);
            header_cell(ui, desc_w, "Description");
        }
    });
    ui.add_space(2.0);
    ui.painter().line_segment(
        [
            egui::pos2(ui.cursor().left(), ui.cursor().top()),
            egui::pos2(ui.cursor().left() + ui.available_width(), ui.cursor().top()),
        ],
        egui::Stroke::new(
            1.0_f32,
            with_alpha(border(), if is_light() { 160 } else { 110 }),
        ),
    );
    ui.add_space(4.0);

    let mut to_remove: Option<usize> = None;
    let mut to_move: Option<(usize, usize)> = None;
    let row_count = rows.len();
    // Stable ID salt for this table — the table title plus a role so that
    // two kv_tables on the same page (e.g. Params and Headers) don't
    // collide.  Widget IDs are then derived from (salt, row_index, field)
    // so they stay stable when the ghost row transitions to a real row
    // (which adds a checkbox in front of the TextEdits). Without stable
    // IDs, egui reassigns auto-IDs and the user's focus is lost mid-type.
    let id_salt = egui::Id::unique(("kv_table", title));

    // While a row of this table is dragged it is lifted out (drawn as a
    // floating card) and the rest close up around an eased gap at the drop
    // slot. The trailing blank row is never a drop slot.
    let ctx = ui.ctx().clone();
    let drag = egui::DragAndDrop::payload::<KvRowDrag>(&ctx)
        .filter(|d| d.table == id_salt && d.from + 1 < row_count);
    let target_id = id_salt.with("drag_target");
    let pitch_id = id_salt.with("row_pitch");
    let dragging_id = id_salt.with("dragging");
    let gap_id = |slot: usize| id_salt.with(("drag_gap", slot));
    let pitch = ctx.data(|m| m.get_temp::<f32>(pitch_id)).unwrap_or(38.0);
    let was_dragging = ctx
        .data(|m| m.get_temp::<bool>(dragging_id))
        .unwrap_or(false);
    match (&drag, was_dragging) {
        (Some(d), false) => {
            // The lifted row's own slot starts open, so nothing jumps.
            ctx.animate_value_with_time(gap_id(d.from), pitch, 0.0);
            ctx.data_mut(|m| m.insert_temp(dragging_id, true));
        }
        (None, true) => {
            for slot in 0..=row_count {
                ctx.animate_value_with_time(gap_id(slot), 0.0, 0.0);
            }
            ctx.data_mut(|m| {
                m.insert_temp(dragging_id, false);
                m.remove_temp::<usize>(target_id);
            });
        }
        _ => {}
    }
    let target = drag.as_ref().map(|d| {
        ctx.data(|m| m.get_temp::<usize>(target_id))
            .unwrap_or(d.from)
            .min(row_count - 2)
    });
    let order: Vec<usize> = (0..row_count)
        .filter(|&i| drag.as_ref().is_none_or(|d| d.from != i))
        .collect();
    let mut centers: Vec<f32> = Vec::new();
    let mut slot = 0usize;
    let mut prev_top: Option<f32> = None;
    let mut table_span: Option<(f32, f32)> = None;
    let mut row_rects: Option<KvRowRects> = None;

    for &i in &order {
        if let Some(t) = target {
            let h = ctx.animate_value_with_time(
                gap_id(slot),
                if slot == t { pitch } else { 0.0 },
                0.12,
            );
            if h > 0.5 {
                ui.add_space(h);
            }
        }
        let row = &mut rows[i];
        let is_blank = row.is_blank();
        let is_last_blank = is_blank && i == row_count - 1;
        // Keep the trailing ghost row neutral. It is an affordance for
        // typing the next key/value pair, not a selected/warning row.
        // Focus below adds a thin accent line when the user enters it.
        // No zebra — the per-row separators already pair key↔value, and
        // stripes on top of them read as double row structure.
        let mut cells = [egui::Rect::NOTHING; 4];
        let row_frame = egui::Frame::NONE
            .fill(egui::Color32::TRANSPARENT)
            .corner_radius(egui::CornerRadius::same(5))
            .inner_margin(egui::Margin::symmetric(row_margin_x, 3));
        let row_rect = egui::Frame::NONE
            .fill(egui::Color32::TRANSPARENT)
            .corner_radius(egui::CornerRadius::same(5))
            .inner_margin(egui::Margin::symmetric(0, 0))
            .show(ui, |ui| {
                let row_inner = row_frame.show(ui, |ui| {
                    let mut row_has_focus = false;
                    ui.horizontal(|ui| {
                        if is_last_blank {
                            (cells[0], cells[1]) = lead_slots(ui, row_h);
                        } else {
                            let (handle_rect, handle_resp) = ui.allocate_exact_size(
                                egui::vec2(handle_w, row_h),
                                egui::Sense::drag(),
                            );
                            let handle_resp = handle_resp
                                .on_hover_cursor(egui::CursorIcon::Grab)
                                .on_hover_text("Drag to reorder");
                            ui.painter().text(
                                handle_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                egui_phosphor::regular::DOTS_SIX_VERTICAL,
                                egui::FontId::proportional(13.0),
                                if handle_resp.hovered() || handle_resp.dragged() {
                                    text()
                                } else {
                                    border()
                                },
                            );
                            if handle_resp.drag_started() {
                                let grab = handle_resp
                                    .interact_pointer_pos()
                                    .map(|p| p - handle_rect.left_top())
                                    .unwrap_or_default();
                                egui::DragAndDrop::set_payload(
                                    ui.ctx(),
                                    KvRowDrag {
                                        table: id_salt,
                                        from: i,
                                        grab,
                                        key: row.key.clone(),
                                        value: row.value.clone(),
                                        enabled: row.enabled,
                                    },
                                );
                            }
                            let toggle_label = if row.enabled {
                                egui_phosphor::regular::CHECK
                            } else {
                                ""
                            };
                            let toggle = egui::Button::new(
                                egui::RichText::new(toggle_label).size(9.0).color(accent()),
                            )
                            .fill(if row.enabled {
                                with_alpha(accent(), if is_light() { 14 } else { 22 })
                            } else {
                                egui::Color32::TRANSPARENT
                            })
                            .stroke(egui::Stroke::new(
                                1.0_f32,
                                if row.enabled {
                                    with_alpha(accent(), 165)
                                } else {
                                    border()
                                },
                            ))
                            .corner_radius(egui::CornerRadius::same(3));
                            let toggle_resp = ui
                                .scope(|ui| {
                                    // Zero padding keeps the toggle exactly toggle_size wide, checked or not.
                                    ui.spacing_mut().button_padding = egui::Vec2::ZERO;
                                    ui.add_sized([toggle_size, toggle_size], toggle)
                                })
                                .inner
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text(if row.enabled {
                                    "Disable row"
                                } else {
                                    "Enable row"
                                });
                            paint_focus_ring(ui, &toggle_resp);
                            name_control(
                                &toggle_resp,
                                if row.enabled {
                                    "Disable row"
                                } else {
                                    "Enable row"
                                },
                            );
                            (cells[0], cells[1]) = (handle_rect, toggle_resp.rect);
                            row_has_focus |= toggle_resp.has_focus();
                            if toggle_resp.clicked() {
                                row.enabled = !row.enabled;
                                changed = true;
                            }
                        }
                        ui.add_space(cell_pad);

                        let text_color = if row.enabled { text() } else { muted() };

                        // Frameless inputs — no filled bg, no border. Cells
                        // inherit the canvas color, structure comes from the
                        // column-header row + faint separator line above.
                        // Matches Postman's "ghost cells" look, avoids the
                        // "white pill on white/gray" appearance inputs had
                        // when they used `elevated()` as a fill.
                        let key_resp = ui.add_sized(
                            [key_w, row_h],
                            egui::TextEdit::singleline(&mut row.key)
                                .id(id_salt.with((i, "key")))
                                .hint_text(if is_last_blank { hint("Key") } else { hint("") })
                                .text_color(text_color)
                                .frame(text_edit_no_frame()),
                        );
                        if key_resp.changed() {
                            sanitize_pasted(&mut row.key);
                            changed = true;
                        }
                        cells[2] = key_resp.rect;
                        row_has_focus |= key_resp.has_focus();
                        ui.add_space(cell_pad);

                        let sensitive_value = !is_last_blank && is_sensitive_key(&row.key);
                        let val_resp = ui.add_sized(
                            [val_w, row_h],
                            egui::TextEdit::singleline(&mut row.value)
                                .id(id_salt.with((i, "value")))
                                .hint_text(if is_last_blank {
                                    hint("Value")
                                } else {
                                    hint("")
                                })
                                .text_color(text_color)
                                .password(sensitive_value || row.secret)
                                .frame(text_edit_no_frame()),
                        );
                        if val_resp.changed() {
                            sanitize_pasted(&mut row.value);
                            changed = true;
                        }
                        cells[3] = val_resp.rect;
                        row_has_focus |= val_resp.has_focus();

                        if show_description {
                            ui.add_space(cell_pad);
                            let desc_resp = ui.add_sized(
                                [desc_w, row_h],
                                egui::TextEdit::singleline(&mut row.description)
                                    .id(id_salt.with((i, "desc")))
                                    .hint_text(if is_last_blank {
                                        hint("Description")
                                    } else {
                                        hint("")
                                    })
                                    .text_color(text_color)
                                    .frame(text_edit_no_frame()),
                            );
                            if desc_resp.changed() {
                                sanitize_pasted(&mut row.description);
                                changed = true;
                            }
                            row_has_focus |= desc_resp.has_focus();
                        }

                        if show_secret {
                            ui.add_space(cell_pad);
                            if is_last_blank {
                                ui.add_space(secret_w);
                            } else {
                                let lock_label = if row.secret {
                                    egui_phosphor::regular::LOCK
                                } else {
                                    egui_phosphor::regular::LOCK_OPEN
                                };
                                let lock_resp = ui
                                    .add_sized(
                                        [secret_w, row_h],
                                        egui::Button::new(
                                            egui::RichText::new(lock_label).size(11.0).color(
                                                if row.secret { accent() } else { border() },
                                            ),
                                        )
                                        .fill(egui::Color32::TRANSPARENT)
                                        .stroke(egui::Stroke::NONE)
                                        .corner_radius(egui::CornerRadius::same(5)),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(if row.secret {
                                        "Stored in the system keychain"
                                    } else {
                                        "Store this value in the system keychain"
                                    });
                                paint_focus_ring(ui, &lock_resp);
                                name_control(
                                    &lock_resp,
                                    if row.secret {
                                        "Stored in the system keychain"
                                    } else {
                                        "Store this value in the system keychain"
                                    },
                                );
                                row_has_focus |= lock_resp.has_focus();
                                if lock_resp.clicked() {
                                    row.secret = !row.secret;
                                    changed = true;
                                }
                            }
                        }

                        ui.add_space(cell_pad);
                        if is_last_blank {
                            ui.add_space(del_w);
                        } else {
                            let remove_resp = ui
                                .add_sized(
                                    [del_w, row_h],
                                    egui::Button::new(
                                        egui::RichText::new(egui_phosphor::regular::X)
                                            .size(12.0)
                                            .color(if row.enabled { muted() } else { border() }),
                                    )
                                    .fill(egui::Color32::TRANSPARENT)
                                    .stroke(egui::Stroke::NONE)
                                    .corner_radius(egui::CornerRadius::same(5)),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("Remove row");
                            paint_focus_ring(ui, &remove_resp);
                            name_control(&remove_resp, "Remove row");
                            row_has_focus |= remove_resp.has_focus();
                            if remove_resp.clicked() {
                                to_remove = Some(i);
                            }
                        }
                    });
                    row_has_focus
                });
                let row_resp = row_inner.response;
                let row_has_focus = row_inner.inner;
                let [handle, toggle, key, value] = cells;
                row_rects = Some(KvRowRects {
                    row: row_resp.rect,
                    handle,
                    toggle,
                    key,
                    value,
                });
                let row_hovered = ui.rect_contains_pointer(row_resp.rect);
                if ui.is_rect_visible(row_resp.rect) {
                    // Focus keeps its accent stroke (the one border that
                    // earns its place); plain hover is a quiet fill, per the
                    // flat-theme rule — no box around every hovered row.
                    if row_has_focus {
                        ui.painter().rect_stroke(
                            row_resp.rect.expand(0.5),
                            egui::CornerRadius::same(5),
                            egui::Stroke::new(1.0_f32, accent().linear_multiply(0.8)),
                            egui::StrokeKind::Middle,
                        );
                    } else if row_hovered && drag.is_none() {
                        ui.painter().rect_filled(
                            row_resp.rect,
                            egui::CornerRadius::same(5),
                            with_alpha(text(), 8),
                        );
                    }
                }
            })
            .response
            .rect;
        if !is_last_blank {
            centers.push(row_rect.center().y);
            slot += 1;
            if drag.is_none() {
                if let Some(prev) = prev_top {
                    ctx.data_mut(|m| m.insert_temp(pitch_id, row_rect.top() - prev));
                }
            }
            prev_top = Some(row_rect.top());
        }
        let (top, bottom) = table_span.unwrap_or((row_rect.top(), row_rect.bottom()));
        table_span = Some((top.min(row_rect.top()), bottom.max(row_rect.bottom())));
        // Thin separator below each row so short values stay visually
        // grouped with their key — without it, `page_num / 1` forces
        // the eye to trace 1000px across empty canvas to pair them.
        // Suppressed on the trailing blank row (nothing below to
        // separate from).
        if !is_last_blank {
            ui.add_space(2.0);
            let y = ui.cursor().top();
            ui.painter().line_segment(
                [
                    egui::pos2(ui.cursor().left(), y),
                    egui::pos2(ui.cursor().left() + ui.available_width(), y),
                ],
                egui::Stroke::new(
                    1.0_f32,
                    with_alpha(border(), if is_light() { 150 } else { 105 }),
                ),
            );
        }
        ui.add_space(2.0);
    }

    if let (Some(d), Some(pointer), Some(r)) = (&drag, ctx.pointer_interact_pos(), &row_rects) {
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        let t = kv_preview_target(&centers, pointer.y).min(row_count - 2);
        ctx.data_mut(|m| m.insert_temp(target_id, t));
        paint_kv_drag_card(ui, d, pointer, r);
        if ctx.input(|i| i.pointer.any_released()) {
            // Dropping well outside the table cancels, like Escape.
            let inside = table_span
                .map(|(top, bottom)| pointer.y > top - pitch && pointer.y < bottom + pitch)
                .unwrap_or(false);
            if inside && t != d.from {
                to_move = Some((d.from, t));
            }
        }
    }

    if let Some(i) = to_remove {
        rows.remove(i);
        changed = true;
    }
    if let Some((from, to)) = to_move {
        reorder_move(rows, from, to);
        changed = true;
    }

    // No "+ Add row" button: a blank ghost row is always kept at the
    // bottom (see `rows.push(KvRow::empty())` above), and a new one
    // auto-appears the moment the user types into it. This matches
    // Postman's behavior.

    changed
}

#[derive(Clone, Copy)]
pub enum TabAction {
    None,
    Activate,
    Close,
    CloseOthers,
    CloseAll,
    SaveDraft,
    Duplicate,
    TogglePin,
    /// User double-clicked the tab — caller starts inline rename.
    StartRename,
    /// A tab was dragged from `from` and dropped onto this tab.
    /// Caller relocates `open_tabs[from]` to land at this tab's index.
    Reorder {
        from: usize,
    },
}

/// Drag payload for tab-strip reordering. Kept separate from the
/// sidebar's `DragPayload` so dropping a tab can't accidentally fire
/// a sidebar reorder (and vice versa) — egui's `has_payload_of_type`
/// matches by type id, so distinct types stay isolated.
#[derive(Clone, Debug)]
pub struct TabDragPayload {
    pub from_index: usize,
}

#[allow(clippy::too_many_arguments)]
pub fn render_single_tab(
    ui: &mut egui::Ui,
    idx: usize,
    method: &HttpMethod,
    name: &str,
    url: &str,
    is_active: bool,
    is_draft: bool,
    has_unsaved_changes: bool,
    is_pinned: bool,
    is_renaming: bool,
) -> (TabAction, egui::Rect) {
    let tab_height = 34.0;
    let tab_width = 190.0;
    let (rect, mut resp) = ui.allocate_exact_size(
        egui::vec2(tab_width, tab_height),
        egui::Sense::click_and_drag(),
    );
    resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    let mut action = TabAction::None;

    // Drag-reorder: announce ourselves as the source the moment the
    // user starts dragging this tab. Payload carries the from-index;
    // the drop target (any other tab hovered on release) reads it via
    // `dnd_release_payload`. Mirrors the sidebar's in-folder reorder
    // pattern (DragPayload there → TabDragPayload here, kept separate
    // so the two drop zones don't cross-fire).
    if resp.drag_started() {
        egui::DragAndDrop::set_payload::<TabDragPayload>(
            ui.ctx(),
            TabDragPayload { from_index: idx },
        );
    }
    let dragging_some_tab = egui::DragAndDrop::has_payload_of_type::<TabDragPayload>(ui.ctx());
    if dragging_some_tab && resp.dragged() {
        // Outline the tab being dragged with a faint accent border —
        // same affordance the sidebar rows use during reorder.
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(8),
            egui::Stroke::new(1.5_f32, accent()),
            egui::StrokeKind::Middle,
        );
    }
    if resp.hovered() && dragging_some_tab && ui.ctx().input(|i| i.pointer.any_down()) {
        // Drop indicator — vertical accent bar on the left edge of
        // the tab the user is about to drop onto. Vertical (not the
        // sidebar's horizontal line) because the tab strip is laid
        // out horizontally.
        ui.painter().line_segment(
            [
                egui::pos2(rect.left() + 1.0, rect.top() + 4.0),
                egui::pos2(rect.left() + 1.0, rect.bottom() - 4.0),
            ],
            egui::Stroke::new(2.0_f32, accent()),
        );
    }
    if let Some(payload) = resp.dnd_release_payload::<TabDragPayload>() {
        if payload.from_index != idx {
            action = TabAction::Reorder {
                from: payload.from_index,
            };
        }
    }

    if ui.is_rect_visible(rect) {
        // Tab chrome — neutral surface plus a single selected underline.
        // In a dense developer tool, selection should be obvious without
        // turning the whole tab into an accent block.
        let tab_bg = if is_active {
            sunken()
        } else if resp.hovered() {
            hover()
        } else {
            egui::Color32::TRANSPARENT
        };
        let rounding = egui::CornerRadius {
            nw: 6,
            ne: 6,
            sw: 0,
            se: 0,
        };
        ui.painter().rect_filled(rect, rounding, tab_bg);

        if is_active {
            // Bottom underline, inset slightly so it doesn't butt against
            // the content frame below. 2.5 px matches the inline
            // `tab_button` indicator used for Body / Headers / Tests.
            let y = rect.bottom() - 1.5;
            let pad = 10.0;
            ui.painter().line_segment(
                [
                    egui::pos2(rect.left() + pad, y),
                    egui::pos2(rect.right() - pad, y),
                ],
                egui::Stroke::new(3.0_f32, accent()),
            );
        }

        let mut pad_left = rect.left() + 12.0;
        let mid_y = rect.center().y;

        // Pin glyph (before the method) when the tab is pinned — small
        // accent-colored Phosphor pin. Shrinks the method label slot by
        // ~14 px so the rest of the layout just shifts right.
        if is_pinned {
            ui.painter().text(
                egui::pos2(pad_left, mid_y),
                egui::Align2::LEFT_CENTER,
                egui_phosphor::regular::PUSH_PIN_SIMPLE,
                egui::FontId::proportional(11.5),
                accent(),
            );
            pad_left += 14.0;
        }
        paint_method_tag(ui.painter(), egui::pos2(pad_left, mid_y), method);

        let name_x = pad_left + METHOD_SLOT_W;
        let name_color = if is_active {
            text()
        } else if resp.hovered() {
            text().linear_multiply(0.85)
        } else {
            muted()
        };
        let name_font = egui::FontId::new(12.0, egui::FontFamily::Proportional);
        // Reserve space for close button plus the optional amber dot.
        let has_indicator = has_unsaved_changes;
        let right_reserve: f32 = if has_indicator { 40.0 } else { 28.0 };
        let max_w = (rect.right() - right_reserve) - name_x;
        // While renaming, the caller paints an overlay TextEdit at
        // the name slot, so suppress the static name here to avoid
        // double-rendering / ghosting.
        if !is_renaming {
            let display = elide(name, max_w.max(0.0), &name_font, ui);
            ui.painter().text(
                egui::pos2(name_x, mid_y),
                egui::Align2::LEFT_CENTER,
                display,
                name_font,
                name_color,
            );
        }

        // Unsaved indicator: drafts are inherently unsaved; saved
        // requests show it after edits until the user explicitly saves.
        if has_indicator {
            let dot_x = rect.right() - 30.0;
            ui.painter()
                .circle_filled(egui::pos2(dot_x, mid_y), 3.5, warning());
        }
    }

    paint_focus_ring(ui, &resp);
    name_control(&resp, name);

    let close_rect = egui::Rect::from_min_size(
        egui::pos2(rect.right() - 22.0, rect.center().y - 9.0),
        egui::vec2(18.0, 18.0),
    );
    let close_resp = ui.interact(
        close_rect,
        ui.make_persistent_id(format!("tab_close_{}", idx)),
        egui::Sense::click(),
    );
    if ui.is_rect_visible(close_rect) {
        let hovered = close_resp.hovered();
        if hovered {
            ui.painter()
                .rect_filled(close_rect, egui::CornerRadius::same(4), hover());
        }
        let color = if hovered { text() } else { muted() };
        ui.painter().text(
            close_rect.center(),
            egui::Align2::CENTER_CENTER,
            egui_phosphor::regular::X,
            egui::FontId::proportional(12.0),
            color,
        );
    }
    paint_focus_ring(ui, &close_resp);
    name_control(&close_resp, "Close tab");
    let close_resp = close_resp.on_hover_text("Close tab");

    if close_resp.clicked() {
        action = TabAction::Close;
    } else if resp.double_clicked() {
        // Postman / browser convention: double-click the tab to
        // rename the underlying request inline. Single click still
        // activates; the close button + drag-source live on the same
        // Response, so we check double-click first.
        action = TabAction::StartRename;
    } else if resp.clicked() {
        let click_pos = ui.input(|i| i.pointer.interact_pos()).unwrap_or_default();
        if !close_rect.contains(click_pos) {
            action = TabAction::Activate;
        }
    }

    // Hover preview — shows the full name and URL when the pointer
    // lingers on the tab, like Postman's tab tooltip.
    let tip_name = name.to_string();
    let tip_url = url.to_string();
    let tip_is_draft = is_draft;
    let tip_has_unsaved_changes = has_unsaved_changes;
    resp.clone().on_hover_ui(move |ui| {
        ui.set_max_width(360.0);
        ui.label(
            egui::RichText::new(&tip_name)
                .size(13.0)
                .strong()
                .color(text()),
        );
        ui.add_space(4.0);
        if tip_url.is_empty() {
            ui.label(
                egui::RichText::new("(no URL)")
                    .color(muted())
                    .size(11.0)
                    .italics(),
            );
        } else {
            ui.label(egui::RichText::new(&tip_url).color(muted()).size(11.0));
        }
        if tip_is_draft {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let (dot_rect, _) =
                    ui.allocate_exact_size(egui::vec2(9.0, 11.0), egui::Sense::hover());
                ui.painter()
                    .circle_filled(dot_rect.center(), 3.0, warning());
                ui.label(
                    egui::RichText::new("Unsaved draft")
                        .color(warning())
                        .size(11.0)
                        .strong(),
                );
            });
        } else if tip_has_unsaved_changes {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let (dot_rect, _) =
                    ui.allocate_exact_size(egui::vec2(9.0, 11.0), egui::Sense::hover());
                ui.painter()
                    .circle_filled(dot_rect.center(), 3.0, warning());
                ui.label(
                    egui::RichText::new("Unsaved changes")
                        .color(warning())
                        .size(11.0)
                        .strong(),
                );
            });
        }
    });

    resp.context_menu(|ui| {
        if is_draft {
            if ui.button("Save to folder...").clicked() {
                action = TabAction::SaveDraft;
                ui.close();
            }
            ui.separator();
        }
        if ui.button("Duplicate tab").clicked() {
            action = TabAction::Duplicate;
            ui.close();
        }
        let pin_label = if is_pinned { "Unpin tab" } else { "Pin tab" };
        if ui.button(pin_label).clicked() {
            action = TabAction::TogglePin;
            ui.close();
        }
        ui.separator();
        if ui.button("Close").clicked() {
            action = TabAction::Close;
            ui.close();
        }
        if ui.button("Close others").clicked() {
            action = TabAction::CloseOthers;
            ui.close();
        }
        if ui.button("Close all").clicked() {
            action = TabAction::CloseAll;
            ui.close();
        }
        if ui.button("Rename").clicked() {
            action = TabAction::StartRename;
            ui.close();
        }
    });

    (action, rect)
}

/// Paints a collapsing-header chevron (▶ / ▼) using primitive shapes so it
/// stays font-safe. Plug into `egui::CollapsingHeader::icon(...)`.
/// `openness` ∈ [0, 1]: 0 = collapsed (▶ right), 1 = expanded (▼ down).
pub fn paint_folder_chevron(ui: &mut egui::Ui, openness: f32, response: &egui::Response) {
    let rect = response.rect;
    let center = rect.center();
    let r = 4.5;
    // Start with a right-pointing triangle, rotate by 90° × openness.
    let angle = openness * std::f32::consts::FRAC_PI_2;
    let rot = |p: egui::Vec2| -> egui::Vec2 {
        let (s, c) = angle.sin_cos();
        egui::vec2(p.x * c - p.y * s, p.x * s + p.y * c)
    };
    let p0 = center + rot(egui::vec2(-r * 0.6, -r));
    let p1 = center + rot(egui::vec2(-r * 0.6, r));
    let p2 = center + rot(egui::vec2(r, 0.0));
    ui.painter().add(egui::Shape::convex_polygon(
        vec![p0, p1, p2],
        muted(),
        egui::Stroke::NONE,
    ));
}

/// Extension trait that lets any clickable `egui::Response` opt into
/// the pointing-hand cursor with a single short method call, so we
/// don't repeat `.on_hover_cursor(CursorIcon::PointingHand)` dozens
/// of times. Web browsers show the hand cursor on links/buttons by
/// default; egui doesn't — this just restores that expectation.
/// Retained (even though most call sites currently inline
/// `.on_hover_cursor(...)`) so new buttons can opt in with `.hand()`.
#[allow(dead_code)]
pub trait HandCursor {
    fn hand(self) -> Self;
}
#[allow(dead_code)]
impl HandCursor for egui::Response {
    fn hand(self) -> Self {
        self.on_hover_cursor(egui::CursorIcon::PointingHand)
    }
}

/// Compact square icon button using a Phosphor icon glyph.
/// 22×20 clickable area — fits in toolbars alongside pills and filters.
pub fn icon_btn(ui: &mut egui::Ui, icon: &str, hover_text: &str) -> egui::Response {
    let size = egui::vec2(22.0, 20.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    name_control(&resp, hover_text);
    if ui.is_rect_visible(rect) {
        let color = if resp.hovered() { text() } else { muted() };
        if resp.hovered() {
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::same(4), hover());
        }
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            icon,
            egui::FontId::proportional(15.0),
            color,
        );
    }
    paint_focus_ring(ui, &resp);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(hover_text)
}

/// Put a TextEdit's caret after its last character, with nothing selected.
pub fn caret_at_end(ctx: &egui::Context, id: egui::Id, text: &str) {
    if let Some(mut state) = egui::text_edit::TextEditState::load(ctx, id) {
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::one(
                egui::text::CCursor::new(text.chars().count()),
            )));
        state.store(ctx, id);
    }
}

/// Byte range of the http(s) URL covering byte offset `idx`, if any;
/// trailing punctuation from the surrounding JSON or prose is dropped.
pub fn url_at(text: &str, idx: usize) -> Option<std::ops::Range<usize>> {
    if idx >= text.len() || !text.is_char_boundary(idx) {
        return None;
    }
    let is_edge = |c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | '`');
    let start = text[..idx]
        .char_indices()
        .rev()
        .find(|&(_, c)| is_edge(c))
        .map(|(i, c)| i + c.len_utf8())
        .unwrap_or(0);
    let end = text[idx..]
        .char_indices()
        .find(|&(_, c)| is_edge(c))
        .map(|(i, _)| idx + i)
        .unwrap_or(text.len());
    let token = text[start..end].trim_end_matches([',', '.', ';', ')', ']', '}']);
    let end = start + token.len();
    if idx >= end || normalize_link(token).is_none() {
        return None;
    }
    Some(start..end)
}

/// A response-body URL parsed and limited to http/https — the body is
/// server-controlled, so no `file:` or `javascript:`. Undoes JSON `\/`.
pub fn normalize_link(raw: &str) -> Option<String> {
    let url = reqwest::Url::parse(&raw.replace("\\/", "/")).ok()?;
    match url.scheme() {
        "http" | "https" if url.host_str().is_some() => Some(url.to_string()),
        _ => None,
    }
}

/// A link clicked somewhere in the response body this frame.
#[derive(Clone, Default)]
pub struct LinkClick {
    pub url: String,
    pub pos: egui::Pos2,
}

fn link_click_id() -> egui::Id {
    egui::Id::unique("response_link_click")
}

/// Hand a clicked link to the response panel, which owns the action menu.
pub fn emit_link_click(ctx: &egui::Context, url: String, pos: egui::Pos2) {
    ctx.data_mut(|d| d.insert_temp(link_click_id(), LinkClick { url, pos }));
}

pub fn take_link_click(ctx: &egui::Context) -> Option<LinkClick> {
    ctx.data_mut(|d| d.remove_temp::<LinkClick>(link_click_id()))
}

/// Read-only response text whose http(s) URLs are clickable links. Anchored
/// top-left: centring pushed wide lines off the left edge, out of scroll range.
pub fn link_aware_text(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    text_edit: egui::TextEdit<'_>,
    text: &str,
) -> egui::Response {
    let layout = egui::Layout::top_down(egui::Align::Min);
    let output = ui
        .allocate_ui_with_layout(size, layout, |ui| text_edit.min_size(size).show(ui))
        .inner;
    let resp = output.response.response;
    let Some(pointer) = resp.hover_pos() else {
        return resp;
    };
    let cursor = output.galley.cursor_from_pos(pointer - output.galley_pos);
    let char_idx = cursor.index.0;
    let Some(byte_idx) = text.char_indices().nth(char_idx).map(|(i, _)| i) else {
        return resp;
    };
    let Some(range) = url_at(text, byte_idx) else {
        return resp;
    };
    let char_of = |b: usize| text[..b].chars().count();
    let a = output
        .galley
        .pos_from_cursor(egui::text::CCursor::new(char_of(range.start)));
    let b = output
        .galley
        .pos_from_cursor(egui::text::CCursor::new(char_of(range.end)));
    if (a.bottom() - b.bottom()).abs() < 1.0 {
        let y = output.galley_pos.y + a.bottom() - 1.0;
        ui.painter().line_segment(
            [
                egui::pos2(output.galley_pos.x + a.left(), y),
                egui::pos2(output.galley_pos.x + b.left(), y),
            ],
            egui::Stroke::new(1.0_f32, accent()),
        );
    }
    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    if resp.clicked() {
        if let Some(url) = normalize_link(&text[range]) {
            emit_link_click(ui.ctx(), url, pointer);
        }
    }
    resp
}

/// Context-menu row: icon + label, full menu width, hover fill.
pub fn menu_item(ui: &mut egui::Ui, icon: &str, label: &str) -> egui::Response {
    menu_item_impl(ui, icon, label, false)
}

/// Destructive variant — red label and icon, red-tinted hover fill.
pub fn menu_item_danger(ui: &mut egui::Ui, icon: &str, label: &str) -> egui::Response {
    menu_item_impl(ui, icon, label, true)
}

fn menu_item_impl(ui: &mut egui::Ui, icon: &str, label: &str, danger: bool) -> egui::Response {
    let width = ui.available_width().max(160.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 26.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        if resp.hovered() {
            let fill = if danger {
                with_alpha(danger_red(), if is_light() { 22 } else { 36 })
            } else {
                // The theme's tuned hover step — elevated() goes the wrong
                // way (lighter than the popup bg) on the Light theme.
                ui.visuals().widgets.hovered.bg_fill
            };
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::same(4), fill);
        }
        let icon_color = if danger {
            danger_red()
        } else if resp.hovered() {
            text()
        } else {
            muted()
        };
        let label_color = if danger { danger_red() } else { text() };
        ui.painter().text(
            egui::pos2(rect.left() + 10.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            icon,
            egui::FontId::proportional(tokens().fs_body + 1.0),
            icon_color,
        );
        ui.painter().text(
            egui::pos2(rect.left() + 32.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(tokens().fs_body),
            label_color,
        );
    }
    paint_focus_ring(ui, &resp);
    name_control(&resp, label);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// What sits in the slot before a `list_row` label.
pub enum RowLeading<'a> {
    None,
    Icon(&'a str),
    Method(&'a HttpMethod),
}

pub struct ListRow<'a> {
    pub label: &'a str,
    pub leading: RowLeading<'a>,
    /// Caption text, muted, right-aligned.
    pub trailing: Option<&'a str>,
    pub selected: bool,
    /// 14 per tree level.
    pub indent: f32,
}

pub(crate) const ROW_HEIGHT: f32 = 28.0;
pub(crate) const METHOD_SLOT_W: f32 = 52.0;

/// Allocates and paints one row; the caller adds drag, rename or context menu on the Response.
pub fn list_row(ui: &mut egui::Ui, row: ListRow<'_>, sense: egui::Sense) -> egui::Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, ROW_HEIGHT), sense);
    let enabled = ui.is_enabled();
    if ui.is_rect_visible(rect) {
        paint_list_row(ui, rect, &resp, &row, enabled);
    }
    if sense.senses_click() {
        name_control(&resp, row.label);
    }
    if enabled && sense.senses_click() {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

fn paint_list_row(
    ui: &egui::Ui,
    rect: egui::Rect,
    resp: &egui::Response,
    row: &ListRow<'_>,
    enabled: bool,
) {
    let t = tokens();
    let painter = ui.painter();
    let radius = egui::CornerRadius::same(4);
    let fill = if row.selected {
        Some(selection_fill())
    } else if enabled && resp.is_pointer_button_down_on() {
        Some(t.pressed)
    } else if enabled && resp.hovered() {
        Some(t.hover)
    } else {
        None
    };
    if let Some(fill) = fill {
        painter.rect_filled(rect, radius, fill);
    }
    if row.selected {
        let bar = egui::Rect::from_center_size(
            egui::pos2(rect.left() + 1.0, rect.center().y),
            egui::vec2(2.0, 16.0),
        );
        painter.rect_filled(bar, egui::CornerRadius::same(1), t.accent);
    }
    if resp.has_focus() {
        painter.rect_stroke(
            rect.shrink(0.5),
            radius,
            egui::Stroke::new(1.0, t.accent),
            egui::StrokeKind::Middle,
        );
    }

    let mid_y = rect.center().y;
    let mut x = rect.left() + 8.0 + row.indent;
    let icon_color = if enabled { t.muted } else { t.placeholder };
    match row.leading {
        RowLeading::None => {}
        RowLeading::Icon(icon) => {
            painter.text(
                egui::pos2(x + 10.0, mid_y),
                egui::Align2::CENTER_CENTER,
                icon,
                egui::FontId::proportional(16.0),
                icon_color,
            );
            x += 20.0 + 6.0;
        }
        RowLeading::Method(method) => {
            paint_method_tag(painter, egui::pos2(x, mid_y), method);
            x += METHOD_SLOT_W + 6.0;
        }
    }

    let mut label_right = rect.right() - 8.0;
    if let Some(trailing) = row.trailing {
        let galley = painter.layout_no_wrap(
            trailing.to_string(),
            egui::FontId::proportional(t.fs_caption),
            t.muted,
        );
        let pos = egui::pos2(label_right - galley.size().x, mid_y - galley.size().y / 2.0);
        label_right = pos.x - 8.0;
        painter.galley(pos, galley, t.muted);
    }

    let font = egui::FontId::proportional(t.fs_body);
    let label = elide(row.label, label_right - x, &font, ui);
    let label_color = if enabled { t.text } else { t.muted };
    painter.text(
        egui::pos2(x, mid_y),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        label_color,
    );
}

/// Section title in the `section` role; `count` follows in caption size.
pub fn section_header(ui: &mut egui::Ui, title: &str, count: Option<usize>) -> egui::Response {
    let t = tokens();
    if ui.cursor().top() > ui.max_rect().top() + 0.5 {
        ui.add_space(8.0);
    }
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, ROW_HEIGHT), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let galley =
            painter.layout_no_wrap(title.to_string(), font_semibold(t.fs_section), t.muted);
        let title_w = galley.size().x;
        let pos = egui::pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
        painter.galley(pos, galley, t.muted);
        if let Some(n) = count {
            painter.text(
                egui::pos2(rect.left() + title_w + 6.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                n.to_string(),
                egui::FontId::proportional(t.fs_caption),
                t.muted,
            );
        }
    }
    ui.add_space(2.0);
    resp
}

/// `section_header` styling as one RichText, for `CollapsingHeader` labels.
pub fn section_text(title: &str, count: Option<usize>) -> egui::RichText {
    let t = tokens();
    let text = match count {
        Some(n) => format!("{title}  {n}"),
        None => title.to_string(),
    };
    egui::RichText::new(text)
        .font(font_semibold(t.fs_section))
        .color(t.muted)
}

fn method_tag_font() -> egui::FontId {
    method_tag_font_for(current_theme())
}

fn method_tag_font_for(theme: Theme) -> egui::FontId {
    let size = match theme {
        Theme::Postman => 10.0,
        Theme::Dark | Theme::Light => 10.5,
    };
    font_semibold(size)
}

/// Method name in its colour, left-aligned in a fixed slot so names line up.
pub fn method_tag(ui: &mut egui::Ui, method: &HttpMethod) -> egui::Response {
    let height = ui.spacing().interact_size.y;
    let (rect, resp) =
        ui.allocate_exact_size(egui::vec2(METHOD_SLOT_W, height), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        paint_method_tag(ui.painter(), rect.left_center(), method);
    }
    resp
}

/// Paints a method tag whose left edge is centred vertically on `left_center`.
pub fn paint_method_tag(painter: &egui::Painter, left_center: egui::Pos2, method: &HttpMethod) {
    painter.text(
        left_center,
        egui::Align2::LEFT_CENTER,
        method.to_string(),
        method_tag_font(),
        method_color(method),
    );
}

/// Returns true when the action button was clicked.
pub fn empty_state(
    ui: &mut egui::Ui,
    icon: &str,
    title: &str,
    body: &str,
    action: Option<&str>,
) -> bool {
    let t = tokens();
    let width = ui.available_width().min(320.0);
    let mut clicked = false;
    ui.vertical_centered(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(width, 0.0),
            egui::Layout::top_down(egui::Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.add_space(32.0);
                ui.label(
                    egui::RichText::new(icon)
                        .font(egui::FontId::proportional(28.0))
                        .color(t.muted),
                );
                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new(title)
                        .font(font_semibold(14.0))
                        .color(t.text),
                );
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(body)
                            .font(egui::FontId::proportional(t.fs_body))
                            .color(t.muted),
                    )
                    .wrap(),
                );
                if let Some(action) = action {
                    ui.add_space(16.0);
                    clicked = ui
                        .add(primary_button(action).min_size(egui::vec2(0.0, 28.0)))
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked();
                }
                ui.add_space(32.0);
            },
        );
    });
    clicked
}

pub fn folder_matches(folder: &Folder, q: &str) -> bool {
    if q.is_empty() {
        return true;
    }
    if folder.name.to_lowercase().contains(q) {
        return true;
    }
    if folder.requests.iter().any(|r| request_matches(r, q)) {
        return true;
    }
    folder.subfolders.iter().any(|sub| folder_matches(sub, q))
}

pub fn request_matches(r: &crate::model::Request, q: &str) -> bool {
    if q.is_empty() {
        return true;
    }
    r.name.to_lowercase().contains(q)
        || r.url.to_lowercase().contains(q)
        || format!("{}", r.method).to_lowercase().contains(q)
}

pub fn count_matches(folders: &[Folder], q: &str) -> usize {
    let mut n = 0;
    for f in folders {
        for r in &f.requests {
            if request_matches(r, q) {
                n += 1;
            }
        }
        n += count_matches(&f.subfolders, q);
    }
    n
}

/// Render a JSON `Value` as an interactive, collapsible tree. Objects
/// and arrays become expandable nodes; leaves are rendered inline as
/// `key: value` with syntax colors. `filter` (lowercase) hides any
/// subtree that has no matching key/value; an empty filter shows all.
///
/// Right-click any row to copy its dot/bracket path
/// (e.g. `data.items[0].id`) to the clipboard — slots directly into
/// extractors and assertions.
pub fn render_json_tree(
    ui: &mut egui::Ui,
    id: egui::Id,
    key: &str,
    value: &Value,
    filter: &str,
    depth: usize,
) {
    render_json_tree_inner(ui, id, key, value, filter, depth, "");
}

fn render_json_tree_inner(
    ui: &mut egui::Ui,
    id: egui::Id,
    key: &str,
    value: &Value,
    filter: &str,
    depth: usize,
    parent_path: &str,
) {
    if !filter.is_empty() && !subtree_matches(key, value, filter) {
        return;
    }

    let current_path = compose_json_path(parent_path, key);

    match value {
        Value::Object(map) => {
            let summary = format!(
                "{{...}} ({} key{})",
                map.len(),
                if map.len() == 1 { "" } else { "s" }
            );
            json_header_with_menu(ui, id, key, &summary, depth, &current_path, |ui| {
                for (k, v) in map {
                    render_json_tree_inner(ui, id.with(k), k, v, filter, depth + 1, &current_path);
                }
            });
        }
        Value::Array(items) => {
            let summary = format!(
                "[...] ({} item{})",
                items.len(),
                if items.len() == 1 { "" } else { "s" }
            );
            json_header_with_menu(ui, id, key, &summary, depth, &current_path, |ui| {
                for (i, v) in items.iter().enumerate() {
                    let sub_key = format!("[{}]", i);
                    render_json_tree_inner(
                        ui,
                        id.with(i),
                        &sub_key,
                        v,
                        filter,
                        depth + 1,
                        &current_path,
                    );
                }
            });
        }
        _ => {
            // Allocate a clickable row so we can attach a right-click
            // context menu to the leaf.
            let row_h = 18.0;
            let (rect, resp) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), row_h),
                egui::Sense::click(),
            );
            if ui.is_rect_visible(rect) {
                if resp.hovered() {
                    ui.painter()
                        .rect_filled(rect, egui::CornerRadius::same(3), elevated());
                }
                // CollapsingHeader puts a sibling header's text one indent in; the body indent nests levels.
                let mut x = rect.left() + ui.spacing().indent;
                let y = rect.center().y;
                let font = egui::FontId::monospace(12.5);
                if !key.is_empty() {
                    let key_text = format!("{}:", key);
                    let key_galley = ui.painter().layout_no_wrap(
                        key_text.clone(),
                        font.clone(),
                        tokens().accent_text,
                    );
                    ui.painter().galley(
                        egui::pos2(x, y - key_galley.size().y / 2.0),
                        key_galley.clone(),
                        tokens().accent_text,
                    );
                    x += key_galley.size().x + 6.0;
                }
                let (color, text) = json_leaf_style(value);
                let galley = ui.painter().layout_no_wrap(text, font, color);
                let value_rect = egui::Rect::from_min_size(
                    egui::pos2(x, y - galley.size().y / 2.0),
                    galley.size(),
                );
                ui.painter().galley(value_rect.min, galley, color);
                let link = match value {
                    Value::String(s) => normalize_link(s),
                    _ => None,
                };
                if let Some(url) = link {
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        ui.painter().line_segment(
                            [value_rect.left_bottom(), value_rect.right_bottom()],
                            egui::Stroke::new(1.0_f32, accent()),
                        );
                    }
                    if resp.clicked() {
                        let pos = resp
                            .interact_pointer_pos()
                            .unwrap_or(value_rect.left_bottom());
                        emit_link_click(ui.ctx(), url, pos);
                    }
                }
            }
            attach_path_menu(&resp, &current_path);
        }
    }
}

/// "data" + "items" → "data.items"; "data.items" + "[0]" → "data.items[0]";
/// empty parent + key "data" → "data"; empty key (root) → "".
fn compose_json_path(parent: &str, key: &str) -> String {
    if key.is_empty() {
        return parent.to_string();
    }
    if parent.is_empty() {
        // Top-level array index "[0]" stays "[0]"; top-level object key "data" stays "data".
        return key.to_string();
    }
    if key.starts_with('[') {
        format!("{}{}", parent, key)
    } else {
        format!("{}.{}", parent, key)
    }
}

/// Same as the original `json_header` but the entire header response
/// gets a right-click menu offering "Copy path".
fn json_header_with_menu(
    ui: &mut egui::Ui,
    id: egui::Id,
    key: &str,
    summary: &str,
    depth: usize,
    path: &str,
    body: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        // Collapse vertical item spacing for nested rows so lines sit
        // snugly on top of each other, like a proper tree. Leaves the
        // outer panel's spacing alone.
        ui.spacing_mut().item_spacing.y = 1.0;
        let header_text = if key.is_empty() {
            summary.to_string()
        } else {
            format!("{} {}", key, summary)
        };
        let head = egui::CollapsingHeader::new(
            egui::RichText::new(header_text)
                .color(if key.is_empty() { muted() } else { text() })
                .font(egui::FontId::monospace(12.5)),
        )
        .id_salt(id)
        .default_open(depth < 2)
        .icon(paint_folder_chevron);
        let resp = head.show(ui, body);
        attach_path_menu(&resp.header_response, path);
    });
}

/// Attach a right-click "Copy path" menu to any clickable Response.
/// Empty paths (root) show the option as disabled to avoid copying
/// "" silently.
fn attach_path_menu(resp: &egui::Response, path: &str) {
    let path = path.to_string();
    let label = if path.is_empty() {
        "Copy path (root)".to_string()
    } else {
        format!("Copy path  ·  {}", short_path(&path))
    };
    resp.context_menu(|ui| {
        if ui.button(&label).clicked() {
            ui.ctx().copy_text(path.clone());
            ui.close();
        }
    });
}

fn short_path(p: &str) -> String {
    const MAX: usize = 48;
    if p.len() <= MAX {
        p.to_string()
    } else {
        // Byte offset `len - (MAX - 1)` can land inside a multibyte
        // char (CJK/emoji keys) — walk forward to the next boundary
        // so the slice can't panic.
        let mut cut = p.len() - (MAX - 1);
        while !p.is_char_boundary(cut) {
            cut += 1;
        }
        format!("…{}", &p[cut..])
    }
}

// Original `json_header` is superseded by `json_header_with_menu`,
// which adds the right-click "Copy path" menu. Removed to avoid
// dead-code drift; restore from git history if needed.
#[allow(dead_code)]
fn json_header(
    ui: &mut egui::Ui,
    id: egui::Id,
    key: &str,
    summary: &str,
    depth: usize,
    body: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        ui.add_space(16.0 * depth as f32);
        let header_text = if key.is_empty() {
            summary.to_string()
        } else {
            format!("{}  {}", key, summary)
        };
        let head = egui::CollapsingHeader::new(
            egui::RichText::new(header_text)
                .color(if key.is_empty() { muted() } else { text() })
                .font(egui::FontId::monospace(12.5)),
        )
        .id_salt(id)
        .default_open(depth < 2)
        .icon(paint_folder_chevron);
        head.show(ui, body);
    });
}

fn json_leaf_style(v: &Value) -> (egui::Color32, String) {
    // Each colour keeps at least 4.5:1 on its theme's panel.
    let (string, number, boolean) = match current_theme() {
        Theme::Dark => (
            egui::Color32::from_rgb(230, 219, 116),
            egui::Color32::from_rgb(174, 129, 255),
            egui::Color32::from_rgb(249, 65, 127),
        ),
        Theme::Light | Theme::Postman => (
            egui::Color32::from_rgb(10, 48, 105),
            egui::Color32::from_rgb(149, 56, 0),
            egui::Color32::from_rgb(207, 34, 46),
        ),
    };
    match v {
        Value::String(s) => (string, format!("\"{}\"", s)),
        Value::Number(n) => (number, n.to_string()),
        Value::Bool(b) => (boolean, b.to_string()),
        Value::Null => (muted(), "null".to_string()),
        _ => (text(), v.to_string()),
    }
}

fn subtree_matches(key: &str, value: &Value, filter: &str) -> bool {
    if filter.is_empty() {
        return true;
    }
    if key.to_lowercase().contains(filter) {
        return true;
    }
    match value {
        Value::Object(map) => map.iter().any(|(k, v)| subtree_matches(k, v, filter)),
        Value::Array(items) => items.iter().any(|v| subtree_matches("", v, filter)),
        Value::String(s) => s.to_lowercase().contains(filter),
        Value::Number(n) => n.to_string().contains(filter),
        Value::Bool(b) => b.to_string().contains(filter),
        Value::Null => "null".contains(filter),
    }
}

/// Gantt-style phase breakdown for the response-time hover popover,
/// similar to Postman. We only measure three phases honestly from
/// reqwest (Prepare / Waiting-TTFB / Download); finer phases like DNS
/// lookup and TCP handshake are rolled into Waiting because the high-
/// level client doesn't expose them.
pub fn render_time_breakdown(
    ui: &mut egui::Ui,
    prepare_ms: u64,
    waiting_ms: u64,
    download_ms: u64,
    total_ms: u64,
) {
    ui.set_min_width(320.0);

    // Title + total.
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Response Time")
                .strong()
                .color(text())
                .size(13.0),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(format!("{} ms", total_ms))
                    .strong()
                    .color(text())
                    .size(13.0),
            );
        });
    });
    ui.add_space(6.0);

    let scale = total_ms.max(1) as f32;
    let row = |ui: &mut egui::Ui, label: &str, start_ms: u64, dur_ms: u64, color: egui::Color32| {
        let row_h = 18.0;
        let bar_total_w: f32 = 140.0;
        ui.horizontal(|ui| {
            ui.add_sized(
                egui::vec2(130.0, row_h),
                egui::Label::new(egui::RichText::new(label).color(muted()).size(12.0)),
            );
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(bar_total_w, row_h), egui::Sense::hover());
            let offset = (start_ms as f32 / scale) * bar_total_w;
            let width = ((dur_ms as f32 / scale) * bar_total_w).max(2.0);
            let bar = egui::Rect::from_min_size(
                egui::pos2(rect.left() + offset, rect.center().y - 4.0),
                egui::vec2(width, 8.0),
            );
            ui.painter()
                .rect_filled(bar, egui::CornerRadius::same(2), color);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{} ms", dur_ms))
                        .color(muted())
                        .size(12.0),
                );
            });
        });
    };

    // Phase start offsets in ms (cumulative).
    let prepare_start = 0;
    let waiting_start = prepare_ms;
    let download_start = prepare_ms + waiting_ms;

    row(ui, "Prepare", prepare_start, prepare_ms, muted());
    row(ui, "Waiting (TTFB)", waiting_start, waiting_ms, accent());
    row(ui, "Download", download_start, download_ms, success_green());

    ui.add_space(2.0);
    ui.separator();
    ui.add_space(2.0);
    ui.label(
        egui::RichText::new(
            "DNS / TCP / TLS phases are rolled into Waiting; reqwest's \
             high-level client doesn't expose them individually.",
        )
        .size(10.5)
        .color(muted()),
    );
}

/// Human-readable byte size — B / KB / MB. Single-decimal precision.
pub fn format_bytes(n: usize) -> String {
    if n < 1024 {
        format!("{} B", n)
    } else if n < 1024 * 1024 {
        format!("{:.1} KB", n as f64 / 1024.0)
    } else {
        format!("{:.1} MB", n as f64 / (1024.0 * 1024.0))
    }
}

/// Draws the Postman-style size-breakdown tooltip: Response Size on top,
/// Request Size below, each with Headers + Body rows. Meant to be
/// handed to `Response::on_hover_ui`.
pub fn render_size_breakdown(
    ui: &mut egui::Ui,
    response_headers_bytes: usize,
    response_body_bytes: usize,
    request_headers_bytes: usize,
    request_body_bytes: usize,
) {
    ui.set_min_width(240.0);
    let section = |ui: &mut egui::Ui,
                   title: &str,
                   total: usize,
                   headers: usize,
                   body: usize,
                   icon: &str,
                   accent: egui::Color32| {
        // Section header — colored badge + title + total.
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
            ui.painter().rect_filled(
                rect,
                egui::CornerRadius::same(4),
                accent.linear_multiply(0.25),
            );
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                icon,
                egui::FontId::proportional(12.0),
                accent,
            );
            ui.label(egui::RichText::new(title).strong().color(text()).size(13.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format_bytes(total))
                        .strong()
                        .color(text())
                        .size(13.0),
                );
            });
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.add_space(22.0);
            ui.label(egui::RichText::new("Headers").color(muted()).size(12.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format_bytes(headers))
                        .color(muted())
                        .size(12.0),
                );
            });
        });
        ui.horizontal(|ui| {
            ui.add_space(22.0);
            ui.label(egui::RichText::new("Body").color(muted()).size(12.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format_bytes(body))
                        .color(muted())
                        .size(12.0),
                );
            });
        });
    };

    let resp_total = response_headers_bytes + response_body_bytes;
    let req_total = request_headers_bytes + request_body_bytes;
    // Arrow-down for Response (inbound), arrow-up for Request (outbound).
    section(
        ui,
        "Response Size",
        resp_total,
        response_headers_bytes,
        response_body_bytes,
        egui_phosphor::regular::ARROW_DOWN,
        tokens().accent_text,
    );
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(6.0);
    section(
        ui,
        "Request Size",
        req_total,
        request_headers_bytes,
        request_body_bytes,
        egui_phosphor::regular::ARROW_UP,
        warning(),
    );
}

pub fn short_name_from_url(url: &str) -> String {
    let stripped = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    let cutoff = stripped.find('?').unwrap_or(stripped.len());
    stripped[..cutoff].trim_end_matches('/').to_string()
}

#[allow(dead_code)]
pub fn sanitize_filename(name: &str) -> Option<String> {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('_').to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

/// Mask a secret token for display.
pub fn mask_token(token: &str) -> String {
    mask_secret_value(token)
}

#[cfg(test)]
mod tests {
    use super::{kv_preview_target, normalize_link, reorder_move, short_path, url_at};
    use crate::model::{HttpMethod, Theme};
    use crate::theme::{elevated, text, with_alpha};

    #[test]
    fn icon_controls_get_a_button_role_and_a_readable_name() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut nodes = vec![];
        for _ in 0..2 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                super::icon_btn(ui, egui_phosphor::regular::COPY, "Copy response");
                let glyph = ui.add(egui::Button::new(egui_phosphor::regular::X));
                super::name_control(&glyph, "Remove row");
            });
            out.textures_delta.clear();
            nodes = out.platform_output.accesskit_update.unwrap().nodes;
        }
        for label in ["Copy response", "Remove row"] {
            assert!(
                nodes
                    .iter()
                    .any(|(_, n)| n.label() == Some(label) && n.role() == egui::Role::Button),
                "no button named {label:?}"
            );
        }
    }

    #[test]
    fn focused_icon_button_paints_a_focus_ring() {
        let ctx = egui::Context::default();
        let id = std::cell::Cell::new(None);
        let mut shapes = vec![];
        for _ in 0..3 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                let resp = super::icon_btn(ui, egui_phosphor::regular::COPY, "Copy");
                if id.get().is_none() {
                    resp.request_focus();
                }
                id.set(Some(resp.id));
            });
            out.textures_delta.clear();
            shapes = out.shapes;
        }
        let accent = crate::theme::accent();
        assert!(shapes.iter().any(|s| matches!(
            &s.shape,
            egui::Shape::Rect(r) if r.stroke.color == accent && r.stroke.width > 0.0
        )));
    }

    #[test]
    fn kv_preview_target_counts_rows_above_pointer() {
        // Centres of the other rows while one is lifted out.
        let centers = [100.0, 140.0, 180.0];
        assert_eq!(kv_preview_target(&centers, 50.0), 0);
        assert_eq!(kv_preview_target(&centers, 120.0), 1);
        assert_eq!(kv_preview_target(&centers, 175.0), 2);
        assert_eq!(kv_preview_target(&centers, 400.0), 3);
    }

    fn kv_frame(
        ctx: &egui::Context,
        rows: &mut Vec<crate::model::KvRow>,
        t: f64,
        events: Vec<egui::Event>,
    ) -> (bool, Vec<egui::epaint::ClippedShape>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 600.0),
            )),
            time: Some(t),
            predicted_dt: 1.0 / 60.0,
            events,
            ..Default::default()
        };
        let mut changed = false;
        let mut out = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                changed = super::render_kv_table(ui, "Params", rows, true, false);
            });
        });
        out.textures_delta.clear();
        (changed, out.shapes)
    }

    #[test]
    fn kv_table_stays_inside_its_width() {
        for show_description in [false, true] {
            for width in [600.0, 1000.0] {
                let ctx = egui::Context::default();
                // The theme's item spacing, which every cell in a row pays.
                ctx.global_style_mut(|s| s.spacing.item_spacing = egui::vec2(8.0, 8.0));
                let mut rows = vec![crate::model::KvRow::new("k1", "v1")];
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1600.0, 600.0),
                    )),
                    ..Default::default()
                };
                let mut overflow = 0.0;
                let mut out = ctx.run_ui(input, |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        ui.allocate_ui(egui::vec2(width, 500.0), |ui| {
                            let right = ui.max_rect().right();
                            super::render_kv_table(
                                ui,
                                "Params",
                                &mut rows,
                                show_description,
                                false,
                            );
                            overflow = ui.min_rect().right() - right;
                        });
                    });
                });
                out.textures_delta.clear();
                assert!(
                    overflow <= 0.0,
                    "description {show_description}, width {width}: {overflow}px past the right edge"
                );
            }
        }
    }

    fn handle_positions(shapes: &[egui::epaint::ClippedShape]) -> Vec<egui::Pos2> {
        let mut out: Vec<egui::Pos2> = shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t)
                    if t.galley.job.text == egui_phosphor::regular::DOTS_SIX_VERTICAL =>
                {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .collect();
        out.sort_by(|a, b| a.y.total_cmp(&b.y));
        out
    }

    #[test]
    fn kv_drag_end_to_end_moves_row_and_animates() {
        // Real pointer events through render_kv_table: press a's handle,
        // drag below c, release. Pure egui — same path on macOS and Linux.
        let ctx = egui::Context::default();
        let mk = |k: &str| crate::model::KvRow {
            enabled: true,
            key: k.to_string(),
            value: format!("{}-v", k),
            description: String::new(),
            secret: false,
            secret_ref: String::new(),
        };
        let mut rows = vec![mk("a"), mk("b"), mk("c")];
        let mut t = 0.0;
        kv_frame(&ctx, &mut rows, t, vec![]);
        let (_, shapes) = kv_frame(&ctx, &mut rows, t, vec![]);
        let handles = handle_positions(&shapes);
        assert_eq!(handles.len(), 3, "one handle per real row");
        let (start, end_y) = (handles[0], handles[2].y + 30.0);

        let press = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        t += 0.016;
        kv_frame(
            &ctx,
            &mut rows,
            t,
            vec![egui::Event::PointerMoved(start), press(start, true)],
        );
        let mut y = start.y;
        let mut gap_seen = false;
        while y < end_y {
            y += 8.0;
            t += 0.016;
            let (_, shapes) = kv_frame(
                &ctx,
                &mut rows,
                t,
                vec![egui::Event::PointerMoved(egui::pos2(start.x, y))],
            );
            // While lifted, row "a" isn't in the table; its key text exists
            // only on the floating card, which must sit at the pointer.
            let card_at_pointer = shapes.iter().any(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.job.text == "a" => {
                    (t.pos.y + t.galley.size().y / 2.0 - y).abs() < 12.0
                }
                _ => false,
            });
            gap_seen |= card_at_pointer && y > start.y + 20.0;
        }
        assert!(gap_seen, "floating card should follow the pointer");
        // Let the gap animation settle, then release.
        for _ in 0..12 {
            t += 0.016;
            kv_frame(&ctx, &mut rows, t, vec![]);
        }
        t += 0.016;
        let (changed, _) = kv_frame(
            &ctx,
            &mut rows,
            t,
            vec![press(egui::pos2(start.x, y), false)],
        );
        assert!(changed);
        let keys: Vec<&str> = rows.iter().map(|r| r.key.as_str()).collect();
        assert_eq!(keys, vec!["b", "c", "a", ""]);
    }

    #[test]
    fn kv_drag_to_bottom_keeps_blank_row_last() {
        // a, b, c, <blank>: drag a below c — target 2 of 3 real rows.
        let mut rows = vec!["a", "b", "c", ""];
        let t = kv_preview_target(&[100.0, 140.0], 500.0).min(rows.len() - 2);
        reorder_move(&mut rows, 0, t);
        assert_eq!(rows, vec!["b", "c", "a", ""]);
    }

    #[test]
    fn kv_header_labels_start_at_the_first_row_text() {
        // The callers' shapes: Params/Headers, Fields/Cookies, and the untitled env table.
        for (title, show_description) in [("Params", true), ("Cookies", false), ("", false)] {
            // Ghost row only, then an enabled and a disabled first row.
            for first in [None, Some(true), Some(false)] {
                let ctx = egui::Context::default();
                let mut rows: Vec<crate::model::KvRow> = first
                    .map(|enabled| crate::model::KvRow {
                        enabled,
                        description: "d1".into(),
                        ..crate::model::KvRow::new("k1", "v1")
                    })
                    .into_iter()
                    .collect();
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(900.0, 600.0),
                    )),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        super::render_kv_table(ui, title, &mut rows, show_description, false);
                    });
                });
                out.textures_delta.clear();
                let lefts = |s: &str| -> Vec<f32> {
                    out.shapes
                        .iter()
                        .filter_map(|c| match &c.shape {
                            egui::Shape::Text(t) if t.galley.job.text == s => {
                                Some(t.pos.x + t.galley.rect.left())
                            }
                            _ => None,
                        })
                        .collect()
                };
                let mut columns = vec![("Key", "k1"), ("Value", "v1")];
                if show_description {
                    columns.push(("Description", "d1"));
                }
                for (header, cell) in columns {
                    let header_lefts = lefts(header);
                    // With no rows the ghost row's hint repeats the header text.
                    let row_left = if first.is_some() {
                        lefts(cell)[0]
                    } else {
                        header_lefts[1]
                    };
                    assert!(
                        (header_lefts[0] - row_left).abs() <= 1.0,
                        "{title:?} {first:?} {header}: header {} vs row {row_left}",
                        header_lefts[0]
                    );
                }
            }
        }
    }

    #[test]
    fn url_at_finds_a_json_string_url() {
        let text = r#"{"url": "https://api.example.com/v1/items?page=2", "n": 1}"#;
        let idx = text.find("example").unwrap();
        let range = url_at(text, idx).unwrap();
        assert_eq!(&text[range], "https://api.example.com/v1/items?page=2");
        assert!(url_at(text, text.find("\"n\"").unwrap()).is_none());
    }

    #[test]
    fn url_at_drops_trailing_punctuation() {
        let text = "see https://example.com/docs.";
        let range = url_at(text, text.find("example").unwrap()).unwrap();
        assert_eq!(&text[range], "https://example.com/docs");
    }

    #[test]
    fn normalize_link_only_allows_http_and_unescapes_json() {
        assert_eq!(
            normalize_link(r"https:\/\/example.com\/a").as_deref(),
            Some("https://example.com/a")
        );
        assert!(normalize_link("javascript:alert(1)").is_none());
        assert!(normalize_link("file:///etc/passwd").is_none());
        assert!(normalize_link("not a url").is_none());
    }

    #[test]
    fn short_path_leaves_short_paths_alone() {
        assert_eq!(short_path("data.items[0].name"), "data.items[0].name");
    }

    #[test]
    fn short_path_truncates_multibyte_on_char_boundary() {
        // 61 bytes; the naive cut at len-47 = 14 lands mid-char
        // ('字' is 3 bytes, boundaries at 1, 4, 7, …).
        let p = format!("x{}", "字".repeat(20));
        assert!(p.len() > 48);
        let s = short_path(&p);
        assert!(s.starts_with('…'));
        // Suffix after the ellipsis is a real tail of the original.
        assert!(p.ends_with(&s['…'.len_utf8()..]));
        assert!(s.len() <= '…'.len_utf8() + 47);
    }

    fn widget_frame(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        add: impl FnMut(&mut egui::Ui),
    ) -> Vec<egui::epaint::ClippedShape> {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 400.0),
            )),
            events,
            ..Default::default()
        };
        let mut add = add;
        let mut out = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| add(ui));
        });
        out.textures_delta.clear();
        out.shapes
    }

    fn text_shape<'a>(
        shapes: &'a [egui::epaint::ClippedShape],
        text: &str,
    ) -> Option<&'a egui::epaint::TextShape> {
        shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.job.text == text => Some(t),
            _ => None,
        })
    }

    fn row<'a>(label: &'a str, method: &'a HttpMethod, selected: bool) -> super::ListRow<'a> {
        super::ListRow {
            label,
            leading: super::RowLeading::Method(method),
            trailing: Some("12 ms"),
            selected,
            indent: 14.0,
        }
    }

    #[test]
    fn list_row_has_fixed_height_and_lines_up_method_and_label() {
        let ctx = egui::Context::default();
        let mut rects = Vec::new();
        let shapes = widget_frame(&ctx, vec![], |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let get = HttpMethod::GET;
            let options = HttpMethod::OPTIONS;
            rects.push(super::list_row(ui, row("Users", &get, false), egui::Sense::click()).rect);
            rects.push(
                super::list_row(ui, row("Health", &options, false), egui::Sense::click()).rect,
            );
        });
        assert_eq!(rects[0].height(), super::ROW_HEIGHT);
        assert_eq!(rects[1].top(), rects[0].bottom());
        let get = text_shape(&shapes, "GET").expect("GET tag");
        let options = text_shape(&shapes, "OPTIONS").expect("OPTIONS tag");
        assert_eq!(get.pos.x, options.pos.x);
        assert_eq!(get.pos.x, rects[0].left() + 8.0 + 14.0);
        let users = text_shape(&shapes, "Users").expect("label");
        let health = text_shape(&shapes, "Health").expect("label");
        assert_eq!(users.pos.x, get.pos.x + super::METHOD_SLOT_W + 6.0);
        assert_eq!(users.pos.x, health.pos.x);
        let trailing = text_shape(&shapes, "12 ms").expect("trailing");
        let right = trailing.pos.x + trailing.galley.size().x;
        assert!((right - (rects[0].right() - 8.0)).abs() < 0.5);
    }

    #[test]
    fn list_row_elides_long_label_before_trailing() {
        let ctx = egui::Context::default();
        let long = "a very long request name ".repeat(10);
        let shapes = widget_frame(&ctx, vec![], |ui| {
            let get = HttpMethod::GET;
            super::list_row(ui, row(&long, &get, false), egui::Sense::click());
        });
        let label = shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.job.text.ends_with('…') => Some(t),
                _ => None,
            })
            .expect("elided label");
        let trailing = text_shape(&shapes, "12 ms").expect("trailing");
        assert!(label.pos.x + label.galley.size().x <= trailing.pos.x - 8.0 + 0.5);
    }

    #[test]
    fn selected_row_paints_the_accent_bar() {
        let ctx = egui::Context::default();
        let mut rect = egui::Rect::NOTHING;
        let shapes = widget_frame(&ctx, vec![], |ui| {
            let get = HttpMethod::GET;
            rect = super::list_row(ui, row("Users", &get, true), egui::Sense::click()).rect;
        });
        let bar = shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Rect(r) if r.rect.width() == 2.0 => Some(r.rect),
            _ => None,
        });
        let bar = bar.expect("selection bar");
        assert_eq!(bar.left(), rect.left());
        assert_eq!(bar.height(), 16.0);
        assert_eq!(bar.center().y, rect.center().y);
    }

    #[test]
    fn section_header_is_a_full_row_with_count() {
        let ctx = egui::Context::default();
        let mut rects = Vec::new();
        let shapes = widget_frame(&ctx, vec![], |ui| {
            rects.push(super::section_header(ui, "Collections", Some(3)).rect);
            rects.push(super::section_header(ui, "History", None).rect);
        });
        assert_eq!(rects[0].height(), super::ROW_HEIGHT);
        assert!(rects[1].top() - rects[0].bottom() >= 8.0 + 2.0);
        let title = text_shape(&shapes, "Collections").expect("title");
        let count = text_shape(&shapes, "3").expect("count");
        assert!(count.pos.x >= title.pos.x + title.galley.size().x + 6.0 - 0.5);
    }

    #[test]
    fn method_tag_allocates_its_slot() {
        let ctx = egui::Context::default();
        let mut rect = egui::Rect::NOTHING;
        let shapes = widget_frame(&ctx, vec![], |ui| {
            rect = super::method_tag(ui, &HttpMethod::DELETE).rect;
        });
        assert_eq!(rect.width(), super::METHOD_SLOT_W);
        let tag = text_shape(&shapes, "DELETE").expect("tag");
        assert_eq!(tag.pos.x, rect.left());
    }

    #[test]
    fn empty_state_reports_action_click() {
        let ctx = egui::Context::default();
        let mut clicked = false;
        let mut frame = |events| {
            let mut hit = false;
            let shapes = widget_frame(&ctx, events, |ui| {
                hit = super::empty_state(
                    ui,
                    egui_phosphor::regular::GLOBE_SIMPLE,
                    "No environments yet",
                    "An environment holds variables such as a base URL.",
                    Some("New environment"),
                );
            });
            clicked |= hit;
            shapes
        };
        let shapes = frame(vec![]);
        let label = text_shape(&shapes, "New environment").expect("action button");
        let pos = label.visual_bounding_rect().center();
        let press = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(pos)]);
        frame(vec![press(true)]);
        frame(vec![press(false)]);
        assert!(clicked);
        let title = text_shape(&shapes, "No environments yet").expect("title");
        let c = title.visual_bounding_rect().center().x;
        assert!((c - 200.0).abs() < 1.0);
    }

    fn install_semibold(ctx: &egui::Context) {
        let mut fonts = egui::FontDefinitions::default();
        let tweak = egui::FontTweak {
            coords: egui::epaint::text::VariationCoords::new([(b"wght", 600.0)]),
            ..Default::default()
        };
        fonts.font_data.insert(
            "Inter SemiBold".to_owned(),
            std::sync::Arc::new(
                egui::FontData::from_static(include_bytes!("../assets/InterVariable.ttf"))
                    .tweak(tweak),
            ),
        );
        fonts.families.insert(
            egui::FontFamily::Name("semibold".into()),
            vec!["Inter SemiBold".to_owned()],
        );
        ctx.set_fonts(fonts);
    }

    /// Left and right edges of the pixels a text shape actually draws.
    fn ink_x(ctx: &egui::Context, shape: egui::Shape) -> (f32, f32) {
        let clipped = egui::epaint::ClippedShape::new(egui::Rect::EVERYTHING, shape);
        ctx.tessellate(vec![clipped], 1.0)
            .iter()
            .filter_map(|p| match &p.primitive {
                egui::epaint::Primitive::Mesh(m) => Some(m),
                _ => None,
            })
            .flat_map(|m| m.vertices.iter().map(|v| v.pos.x))
            .fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)))
    }

    #[test]
    fn method_tags_fit_their_slot_on_every_theme() {
        let ctx = egui::Context::default();
        install_semibold(&ctx);
        let mut shapes = Vec::new();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            for theme in [Theme::Dark, Theme::Light, Theme::Postman] {
                for method in HttpMethod::ALL {
                    let galley = ui.painter().layout_no_wrap(
                        method.to_string(),
                        super::method_tag_font_for(theme),
                        egui::Color32::WHITE,
                    );
                    shapes.push((theme, method, galley));
                }
            }
        });
        out.textures_delta.clear();
        for (theme, method, galley) in shapes {
            let shape = egui::Shape::galley(egui::Pos2::ZERO, galley, egui::Color32::WHITE);
            let (_, right) = ink_x(&ctx, shape);
            assert!(
                right <= super::METHOD_SLOT_W - 3.0,
                "{theme:?} {method}: {right}px of ink in a {}px slot",
                super::METHOD_SLOT_W
            );
        }
    }

    #[test]
    fn tab_name_starts_after_the_method_tag() {
        let ctx = egui::Context::default();
        install_semibold(&ctx);
        let shapes = widget_frame(&ctx, vec![], |ui| {
            super::render_single_tab(
                ui,
                0,
                &HttpMethod::OPTIONS,
                "Health",
                "",
                false,
                false,
                false,
                false,
                false,
            );
        });
        let ink = |s: &str| {
            let t = text_shape(&shapes, s).expect(s);
            ink_x(&ctx, egui::Shape::Text(t.clone()))
        };
        let (_, tag_right) = ink("OPTIONS");
        let (name_left, _) = ink("Health");
        assert!(
            name_left - tag_right >= 3.0,
            "tag ink ends at {tag_right}, name starts at {name_left}"
        );
    }

    #[test]
    fn kv_drag_card_lines_up_with_its_row() {
        let ctx = egui::Context::default();
        let mk = |k: &str| crate::model::KvRow::new(k, format!("{k}-v"));
        let mut rows = vec![mk("a"), mk("b"), mk("c")];
        let mut t = 0.0;
        kv_frame(&ctx, &mut rows, t, vec![]);
        let (_, shapes) = kv_frame(&ctx, &mut rows, t, vec![]);
        let handles = handle_positions(&shapes);
        let text_left = |shapes: &[egui::epaint::ClippedShape], s: &str| {
            let t = text_shape(shapes, s).expect(s);
            t.pos.x + t.galley.rect.left()
        };

        // Hovering row b paints its full row rect.
        t += 0.016;
        let (_, shapes) = kv_frame(
            &ctx,
            &mut rows,
            t,
            vec![egui::Event::PointerMoved(handles[1])],
        );
        let hover_fill = with_alpha(text(), 8);
        let row = shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Rect(r) if r.fill == hover_fill => Some(r.rect),
                _ => None,
            })
            .expect("hovered row fill");
        let (row_key, row_value) = (text_left(&shapes, "b"), text_left(&shapes, "b-v"));

        let press = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let start = handles[0];
        t += 0.016;
        kv_frame(
            &ctx,
            &mut rows,
            t,
            vec![egui::Event::PointerMoved(start), press(start, true)],
        );
        let mut shapes = Vec::new();
        for step in 1..=4 {
            t += 0.016;
            let pos = start + egui::vec2(0.0, 8.0 * step as f32);
            shapes = kv_frame(&ctx, &mut rows, t, vec![egui::Event::PointerMoved(pos)]).1;
        }
        let card = shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Rect(r) if r.fill == elevated() => Some(r.rect),
                _ => None,
            })
            .expect("drag card");
        assert!(
            (card.left() - row.left()).abs() <= 0.5,
            "{card:?} vs {row:?}"
        );
        assert!(
            (card.right() - row.right()).abs() <= 0.5,
            "{card:?} vs {row:?}"
        );
        assert!((card.height() - row.height()).abs() <= 0.5);
        let card_key = text_left(&shapes, "a");
        let card_value = text_left(&shapes, "a-v");
        assert!(
            (card_key - row_key).abs() <= 0.5,
            "key {card_key} vs {row_key}"
        );
        assert!(
            (card_value - row_value).abs() <= 0.5,
            "value {card_value} vs {row_value}"
        );
    }

    #[test]
    fn json_tree_siblings_line_up() {
        let ctx = egui::Context::default();
        let value = serde_json::json!({"a": {"b": {"x": 1}, "f": 3}, "h": 1});
        let mut shapes = Vec::new();
        for _ in 0..2 {
            shapes = widget_frame(&ctx, vec![], |ui| {
                super::render_json_tree(ui, egui::Id::unique("tree"), "", &value, "", 0);
            });
        }
        let left = |s: &str| text_shape(&shapes, s).expect(s).pos.x;
        for (header, leaf) in [("a {...} (2 keys)", "h:"), ("b {...} (1 key)", "f:")] {
            assert!(
                (left(header) - left(leaf)).abs() <= 0.5,
                "{header} at {} vs {leaf} at {}",
                left(header),
                left(leaf)
            );
        }
    }

    fn request(url: &str, token: &str) -> crate::model::Request {
        crate::model::Request {
            id: "r".to_string(),
            name: "r".to_string(),
            description: String::new(),
            method: HttpMethod::GET,
            url: url.to_string(),
            query_params: vec![],
            path_params: vec![],
            headers: vec![],
            cookies: vec![],
            body: String::new(),
            body_ext: None,
            auth: crate::model::Auth::Bearer {
                token: token.to_string(),
            },
            extractors: vec![],
            assertions: vec![],
            source: None,
        }
    }

    fn staging(vars: &[(&str, &str)]) -> crate::model::Environment {
        crate::model::Environment {
            id: "e".to_string(),
            name: "Staging".to_string(),
            variables: vars
                .iter()
                .map(|(k, v)| crate::model::KvRow {
                    enabled: true,
                    key: k.to_string(),
                    value: v.to_string(),
                    description: String::new(),
                    secret: false,
                    secret_ref: String::new(),
                })
                .collect(),
            cookies: vec![],
        }
    }

    #[test]
    fn unresolved_variables_are_named_before_send() {
        let req = request("{{base_url}}/users", "{{token}}");
        let env = staging(&[("base_url", "https://api.test")]);
        assert_eq!(
            super::unresolved_vars_warning(&req, Some(&env)).as_deref(),
            Some("No value for {{token}} in Staging")
        );
        assert_eq!(
            super::unresolved_vars_warning(&req, None).as_deref(),
            Some("No environment selected: {{base_url}}, {{token}} sent as text")
        );
        let full = staging(&[("base_url", "https://api.test"), ("token", "t")]);
        assert_eq!(super::unresolved_vars_warning(&req, Some(&full)), None);
    }
}
