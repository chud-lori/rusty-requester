//! Central panel — tab bar at top, URL bar, request-editor tabs
//! (Params / Headers / Cookies / Body / Auth / Tests) stacked above a
//! drag-resizable split with the response panel.

use crate::io::curl;
use crate::model::*;
use crate::snippet::build_json_layout_job_content_only_with_search;
use crate::theme::*;
use crate::widgets::*;
use crate::ApiClient;
use eframe::egui;

/// A fixed-size, left-aligned label slot shared by `auth_header` and `auth_field_row`.
fn auth_label_slot(ui: &mut egui::Ui, size: egui::Vec2, label: egui::RichText) {
    ui.allocate_ui_with_layout(
        size,
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_size(size);
            ui.label(label);
        },
    );
}

fn auth_header(ui: &mut egui::Ui) {
    let label_w = 112.0;
    let gap = 12.0;
    let t = tokens();
    let caption = |s: &str| egui::RichText::new(s).size(t.fs_caption).color(t.muted);
    ui.horizontal(|ui| {
        // Mirrors the field row's frame inset, gap and text-edit inset.
        let frame_inset = 8.0;
        let text_inset = f32::from(text_edit_no_frame().inner_margin.left);
        ui.add_space(frame_inset);
        auth_label_slot(ui, egui::vec2(label_w, 16.0), caption("Key"));
        ui.add_space(gap + text_inset);
        ui.label(caption("Value"));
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
}

fn auth_field_row(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
    value: &mut String,
    placeholder: &str,
    password: bool,
    reserve_right: f32,
) -> bool {
    let label_w = 112.0;
    let row_h = 30.0;
    let gap = 12.0;
    let mut changed = false;

    let bg = if is_light() {
        with_alpha(border(), 46)
    } else {
        with_alpha(elevated(), 54)
    };
    egui::Frame::NONE
        .fill(bg)
        .corner_radius(egui::CornerRadius::same(7))
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                auth_label_slot(
                    ui,
                    egui::vec2(label_w, row_h),
                    egui::RichText::new(label).color(muted()).size(12.0),
                );
                ui.add_space(gap);
                let width = (ui.available_width() - reserve_right).max(140.0);
                if ui
                    .add_sized(
                        [width, row_h],
                        egui::TextEdit::singleline(value)
                            .id(ui.make_persistent_id(id))
                            .hint_text(hint(placeholder))
                            .password(password)
                            .text_color(text())
                            .frame(text_edit_no_frame()),
                    )
                    .changed()
                {
                    changed = true;
                }
            });
        });

    changed
}

const TOGGLE_W: f32 = 18.0;

fn compact_toggle(ui: &mut egui::Ui, enabled: &mut bool, hover_text: &str) -> egui::Response {
    let toggle_label = if *enabled {
        egui_phosphor::regular::CHECK
    } else {
        ""
    };
    let resp = ui
        .scope(|ui| {
            // Zero padding so the button is exactly TOGGLE_W wide; add_sized never shrinks it.
            ui.spacing_mut().button_padding = egui::Vec2::ZERO;
            ui.add_sized(
                [TOGGLE_W, TOGGLE_W],
                egui::Button::new(egui::RichText::new(toggle_label).size(9.5).color(text()))
                    .fill(if *enabled {
                        with_alpha(accent(), if is_light() { 14 } else { 22 })
                    } else {
                        egui::Color32::TRANSPARENT
                    })
                    .stroke(egui::Stroke::new(
                        if *enabled { 1.2_f32 } else { 1.0_f32 },
                        if *enabled {
                            with_alpha(accent(), 165)
                        } else {
                            border()
                        },
                    ))
                    .corner_radius(egui::CornerRadius::same(4)),
            )
        })
        .inner
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(hover_text);
    if resp.clicked() {
        *enabled = !*enabled;
    }
    resp
}

impl ApiClient {
    pub(crate) fn render_central(&mut self, ui: &mut egui::Ui) {
        let theme_bg = crate::theme::palette_for(self.effective_theme()).bg;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(theme_bg)
                    .inner_margin(egui::Margin::symmetric(0, 0)),
            )
            .show(ui, |ui| {
                // Defensive floor: paint the full panel rect with the
                // theme bg BEFORE any children render. Without this, if
                // any child widget (scroll track, code editor, etc.)
                // leaves a sub-region with an un-themed dark/transparent
                // fill, the OS default (near-black) bleeds through as a
                // "black strip".
                ui.painter()
                    .rect_filled(ui.max_rect(), egui::CornerRadius::ZERO, theme_bg);
                self.render_tabs_bar(ui);

                // Collection overview — activated via sidebar folder's
                // `⋯` menu or right-click → "Open overview". Shows folder
                // title / stats / editable description instead of the
                // request editor. Dismissed automatically when the user
                // opens any request (see `open_request`).
                if self.viewing_folder_id.is_some() {
                    self.render_collection_overview(ui);
                    return;
                }

                if self.selected_request_id.is_none() {
                    ui.centered_and_justified(|ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space(ui.available_height() * 0.25);
                            if let Some(tex) = &self.app_icon {
                                ui.add(
                                    egui::Image::from_texture(tex)
                                        .fit_to_exact_size(egui::vec2(96.0, 96.0))
                                        .corner_radius(egui::CornerRadius::same(18)),
                                );
                            }
                            ui.add_space(12.0);
                            ui.label(
                                egui::RichText::new("Rusty Requester")
                                    .font(font_semibold(tokens().fs_heading))
                                    .color(text()),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(
                                    "Pick a request from the sidebar, or create a new one.",
                                )
                                .size(13.0)
                                .color(muted()),
                            );
                        });
                    });
                    return;
                }

                egui::Frame::NONE
                    .inner_margin(egui::Margin {
                        // Tight left margin — sidebar ends here, we want central
                        // content to start right after without a visible dead
                        // zone. The background layer paints bg() underneath so
                        // the tiny sliver between panels is invisible.
                        left: 10,
                        right: 16,
                        top: 10,
                        bottom: 8,
                    })
                    .show(ui, |ui| {
                        self.render_url_bar(ui);
                        ui.add_space(8.0);

                        // Vertical split with a draggable handle between
                        // the request-editor section (top) and the response
                        // section (bottom) — Postman-style.
                        let drag_handle_h: f32 = 5.0;
                        let min_req = 160.0_f32;
                        let min_resp = 140.0_f32;
                        let total_h = ui.available_height();
                        let max_req = (total_h - drag_handle_h - min_resp).max(min_req);
                        self.request_split_px = self.request_split_px.clamp(min_req, max_req);
                        let req_h = self.request_split_px;

                        // Top: request editor
                        ui.allocate_ui(egui::vec2(ui.available_width(), req_h), |ui| {
                            self.render_request_tabs(ui);
                        });

                        // Drag handle — 5px-tall invisible strip with a
                        // 1px accent line painted in the middle. Cursor
                        // changes to ResizeRow on hover.
                        let handle_resp = ui.allocate_response(
                            egui::vec2(ui.available_width(), drag_handle_h),
                            egui::Sense::drag(),
                        );
                        if handle_resp.hovered() || handle_resp.dragged() {
                            ui.output_mut(|o| {
                                o.cursor_icon = egui::CursorIcon::ResizeRow;
                            });
                        }
                        if ui.is_rect_visible(handle_resp.rect) {
                            let line_y = handle_resp.rect.center().y;
                            let line_color = if handle_resp.hovered() || handle_resp.dragged() {
                                accent()
                            } else {
                                border()
                            };
                            ui.painter().line_segment(
                                [
                                    egui::pos2(handle_resp.rect.left() + 20.0, line_y),
                                    egui::pos2(handle_resp.rect.right() - 20.0, line_y),
                                ],
                                egui::Stroke::new(1.0_f32, line_color),
                            );
                        }
                        if handle_resp.dragged() {
                            self.request_split_px = (self.request_split_px
                                + handle_resp.drag_delta().y)
                                .clamp(min_req, max_req);
                        }

                        // Bottom: response section fills the rest.
                        self.render_response(ui);
                    });
            });
    }

    fn render_tabs_bar(&mut self, ui: &mut egui::Ui) {
        // Always render the tabs bar — the "+" button lives here so users
        // can create a new unsaved draft request at any time.
        //
        // Bg matches the page (not `panel_dark`) — Postman-style flat
        // chrome. Active tab fill alone signals "selected", no darker
        // horizontal seam between the tab strip and the content below.
        let bar_height = 38.0;
        #[cfg(target_os = "macos")]
        let titlebar_drag_height = 28.0;
        egui::Frame::NONE
            .fill(crate::theme::bg())
            .inner_margin(egui::Margin {
                left: 10,
                right: 10,
                top: if cfg!(target_os = "macos") { 0 } else { 4 },
                bottom: 0,
            })
            .show(ui, |ui| {
                #[cfg(target_os = "macos")]
                let total_height = bar_height + titlebar_drag_height;
                #[cfg(not(target_os = "macos"))]
                let total_height = bar_height;
                ui.set_min_height(total_height);
                ui.set_max_height(total_height);

                #[cfg(target_os = "macos")]
                self.render_window_drag_strip(ui, titlebar_drag_height);

                let mut activate: Option<usize> = None;
                let mut close: Option<usize> = None;
                let mut close_others: Option<usize> = None;
                let mut close_all = false;
                let mut new_draft = false;
                let mut save_draft: Option<usize> = None;
                let mut duplicate: Option<usize> = None;
                let mut toggle_pin: Option<usize> = None;
                let mut start_rename: Option<usize> = None;
                let mut reorder: Option<(usize, usize)> = None;
                let shown_request_id = self.selected_request_id.clone();
                let viewing_overview = self.viewing_folder_id.is_some();

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    // Reserve the right-side slot for a pinned `+` button
                    // so it's always visible, even when tabs overflow.
                    // The tab ScrollArea takes `available_width - plus_slot`
                    // and scrolls within that; the `+` sits outside the
                    // scroll area. Natural affordance that tabs scroll
                    // past the pinned button, no gradient needed.
                    let plus_slot = 36.0;
                    let scroll_width = (ui.available_width() - plus_slot).max(80.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(scroll_width, bar_height),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            // egui's horizontal-only ScrollArea reads
                            // `smooth_scroll_delta.x` — a regular mouse wheel
                            // produces y-only delta, so without help the
                            // strip won't scroll on wheel. When the
                            // pointer is over this region and only a
                            // vertical wheel delta is present, swap it
                            // into the x axis so the ScrollArea consumes
                            // it as horizontal scroll.
                            if ui.rect_contains_pointer(ui.max_rect()) {
                                ui.ctx().input_mut(|i| {
                                    if i.smooth_scroll_delta.x == 0.0
                                        && i.smooth_scroll_delta.y != 0.0
                                    {
                                        i.smooth_scroll_delta =
                                            egui::vec2(i.smooth_scroll_delta.y, 0.0);
                                    }
                                });
                            }
                            egui::ScrollArea::horizontal()
                                .id_salt("tabs_bar_scroll")
                                .auto_shrink([false, false])
                                .scroll_bar_visibility(
                                    egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                                )
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        let tabs_snapshot = self.state.open_tabs.clone();
                                        for (i, tab) in tabs_snapshot.iter().enumerate() {
                                            let info = find_request_info(
                                                &self.state.folders,
                                                &self.state.drafts,
                                                &tab.folder_path,
                                                &tab.request_id,
                                            );
                                            let (method, name, url) = info.clone().unwrap_or((
                                                HttpMethod::GET,
                                                "(missing)".to_string(),
                                                String::new(),
                                            ));
                                            let is_active = tab_is_active(
                                                shown_request_id.as_deref(),
                                                viewing_overview,
                                                &tab.request_id,
                                            );
                                            let is_renaming = self.rename_in_tab
                                                && self.renaming_request_id.as_deref()
                                                    == Some(tab.request_id.as_str());
                                            let has_unsaved_changes =
                                                self.request_tab_has_unsaved_changes(tab);

                                            let (action, tab_rect) = render_single_tab(
                                                ui,
                                                i,
                                                &method,
                                                &name,
                                                &url,
                                                is_active,
                                                tab.is_draft(),
                                                has_unsaved_changes,
                                                tab.pinned,
                                                is_renaming,
                                            );
                                            if is_active && self.scroll_active_tab_into_view {
                                                ui.scroll_to_rect(
                                                    tab_rect,
                                                    Some(egui::Align::Center),
                                                );
                                                self.scroll_active_tab_into_view = false;
                                            }

                                            // Inline rename TextEdit overlay — replaces
                                            // the tab name slot when this tab is the one
                                            // currently being renamed. Same UX as the
                                            // sidebar's row-level rename (Enter commits,
                                            // Esc cancels, focus-loss commits).
                                            if is_renaming {
                                                // Same name x as render_single_tab; the edit's text lands on it.
                                                let name_x = tab_rect.left()
                                                    + if tab.pinned { 14.0 + 12.0 } else { 12.0 }
                                                    + METHOD_SLOT_W;
                                                let inset = egui::vec2(6.0, 2.0);
                                                let text_inset = f32::from(
                                                    text_edit_no_frame().inner_margin.left,
                                                );
                                                let right_reserve =
                                                    if tab.is_draft() { 40.0 } else { 28.0 };
                                                let edit_rect = egui::Rect::from_min_max(
                                                    egui::pos2(
                                                        name_x - inset.x - text_inset,
                                                        tab_rect.top() + 4.0,
                                                    ),
                                                    egui::pos2(
                                                        tab_rect.right() - right_reserve,
                                                        tab_rect.bottom() - 4.0,
                                                    ),
                                                );
                                                ui.painter().rect_filled(
                                                    edit_rect,
                                                    egui::CornerRadius::same(4),
                                                    panel_dark(),
                                                );
                                                ui.painter().rect_stroke(
                                                    edit_rect,
                                                    egui::CornerRadius::same(4),
                                                    egui::Stroke::new(1.5_f32, accent()),
                                                    egui::StrokeKind::Middle,
                                                );
                                                let inner = edit_rect.shrink2(inset);
                                                let edit_resp = ui.put(
                                                    inner,
                                                    egui::TextEdit::singleline(
                                                        &mut self.rename_request_text,
                                                    )
                                                    .desired_width(inner.width())
                                                    .frame(text_edit_no_frame())
                                                    .text_color(text())
                                                    .font(egui::FontId::new(
                                                        12.0,
                                                        egui::FontFamily::Proportional,
                                                    )),
                                                );
                                                if self.request_rename_focus_pending {
                                                    if edit_resp.has_focus() {
                                                        caret_at_end(
                                                            ui.ctx(),
                                                            edit_resp.id,
                                                            &self.rename_request_text,
                                                        );
                                                        self.request_rename_focus_pending = false;
                                                    } else {
                                                        edit_resp.request_focus();
                                                    }
                                                }
                                                let escape =
                                                    ui.input(|i| i.key_pressed(egui::Key::Escape));
                                                if escape {
                                                    self.renaming_request_id = None;
                                                } else if edit_resp.lost_focus() {
                                                    let id = tab.request_id.clone();
                                                    let new_name =
                                                        self.rename_request_text.trim().to_string();
                                                    if !new_name.is_empty() {
                                                        self.rename_request(&id, new_name);
                                                    }
                                                    self.renaming_request_id = None;
                                                }
                                            }

                                            match action {
                                                TabAction::Activate => activate = Some(i),
                                                TabAction::Close => close = Some(i),
                                                TabAction::CloseOthers => close_others = Some(i),
                                                TabAction::CloseAll => close_all = true,
                                                TabAction::SaveDraft => save_draft = Some(i),
                                                TabAction::Duplicate => duplicate = Some(i),
                                                TabAction::TogglePin => toggle_pin = Some(i),
                                                TabAction::StartRename => start_rename = Some(i),
                                                TabAction::Reorder { from } => {
                                                    reorder = Some((from, i))
                                                }
                                                TabAction::None => {}
                                            }
                                        }
                                    });
                                });
                        },
                    );

                    // Pinned `+` outside the ScrollArea — always visible
                    // regardless of how many tabs are open.
                    let (plus_rect, plus_resp) =
                        ui.allocate_exact_size(egui::vec2(30.0, 28.0), egui::Sense::click());
                    if ui.is_rect_visible(plus_rect) {
                        let hovered = plus_resp.hovered();
                        if hovered {
                            ui.painter().rect_filled(
                                plus_rect,
                                egui::CornerRadius::same(4),
                                crate::theme::elevated(),
                            );
                        }
                        let color = if hovered {
                            crate::theme::text()
                        } else {
                            crate::theme::muted()
                        };
                        ui.painter().text(
                            plus_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "+",
                            egui::FontId::new(18.0, egui::FontFamily::Proportional),
                            color,
                        );
                    }
                    paint_focus_ring(ui, &plus_resp);
                    name_control(&plus_resp, "New request");
                    if plus_resp
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("New request (unsaved)")
                        .clicked()
                    {
                        new_draft = true;
                    }
                });

                if let Some(i) = activate {
                    if let Some(tab) = self.state.open_tabs.get(i).cloned() {
                        // Route through `open_request` so the per-tab
                        // response cache stash/restore fires — the
                        // previous inline clear path wiped the response
                        // on every tab switch.
                        // Also queue a one-shot sidebar reveal so the
                        // tree expands parents + scrolls the row into
                        // view (only on tab click — opening from the
                        // sidebar itself doesn't need this, since the
                        // row is already where the user clicked).
                        self.reveal_in_sidebar_pending =
                            Some((tab.folder_path.clone(), tab.request_id.clone()));
                        self.open_request(tab.folder_path, tab.request_id);
                    }
                }
                if let Some(i) = close {
                    self.close_tab(i);
                }
                if let Some(i) = close_others {
                    self.close_other_tabs(i);
                }
                if close_all {
                    self.close_all_tabs();
                }
                if new_draft {
                    self.new_draft_request();
                }
                if let Some(idx) = save_draft {
                    self.begin_save_draft(idx);
                }
                if let Some(idx) = duplicate {
                    self.duplicate_tab(idx);
                }
                if let Some(idx) = toggle_pin {
                    if let Some(tab) = self.state.open_tabs.get_mut(idx) {
                        tab.pinned = !tab.pinned;
                        self.save_state();
                    }
                }
                if let Some(idx) = start_rename {
                    if let Some(tab) = self.state.open_tabs.get(idx).cloned() {
                        let info = find_request_info(
                            &self.state.folders,
                            &self.state.drafts,
                            &tab.folder_path,
                            &tab.request_id,
                        );
                        if let Some((_, current_name, _)) = info {
                            self.renaming_request_id = Some(tab.request_id.clone());
                            self.rename_request_text = current_name;
                            self.request_rename_focus_pending = true;
                            self.rename_in_tab = true;
                        }
                    }
                }
                if let Some((from, to)) = reorder {
                    if from < self.state.open_tabs.len() && to < self.state.open_tabs.len() {
                        let moved = self.state.open_tabs.remove(from);
                        // After remove, the target index is unchanged when
                        // moving rightward (from < to) but stays put if
                        // moving leftward (from > to). `remove` already
                        // shifted indices ≥ `from` down by one, so for
                        // from < to we want `to - 1` (the gap closed), for
                        // from > to we want `to` (the gap is to the right).
                        let insert_at = if from < to { to - 1 } else { to };
                        self.state.open_tabs.insert(insert_at, moved);
                        self.save_state();
                    }
                }
            });
    }

    #[cfg(target_os = "macos")]
    fn render_window_drag_strip(&mut self, ui: &mut egui::Ui, height: f32) {
        ui.horizontal(|ui| {
            // Keep the invisible drag target away from the macOS traffic lights.
            ui.add_space(74.0);
            let width = ui.available_width().max(0.0);
            let (_rect, response) =
                ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click_and_drag());

            if response.double_clicked() {
                let currently_maximized = ui
                    .ctx()
                    .input(|i| i.viewport().maximized.unwrap_or(self.main_window_maximized));
                self.main_window_maximized = !currently_maximized;
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(
                    self.main_window_maximized,
                ));
            } else if response.drag_started() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
        });
    }

    /// Open the "Save to folder" modal for the draft at tab index `idx`.
    fn render_url_bar(&mut self, ui: &mut egui::Ui) {
        // Rounded container around the URL row. Fill matches the
        // canvas exactly (`bg()`) so there's no visible shade
        // mismatch inside vs outside the rectangle; the thin border
        // is the only differentiator. This gives the row structure
        // without the previous dark-on-dark contrast illusion.
        egui::Frame::NONE
            .fill(bg())
            .inner_margin(12.0)
            .corner_radius(10)
            .stroke(egui::Stroke::new(1.0_f32, border()))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let mc = method_color(&self.editing_method);
                    egui::ComboBox::from_id_salt("method_combo")
                        .selected_text(
                            egui::RichText::new(format!("{}", self.editing_method))
                                .color(mc)
                                .strong()
                                .size(13.0),
                        )
                        .width(90.0)
                        .show_ui(ui, |ui| {
                            for method in HttpMethod::ALL {
                                let mc2 = method_color(&method);
                                if ui
                                    .selectable_value(
                                        &mut self.editing_method,
                                        method.clone(),
                                        egui::RichText::new(format!("{}", method))
                                            .color(mc2)
                                            .strong(),
                                    )
                                    .clicked()
                                {
                                    let m = self.editing_method.clone();
                                    self.update_current_request(|req| req.method = m);
                                }
                            }
                        });

                    // Reserve space for Send + Code buttons (~180 px).
                    let btn_space = 180.0;
                    let avail = (ui.available_width() - btn_space).max(200.0);
                    let url_edit = ui.add(
                        egui::TextEdit::singleline(&mut self.editing_url)
                            .id_source("url_bar_edit")
                            .desired_width(avail)
                            .hint_text(hint(
                                "https://api.example.com/endpoint  (or paste a cURL command)",
                            ))
                            .font(egui::TextStyle::Monospace)
                            .frame(text_edit_no_frame()),
                    );
                    if std::mem::take(&mut self.url_focus_pending) {
                        url_edit.request_focus();
                    }
                    if url_edit.changed() {
                        let trimmed = self.editing_url.trim_start();
                        let looks_like_curl = trimmed.starts_with("curl ")
                            || trimmed.starts_with("curl\t")
                            || trimmed.starts_with("curl\n")
                            || trimmed == "curl";
                        if looks_like_curl && trimmed.len() > 5 {
                            match curl::parse_curl(&self.editing_url) {
                                Ok(parsed) => {
                                    self.editing_method = parsed.method;
                                    self.editing_url =
                                        curl::build_full_url(&parsed.url, &parsed.query_params);
                                    self.editing_params = parsed.query_params;
                                    self.editing_headers = parsed.headers;
                                    self.editing_cookies = parsed.cookies;
                                    self.editing_body = parsed.body;
                                    self.editing_auth = parsed.auth;
                                    self.commit_editing();
                                    self.show_toast("Imported cURL into request");
                                }
                                Err(_) => {
                                    let (base, parsed_params) = curl::split_url(&self.editing_url);
                                    self.editing_params = parsed_params;
                                    let params = self.editing_params.clone();
                                    self.update_current_request(|req| {
                                        req.url = base;
                                        req.query_params = params;
                                    });
                                }
                            }
                        } else {
                            // Postman-style URL↔Params sync: parse
                            // query params from the URL bar into the
                            // Params table. editing_url keeps the full
                            // URL; commit_editing splits it for storage.
                            let (base, parsed_params) = curl::split_url(&self.editing_url);
                            self.editing_params = parsed_params;
                            let params = self.editing_params.clone();
                            self.update_current_request(|req| {
                                req.url = base;
                                req.query_params = params;
                            });
                        }
                    }

                    let send_pressed =
                        url_edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

                    // The Send button flips to Cancel while a request
                    // is in flight. `is_loading` stays true for the
                    // entire duration of the tokio task; clicking
                    // Cancel calls `abort()` on the JoinHandle and
                    // drops the connection.
                    let (send_btn, tooltip) = if self.is_loading {
                        (danger_button("Cancel"), "Cancel the in-flight request")
                    } else {
                        (primary_button("Send"), "Send (⌘/Ctrl + Enter)")
                    };

                    let send_click = ui
                        .add(send_btn.min_size(egui::vec2(80.0, 28.0)))
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(tooltip)
                        .clicked();

                    if ui
                        .add(secondary_button("</> Code").min_size(egui::vec2(74.0, 28.0)))
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("Toggle code-snippet panel")
                        .clicked()
                    {
                        self.commit_editing();
                        self.show_snippet_panel = !self.show_snippet_panel;
                    }

                    // One click handler for both states: Cancel when
                    // loading, Send otherwise. ⌘/Ctrl+Enter and
                    // Enter-in-URL-bar always Send (never Cancel).
                    if send_click {
                        if self.is_loading {
                            self.cancel_request();
                        } else {
                            self.send_request();
                        }
                    } else if send_pressed && !self.is_loading {
                        self.send_request();
                    }
                });
            });
    }

    fn render_request_tabs(&mut self, ui: &mut egui::Ui) {
        // Tab count labels — skip the trailing blank "ghost" row that
        // `render_kv_table` appends for the user to type into. Without
        // this filter, a brand-new request shows "Params (1)" even
        // though the row is empty.
        let params_count = self.editing_params.iter().filter(|r| !r.is_blank()).count();
        let headers_count = self
            .editing_headers
            .iter()
            .filter(|r| !r.is_blank())
            .count();
        let cookies_count = self
            .editing_cookies
            .iter()
            .filter(|r| !r.is_blank())
            .count();
        let params_label = if params_count == 0 {
            "Params".to_string()
        } else {
            format!("Params ({})", params_count)
        };
        let headers_label = if headers_count == 0 {
            "Headers".to_string()
        } else {
            format!("Headers ({})", headers_count)
        };
        let cookies_label = if cookies_count == 0 {
            "Cookies".to_string()
        } else {
            format!("Cookies ({})", cookies_count)
        };
        let body_has_content = !self.editing_body.is_empty();
        let body_label = "Body".to_string();
        let auth_label = match &self.editing_auth {
            Auth::None => "Auth".to_string(),
            Auth::Bearer { .. } => "Auth (Bearer)".to_string(),
            Auth::Basic { .. } => "Auth (Basic)".to_string(),
            Auth::OAuth2(_) => "Auth (OAuth 2.0)".to_string(),
        };
        let active_extractors = self
            .editing_extractors
            .iter()
            .filter(|e| e.enabled && !e.variable.trim().is_empty())
            .count();
        let tests_label = if active_extractors == 0 {
            "Tests".to_string()
        } else {
            format!("Tests ({})", active_extractors)
        };

        request_tab_row(
            ui,
            &mut self.request_tab,
            &[
                (RequestTab::Params, &params_label),
                (RequestTab::Headers, &headers_label),
                (RequestTab::Cookies, &cookies_label),
                (RequestTab::Body, &body_label),
                (RequestTab::Auth, &auth_label),
                (RequestTab::Tests, &tests_label),
            ],
            body_has_content,
        );

        // Use whatever vertical space we've been given by the caller
        // (render_central allocates the request section with a fixed
        // height so the user can drag-resize the split).
        egui::Frame::NONE
            .fill(bg())
            .inner_margin(12.0)
            .corner_radius(10)
            .stroke(egui::Stroke::new(1.0_f32, border()))
            .show(ui, |ui| {
                let avail = ui.available_height();
                egui::ScrollArea::vertical()
                    .id_salt("request_tab_scroll")
                    .max_height(avail)
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.request_tab {
                        RequestTab::Params => self.render_params_tab(ui),
                        RequestTab::Headers => self.render_headers_tab(ui),
                        RequestTab::Cookies => self.render_cookies_tab(ui),
                        RequestTab::Body => self.render_body_tab(ui),
                        RequestTab::Auth => self.render_auth_tab(ui),
                        RequestTab::Tests => self.render_tests_tab(ui),
                    });
            });
    }

    fn render_params_tab(&mut self, ui: &mut egui::Ui) {
        let changed = render_kv_table(ui, "Query Params", &mut self.editing_params, true, false);
        if changed {
            // Reverse sync: rebuild the URL bar's query string from
            // the table so both views stay in sync (Postman-style).
            let (base, _) = curl::split_url(&self.editing_url);
            self.editing_url = curl::build_full_url(&base, &self.editing_params);
            let params = self.editing_params.clone();
            self.update_current_request(|r| r.query_params = params);
        }
    }

    fn render_headers_tab(&mut self, ui: &mut egui::Ui) {
        let changed = render_kv_table(ui, "Headers", &mut self.editing_headers, true, false);
        if changed {
            let headers = self.editing_headers.clone();
            self.update_current_request(|r| r.headers = headers);
        }
    }

    fn render_body_tab(&mut self, ui: &mut egui::Ui) {
        let current_mode = match &self.editing_body_ext {
            None => BodyMode::Raw,
            Some(BodyExt::FormUrlEncoded { .. }) => BodyMode::FormUrlEncoded,
            Some(BodyExt::MultipartForm { .. }) => BodyMode::MultipartForm,
            Some(BodyExt::GraphQL { .. }) => BodyMode::GraphQL,
        };
        let mut new_mode = current_mode;
        // Postman-style radio row — native radio circles, no saturated
        // fills or a redundant "Body type" label. The options label
        // themselves ("Raw", "x-www-form-urlencoded", ...) are
        // self-descriptive.
        ui.horizontal(|ui| {
            for &m in &[
                BodyMode::Raw,
                BodyMode::FormUrlEncoded,
                BodyMode::MultipartForm,
                BodyMode::GraphQL,
            ] {
                ui.radio_value(&mut new_mode, m, m.label());
                ui.add_space(6.0);
            }
        });
        if new_mode != current_mode {
            self.editing_body_ext = match new_mode {
                BodyMode::Raw => None,
                BodyMode::FormUrlEncoded => Some(BodyExt::FormUrlEncoded { fields: vec![] }),
                BodyMode::MultipartForm => Some(BodyExt::MultipartForm {
                    fields: vec![],
                    files: vec![],
                }),
                BodyMode::GraphQL => Some(BodyExt::GraphQL {
                    variables: String::new(),
                }),
            };
            let body_ext = self.editing_body_ext.clone();
            self.update_current_request(|r| r.body_ext = body_ext);
        }
        ui.add_space(8.0);

        match new_mode {
            BodyMode::Raw => self.render_body_raw(ui),
            BodyMode::FormUrlEncoded => self.render_body_form(ui, false),
            BodyMode::MultipartForm => self.render_body_form(ui, true),
            BodyMode::GraphQL => self.render_body_graphql(ui),
        }
    }

    fn render_body_raw(&mut self, ui: &mut egui::Ui) {
        let mut prettify = false;
        let mut minify = false;
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Postman-style subtle action links on the right, not
                // tacked-on buttons.
                if ui
                    .link(
                        egui::RichText::new("Beautify")
                            .size(11.5)
                            .color(tokens().accent_text),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Pretty-print JSON")
                    .clicked()
                {
                    prettify = true;
                }
                ui.add_space(8.0);
                if ui
                    .link(egui::RichText::new("Minify").size(11.5).color(muted()))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Collapse JSON to one line")
                    .clicked()
                {
                    minify = true;
                }
                ui.add_space(12.0);
                let size_label = if self.editing_body.is_empty() {
                    "empty".to_string()
                } else {
                    format!("{} bytes", self.editing_body.len())
                };
                ui.label(
                    egui::RichText::new(size_label)
                        .size(tokens().fs_caption)
                        .color(muted()),
                )
                .on_hover_text(
                    "Size in UTF-8 bytes, exactly what goes on the wire.\n\
                     ASCII chars are 1 byte each; accented / non-Latin chars \
                     can be 2-4 bytes.",
                );
            });
        });
        if prettify {
            match serde_json::from_str::<serde_json::Value>(&self.editing_body) {
                Ok(v) => match serde_json::to_string_pretty(&v) {
                    Ok(s) => {
                        self.editing_body = s;
                        let body = self.editing_body.clone();
                        self.update_current_request(|r| r.body = body);
                        self.show_toast("Body prettified");
                    }
                    Err(e) => self.show_toast(format!("Prettify failed: {}", e)),
                },
                Err(_) => self.show_toast("Body is not valid JSON"),
            }
        }
        if minify {
            match serde_json::from_str::<serde_json::Value>(&self.editing_body) {
                Ok(v) => match serde_json::to_string(&v) {
                    Ok(s) => {
                        self.editing_body = s;
                        let body = self.editing_body.clone();
                        self.update_current_request(|r| r.body = body);
                        self.show_toast("Body minified");
                    }
                    Err(e) => self.show_toast(format!("Minify failed: {}", e)),
                },
                Err(_) => self.show_toast("Body is not valid JSON"),
            }
        }
        ui.add_space(4.0);
        let avail_h = (ui.available_height() - 4.0).max(80.0);
        let body_changed = body_editor_with_gutter(ui, &mut self.editing_body, avail_h);
        if body_changed {
            let body = self.editing_body.clone();
            self.update_current_request(|r| r.body = body);
        }
    }

    fn render_body_form(&mut self, ui: &mut egui::Ui, multipart: bool) {
        ui.label(
            egui::RichText::new(if multipart {
                "multipart/form-data fields"
            } else {
                "x-www-form-urlencoded fields"
            })
            .size(tokens().fs_caption)
            .color(muted()),
        );
        ui.add_space(4.0);
        // Take ownership of the inner Vecs, render the tables, write back.
        let (mut fields, mut files) = match &self.editing_body_ext {
            Some(BodyExt::FormUrlEncoded { fields }) => (fields.clone(), vec![]),
            Some(BodyExt::MultipartForm { fields, files }) => (fields.clone(), files.clone()),
            _ => (vec![], vec![]),
        };
        let mut changed = render_kv_table(ui, "Fields", &mut fields, false, false);
        if multipart {
            ui.add_space(8.0);
            changed |= render_kv_table(
                ui,
                "Files (field name, file path)",
                &mut files,
                false,
                false,
            );
            if ui.button("Choose file…").clicked() {
                if let Some(path) = rfd::FileDialog::new().pick_file() {
                    files.retain(|f| !f.is_blank());
                    files.push(KvRow::new("file", path.to_string_lossy()));
                    changed = true;
                }
            }
        }
        if changed {
            let new_ext = if multipart {
                BodyExt::MultipartForm { fields, files }
            } else {
                BodyExt::FormUrlEncoded { fields }
            };
            self.editing_body_ext = Some(new_ext);
            let body_ext = self.editing_body_ext.clone();
            self.update_current_request(|r| r.body_ext = body_ext);
        }
    }

    fn render_body_graphql(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("Sent as JSON `{ query, variables }` with application/json.")
                .size(tokens().fs_caption)
                .color(muted()),
        );
        ui.add_space(4.0);

        let avail_h = ui.available_height();
        let query_h = (avail_h * 0.6).max(80.0);
        let vars_h = (avail_h - query_h - 30.0).max(60.0);

        ui.label(
            egui::RichText::new("Query")
                .size(tokens().fs_caption)
                .strong()
                .color(text()),
        );
        if ui
            .add_sized(
                [ui.available_width(), query_h],
                egui::TextEdit::multiline(&mut self.editing_body)
                    .code_editor()
                    .hint_text(hint("query MyQuery { ... }"))
                    .font(egui::TextStyle::Monospace),
            )
            .changed()
        {
            let body = self.editing_body.clone();
            self.update_current_request(|r| r.body = body);
        }

        ui.add_space(6.0);
        ui.label(
            egui::RichText::new("Variables (JSON)")
                .size(tokens().fs_caption)
                .strong()
                .color(text()),
        );
        let mut vars = match &self.editing_body_ext {
            Some(BodyExt::GraphQL { variables }) => variables.clone(),
            _ => String::new(),
        };
        if ui
            .add_sized(
                [ui.available_width(), vars_h],
                egui::TextEdit::multiline(&mut vars)
                    .code_editor()
                    .hint_text(hint("{ \"id\": 123 }"))
                    .font(egui::TextStyle::Monospace),
            )
            .changed()
        {
            self.editing_body_ext = Some(BodyExt::GraphQL { variables: vars });
            let body_ext = self.editing_body_ext.clone();
            self.update_current_request(|r| r.body_ext = body_ext);
        }
    }

    fn render_cookies_tab(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("Cookies are merged into a Cookie header on send.")
                .size(tokens().fs_caption)
                .color(muted()),
        );
        ui.add_space(4.0);
        let changed = render_kv_table(ui, "Cookies", &mut self.editing_cookies, false, false);
        if changed {
            let cookies = self.editing_cookies.clone();
            self.update_current_request(|r| r.cookies = cookies);
        }
    }

    fn render_auth_tab(&mut self, ui: &mut egui::Ui) {
        let mut kind = AuthKind::from(&self.editing_auth);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Type").color(muted()));
            egui::ComboBox::from_id_salt("auth_kind")
                .selected_text(match kind {
                    AuthKind::None => "No Auth",
                    AuthKind::Bearer => "Bearer Token",
                    AuthKind::Basic => "Basic Auth",
                    AuthKind::OAuth2 => "OAuth 2.0",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut kind, AuthKind::None, "No Auth");
                    ui.selectable_value(&mut kind, AuthKind::Bearer, "Bearer Token");
                    ui.selectable_value(&mut kind, AuthKind::Basic, "Basic Auth");
                    ui.selectable_value(&mut kind, AuthKind::OAuth2, "OAuth 2.0");
                });
        });

        let current_kind = AuthKind::from(&self.editing_auth);
        if kind != current_kind {
            self.editing_auth = match kind {
                AuthKind::None => Auth::None,
                AuthKind::Bearer => Auth::Bearer {
                    token: match &self.editing_auth {
                        Auth::Bearer { token } => token.clone(),
                        _ => self
                            .editing_headers
                            .iter()
                            .find(|h| h.key.eq_ignore_ascii_case("Authorization"))
                            .and_then(|h| curl::bearer_token_from_authorization_header(&h.value))
                            .unwrap_or_default(),
                    },
                },
                AuthKind::Basic => match &self.editing_auth {
                    Auth::Basic { username, password } => Auth::Basic {
                        username: username.clone(),
                        password: password.clone(),
                    },
                    _ => Auth::Basic {
                        username: String::new(),
                        password: String::new(),
                    },
                },
                AuthKind::OAuth2 => match &self.editing_auth {
                    Auth::OAuth2(s) => Auth::OAuth2(s.clone()),
                    _ => Auth::OAuth2(Box::default()),
                },
            };
            let auth = self.editing_auth.clone();
            self.update_current_request(|r| r.auth = auth);
        }

        ui.add_space(8.0);
        let mut changed = false;
        match &mut self.editing_auth {
            Auth::None => {
                ui.label(
                    egui::RichText::new("No authentication will be sent.")
                        .color(muted())
                        .size(12.0),
                );
            }
            Auth::Bearer { token } => {
                auth_header(ui);
                ui.horizontal(|ui| {
                    changed |= auth_field_row(
                        ui,
                        "auth_bearer_token",
                        "Token",
                        token,
                        "Bearer token",
                        !self.show_bearer_token,
                        38.0,
                    );
                    let (icon, label) = if self.show_bearer_token {
                        (egui_phosphor::regular::EYE_SLASH, "Hide token")
                    } else {
                        (egui_phosphor::regular::EYE, "Show token")
                    };
                    if icon_btn(ui, icon, label).clicked() {
                        self.show_bearer_token = !self.show_bearer_token;
                    }
                });
                // JWT decoder — if the token looks like `header.payload.sig`
                // with 2 dots and each part is base64url-ish, render the
                // decoded header + payload below.
                if let Some((header_json, payload_json)) = try_decode_jwt(token) {
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new("Decoded JWT")
                            .size(tokens().fs_caption)
                            .strong()
                            .color(muted()),
                    );
                    ui.add_space(4.0);
                    egui::CollapsingHeader::new(
                        egui::RichText::new("Header").color(text()).size(12.5),
                    )
                    .default_open(true)
                    .show(ui, |ui| {
                        let mut s: &str = &header_json;
                        ui.add(
                            egui::TextEdit::multiline(&mut s)
                                .code_editor()
                                .desired_rows(3)
                                .desired_width(f32::INFINITY)
                                .font(egui::TextStyle::Monospace),
                        );
                    });
                    egui::CollapsingHeader::new(
                        egui::RichText::new("Payload").color(text()).size(12.5),
                    )
                    .default_open(true)
                    .show(ui, |ui| {
                        let mut s: &str = &payload_json;
                        ui.add(
                            egui::TextEdit::multiline(&mut s)
                                .code_editor()
                                .desired_rows(6)
                                .desired_width(f32::INFINITY)
                                .font(egui::TextStyle::Monospace),
                        );
                    });
                    ui.label(
                        egui::RichText::new(
                            "Signature is not verified. The header and payload are only base64-decoded.",
                        )
                        .size(tokens().fs_caption)
                        .color(muted()),
                    );
                }
            }
            Auth::Basic { username, password } => {
                auth_header(ui);
                changed |= auth_field_row(
                    ui,
                    "auth_basic_username",
                    "Username",
                    username,
                    "username",
                    false,
                    0.0,
                );
                ui.add_space(4.0);
                changed |= auth_field_row(
                    ui,
                    "auth_basic_password",
                    "Password",
                    password,
                    "password",
                    true,
                    0.0,
                );
            }
            Auth::OAuth2(s) => {
                // Config form — six fields. Stored persistently on
                // the request; `Get New Token` uses these to drive
                // the PKCE flow.
                auth_header(ui);
                changed |= auth_field_row(
                    ui,
                    "oauth2_auth_url",
                    "Auth URL",
                    &mut s.config.auth_url,
                    "https://provider.example.com/oauth/authorize",
                    false,
                    0.0,
                );
                ui.add_space(4.0);
                changed |= auth_field_row(
                    ui,
                    "oauth2_token_url",
                    "Token URL",
                    &mut s.config.token_url,
                    "https://provider.example.com/oauth/token",
                    false,
                    0.0,
                );
                ui.add_space(4.0);
                changed |= auth_field_row(
                    ui,
                    "oauth2_client_id",
                    "Client ID",
                    &mut s.config.client_id,
                    "",
                    false,
                    0.0,
                );
                ui.add_space(4.0);
                changed |= auth_field_row(
                    ui,
                    "oauth2_client_secret",
                    "Client secret",
                    &mut s.config.client_secret,
                    "(public / PKCE clients: leave empty)",
                    true,
                    0.0,
                );
                ui.add_space(4.0);
                changed |= auth_field_row(
                    ui,
                    "oauth2_scope",
                    "Scope",
                    &mut s.config.scope,
                    "read:all write:all",
                    false,
                    0.0,
                );
                ui.add_space(4.0);
                changed |= auth_field_row(
                    ui,
                    "oauth2_redirect_uri",
                    "Redirect URI",
                    &mut s.config.redirect_uri,
                    "http://127.0.0.1/callback",
                    false,
                    0.0,
                );

                ui.add_space(8.0);
                // Status line + action button.
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0);
                let (status_text, status_color) = if s.access_token.is_empty() {
                    ("No token yet. Click Get New Token.", muted())
                } else if let Some(exp) = s.expires_at {
                    let secs_left = exp - now;
                    if secs_left <= 0 {
                        (
                            "Access token expired. Click Get New Token.",
                            tokens().danger,
                        )
                    } else if secs_left < 60 {
                        ("Access token expires in <1 min", tokens().warning)
                    } else {
                        ("Access token valid", tokens().success)
                    }
                } else {
                    ("Access token stored (no expiry info)", tokens().success)
                };
                // Collect intents from the closures (can't call
                // `self.start_oauth_flow()` while `s` holds a mutable
                // borrow of `self.editing_auth`).
                let busy = self.oauth_flow_rx.is_some();
                let flow_status = self.oauth_flow_status.clone();
                let has_token = !s.access_token.is_empty();
                let mut start_flow = false;
                let mut clear_token = false;
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(status_text)
                            .color(status_color)
                            .size(12.0),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let btn_text = if busy { "Waiting…" } else { "Get New Token" };
                        let btn = primary_button(btn_text).min_size(egui::vec2(140.0, 28.0));
                        let resp = ui.add_enabled(!busy, btn);
                        if resp.clicked() {
                            start_flow = true;
                        }
                        if has_token && ui.small_button("Clear token").clicked() {
                            clear_token = true;
                        }
                    });
                });
                if clear_token {
                    s.access_token.clear();
                    s.refresh_token.clear();
                    s.expires_at = None;
                    changed = true;
                }
                if let Some(msg) = flow_status {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(msg)
                            .color(muted())
                            .size(tokens().fs_caption),
                    );
                }
                // `start_flow` is handled after the match ends (below)
                // so we don't hold `&mut self.editing_auth` across the
                // call to `self.start_oauth_flow()`.
                if start_flow {
                    self.oauth_start_requested = true;
                }

                if !s.access_token.is_empty() {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new("Access token (stored in data.json)")
                            .size(tokens().fs_caption)
                            .color(muted()),
                    );
                    // Masked preview — show first + last 8 chars.
                    let preview = mask_token(&s.access_token);
                    ui.label(
                        egui::RichText::new(preview)
                            .font(egui::FontId::monospace(11.5))
                            .color(text()),
                    );
                }
            }
        }
        if changed {
            let auth = self.editing_auth.clone();
            self.update_current_request(|r| r.auth = auth);
        }
        if std::mem::take(&mut self.oauth_start_requested) {
            self.start_oauth_flow();
        }
    }

    /// Post-response extractors — rules that pull a value out of the
    /// response (JSON-path into body, header name, or status code) and
    /// write it into the currently-active environment as a variable.
    /// Next request can reference it with `{{name}}`.
    fn render_tests_tab(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("Extractors")
                .size(tokens().fs_caption)
                .strong()
                .color(muted()),
        );
        ui.add_space(3.0);
        ui.label(
            egui::RichText::new("Pull values from the response into environment variables.")
                .size(11.5)
                .color(muted()),
        );
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new(
                "Body path: dot + bracket syntax, e.g. `data.token` or `items[0].id`.",
            )
            .size(tokens().fs_caption)
            .color(muted()),
        );
        ui.add_space(8.0);

        // Ensure a trailing blank ghost row so users can just start typing.
        if self
            .editing_extractors
            .last()
            .map(|e| !e.variable.is_empty() || !e.expression.is_empty())
            .unwrap_or(true)
        {
            self.editing_extractors.push(ResponseExtractor {
                enabled: true,
                variable: String::new(),
                source: ExtractorSource::Body,
                expression: String::new(),
            });
        }

        let changed = extractors_table(ui, &mut self.editing_extractors);
        if changed {
            let ext = self.editing_extractors.clone();
            self.update_current_request(|r| r.extractors = ext);
        }

        if self.state.active_env_id.is_none() {
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new(
                    "No active environment, so extracted values will be discarded. \
                     Pick or create an environment from the sidebar.",
                )
                .size(11.5)
                .color(tokens().warning),
            );
        }

        ui.add_space(20.0);
        ui.separator();
        ui.add_space(10.0);
        self.render_assertions_section(ui);
    }

    /// Pass/fail rules evaluated against the response after each
    /// send. The outcome is shown as a colored dot in the leftmost
    /// column of each row (green = pass, red = fail, yellow = error,
    /// grey = not yet run).
    fn render_assertions_section(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("Assertions")
                .size(tokens().fs_caption)
                .strong()
                .color(muted()),
        );
        ui.add_space(3.0);
        ui.label(
            egui::RichText::new(
                "Check the response matches your expectations. Body uses the \
                 same dot/bracket path as Extractors.",
            )
            .size(11.5)
            .color(muted()),
        );
        ui.add_space(8.0);

        // Trailing ghost row.
        if self
            .editing_assertions
            .last()
            .map(|a| !a.expression.is_empty() || !a.expected.is_empty())
            .unwrap_or(true)
        {
            self.editing_assertions.push(ResponseAssertion {
                enabled: true,
                source: AssertionSource::Status,
                expression: String::new(),
                op: AssertionOp::Equals,
                expected: String::new(),
            });
        }
        // Keep results vector in lock-step length with assertions.
        if self.assertion_results.len() < self.editing_assertions.len() {
            self.assertion_results
                .resize(self.editing_assertions.len(), None);
        } else if self.assertion_results.len() > self.editing_assertions.len() {
            self.assertion_results
                .truncate(self.editing_assertions.len());
        }

        let changed = assertions_table(
            ui,
            &mut self.editing_assertions,
            &mut self.assertion_results,
        );
        if changed {
            let asrt = self.editing_assertions.clone();
            self.update_current_request(|r| r.assertions = asrt);
        }
    }

    /// Collection/folder "homepage": big title, quick stats, editable
    /// description, and a list of contained requests. Persists
    /// description changes back into the folder tree on every edit.
    fn render_collection_overview(&mut self, ui: &mut egui::Ui) {
        let folder_id = match &self.viewing_folder_id {
            Some(id) => id.clone(),
            None => return,
        };
        // Snapshot what we need; don't hold a borrow across the
        // whole render closure (we also want to write the description
        // back on change).
        let Some(folder_snapshot) =
            crate::find_folder_by_id(&self.state.folders, &folder_id).cloned()
        else {
            // Folder was deleted while we were viewing it — just
            // leave overview mode.
            self.close_folder_overview();
            return;
        };
        let (req_count, sub_count) = count_requests_and_folders(&folder_snapshot);

        egui::Frame::NONE
            .inner_margin(egui::Margin {
                left: 32,
                right: 32,
                top: 26,
                bottom: 10,
            })
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(("overview_scroll", folder_snapshot.id.clone()))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if overview_title_row(ui, &folder_snapshot.name) {
                            self.close_folder_overview();
                        }
                        ui.add_space(6.0);

                        // Stats line — "N requests · M subfolders"
                        let stats = format!(
                            "{} request{} · {} subfolder{}",
                            req_count,
                            if req_count == 1 { "" } else { "s" },
                            sub_count,
                            if sub_count == 1 { "" } else { "s" },
                        );
                        ui.label(
                            egui::RichText::new(stats)
                                .size(tokens().fs_caption)
                                .color(muted()),
                        );
                        ui.add_space(16.0);

                        // Description — editable multiline field. Auto-
                        // saves on every change; no "Save" button.
                        section_header(ui, "Description", None);
                        let desc_resp = egui::Frame::NONE
                            .fill(elevated())
                            .stroke(egui::Stroke::new(1.0_f32, border()))
                            .corner_radius(egui::CornerRadius::same(8))
                            .inner_margin(egui::Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.add_sized(
                                    [ui.available_width(), 86.0],
                                    egui::TextEdit::multiline(&mut self.editing_folder_desc)
                                        .hint_text(
                                            "Write a description for this collection. Explain what it's for, auth quirks, env setup, etc.",
                                        )
                                        .desired_rows(4)
                                        .desired_width(f32::INFINITY)
                                        .frame(text_edit_no_frame()),
                                )
                            })
                            .inner;
                        if desc_resp.changed() {
                            let new_desc = self.editing_folder_desc.clone();
                            if let Some(folder) =
                                crate::find_folder_by_id_mut(&mut self.state.folders, &folder_id)
                            {
                                folder.description = new_desc;
                            }
                            self.save_state();
                        }
                        ui.add_space(20.0);

                        // Request list — click to jump into that request.
                        if !folder_snapshot.requests.is_empty() {
                            let path = folder_path_from_root(&self.state.folders, &folder_id)
                                .unwrap_or_default();
                            if let Some(i) = overview_request_rows(ui, &folder_snapshot.requests)
                            {
                                let id = folder_snapshot.requests[i].id.clone();
                                self.open_request(path, id);
                            }
                        } else {
                            ui.label(
                                egui::RichText::new(
                                    "This collection has no requests yet. \
                                     Right-click it in the sidebar to add one.",
                                )
                                .size(12.0)
                                .color(muted())
                                .italics(),
                            );
                        }
                    });
            });
    }
}

/// The overview title, truncated before the close X; returns true when X is clicked.
fn overview_title_row(ui: &mut egui::Ui, name: &str) -> bool {
    ui.horizontal_top(|ui| {
        let close_w = 20.0;
        let title_w = (ui.available_width() - close_w - ui.spacing().item_spacing.x).max(0.0);
        ui.allocate_ui(egui::vec2(title_w, 0.0), |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(name)
                        .font(font_semibold(tokens().fs_heading))
                        .color(text()),
                )
                .truncate(),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            close_x_button(ui, "Close collection overview").clicked()
        })
        .inner
    })
    .inner
}

/// Rows for the overview's request list; returns the index of the clicked row.
fn overview_request_rows(ui: &mut egui::Ui, requests: &[Request]) -> Option<usize> {
    section_header(ui, "Requests", None);
    let mut clicked = None;
    for (i, req) in requests.iter().enumerate() {
        let row = ListRow {
            label: &req.name,
            leading: RowLeading::Method(&req.method),
            trailing: None,
            selected: false,
            indent: 0.0,
        };
        if list_row(ui, row, egui::Sense::click()).clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// Reserves the header strip above a table; `paint_table_headers` fills it once the first row is laid out.
fn table_header_strip(ui: &mut egui::Ui) -> egui::Rect {
    let (strip, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 16.0), egui::Sense::hover());
    ui.add_space(2.0);
    ui.separator();
    ui.add_space(4.0);
    strip
}

fn paint_table_headers(ui: &egui::Ui, strip: egui::Rect, columns: &[(f32, &str)]) {
    let t = tokens();
    for &(x, label) in columns {
        ui.painter().text(
            egui::pos2(x, strip.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(t.fs_caption),
            t.muted,
        );
    }
}

/// Extractor rows sized to the available width; returns true on any edit.
fn extractors_table(ui: &mut egui::Ui, rows: &mut Vec<ResponseExtractor>) -> bool {
    let pad = 6.0;
    let gap = pad + ui.spacing().item_spacing.x;
    let src_w = 110.0;
    let del_w = 20.0;
    let right_margin = 12.0;
    let rest =
        (ui.available_width() - right_margin - TOGGLE_W - src_w - del_w - gap * 4.0).max(0.0);
    let var_w = (rest / 2.0).min(180.0);
    let expr_w = rest - var_w;
    let row_h = 24.0;
    let text_inset = f32::from(text_edit_no_frame().inner_margin.left);
    let combo_inset = ui.spacing().button_padding.x;

    let strip = table_header_strip(ui);
    let mut columns = Vec::new();
    let mut changed = false;
    let mut to_remove: Option<usize> = None;
    let row_count = rows.len();
    let id_salt = egui::Id::unique("extractors_table");
    for (i, ex) in rows.iter_mut().enumerate() {
        let is_ghost = i == row_count - 1 && ex.variable.is_empty() && ex.expression.is_empty();
        ui.horizontal(|ui| {
            if is_ghost {
                ui.allocate_exact_size(egui::vec2(TOGGLE_W, TOGGLE_W), egui::Sense::hover());
            } else {
                let before = ex.enabled;
                compact_toggle(ui, &mut ex.enabled, "Toggle extractor");
                if ex.enabled != before {
                    changed = true;
                }
            }
            ui.add_space(pad);

            let color = if ex.enabled { text() } else { muted() };
            let var = ui.add_sized(
                [var_w, row_h],
                egui::TextEdit::singleline(&mut ex.variable)
                    .id(id_salt.with((i, "var")))
                    .hint_text(if is_ghost { "var_name" } else { "" })
                    .text_color(color)
                    .frame(text_edit_no_frame()),
            );
            changed |= var.changed();
            ui.add_space(pad);

            let src = egui::ComboBox::from_id_salt(id_salt.with((i, "src")))
                .selected_text(ex.source.label())
                .width(src_w)
                .show_ui(ui, |ui| {
                    for s in [
                        ExtractorSource::Body,
                        ExtractorSource::Header,
                        ExtractorSource::Status,
                    ] {
                        if ui.selectable_label(ex.source == s, s.label()).clicked()
                            && ex.source != s
                        {
                            ex.source = s;
                            changed = true;
                        }
                    }
                })
                .response;
            ui.add_space(pad);

            let hint = match ex.source {
                ExtractorSource::Body => "data.token",
                ExtractorSource::Header => "X-Request-Id",
                ExtractorSource::Status => "(ignored)",
            };
            let expr_enabled = !matches!(ex.source, ExtractorSource::Status);
            let expr = ui.add_sized(
                [expr_w, row_h],
                egui::TextEdit::singleline(&mut ex.expression)
                    .id(id_salt.with((i, "expr")))
                    .hint_text(if expr_enabled && is_ghost { hint } else { "" })
                    .interactive(expr_enabled)
                    .text_color(color)
                    .frame(text_edit_no_frame()),
            );
            changed |= expr.changed();

            ui.add_space(pad);
            if is_ghost {
                ui.allocate_exact_size(egui::vec2(del_w, del_w), egui::Sense::hover());
            } else if close_x_button(ui, "Remove extractor").clicked() {
                to_remove = Some(i);
            }
            if i == 0 {
                columns = vec![
                    (var.rect.left() + text_inset, "Variable"),
                    (src.rect.left() + combo_inset, "Source"),
                    (expr.rect.left() + text_inset, "Expression"),
                ];
            }
        });
        ui.add_space(2.0);
    }
    paint_table_headers(ui, strip, &columns);

    if let Some(i) = to_remove {
        rows.remove(i);
        changed = true;
    }
    changed
}

/// Assertion rows sized to the available width; `results` is kept index-aligned with `rows`.
fn assertions_table(
    ui: &mut egui::Ui,
    rows: &mut Vec<ResponseAssertion>,
    results: &mut Vec<Option<AssertionResult>>,
) -> bool {
    let dot_w = 14.0;
    let pad = 6.0;
    let gap = pad + ui.spacing().item_spacing.x;
    let src_w = 90.0;
    // Wide enough for "matches /re/" at the largest button font; a wider label would grow the combo.
    let op_w = 120.0;
    let del_w = 20.0;
    let right_margin = 12.0;
    let rest =
        (ui.available_width() - right_margin - dot_w - TOGGLE_W - src_w - op_w - del_w - gap * 6.0)
            .max(0.0);
    let expr_w = (rest / 2.0).min(160.0);
    let exp_w = rest - expr_w;
    let row_h = 24.0;
    let text_inset = f32::from(text_edit_no_frame().inner_margin.left);
    let combo_inset = ui.spacing().button_padding.x;

    let strip = table_header_strip(ui);
    let mut columns = Vec::new();
    let mut changed = false;
    let mut to_remove: Option<usize> = None;
    let row_count = rows.len();
    let id_salt = egui::Id::unique("assertions_table");

    for (i, asr) in rows.iter_mut().enumerate() {
        let is_ghost = i == row_count - 1 && asr.expression.is_empty() && asr.expected.is_empty();
        let result = results.get(i).cloned().flatten();
        ui.horizontal(|ui| {
            // Result dot
            let (rect, _) = ui.allocate_exact_size(egui::vec2(dot_w, row_h), egui::Sense::hover());
            if !is_ghost && asr.enabled {
                let color = match &result {
                    Some(AssertionResult::Pass) => success_green(),
                    Some(AssertionResult::Fail(_)) => danger_red(),
                    Some(AssertionResult::Error(_)) => warning(),
                    None => border(),
                };
                ui.painter().circle_filled(rect.center(), 4.0, color);
                if let Some(r) = &result {
                    let tip = match r {
                        AssertionResult::Pass => "Passed".to_string(),
                        AssertionResult::Fail(why) => format!("Failed: {}", why),
                        AssertionResult::Error(why) => format!("Error: {}", why),
                    };
                    ui.interact(rect, id_salt.with((i, "dot")), egui::Sense::hover())
                        .on_hover_text(tip);
                }
            }

            ui.add_space(pad);
            if is_ghost {
                ui.allocate_exact_size(egui::vec2(TOGGLE_W, TOGGLE_W), egui::Sense::hover());
            } else {
                let before = asr.enabled;
                compact_toggle(ui, &mut asr.enabled, "Toggle assertion");
                if asr.enabled != before {
                    changed = true;
                }
            }
            ui.add_space(pad);

            let color = if asr.enabled { text() } else { muted() };

            // Source picker
            let src = egui::ComboBox::from_id_salt(id_salt.with((i, "src")))
                .selected_text(asr.source.label())
                .width(src_w)
                .show_ui(ui, |ui| {
                    for s in [
                        AssertionSource::Status,
                        AssertionSource::Header,
                        AssertionSource::Body,
                    ] {
                        if ui.selectable_label(asr.source == s, s.label()).clicked()
                            && asr.source != s
                        {
                            asr.source = s;
                            changed = true;
                        }
                    }
                })
                .response;
            ui.add_space(pad);

            let expr_enabled = !matches!(asr.source, AssertionSource::Status);
            let expr_hint = match asr.source {
                AssertionSource::Body => "data.token",
                AssertionSource::Header => "X-Request-Id",
                AssertionSource::Status => "",
            };
            let expr = ui.add_sized(
                [expr_w, row_h],
                egui::TextEdit::singleline(&mut asr.expression)
                    .id(id_salt.with((i, "expr")))
                    .hint_text(if expr_enabled && is_ghost {
                        expr_hint
                    } else {
                        ""
                    })
                    .interactive(expr_enabled)
                    .text_color(color)
                    .frame(text_edit_no_frame()),
            );
            changed |= expr.changed();
            ui.add_space(pad);

            // Operator picker
            let op = egui::ComboBox::from_id_salt(id_salt.with((i, "op")))
                .selected_text(asr.op.label())
                .width(op_w)
                .show_ui(ui, |ui| {
                    for op in [
                        AssertionOp::Equals,
                        AssertionOp::NotEquals,
                        AssertionOp::Contains,
                        AssertionOp::Matches,
                        AssertionOp::Exists,
                        AssertionOp::GreaterThan,
                        AssertionOp::LessThan,
                    ] {
                        if ui.selectable_label(asr.op == op, op.label()).clicked() && asr.op != op {
                            asr.op = op;
                            changed = true;
                        }
                    }
                })
                .response;
            ui.add_space(pad);

            let expected_enabled = asr.op.takes_expected();
            let expected = ui.add_sized(
                [exp_w, row_h],
                egui::TextEdit::singleline(&mut asr.expected)
                    .id(id_salt.with((i, "expected")))
                    .hint_text(if expected_enabled && is_ghost {
                        "expected value"
                    } else {
                        ""
                    })
                    .interactive(expected_enabled)
                    .text_color(color)
                    .frame(text_edit_no_frame()),
            );
            changed |= expected.changed();

            ui.add_space(pad);
            if is_ghost {
                ui.allocate_exact_size(egui::vec2(del_w, del_w), egui::Sense::hover());
            } else if close_x_button(ui, "Remove assertion").clicked() {
                to_remove = Some(i);
            }
            if i == 0 {
                columns = vec![
                    (src.rect.left() + combo_inset, "Source"),
                    (expr.rect.left() + text_inset, "Expression"),
                    (op.rect.left() + combo_inset, "Operator"),
                    (expected.rect.left() + text_inset, "Expected"),
                ];
            }
        });
        ui.add_space(2.0);
    }
    paint_table_headers(ui, strip, &columns);

    if let Some(i) = to_remove {
        rows.remove(i);
        results.remove(i);
        changed = true;
    }
    changed
}

/// Raw body editor with a line-number gutter; returns true when the body changed.
fn body_editor_with_gutter(ui: &mut egui::Ui, body: &mut String, height: f32) -> bool {
    ui.horizontal_top(|ui| {
        let gutter_w = 34.0;
        let (gutter, _) =
            ui.allocate_exact_size(egui::vec2(gutter_w, height), egui::Sense::hover());
        ui.add_space(4.0);
        // Syntax highlight via the same JSON layouter the response
        // body uses. For non-JSON raw text the layouter just tokenizes
        // quoted strings and numbers, a sensible fallback for most bodies.
        let mut layouter = |ui: &egui::Ui, s: &dyn egui::TextBuffer, wrap_width: f32| {
            let s = s.as_str();
            let mut job = build_json_layout_job_content_only_with_search(s, "");
            job.wrap.max_width = wrap_width;
            ui.fonts_mut(|f| f.layout_job(job))
        };
        let size = egui::vec2(ui.available_width(), height);
        let layout = egui::Layout::centered_and_justified(ui.layout().main_dir());
        let output = ui
            .allocate_ui_with_layout(size, layout, |ui| {
                egui::TextEdit::multiline(body)
                    .frame(text_edit_no_frame())
                    .hint_text(hint("Request body (JSON, text, ...)"))
                    .font(egui::TextStyle::Monospace)
                    .layouter(&mut layouter)
                    .show(ui)
            })
            .inner;
        // Numbers sit on the galley's rows, so they track the real line pitch and wrapped lines.
        let font = egui::FontId::monospace(12.5);
        let painter = ui.painter();
        let mut line = 1;
        let mut starts_line = true;
        for row in &output.galley.rows {
            if starts_line {
                painter.text(
                    egui::pos2(gutter.center().x, output.galley_pos.y + row.pos.y),
                    egui::Align2::CENTER_TOP,
                    format!("{:>3}", line),
                    font.clone(),
                    hint_color(),
                );
                line += 1;
            }
            starts_line = row.ends_with_newline;
        }
        output.response.changed()
    })
    .inner
}

/// The request-editor tab strip; scrolls sideways instead of widening the editor.
fn request_tab_row(
    ui: &mut egui::Ui,
    current: &mut RequestTab,
    tabs: &[(RequestTab, &str)],
    body_has_content: bool,
) {
    egui::ScrollArea::horizontal()
        .id_salt("request_tabs_scroll")
        .auto_shrink([false, true])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                for &(tab, label) in tabs {
                    let dot = tab == RequestTab::Body && body_has_content;
                    tab_button_with_dot(ui, current, tab, label, dot);
                }
            });
        });
}

/// A tab looks active only while its request is the one on screen.
fn tab_is_active(selected: Option<&str>, viewing_overview: bool, tab_id: &str) -> bool {
    !viewing_overview && selected == Some(tab_id)
}

/// Count requests and subfolders recursively.
fn count_requests_and_folders(folder: &Folder) -> (usize, usize) {
    let mut reqs = folder.requests.len();
    let mut subs = folder.subfolders.len();
    for sub in &folder.subfolders {
        let (r, s) = count_requests_and_folders(sub);
        reqs += r;
        subs += s;
    }
    (reqs, subs)
}

/// Find the path of IDs from the top-level collections array down to
/// the folder with the given id. Returns `None` if not found.
fn folder_path_from_root(folders: &[Folder], target: &str) -> Option<Vec<String>> {
    fn dfs(folders: &[Folder], target: &str, path: &mut Vec<String>) -> bool {
        for f in folders {
            path.push(f.id.clone());
            if f.id == target {
                return true;
            }
            if dfs(&f.subfolders, target, path) {
                return true;
            }
            path.pop();
        }
        false
    }
    let mut path = Vec::new();
    if dfs(folders, target, &mut path) {
        Some(path)
    } else {
        None
    }
}

/// Attempt to decode a token as a JWT. Returns the pretty-printed
/// header + payload as `(header_json, payload_json)` on success. We
/// don't verify the signature — this is a dev convenience for
/// eyeballing claims, not a security check.
fn try_decode_jwt(token: &str) -> Option<(String, String)> {
    let parts: Vec<&str> = token.trim().split('.').collect();
    if parts.len() != 3 {
        return None;
    }
    let decode_segment = |s: &str| -> Option<String> {
        use base64::Engine;
        let padded = {
            let pad = (4 - s.len() % 4) % 4;
            let mut t = s.to_string();
            for _ in 0..pad {
                t.push('=');
            }
            t
        };
        let bytes = base64::engine::general_purpose::URL_SAFE
            .decode(padded.as_bytes())
            .ok()?;
        let raw = String::from_utf8(bytes).ok()?;
        match serde_json::from_str::<serde_json::Value>(&raw) {
            Ok(v) => serde_json::to_string_pretty(&v).ok(),
            Err(_) => None,
        }
    };
    let header = decode_segment(parts[0])?;
    let payload = decode_segment(parts[1])?;
    Some((header, payload))
}

#[cfg(test)]
mod tests {
    use super::{
        assertions_table, body_editor_with_gutter, extractors_table, overview_request_rows,
        overview_title_row, request_tab_row, tab_is_active,
    };
    use crate::model::*;
    use eframe::egui;

    #[test]
    fn tab_is_active_only_when_its_request_is_shown() {
        assert!(tab_is_active(Some("a"), false, "a"));
        assert!(!tab_is_active(Some("b"), false, "a"));
        assert!(!tab_is_active(None, false, "a"));
        assert!(!tab_is_active(Some("a"), true, "a"));
    }

    fn request(id: &str, name: &str) -> Request {
        serde_json::from_value(serde_json::json!({
            "id": id,
            "name": name,
            "method": "GET",
            "url": name,
            "body": "",
        }))
        .unwrap()
    }

    fn overview_frame(
        ctx: &egui::Context,
        requests: &[Request],
        events: Vec<egui::Event>,
    ) -> (Option<usize>, Vec<egui::epaint::ClippedShape>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(300.0, 300.0),
            )),
            events,
            ..Default::default()
        };
        let mut clicked = None;
        let mut out = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                clicked = overview_request_rows(ui, requests);
            });
        });
        out.textures_delta.clear();
        (clicked, out.shapes)
    }

    fn texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, egui::Rect)> {
        shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some((
                    t.galley.job.text.clone(),
                    egui::Rect::from_min_size(t.pos, t.galley.size()),
                )),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn overview_rows_elide_long_urls_inside_the_panel() {
        let ctx = egui::Context::default();
        let long = format!("https://api.example.com/{}", "segment/".repeat(30));
        let requests = [request("r1", &long)];
        let (_, shapes) = overview_frame(&ctx, &requests, vec![]);
        let texts = texts(&shapes);
        assert!(texts.iter().any(|(t, _)| t == "Requests"));
        assert!(texts.iter().any(|(t, _)| t == "GET"));
        let (_, rect) = texts
            .iter()
            .find(|(t, _)| t.starts_with("https://") && t.ends_with('…'))
            .expect("elided url");
        assert!(rect.right() <= 300.0);
    }

    #[test]
    fn clicking_an_overview_row_returns_its_index() {
        let ctx = egui::Context::default();
        let requests = [request("r1", "Users"), request("r2", "Health")];
        let (_, shapes) = overview_frame(&ctx, &requests, vec![]);
        let texts = texts(&shapes);
        let (_, health) = texts.iter().find(|(t, _)| t == "Health").expect("row");
        let pos = health.center();
        let click = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        overview_frame(&ctx, &requests, vec![egui::Event::PointerMoved(pos)]);
        overview_frame(&ctx, &requests, vec![click(true)]);
        let (clicked, _) = overview_frame(&ctx, &requests, vec![click(false)]);
        assert_eq!(clicked, Some(1));
    }

    /// Runs `f` in a child ui of `width`; returns the child's left edge, its used rect, and the shapes.
    fn in_width(
        ctx: &egui::Context,
        width: f32,
        mut f: impl FnMut(&mut egui::Ui),
    ) -> (f32, egui::Rect, Vec<egui::epaint::ClippedShape>) {
        // The app's spacing and button padding; egui's defaults hide the toggle overflow.
        crate::theme::apply_style(ctx, Theme::Dark);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1600.0, 900.0),
            )),
            ..Default::default()
        };
        let mut left = 0.0;
        let mut used = egui::Rect::NOTHING;
        let mut out = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                left = ui.cursor().left();
                used = ui
                    .allocate_ui(egui::vec2(width, 800.0), |ui| {
                        f(ui);
                        ui.min_rect()
                    })
                    .inner;
            });
        });
        out.textures_delta.clear();
        (left, used, out.shapes)
    }

    /// Left ink edge of every text shape reading `s`, top to bottom.
    fn ink_lefts(shapes: &[egui::epaint::ClippedShape], s: &str) -> Vec<f32> {
        let mut found: Vec<(f32, f32)> = shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.job.text == s => {
                    Some((t.pos.y, t.pos.x + t.galley.rect.left()))
                }
                _ => None,
            })
            .collect();
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found.into_iter().map(|(_, x)| x).collect()
    }

    fn assert_near(a: f32, b: f32, what: &str) {
        assert!((a - b).abs() <= 1.0, "{what}: {a} vs {b}");
    }

    #[test]
    fn request_tab_row_never_widens_its_parent() {
        let ctx = egui::Context::default();
        let mut current = RequestTab::Params;
        let tabs = [
            (RequestTab::Params, "Params (3)"),
            (RequestTab::Headers, "Headers (12)"),
            (RequestTab::Cookies, "Cookies (2)"),
            (RequestTab::Body, "Body"),
            (RequestTab::Auth, "Auth (OAuth 2.0)"),
            (RequestTab::Tests, "Tests (4)"),
        ];
        for width in [400.0, 554.0] {
            let (left, used, _) = in_width(&ctx, width, |ui| {
                request_tab_row(ui, &mut current, &tabs, true);
            });
            assert!(
                used.right() <= left + width + 0.5,
                "width {width}: row used {}",
                used.width()
            );
        }
    }

    fn extractor(variable: &str, expression: &str) -> ResponseExtractor {
        ResponseExtractor {
            enabled: true,
            variable: variable.into(),
            source: ExtractorSource::Body,
            expression: expression.into(),
        }
    }

    #[test]
    fn extractors_table_fits_and_headers_sit_on_the_columns() {
        for width in [520.0, 554.0, 900.0] {
            let ctx = egui::Context::default();
            let mut rows = vec![extractor("v1", "e1"), extractor("", "")];
            let (left, used, shapes) = in_width(&ctx, width, |ui| {
                extractors_table(ui, &mut rows);
            });
            assert!(
                used.right() <= left + width + 0.5,
                "width {width}: table used {}",
                used.width()
            );
            let first = |s: &str| ink_lefts(&shapes, s)[0];
            assert_near(first("Variable"), first("v1"), "Variable header");
            assert_near(first("Source"), first("Body"), "Source header");
            assert_near(first("Expression"), first("e1"), "Expression header");
            assert_near(first("var_name"), first("v1"), "ghost variable");
            assert_near(first("data.token"), first("e1"), "ghost expression");
        }
    }

    #[test]
    fn assertions_table_fits_and_headers_sit_on_the_columns() {
        for width in [520.0, 554.0, 900.0] {
            let ctx = egui::Context::default();
            let mut rows = vec![
                ResponseAssertion {
                    enabled: true,
                    source: AssertionSource::Header,
                    expression: "x-id".into(),
                    op: AssertionOp::Matches,
                    expected: "42".into(),
                },
                ResponseAssertion {
                    enabled: true,
                    source: AssertionSource::Status,
                    expression: String::new(),
                    op: AssertionOp::Equals,
                    expected: String::new(),
                },
            ];
            let mut results = vec![Some(AssertionResult::Pass), None];
            let (left, used, shapes) = in_width(&ctx, width, |ui| {
                assertions_table(ui, &mut rows, &mut results);
            });
            assert!(
                used.right() <= left + width + 0.5,
                "width {width}: table used {}",
                used.width()
            );
            let first = |s: &str| ink_lefts(&shapes, s)[0];
            assert_near(first("Source"), first("Header"), "Source header");
            assert_near(first("Expression"), first("x-id"), "Expression header");
            assert_near(first("Operator"), first("matches /re/"), "Operator header");
            assert_near(first("Expected"), first("42"), "Expected header");
            assert_near(first("Status"), first("Header"), "ghost source");
            assert_near(first("equals"), first("matches /re/"), "ghost operator");
            assert_near(first("expected value"), first("42"), "ghost expected");
        }
    }

    #[test]
    fn body_gutter_numbers_sit_on_their_lines() {
        let ctx = egui::Context::default();
        let long = format!("\"k\": \"{}\",", "wrapped ".repeat(20));
        let mut body = (1..=12)
            .map(|i| {
                if i == 3 {
                    long.clone()
                } else {
                    format!("\"k{i}\": {i},")
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let (_, _, shapes) = in_width(&ctx, 420.0, |ui| {
            body_editor_with_gutter(ui, &mut body, 300.0);
        });
        let (galley, pos) = shapes
            .iter()
            .find_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.job.text == body => {
                    Some((t.galley.clone(), t.pos))
                }
                _ => None,
            })
            .expect("body galley");
        let mut line_tops = vec![pos.y + galley.rows[0].pos.y];
        for pair in galley.rows.windows(2) {
            if pair[0].ends_with_newline {
                line_tops.push(pos.y + pair[1].pos.y);
            }
        }
        assert_eq!(line_tops.len(), 12);
        assert!(galley.rows.len() > 12, "line 3 should wrap");
        for (i, top) in line_tops.iter().enumerate() {
            let number = format!("{:>3}", i + 1);
            let y = shapes
                .iter()
                .find_map(|c| match &c.shape {
                    egui::Shape::Text(t) if t.galley.job.text == number => Some(t.pos.y),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("number {}", i + 1));
            assert_near(y, *top, &format!("line {}", i + 1));
        }
    }

    #[test]
    fn overview_title_truncates_before_the_close_x() {
        let ctx = egui::Context::default();
        let name = "A collection with a very long name that would run under the close button";
        let (left, used, shapes) = in_width(&ctx, 500.0, |ui| {
            overview_title_row(ui, name);
        });
        assert!(used.right() <= left + 500.0 + 0.5);
        let rect_of = |s: &str| {
            shapes
                .iter()
                .find_map(|c| match &c.shape {
                    egui::Shape::Text(t) if t.galley.job.text == s => {
                        Some((t.galley.rect.translate(t.pos.to_vec2()), t.galley.elided))
                    }
                    _ => None,
                })
                .expect(s)
        };
        let (title, elided) = rect_of(name);
        let (x, _) = rect_of(egui_phosphor::regular::X);
        assert!(elided, "title should truncate");
        assert!(
            title.right() < x.left(),
            "title ends {} under X at {}",
            title.right(),
            x.left()
        );
    }
}
