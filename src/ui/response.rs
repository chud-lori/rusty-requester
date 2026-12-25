//! Response panel — status/time/size info bar with hover tooltips,
//! body view modes (JSON / Tree / Raw) with syntax highlighting,
//! search & copy toolbar, headers grid, loading spinner, and the
//! empty state.

use crate::model::*;
use crate::snippet::build_json_layout_job_content_only_with_search_active;
use crate::theme::*;
use crate::widgets::*;
use crate::ApiClient;
use eframe::egui;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

impl ApiClient {
    /// Stable response header metadata. This renders inside the single
    /// response surface so status/time/size do not become a separate
    /// stacked card above the body.
    fn render_response_meta_row(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Response")
                    .size(11.5)
                    .color(muted())
                    .strong(),
            );
            ui.add_space(10.0);

            if self.is_loading {
                ui.add(egui::Spinner::new().size(14.0).color(accent()));
                ui.label(
                    egui::RichText::new("Sending request...")
                        .size(12.0)
                        .color(muted()),
                );
                return;
            }

            let sc = status_color(&self.response_status);
            egui::Frame::NONE
                .fill(with_alpha(sc, if is_light() { 22 } else { 34 }))
                .corner_radius(egui::CornerRadius::same(5))
                .inner_margin(egui::Margin::symmetric(7, 2))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(&self.response_status)
                            .color(sc)
                            .strong()
                            .size(12.0),
                    );
                });

            if !self.response_time.is_empty() {
                let prep = self.response_prepare_ms;
                let wait = self.response_waiting_ms;
                let dl = self.response_download_ms;
                let total = self.response_total_ms;
                render_response_metric(ui, &self.response_time).on_hover_ui(move |ui| {
                    render_time_breakdown(ui, prep, wait, dl, total);
                });
            }

            let total_resp_bytes = self.response_headers_bytes + self.response_body_bytes;
            if total_resp_bytes > 0 {
                let resp_h = self.response_headers_bytes;
                let resp_b = self.response_body_bytes;
                let req_h = self.request_headers_bytes;
                let req_b = self.request_body_bytes;
                render_response_metric(ui, &format_bytes(total_resp_bytes)).on_hover_ui(
                    move |ui| {
                        render_size_breakdown(ui, resp_h, resp_b, req_h, req_b);
                    },
                );
            }
        });
    }

    /// Structured SSE event log — one expandable row per event. Newest
    /// event auto-scrolled into view while the stream is live so users
    /// don't have to scroll manually to watch incoming data.
    fn render_events_view(&mut self, ui: &mut egui::Ui) {
        if self.streaming_events.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(40.0);
                ui.label(
                    egui::RichText::new(egui_phosphor::regular::BROADCAST)
                        .size(48.0)
                        .color(muted().linear_multiply(0.6)),
                );
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new(if self.is_loading {
                        "Waiting for events…"
                    } else {
                        "No events received."
                    })
                    .size(13.0)
                    .color(muted()),
                );
            });
            return;
        }

        let total = self.streaming_events.len();
        let live = self.is_loading;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .stick_to_bottom(live)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for (idx, ev) in self.streaming_events.iter().enumerate() {
                    render_event_row(ui, idx, ev, total);
                }
                if live {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let time = ui.ctx().input(|i| i.time);
                        let pulse = ((time * 2.0).sin() * 0.5 + 0.5) as f32;
                        let dot = accent().linear_multiply(0.4 + 0.6 * pulse);
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                        ui.painter().circle_filled(rect.center(), 4.0, dot);
                        ui.label(egui::RichText::new("Listening…").size(11.5).color(muted()));
                    });
                }
            });
    }

    /// Response diff view — unified `+/-` line-diff between the
    /// previous response body and the current one. Added lines are
    /// green with a `+` gutter, removed lines red with `-`, same
    /// lines muted. Header summary shows `+A −B`.
    fn render_diff_view(&mut self, ui: &mut egui::Ui) {
        let Some(before) = self.previous_response_text.as_deref() else {
            ui.vertical_centered(|ui| {
                ui.add_space(40.0);
                ui.label(
                    egui::RichText::new(
                        "Send the request again to see a diff against this response.",
                    )
                    .size(13.0)
                    .color(muted()),
                );
            });
            return;
        };
        let after = self.response_text.as_str();
        // Diffing is the single most expensive derivation in this
        // panel (line-based LCS) — computed once per body pair and
        // cached, never per frame.
        let d = cached_diff(before, after);
        let (added, removed) = (d.added, d.removed);

        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("+{}", added))
                    .color(tokens().success)
                    .strong()
                    .monospace()
                    .size(tokens().fs_mono),
            );
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(format!("−{}", removed))
                    .color(tokens().danger)
                    .strong()
                    .monospace()
                    .size(tokens().fs_mono),
            );
            ui.add_space(12.0);
            ui.label(
                egui::RichText::new("vs previous response")
                    .color(muted())
                    .size(tokens().fs_caption),
            );
        });
        ui.add_space(4.0);

        if added == 0 && removed == 0 {
            ui.label(
                egui::RichText::new("No differences. The response bodies are identical.")
                    .color(muted())
                    .size(tokens().fs_body),
            );
            return;
        }

        let font = egui::FontId::monospace(12.0);
        egui::ScrollArea::vertical()
            .id_salt("diff_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for line in &d.lines {
                    let (prefix, fg, bg) = match line.op {
                        crate::diff::Op::Same => (" ", text(), egui::Color32::TRANSPARENT),
                        crate::diff::Op::Added => {
                            let c = tokens().success;
                            ("+", c, c.linear_multiply(0.12))
                        }
                        crate::diff::Op::Removed => {
                            let c = tokens().danger;
                            ("−", c, c.linear_multiply(0.12))
                        }
                    };
                    let row_h = 16.0;
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), row_h),
                        egui::Sense::hover(),
                    );
                    if ui.is_rect_visible(rect) {
                        if bg != egui::Color32::TRANSPARENT {
                            ui.painter().rect_filled(rect, egui::CornerRadius::ZERO, bg);
                        }
                        ui.painter().text(
                            egui::pos2(rect.left() + 4.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            prefix,
                            font.clone(),
                            fg,
                        );
                        ui.painter().text(
                            egui::pos2(rect.left() + 18.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            &line.text,
                            font.clone(),
                            fg,
                        );
                    }
                }
            });
    }

    /// Error / cancel state — replaces the code editor with a
    /// centered illustration, status headline, error detail pill,
    /// and a helper hint line. Modeled after Postman's "Could not
    /// send request" screen. `cancelled` toggles the wording +
    /// color (amber for user cancel, red for network/DNS/TLS
    /// failure).
    fn render_failed_state(&mut self, ui: &mut egui::Ui, cancelled: bool) {
        let full_w = ui.available_width();
        let full_h = ui.available_height().max(160.0);
        egui::Frame::NONE
            .fill(panel_dark())
            .inner_margin(16.0)
            .corner_radius(10)
            .stroke(egui::Stroke::new(1.0_f32, border()))
            .show(ui, |ui| {
                // Inner margin plus the 1px stroke, on both sides.
                let margin = 34.0;
                ui.set_width(full_w - margin);
                ui.set_min_height(full_h - margin);
                let inner_h = ui.available_height();

                // Headline wording flips between "Cancelled" and the
                // generic "Could not send request" (Postman parity).
                let headline = if cancelled {
                    "Request cancelled"
                } else {
                    "Could not send request"
                };
                // Error tint: amber for user-initiated cancel, red
                // for network failure. Amber reads as "you did this
                // on purpose" so it doesn't alarm.
                let tint = if cancelled {
                    tokens().warning
                } else {
                    tokens().danger
                };

                ui.vertical_centered(|ui| {
                    ui.add_space((inner_h * 0.18).max(24.0));
                    // Large Phosphor icon as the error-state illustration.
                    ui.label(
                        egui::RichText::new(if cancelled {
                            egui_phosphor::regular::PROHIBIT
                        } else {
                            egui_phosphor::regular::WIFI_SLASH
                        })
                        .size(64.0)
                        .color(tint.linear_multiply(0.6)),
                    );
                    ui.add_space(14.0);

                    ui.label(egui::RichText::new(headline).size(14.5).color(muted()));
                    ui.add_space(12.0);

                    // Error detail pill: the root cause from the chain
                    // in `response_text`, with the request line under it.
                    let (detail, context) = error_detail(&self.response_text);
                    let prefix = if cancelled { "Cancelled:" } else { "Error:" };
                    render_error_pill(ui, tint, prefix, &detail);
                    if let Some(context) = context {
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new(context).size(11.5).color(muted()));
                    }

                    ui.add_space(14.0);
                    // Quiet hint line. Different suggestions per
                    // cause — a cancel doesn't need "check the URL",
                    // but a failure does.
                    let hint = if cancelled {
                        "Press Send to try again."
                    } else {
                        "Double-check the URL, host reachability, TLS, and your proxy."
                    };
                    ui.label(egui::RichText::new(hint).size(11.5).color(muted()));
                });
            });
    }

    pub(crate) fn render_response(&mut self, ui: &mut egui::Ui) {
        ui.add_space(2.0);
        // Stable response header first, then one content surface. The
        // Body-only JSON/Tree/Raw selector stays secondary to the
        // primary Body/Headers tabs.
        let mut copy_clicked = false;
        let mut toggle_search = false;
        let mut save_clicked = false;
        let mut inline_room = true;
        let is_json_body = cached_json_parse(&self.response_text).is_some();
        let body_active = matches!(self.response_tab, ResponseTab::Body);
        let is_html_body =
            crate::html_preview::is_html(&self.response_headers, &self.response_text);
        let is_sse_body = crate::sse::is_event_stream(&self.response_headers)
            || !self.streaming_events.is_empty();
        let has_diff_snapshot = self.previous_response_text.is_some();

        // The empty state below already says there is no response yet.
        if !self.response_status.is_empty() {
            self.render_response_meta_row(ui);
            ui.add_space(6.0);
        }

        ui.horizontal(|ui| {
            let body_label = "Body".to_string();
            let headers_label = if self.response_headers.is_empty() {
                "Headers".to_string()
            } else {
                format!("Headers ({})", self.response_headers.len())
            };
            tab_button(ui, &mut self.response_tab, ResponseTab::Body, &body_label);
            tab_button(
                ui,
                &mut self.response_tab,
                ResponseTab::Headers,
                &headers_label,
            );

            // Right side: action icons (Body tab only).
            // When the panel is narrow (snippet panel open + small
            // window) the right-to-left block would overlap the tab
            // labels, since `ui.horizontal` doesn't reserve space
            // between left and right children. We measure remaining
            // width and defer rendering to a second row when there
            // isn't enough room — drawing nothing inside the inner
            // block keeps it from claiming row height.
            //
            // Threshold ~150 px = 3 icon buttons + paddings. Status
            // chips have moved to the meta band above.
            inline_room = ui.available_width() >= 150.0;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !inline_room {
                    return;
                }
                if body_active {
                    if icon_btn(
                        ui,
                        egui_phosphor::regular::DOWNLOAD_SIMPLE,
                        "Save raw response body to file",
                    )
                    .clicked()
                    {
                        save_clicked = true;
                    }
                    ui.add_space(2.0);
                    if icon_btn(ui, egui_phosphor::regular::COPY, "Copy raw response body")
                        .clicked()
                    {
                        copy_clicked = true;
                    }
                    // Inline "Copied!" flash, visible for ~1.5s after
                    // the click. The bottom-right toast is easy to miss
                    // when focus is on the response pane; a label right
                    // next to the button isn't.
                    if let Some(t0) = self.response_copied_at {
                        let now = ui.ctx().input(|i| i.time);
                        let age = now - t0;
                        if age < 1.5 {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} Copied",
                                    egui_phosphor::regular::CHECK
                                ))
                                .color(status_color("200"))
                                .size(12.0),
                            );
                            ui.ctx().request_repaint();
                        } else {
                            self.response_copied_at = None;
                        }
                    }
                    ui.add_space(2.0);
                    if icon_btn(
                        ui,
                        egui_phosphor::regular::MAGNIFYING_GLASS,
                        "Search in body",
                    )
                    .clicked()
                    {
                        toggle_search = true;
                    }
                }
            });
        });
        // Overflow row — only when the inline block didn't fit.
        // Renders the same right-side content pushed to the panel's
        // right edge so the visual rhythm is preserved.
        if !inline_room && body_active {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_btn(
                        ui,
                        egui_phosphor::regular::DOWNLOAD_SIMPLE,
                        "Save raw response body to file",
                    )
                    .clicked()
                    {
                        save_clicked = true;
                    }
                    ui.add_space(2.0);
                    if icon_btn(ui, egui_phosphor::regular::COPY, "Copy raw response body")
                        .clicked()
                    {
                        copy_clicked = true;
                    }
                    if let Some(t0) = self.response_copied_at {
                        let now = ui.ctx().input(|i| i.time);
                        let age = now - t0;
                        if age < 1.5 {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} Copied",
                                    egui_phosphor::regular::CHECK
                                ))
                                .color(status_color("200"))
                                .size(12.0),
                            );
                            ui.ctx().request_repaint();
                        } else {
                            self.response_copied_at = None;
                        }
                    }
                    ui.add_space(2.0);
                    if icon_btn(
                        ui,
                        egui_phosphor::regular::MAGNIFYING_GLASS,
                        "Search in body",
                    )
                    .clicked()
                    {
                        toggle_search = true;
                    }
                });
            });
        }

        let body_active = matches!(self.response_tab, ResponseTab::Body);
        if body_active {
            ui.add_space(3.0);
            let requested_view = self.body_view;
            let effective_view = effective_body_view(
                requested_view,
                is_json_body,
                is_html_body,
                is_sse_body,
                has_diff_snapshot,
            );
            let mut view = requested_view;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                render_body_view_selector(
                    ui,
                    &mut view,
                    effective_view,
                    is_sse_body,
                    is_html_body,
                    has_diff_snapshot,
                    self.streaming_events.len(),
                );
                if view != requested_view {
                    self.body_view = view;
                }

                let selected_effective = effective_body_view(
                    self.body_view,
                    is_json_body,
                    is_html_body,
                    is_sse_body,
                    has_diff_snapshot,
                );
                if matches!(selected_effective, BodyView::Tree) && is_json_body {
                    ui.add_space(8.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.body_tree_filter)
                            .hint_text(hint("Filter keys / values"))
                            .desired_width(170.0),
                    );
                }
            });

            if self.body_search_visible {
                ui.add_space(4.0);
                let horizontal_margin = 8.0;
                let find_w = response_find_row_width(ui.available_width());
                let content_w = response_find_inner_width(find_w, horizontal_margin);
                ui.allocate_ui_with_layout(
                    egui::vec2(find_w, 32.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        egui::Frame::NONE
                            .fill(sunken())
                            .stroke(egui::Stroke::new(1.0_f32, with_alpha(border(), 185)))
                            .corner_radius(egui::CornerRadius::same(6))
                            .inner_margin(egui::Margin::symmetric(horizontal_margin as i8, 4))
                            .show(ui, |ui| {
                                ui.set_min_width(content_w);
                                ui.set_max_width(content_w);
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.label(
                                    egui::RichText::new(egui_phosphor::regular::MAGNIFYING_GLASS)
                                        .size(13.0)
                                        .color(muted()),
                                );
                                let close_w = 22.0;
                                if self.body_search_query != self.body_search_last_query {
                                    self.body_search_last_query = self.body_search_query.clone();
                                    self.body_search_active_match = 0;
                                    self.body_search_scroll_pending = true;
                                }
                                let match_count = count_case_insensitive_matches(
                                    &self.response_text,
                                    &self.body_search_query,
                                );
                                if self.body_search_active_match >= match_count {
                                    self.body_search_active_match = 0;
                                }
                                let count_text = response_find_count_text(
                                    &self.body_search_query,
                                    match_count,
                                    self.body_search_active_match,
                                );
                                let count_w = response_find_count_width(&count_text);
                                let gap_w = if count_text.is_empty() {
                                    ui.spacing().item_spacing.x
                                } else {
                                    ui.spacing().item_spacing.x * 2.0
                                };
                                let icon_w = 14.0;
                                let spacing_w = ui.spacing().item_spacing.x;
                                let input_w = response_find_input_width(
                                    content_w - icon_w - spacing_w,
                                    count_w,
                                    close_w,
                                    gap_w,
                                );
                                let search_id = ui.make_persistent_id("response_body_find_input");
                                let search_focused_before_text_edit =
                                    ui.memory(|m| m.has_focus(search_id));
                                let enter_pressed_before_text_edit = search_focused_before_text_edit
                                    && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                let shift_pressed_before_text_edit =
                                    ui.input(|i| i.modifiers.shift);
                                let search_resp = ui.add_sized(
                                    [input_w, 22.0],
                                    egui::TextEdit::singleline(&mut self.body_search_query)
                                        .id(search_id)
                                        .hint_text(hint("Find"))
                                        .frame(text_edit_no_frame()),
                                );
                                if self.body_search_focus_pending {
                                    self.body_search_focus_pending = false;
                                    search_resp.request_focus();
                                }
                                let search_has_focus =
                                    search_focused_before_text_edit || search_resp.has_focus();
                                if search_has_focus {
                                    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                        self.body_search_visible = false;
                                        self.body_search_query.clear();
                                        self.body_search_last_query.clear();
                                        self.body_search_active_match = 0;
                                    }
                                    if (enter_pressed_before_text_edit
                                        || ui.input(|i| i.key_pressed(egui::Key::Enter)))
                                        && match_count > 0
                                    {
                                        let backward = shift_pressed_before_text_edit;
                                        self.body_search_active_match = next_search_match_index(
                                            self.body_search_active_match,
                                            match_count,
                                            backward,
                                        );
                                        self.body_search_scroll_pending = true;
                                        search_resp.request_focus();
                                    }
                                }

                                if !count_text.is_empty() {
                                    ui.add_sized(
                                        [count_w, 20.0],
                                        egui::Label::new(
                                            egui::RichText::new(count_text)
                                                .size(11.0)
                                                .color(muted()),
                                        ),
                                    );
                                }
                                if close_x_button(ui, "Close search").clicked() {
                                    self.body_search_visible = false;
                                    self.body_search_query.clear();
                                    self.body_search_last_query.clear();
                                    self.body_search_active_match = 0;
                                    self.body_search_scroll_pending = false;
                                }
                            });
                    },
                );
            }
        }

        if toggle_search {
            if self.body_search_visible {
                self.body_search_visible = false;
                self.body_search_query.clear();
                self.body_search_last_query.clear();
                self.body_search_active_match = 0;
                self.body_search_scroll_pending = false;
            } else {
                self.body_search_visible = true;
                self.body_search_focus_pending = true;
                self.body_search_scroll_pending = true;
            }
        }
        if copy_clicked {
            ui.ctx().copy_text(self.response_text.clone());
            self.response_copied_at = Some(ui.ctx().input(|i| i.time));
        }
        if save_clicked {
            let ext = match self
                .response_headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("content-type"))
                .map(|(_, v)| v.to_ascii_lowercase())
                .as_deref()
            {
                Some(v) if v.contains("json") => "json",
                Some(v) if v.contains("xml") => "xml",
                Some(v) if v.contains("html") => "html",
                Some(v) if v.contains("csv") => "csv",
                _ => "txt",
            };
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name(format!("response.{}", ext))
                .save_file()
            {
                match std::fs::write(&path, &self.response_text) {
                    Ok(()) => self.show_toast(format!(
                        "Saved to {}",
                        path.file_name().and_then(|n| n.to_str()).unwrap_or("file")
                    )),
                    Err(e) => self.show_toast(format!("Save failed: {}", e)),
                }
            }
        }
        ui.add_space(4.0);

        // Fill all remaining vertical space.
        let remaining_height = ui.available_height().max(120.0);

        // Loading state — show a centered spinner + timer while the
        // in-flight request is pending. This replaces both the empty
        // state and the stale previous response while a send is in
        // progress, so the UI is obviously "working".
        if self.is_loading {
            let full_w = ui.available_width();
            let full_h = ui.available_height().max(120.0);
            egui::Frame::NONE
                .fill(panel_dark())
                .inner_margin(16.0)
                .corner_radius(10)
                .stroke(egui::Stroke::new(1.0_f32, border()))
                .show(ui, |ui| {
                    // Inner margin plus the 1px stroke, on both sides.
                    let margin = 34.0;
                    ui.set_width(full_w - margin);
                    ui.set_min_height(full_h - margin);
                    let inner_h = ui.available_height();
                    ui.vertical_centered(|ui| {
                        ui.add_space((inner_h * 0.30).max(24.0));
                        ui.add(egui::Spinner::new().size(26.0).color(accent()));
                        ui.add_space(10.0);
                        ui.label(
                            egui::RichText::new("Sending request…")
                                .size(13.0)
                                .color(text()),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(
                                "Press Esc to stay. The response will appear here.",
                            )
                            .size(tokens().fs_caption)
                            .color(muted()),
                        );
                    });
                });
            // Keep the frame animating while we wait.
            ui.ctx().request_repaint();
            return;
        }

        // Postman-style empty state — if we haven't sent a request yet,
        // show a few hint lines instead of an empty body frame.
        if self.response_status.is_empty() {
            let full_w = ui.available_width();
            let full_h = ui.available_height().max(120.0);
            egui::Frame::NONE
                .fill(panel_dark())
                .inner_margin(16.0)
                .corner_radius(10)
                .stroke(egui::Stroke::new(1.0_f32, border()))
                .show(ui, |ui| {
                    // Force the Frame to expand to the full size of the
                    // response panel. Without these, the Frame shrinks to
                    // the hint text, leaving dead grey space on the right
                    // and below (Frame auto-sizes to content).
                    let margin = 34.0; // (16.0 margin + 1.0 stroke) × 2
                    ui.set_width(full_w - margin);
                    ui.set_min_height(full_h - margin);
                    let inner_h = ui.available_height();
                    ui.vertical_centered(|ui| {
                        ui.add_space((inner_h * 0.32).max(24.0));
                        ui.label(
                            egui::RichText::new("No response yet")
                                .size(15.0)
                                .color(text()),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new("Send a request to see the response here.")
                                .size(12.5)
                                .color(muted()),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(if cfg!(target_os = "macos") {
                                "Shortcut: ⌘ Enter"
                            } else {
                                "Shortcut: Ctrl + Enter"
                            })
                            .size(12.0)
                            .color(muted()),
                        );
                    });
                });
            return;
        }

        // Dedicated panel for request failures (network error, DNS,
        // TLS, timeout) and user cancellation. Replaces the code
        // editor — showing a red pill with the error on a centered
        // illustration is far more scannable than "Error: builder
        // error… caused by…" rendered as plain text.
        let is_failed = self.response_status == "Failed";
        let is_cancelled = self.response_status == "Cancelled";
        if is_failed || is_cancelled {
            self.render_failed_state(ui, is_cancelled);
            return;
        }

        let parsed: Option<Rc<serde_json::Value>> = cached_json_parse(&self.response_text);
        let is_json = parsed.is_some();
        let effective_view = effective_body_view(
            self.body_view,
            is_json,
            crate::html_preview::is_html(&self.response_headers, &self.response_text),
            crate::sse::is_event_stream(&self.response_headers)
                || !self.streaming_events.is_empty(),
            self.previous_response_text.is_some(),
        );

        if body_active {
            render_response_summary(
                ui,
                &self.response_status,
                &self.response_headers,
                &self.response_text,
                is_json,
                self.body_view,
            );
        }

        let full_w = ui.available_width();
        let full_h = ui.available_height().max(120.0);
        egui::Frame::NONE
            .fill(panel_dark())
            .inner_margin(12.0)
            .corner_radius(10)
            .stroke(egui::Stroke::new(1.0_f32, border()))
            .show(ui, |ui| {
                // Inner margin plus the 1px stroke, on both sides.
                let margin = 26.0;
                ui.set_width(full_w - margin);
                ui.set_min_height(full_h - margin);

                // Toolbar lives in the row above (inline with Body /
                // Headers tabs); this Frame just hosts the scrollable
                // content.
                egui::ScrollArea::both()
                    .id_salt("response_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.response_tab {
                        ResponseTab::Body => {
                            match effective_view {
                                BodyView::Json => {
                                    // Postman-style folding viewer.
                                    // Gutter has two sub-columns: a
                                    // chevron (▼ open / ▶ closed) for
                                    // every line that opens a multi-
                                    // line `{` or `[` block, and the
                                    // 1-based line number. Clicking the
                                    // chevron toggles `folded_response_lines`.
                                    // The displayed text is rebuilt
                                    // every frame from the original
                                    // body + the fold set: hidden lines
                                    // are skipped, and the opener line
                                    // gets `…}` or `…]` appended so
                                    // collapsed blocks read as a single
                                    // logical entry. TextEdit still
                                    // owns selection / copy / search
                                    // over the visible text.
                                    let gutter_w = 60.0;
                                    let row_h = response_body_line_height(ui);
                                    // Fold pairs, gutter rows, and the
                                    // joined display text are cached —
                                    // rebuilt only when the body or the
                                    // fold set changes, not per frame.
                                    let folded_display = cached_folded_display(
                                        &self.response_text,
                                        &self.folded_response_lines,
                                    );
                                    let display = &folded_display.display;
                                    let mut toggle_fold: Option<u32> = None;
                                    let text_w =
                                        (ui.available_width() - gutter_w - 6.0).max(80.0);
                                    ui.horizontal_top(|ui| {
                                        toggle_fold = render_json_gutter(ui, display, gutter_w, row_h);
                                        ui.add_space(6.0);
                                        let displayed_text: &str = &folded_display.joined;
                                        let mut buf: &str = displayed_text;
                                        let search = self.body_search_query.clone();
                                        let active_match = self.body_search_active_match;
                                        let mut layouter =
                                            move |ui: &egui::Ui, s: &dyn egui::TextBuffer, _wrap_width: f32| {
 let s = s.as_str();
                                                let mut job =
                                                    build_json_layout_job_content_only_with_search_active(
                                                        s,
                                                        &search,
                                                        Some(active_match),
                                                    );
                                                job.wrap.max_width = f32::INFINITY;
                                                ui.fonts_mut(|f| f.layout_job(job))
                                            };
                                        let editor_size = egui::vec2(
                                            text_w.min(ui.available_width().max(0.0)),
                                            ui.available_height().max(120.0),
                                        );
                                        let text_resp = link_aware_text(
                                            ui,
                                            editor_size,
                                            egui::TextEdit::multiline(&mut buf)
                                                .frame(text_edit_no_frame())
                                                .desired_width(f32::INFINITY)
                                                .font(egui::TextStyle::Monospace)
                                                .layouter(&mut layouter),
                                            displayed_text,
                                        );
                                        if self.body_search_scroll_pending {
                                            if let Some(line_idx) = response_find_active_match_line(
                                                displayed_text,
                                                &self.body_search_query,
                                                self.body_search_active_match,
                                            ) {
                                                let target = response_find_scroll_target_rect(
                                                    text_resp.rect,
                                                    line_idx,
                                                    row_h,
                                                );
                                                ui.scroll_to_rect(target, Some(egui::Align::Center));
                                            }
                                            self.body_search_scroll_pending = false;
                                        }
                                    });
                                    if let Some(line_no) = toggle_fold {
                                        if !self.folded_response_lines.remove(&line_no) {
                                            self.folded_response_lines.insert(line_no);
                                        }
                                    }
                                }
                                BodyView::Tree => {
                                    if let Some(v) = parsed {
                                        let filter = self.body_tree_filter.to_lowercase();
                                        render_json_tree(
                                            ui,
                                            egui::Id::unique("resp_tree_root"),
                                            "",
                                            &v,
                                            &filter,
                                            0,
                                        );
                                    }
                                }
                                BodyView::Preview => {
                                    // Strip scripts/styles + decode
                                    // entities on every frame. Cheap
                                    // for typical HTML error pages
                                    // (< 100 KB); for larger bodies
                                    // we'd want to cache, but those
                                    // aren't the common case. Font
                                    // intentionally proportional (not
                                    // monospace) — this is the
                                    // reader-mode view.
                                    let stripped =
                                        crate::html_preview::strip_to_text(&self.response_text);
                                    let mut buf: &str = &stripped;
                                    let editor_size = egui::vec2(
                                        ui.available_width().max(0.0),
                                        ui.available_height().max(120.0),
                                    );
                                    ui.add_sized(
                                        editor_size,
                                        egui::TextEdit::multiline(&mut buf)
                                            .frame(text_edit_no_frame())
                                            .desired_width(editor_size.x),
                                    );
                                }
                                BodyView::Events => {
                                    self.render_events_view(ui);
                                }
                                BodyView::Diff => {
                                    self.render_diff_view(ui);
                                }
                                BodyView::Raw => {
                                    let mut buf: &str = &self.response_text;
                                    let search = self.body_search_query.clone();
                                    let active_match = self.body_search_active_match;
                                    let mut layouter =
                                        move |ui: &egui::Ui, s: &dyn egui::TextBuffer, _wrap_width: f32| {
 let s = s.as_str();
                                            let mut job =
                                                build_json_layout_job_content_only_with_search_active(
                                                    s,
                                                    &search,
                                                    Some(active_match),
                                                );
                                            job.wrap.max_width = f32::INFINITY;
                                            ui.fonts_mut(|f| f.layout_job(job))
                                        };
                                    let editor_size = egui::vec2(
                                        ui.available_width().max(0.0),
                                        ui.available_height().max(120.0),
                                    );
                                    let text_resp = link_aware_text(
                                        ui,
                                        editor_size,
                                        egui::TextEdit::multiline(&mut buf)
                                            .frame(text_edit_no_frame())
                                            .desired_width(f32::INFINITY)
                                            .font(egui::TextStyle::Monospace)
                                            .layouter(&mut layouter),
                                        &self.response_text,
                                    );
                                    if self.body_search_scroll_pending {
                                        if let Some(line_idx) = response_find_active_match_line(
                                            &self.response_text,
                                            &self.body_search_query,
                                            self.body_search_active_match,
                                        ) {
                                            let row_h = response_body_line_height(ui);
                                            let target = response_find_scroll_target_rect(
                                                text_resp.rect,
                                                line_idx,
                                                row_h,
                                            );
                                            ui.scroll_to_rect(target, Some(egui::Align::Center));
                                        }
                                        self.body_search_scroll_pending = false;
                                    }
                                }
                            }
                        }
                        ResponseTab::Headers => {
                            if self.response_headers.is_empty() {
                                ui.label(
                                    egui::RichText::new("No response headers yet.").color(muted()),
                                );
                            } else {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new("Response headers")
                                            .size(12.5)
                                            .strong()
                                            .color(text()),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{} total",
                                            self.response_headers.len()
                                        ))
                                        .size(11.0)
                                        .color(muted()),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if icon_btn(
                                                ui,
                                                egui_phosphor::regular::COPY,
                                                "Copy all response headers",
                                            )
                                            .clicked()
                                            {
                                                let headers_text = self
                                                    .response_headers
                                                    .iter()
                                                    .map(|(k, v)| format!("{}: {}", k, v))
                                                    .collect::<Vec<_>>()
                                                    .join("\n");
                                                ui.ctx().copy_text(headers_text);
                                            }
                                        },
                                    );
                                });
                                ui.add_space(6.0);

                                // Softer header pane: keys use `muted()`
                                // instead of saturated accent() (the rust
                                // red on every row felt harsh), and we
                                // drop the built-in `.striped(true)`
                                // zebra in favor of a single 1-px
                                // `border()` divider between rows —
                                // closer to Postman's calmer table look.
                                egui::Grid::new("resp_headers_grid")
                                    .num_columns(2)
                                    .spacing([20.0, 6.0])
                                    .show(ui, |ui| {
                                        for (k, v) in &self.response_headers {
                                            ui.label(
                                                egui::RichText::new(k).color(muted()).strong(),
                                            );
                                            ui.label(
                                                egui::RichText::new(v)
                                                    .font(egui::FontId::monospace(12.0))
                                                    .color(text()),
                                            );
                                            ui.end_row();
                                        }
                                    });
                            }
                        }
                    });
            });
        let _ = remaining_height;

        if let Some(click) = take_link_click(ui.ctx()) {
            self.response_link_menu = Some(click);
        }
        self.render_response_link_menu(ui.ctx());
    }

    /// Actions for a link clicked in the response body.
    fn render_response_link_menu(&mut self, ctx: &egui::Context) {
        let Some(link) = self.response_link_menu.clone() else {
            return;
        };
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let area = egui::Area::new(egui::Id::unique("response_link_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(link.pos + egui::vec2(0.0, 6.0))
            .show(ctx, |ui| {
                egui::Frame::menu(ui.style()).show(ui, |ui| {
                    ui.set_min_width(220.0);
                    ui.label(
                        egui::RichText::new(truncate_link_label(&link.url))
                            .size(11.0)
                            .color(muted()),
                    );
                    ui.separator();
                    if menu_item(ui, egui_phosphor::regular::GLOBE, "Open in browser").clicked() {
                        if let Err(e) = crate::webbrowser_open(&link.url) {
                            self.show_toast(format!("Could not open browser: {}", e));
                        }
                        close = true;
                    }
                    if menu_item(ui, egui_phosphor::regular::PLUS, "Open as new request").clicked()
                    {
                        self.new_draft_request_with(HttpMethod::GET, link.url.clone());
                        close = true;
                    }
                    if menu_item(ui, egui_phosphor::regular::COPY, "Copy link").clicked() {
                        ui.ctx().copy_text(link.url.clone());
                        self.show_toast("Link copied");
                        close = true;
                    }
                });
            });
        // A click elsewhere dismisses it — but not the click that opened it.
        let clicked_outside = ctx.input(|i| i.pointer.any_click())
            && !ctx
                .pointer_interact_pos()
                .map(|p| area.response.rect.contains(p))
                .unwrap_or(false)
            && ctx.pointer_interact_pos() != Some(link.pos);
        if close || clicked_outside {
            self.response_link_menu = None;
        }
    }
}

// ---------------------------------------------------------------------------
// Per-frame render caches.
//
// The response panel renders every frame (~60 fps) while a body is on
// screen, but its inputs — the response body, the previous body, the
// fold set, the find query — change rarely. Re-parsing / re-diffing /
// re-lowercasing a multi-MB body per frame burns CPU at best and (for
// the quadratic diff) gigabytes of memory at worst, so each heavy
// derivation is cached in a module-local one-entry cache keyed by a
// cheap body fingerprint. The UI is single-threaded, so
// `thread_local!` + `RefCell` suffices; only one response renders at
// a time, so one entry per cache suffices.
//
// Fingerprint: bodies are immutable `String`s once a response lands,
// so `(buffer ptr, len, hash of the first/last 4 KB)` is cheap enough
// to recompute every frame and still changes whenever the body is
// replaced — a new body either lives at a new allocation, has a new
// length, or differs within the sampled edges. Correctness beats
// speed here: showing a stale parse for a new response would be worse
// than the original per-frame cost.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct BodyFingerprint {
    ptr: usize,
    len: usize,
    edge_hash: u64,
}

fn body_fingerprint(text: &str) -> BodyFingerprint {
    use std::hash::{Hash, Hasher};
    const EDGE: usize = 4096;
    let bytes = text.as_bytes();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.len().hash(&mut h);
    if bytes.len() <= EDGE * 3 {
        bytes.hash(&mut h);
    } else {
        // Middle window too — ptr can't be trusted as a tiebreaker: the
        // allocator may hand a freed buffer's address to a new body of
        // the same length, and fixed-shape JSON differs only mid-body.
        let mid = bytes.len() / 2 - EDGE / 2;
        bytes[..EDGE].hash(&mut h);
        bytes[mid..mid + EDGE].hash(&mut h);
        bytes[bytes.len() - EDGE..].hash(&mut h);
    }
    BodyFingerprint {
        ptr: bytes.as_ptr() as usize,
        len: bytes.len(),
        edge_hash: h.finish(),
    }
}

/// Order-independent hash of the fold set — a cheap "revision" for
/// the folded-display cache so fold toggles invalidate it without
/// needing a revision counter on the app struct.
fn fold_set_hash(folded: &std::collections::HashSet<u32>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut acc = folded.len() as u64;
    for &line in folded {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        line.hash(&mut h);
        acc = acc.wrapping_add(h.finish());
    }
    acc
}

/// Cached fold viewer state: gutter rows + the joined display text
/// (what the layouter renders). Both are rebuilt only when the body
/// or the fold set changes.
struct FoldedDisplay {
    display: Vec<DisplayLine>,
    joined: String,
}

/// Cached diff between the previous and current response bodies.
struct CachedDiff {
    lines: Vec<crate::diff::DiffLine>,
    added: usize,
    removed: usize,
}

#[derive(Default)]
struct ResponseRenderCaches {
    parse: Option<(BodyFingerprint, Option<Rc<serde_json::Value>>)>,
    fold: Option<(BodyFingerprint, u64, Rc<FoldedDisplay>)>,
    diff: Option<(BodyFingerprint, BodyFingerprint, Rc<CachedDiff>)>,
    match_count: Option<(BodyFingerprint, String, usize)>,
}

thread_local! {
    static RENDER_CACHES: RefCell<ResponseRenderCaches> =
        RefCell::new(ResponseRenderCaches::default());
}

/// Parse the body as JSON once per body, not once per frame. A failed
/// parse is cached too (as `None`) so non-JSON bodies don't re-parse
/// every frame either.
fn cached_json_parse(body: &str) -> Option<Rc<serde_json::Value>> {
    if body.is_empty() {
        return None;
    }
    let fp = body_fingerprint(body);
    RENDER_CACHES.with(|caches| {
        let mut caches = caches.borrow_mut();
        if let Some((cached_fp, value)) = &caches.parse {
            if *cached_fp == fp {
                return value.clone();
            }
        }
        let value = serde_json::from_str::<serde_json::Value>(body)
            .ok()
            .map(Rc::new);
        caches.parse = Some((fp, value.clone()));
        value
    })
}

/// Fold pairs + folded display rows + joined display text, recomputed
/// only when the body or the fold set changes (fold toggles bump
/// `fold_set_hash`, so they still take effect next frame).
fn cached_folded_display(body: &str, folded: &std::collections::HashSet<u32>) -> Rc<FoldedDisplay> {
    let fp = body_fingerprint(body);
    let fold_rev = fold_set_hash(folded);
    RENDER_CACHES.with(|caches| {
        let mut caches = caches.borrow_mut();
        if let Some((cached_fp, cached_rev, entry)) = &caches.fold {
            if *cached_fp == fp && *cached_rev == fold_rev {
                return entry.clone();
            }
        }
        let pairs = compute_json_fold_pairs(body);
        let display = build_folded_display(body, &pairs, folded);
        let joined = display
            .iter()
            .map(|d| d.content.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let entry = Rc::new(FoldedDisplay { display, joined });
        caches.fold = Some((fp, fold_rev, entry.clone()));
        entry
    })
}

/// Line diff between the previous and current bodies, computed once
/// per body pair instead of once per frame.
fn cached_diff(before: &str, after: &str) -> Rc<CachedDiff> {
    let before_fp = body_fingerprint(before);
    let after_fp = body_fingerprint(after);
    RENDER_CACHES.with(|caches| {
        let mut caches = caches.borrow_mut();
        if let Some((cached_before, cached_after, diff)) = &caches.diff {
            if *cached_before == before_fp && *cached_after == after_fp {
                return diff.clone();
            }
        }
        let lines = crate::diff::diff_lines(before, after);
        let (added, removed) = crate::diff::summarize(&lines);
        let diff = Rc::new(CachedDiff {
            lines,
            added,
            removed,
        });
        caches.diff = Some((before_fp, after_fp, diff.clone()));
        diff
    })
}

/// A real Cloudflare bot challenge, not merely a Cloudflare-fronted page
/// (those often load its email-obfuscation script and mention "cloudflare").
fn is_cloudflare_challenge(headers: &[(String, String)], body: &str) -> bool {
    let mitigated = headers.iter().any(|(k, v)| {
        k.eq_ignore_ascii_case("cf-mitigated") && v.to_ascii_lowercase().contains("challenge")
    });
    if mitigated {
        return true;
    }
    let lower = body.to_ascii_lowercase();
    lower.contains("/cdn-cgi/challenge-platform/") || lower.contains("cf_chl_opt")
}

fn truncate_link_label(url: &str) -> String {
    const MAX: usize = 60;
    if url.chars().count() <= MAX {
        url.to_string()
    } else {
        format!("{}…", url.chars().take(MAX - 1).collect::<String>())
    }
}

fn render_response_metric(ui: &mut egui::Ui, value: &str) -> egui::Response {
    ui.add_space(2.0);
    ui.label(egui::RichText::new("·").size(12.0).color(muted()));
    ui.add_space(2.0);
    ui.add(
        egui::Label::new(
            egui::RichText::new(value)
                .size(12.0)
                .color(muted())
                .strong(),
        )
        .sense(egui::Sense::hover()),
    )
}

fn response_find_width(available_width: f32) -> f32 {
    available_width.clamp(0.0, 360.0)
}

fn response_find_row_width(available_width: f32) -> f32 {
    response_find_width((available_width - 12.0).max(0.0))
}

fn response_find_inner_width(frame_width: f32, horizontal_margin: f32) -> f32 {
    (frame_width - horizontal_margin * 2.0).max(0.0)
}

fn response_find_count_text(query: &str, match_count: usize, active_match: usize) -> String {
    if query.is_empty() {
        String::new()
    } else if match_count == 0 {
        "0/0".to_string()
    } else {
        format!("{}/{}", active_match + 1, match_count)
    }
}

fn response_find_count_width(count_text: &str) -> f32 {
    if count_text.is_empty() {
        0.0
    } else {
        (count_text.chars().count() as f32 * 7.0 + 14.0).clamp(42.0, 96.0)
    }
}

fn response_find_input_width(
    available_width: f32,
    count_width: f32,
    close_width: f32,
    gap_width: f32,
) -> f32 {
    (available_width - count_width - close_width - gap_width).max(0.0)
}

/// Row pitch of the body text, measured on its own layout job because galley rows snap to pixels.
fn response_body_line_height(ui: &egui::Ui) -> f32 {
    let job = build_json_layout_job_content_only_with_search_active("0\n0", "", None);
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    (galley.rows[1].pos.y - galley.rows[0].pos.y).max(1.0)
}

/// Fold chevrons and line numbers for the JSON view; returns the line whose chevron was clicked.
fn render_json_gutter(
    ui: &mut egui::Ui,
    display: &[DisplayLine],
    gutter_w: f32,
    row_h: f32,
) -> Option<u32> {
    let chevron_w = 16.0;
    let mut toggle_fold = None;
    ui.vertical(|ui| {
        ui.set_width(gutter_w);
        ui.spacing_mut().item_spacing.y = 0.0;
        // Rows must be exactly `row_h`; the defaults pad them to 24px.
        ui.spacing_mut().interact_size.y = 0.0;
        ui.spacing_mut().button_padding = egui::Vec2::ZERO;
        // Start where the TextEdit's frame puts the first text row.
        ui.add_space(text_edit_no_frame().inner_margin.top as f32);
        for d in display {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                match d.fold {
                    FoldState::Open | FoldState::Closed => {
                        let glyph = if matches!(d.fold, FoldState::Open) {
                            "▼"
                        } else {
                            "▶"
                        };
                        let resp = ui.add_sized(
                            [chevron_w, row_h],
                            egui::Button::new(
                                egui::RichText::new(glyph)
                                    .color(muted())
                                    .font(egui::FontId::monospace(10.0)),
                            )
                            .frame(false),
                        );
                        let label = if matches!(d.fold, FoldState::Open) {
                            "Fold block"
                        } else {
                            "Unfold block"
                        };
                        paint_focus_ring(ui, &resp);
                        name_control(&resp, label);
                        if resp.on_hover_text(label).clicked() {
                            toggle_fold = Some(d.line_no);
                        }
                    }
                    FoldState::None => ui.add_space(chevron_w),
                }
                ui.add_sized(
                    [gutter_w - chevron_w, row_h],
                    egui::Label::new(
                        egui::RichText::new(format!("{:>3}", d.line_no))
                            .color(tokens().placeholder)
                            .font(egui::FontId::monospace(12.5)),
                    ),
                );
            });
        }
    });
    toggle_fold
}

fn response_find_scroll_target_rect(
    text_rect: egui::Rect,
    line_idx: usize,
    line_height: f32,
) -> egui::Rect {
    let y = text_rect.top() + line_idx as f32 * line_height;
    egui::Rect::from_min_size(
        egui::pos2(text_rect.left(), y),
        egui::vec2(1.0, line_height),
    )
}

fn response_find_active_match_line(text: &str, query: &str, active_match: usize) -> Option<usize> {
    if query.is_empty() {
        return None;
    }

    // Same fold-aware matcher as the highlight layouter — the three
    // consumers (count, active line, painted ranges) must agree or the
    // counter points at matches the view never painted (issue #84).
    let query_lc = query.to_lowercase();
    let mut cursor = 0usize;
    let mut seen = 0usize;

    while let Some((start, end)) = crate::snippet::find_ci_from(text, cursor, &query_lc) {
        if seen == active_match {
            return Some(text[..start].bytes().filter(|b| *b == b'\n').count());
        }
        seen += 1;
        cursor = end;
    }

    None
}

fn count_case_insensitive_matches(text: &str, query: &str) -> usize {
    if query.is_empty() {
        return 0;
    }
    // This runs every frame while the find bar is open — the count is
    // cached so a frame with an unchanged body + query does no O(body) work.
    let fp = body_fingerprint(text);
    let cached = RENDER_CACHES.with(|caches| match &caches.borrow().match_count {
        Some((cfp, cq, count)) if *cfp == fp && cq == query => Some(*count),
        _ => None,
    });
    if let Some(count) = cached {
        return count;
    }
    let query_lc = query.to_lowercase();
    let mut count = 0usize;
    let mut cursor = 0usize;
    while let Some((_, end)) = crate::snippet::find_ci_from(text, cursor, &query_lc) {
        count += 1;
        cursor = end;
    }
    RENDER_CACHES.with(|caches| {
        caches.borrow_mut().match_count = Some((fp, query.to_string(), count));
    });
    count
}

fn next_search_match_index(current: usize, match_count: usize, backward: bool) -> usize {
    if match_count == 0 {
        0
    } else if backward {
        current.checked_sub(1).unwrap_or(match_count - 1)
    } else {
        (current + 1) % match_count
    }
}

fn effective_body_view(
    selected: BodyView,
    is_json: bool,
    is_html: bool,
    is_sse: bool,
    has_diff_snapshot: bool,
) -> BodyView {
    let mut effective = selected;
    if !is_json && matches!(effective, BodyView::Json | BodyView::Tree) {
        effective = BodyView::Raw;
    }
    if matches!(effective, BodyView::Preview) && !is_html {
        effective = BodyView::Raw;
    }
    if matches!(effective, BodyView::Events) && !is_sse {
        effective = BodyView::Raw;
    }
    if is_sse && matches!(effective, BodyView::Json | BodyView::Tree) {
        effective = BodyView::Raw;
    }
    if matches!(effective, BodyView::Diff) && !has_diff_snapshot {
        effective = BodyView::Raw;
    }
    effective
}

fn render_body_view_selector(
    ui: &mut egui::Ui,
    current: &mut BodyView,
    effective: BodyView,
    _is_sse: bool,
    _is_html: bool,
    _has_diff_snapshot: bool,
    _event_count: usize,
) {
    // Specialized renderers still exist for restored state and fallback
    // compatibility, but M1 exposes only the core Body views here.
    let _retained_modes = [BodyView::Preview, BodyView::Events, BodyView::Diff];
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for view in [BodyView::Json, BodyView::Tree, BodyView::Raw] {
            let selected = effective == view;
            let label = body_view_label(view, 0);
            let resp = ui
                .add(
                    egui::Button::new(egui::RichText::new(label).size(13.0).color(if selected {
                        text()
                    } else {
                        muted()
                    }))
                    .fill(egui::Color32::TRANSPARENT)
                    .stroke(egui::Stroke::NONE)
                    .corner_radius(egui::CornerRadius::same(6))
                    .min_size(egui::vec2(54.0, 28.0)),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            paint_focus_ring(ui, &resp);
            if selected {
                let y = resp.rect.bottom() - 1.0;
                ui.painter().line_segment(
                    [
                        egui::pos2(resp.rect.left() + 8.0, y),
                        egui::pos2(resp.rect.right() - 8.0, y),
                    ],
                    egui::Stroke::new(2.5_f32, accent()),
                );
            }
            if resp.clicked() {
                *current = view;
            }
        }
    });
}

fn body_view_label(view: BodyView, event_count: usize) -> String {
    match view {
        BodyView::Json => "JSON".to_string(),
        BodyView::Tree => "Tree".to_string(),
        BodyView::Preview => "Preview".to_string(),
        BodyView::Events => format!("Events ({})", event_count),
        BodyView::Diff => "Diff".to_string(),
        BodyView::Raw => "Raw".to_string(),
    }
}

/// Per-displayed-row state for the JSON folding viewer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FoldState {
    /// Line is not the opener of any multi-line block.
    None,
    /// Line opens a multi-line block and is currently expanded.
    Open,
    /// Line opens a multi-line block and is currently collapsed.
    Closed,
}

struct DisplayLine {
    /// Original 1-based line number in `response_text`. Used for
    /// gutter rendering and as the stable key in `folded_response_lines`.
    line_no: u32,
    /// What the layouter should render for this row. For folded
    /// openers, this is `<opener line> …}` (or `…]`); for hidden
    /// inner lines we don't push a `DisplayLine` at all.
    content: String,
    fold: FoldState,
}

/// Walk the JSON body once and pair every `{`/`[` opener with its
/// matching `}`/`]` closer. Returns `opener_line → closer_line` (both
/// 1-based) only for pairs that span more than one line — single-line
/// `{}` or `[]` aren't worth a fold chevron.
///
/// String-aware (skips braces inside `"…"`); does not validate JSON,
/// just trusts that the body is well-formed enough for fold ranges to
/// be meaningful. Pretty-printed serde output always is.
fn compute_json_fold_pairs(text: &str) -> HashMap<u32, u32> {
    let mut pairs: HashMap<u32, u32> = HashMap::new();
    let mut stack: Vec<u32> = Vec::new();
    let mut line: u32 = 1;
    let mut in_string = false;
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if in_string {
            match c {
                b'\\' => {
                    // Skip the escaped char so e.g. `\"` doesn't end
                    // the string. Newline mid-string isn't legal in
                    // JSON, but if the body has one anyway we still
                    // want to track it.
                    if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                        line += 1;
                    }
                    i += 2;
                    continue;
                }
                b'"' => in_string = false,
                b'\n' => line += 1,
                _ => {}
            }
        } else {
            match c {
                b'\n' => line += 1,
                b'"' => in_string = true,
                b'{' | b'[' => stack.push(line),
                b'}' | b']' => {
                    if let Some(open_line) = stack.pop() {
                        if line > open_line {
                            pairs.insert(open_line, line);
                        }
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    pairs
}

/// Apply the user's fold set to the original text and emit the list
/// of rows the gutter + layouter should render. Folded openers get a
/// `…}` / `…]` placeholder appended so the row visually summarises
/// the hidden block (same idea as Postman / VSCode); the inner lines
/// are simply omitted.
fn build_folded_display(
    text: &str,
    pairs: &HashMap<u32, u32>,
    folded: &std::collections::HashSet<u32>,
) -> Vec<DisplayLine> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out: Vec<DisplayLine> = Vec::with_capacity(lines.len());
    let mut skip_until: Option<u32> = None;
    for (idx, line) in lines.iter().enumerate() {
        let line_no = (idx + 1) as u32;
        if let Some(end) = skip_until {
            if line_no <= end {
                continue;
            }
            skip_until = None;
        }
        let is_opener = pairs.contains_key(&line_no);
        if is_opener && folded.contains(&line_no) {
            let closer = pairs[&line_no];
            let trimmed = line.trim_end();
            let suffix = if trimmed.ends_with('{') {
                " …}"
            } else if trimmed.ends_with('[') {
                " …]"
            } else {
                " …"
            };
            out.push(DisplayLine {
                line_no,
                content: format!("{}{}", line, suffix),
                fold: FoldState::Closed,
            });
            skip_until = Some(closer);
        } else {
            out.push(DisplayLine {
                line_no,
                content: line.to_string(),
                fold: if is_opener {
                    FoldState::Open
                } else {
                    FoldState::None
                },
            });
        }
    }
    out
}

/// Render one SSE event as a collapsible row: a chip header with
/// `#N event-type · time · ids` and the data payload beneath. JSON
/// payloads get pretty-printed with monospace formatting; other text
/// renders verbatim. Expanded by default for the latest event.
fn render_event_row(ui: &mut egui::Ui, idx: usize, ev: &crate::sse::SseEvent, total: usize) {
    let event_label = ev.event_type.as_deref().unwrap_or("message");
    let default_open = idx + 1 == total; // latest is expanded
    let id = egui::Id::unique(("sse_event", idx, ev.timestamp_ms));

    egui::Frame::NONE
        .fill(panel_dark())
        .corner_radius(egui::CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(10, 6))
        .stroke(egui::Stroke::new(1.0_f32, border()))
        .show(ui, |ui| {
            egui::CollapsingHeader::new(header_richtext(idx + 1, event_label, ev))
                .id_salt(id)
                .default_open(default_open)
                .show(ui, |ui| {
                    ui.add_space(2.0);
                    if let Some(id_val) = &ev.id {
                        ui.label(
                            egui::RichText::new(format!("id: {}", id_val))
                                .color(muted())
                                .size(11.0)
                                .monospace(),
                        );
                    }
                    if let Some(retry) = ev.retry_ms {
                        ui.label(
                            egui::RichText::new(format!("retry: {} ms", retry))
                                .color(muted())
                                .size(11.0)
                                .monospace(),
                        );
                    }
                    let data_pretty = match serde_json::from_str::<serde_json::Value>(&ev.data) {
                        Ok(v) => {
                            serde_json::to_string_pretty(&v).unwrap_or_else(|_| ev.data.clone())
                        }
                        Err(_) => ev.data.clone(),
                    };
                    let mut data_ref: &str = &data_pretty;
                    let h = data_pretty.lines().count().clamp(1, 14) as f32 * 16.0 + 10.0;
                    ui.add_sized(
                        egui::vec2(ui.available_width(), h),
                        egui::TextEdit::multiline(&mut data_ref)
                            .frame(text_edit_no_frame())
                            .desired_width(f32::INFINITY)
                            .font(egui::TextStyle::Monospace),
                    );
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let copy = ui
                                .small_button(
                                    egui::RichText::new("Copy data").size(11.0).color(muted()),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            if copy.clicked() {
                                ui.ctx().copy_text(ev.data.clone());
                            }
                        });
                    });
                });
        });
}

fn render_response_summary(
    ui: &mut egui::Ui,
    status: &str,
    headers: &[(String, String)],
    body: &str,
    is_json: bool,
    view: BodyView,
) {
    if body.is_empty() {
        return;
    }

    let Some(summary) = classify_response_summary(status, headers, body, is_json, view) else {
        return;
    };

    egui::Frame::NONE
        .fill(summary.tint.linear_multiply(0.12))
        .stroke(egui::Stroke::new(
            1.0_f32,
            summary.tint.linear_multiply(0.45),
        ))
        .corner_radius(egui::CornerRadius::same(7))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.label(
                    egui::RichText::new(if summary.is_error {
                        egui_phosphor::regular::WARNING
                    } else {
                        egui_phosphor::regular::INFO
                    })
                    .size(15.0)
                    .color(summary.tint),
                );
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(summary.headline)
                            .size(12.5)
                            .strong()
                            .color(text()),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(summary.detail)
                            .size(11.5)
                            .color(muted()),
                    );
                });
            });
        });
    ui.add_space(8.0);
}

struct ResponseSummary {
    headline: String,
    detail: String,
    tint: egui::Color32,
    is_error: bool,
}

fn classify_response_summary(
    status: &str,
    headers: &[(String, String)],
    body: &str,
    is_json: bool,
    view: BodyView,
) -> Option<ResponseSummary> {
    if body.is_empty() {
        return None;
    }

    let status_code = status
        .split_whitespace()
        .next()
        .and_then(|s| s.parse::<u16>().ok());
    let is_error = status_code.map(|code| code >= 400).unwrap_or(false);
    let is_html = crate::html_preview::is_html(headers, body);
    let content_type = content_type(headers).unwrap_or("unknown");
    let is_structured_view = matches!(view, BodyView::Json | BodyView::Tree);

    if !is_error && !is_html && is_json {
        return None;
    }

    let looks_like_cloudflare = is_cloudflare_challenge(headers, body);
    let tint = if is_error {
        status_color(status)
    } else if is_html {
        tokens().warning
    } else {
        muted()
    };
    let headline = if looks_like_cloudflare {
        "Cloudflare challenge returned instead of API data"
    } else if is_error && is_html {
        "Request returned an HTML error page"
    } else if is_error {
        "Request completed with an error status"
    } else if is_html {
        "HTML response detected"
    } else if is_structured_view {
        "Response is not valid JSON"
    } else {
        "Non-JSON response"
    };
    let detail = if looks_like_cloudflare {
        format!(
            "Status: {}. Prefer official API auth, service tokens, or allowlisting; browser session cookies are sensitive.",
            status
        )
    } else if is_html {
        format!(
            "Content-Type: {}. Raw keeps the original body.",
            content_type
        )
    } else if !is_json {
        format!(
            "Content-Type: {}. JSON and Tree views are unavailable; Raw shows the original body.",
            content_type
        )
    } else {
        "Inspect the response body and headers for details.".to_string()
    };

    Some(ResponseSummary {
        headline: headline.to_string(),
        detail,
        tint,
        is_error,
    })
}

fn content_type(headers: &[(String, String)]) -> Option<&str> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-type"))
        .map(|(_, v)| v.as_str())
}

/// Collapsing-header label for an SSE event row: `#12 event-type ·
/// HH:MM:SS.mmm`. The event type is accent-colored so streams with
/// mixed events (e.g. `message` vs `error`) are scannable at a glance.
fn header_richtext(n: usize, event_type: &str, ev: &crate::sse::SseEvent) -> egui::RichText {
    let ts = format_event_ts(ev.timestamp_ms);
    egui::RichText::new(format!("#{}  {}  ·  {}", n, event_type, ts))
        .size(12.5)
        .color(text())
}

fn format_event_ts(ms: u64) -> String {
    let secs = (ms / 1000) % 86400;
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    let millis = ms % 1000;
    format!("{:02}:{:02}:{:02}.{:03}", h, m, s, millis)
}

/// Split an error chain from `format_request_error` into the root cause
/// (the last `caused by:` line) and the first line as context. Without a
/// cause the first line is the detail. Copy still copies the whole chain.
fn error_detail(s: &str) -> (String, Option<String>) {
    let first = s
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or(s)
        .trim_start_matches("Error:")
        .trim()
        .to_string();
    let root = s
        .lines()
        .rev()
        .find_map(|l| l.trim().strip_prefix("caused by:"))
        .map(|l| l.trim().to_string());
    match root {
        Some(root) if !root.is_empty() => (root, Some(first).filter(|f| !f.is_empty())),
        _ => (
            first
                .trim_start_matches("error sending request for url")
                .trim()
                .to_string(),
            None,
        ),
    }
}

/// Error detail pill. Red/amber-tinted rounded bar with an icon,
/// a bold prefix (`Error:` / `Cancelled:`), then the detail.
///
/// One galley wrapped to the available width sizes the pill, so the
/// parent `vertical_centered` can centre it and long errors wrap.
fn render_error_pill(ui: &mut egui::Ui, tint: egui::Color32, prefix: &str, detail: &str) {
    let max_chars = 90;
    let trimmed = if detail.chars().count() > max_chars {
        let cut: String = detail.chars().take(max_chars).collect();
        format!("{}…", cut)
    } else {
        detail.to_string()
    };
    let padding = egui::vec2(12.0, 8.0);
    let stroke = egui::Stroke::new(1.0_f32, tint.linear_multiply(0.55));
    let format = |font_id: egui::FontId, color: egui::Color32| egui::TextFormat {
        font_id,
        color,
        valign: egui::Align::Center,
        ..Default::default()
    };
    let mut job = egui::text::LayoutJob::default();
    job.append(
        egui_phosphor::regular::WARNING,
        0.0,
        format(egui::FontId::proportional(15.0), tint),
    );
    job.append(prefix, 6.0, format(egui::FontId::monospace(12.5), tint));
    job.append(&trimmed, 6.0, format(egui::FontId::monospace(12.0), text()));
    job.wrap.max_width = (ui.available_width() - 2.0 * (padding.x + stroke.width)).max(0.0);
    let galley = ui.fonts_mut(|f| f.layout_job(job));

    let size = galley.size() + 2.0 * (padding + egui::Vec2::splat(stroke.width));
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect(
            rect,
            egui::CornerRadius::same(6),
            tint.linear_multiply(0.22),
            stroke,
            egui::StrokeKind::Inside,
        );
        let text_pos = rect.min + padding + egui::Vec2::splat(stroke.width);
        ui.painter().galley(text_pos, galley, text());
    }
}

// Hand-drawn paint_unplugged_plug and paint_warning_icon removed —
// replaced by Phosphor icon font glyphs (WIFI_SLASH, PROHIBIT, WARNING).

#[cfg(test)]
mod tests {
    use super::*;

    fn pretty(v: serde_json::Value) -> String {
        serde_json::to_string_pretty(&v).unwrap()
    }

    #[test]
    fn fold_pairs_simple_object() {
        // Pretty-printed `{ "a": 1 }` is three lines:
        //   1: {
        //   2:   "a": 1
        //   3: }
        // The opener is line 1, closer is line 3.
        let text = pretty(serde_json::json!({ "a": 1 }));
        let pairs = compute_json_fold_pairs(&text);
        assert_eq!(pairs.get(&1), Some(&3));
        assert_eq!(pairs.len(), 1);
    }

    #[test]
    fn fold_pairs_nested_object_and_array() {
        let text = pretty(serde_json::json!({
            "outer": {
                "inner": [1, 2, 3]
            }
        }));
        let pairs = compute_json_fold_pairs(&text);
        // Three openers — outer object, inner object, inner array —
        // each must point at its own closer line. We don't pin exact
        // line numbers because pretty-print formatting could shift
        // by one across serde versions; we just check that every
        // opener has a strictly-greater closer and the count is right.
        assert_eq!(pairs.len(), 3);
        for (open, close) in &pairs {
            assert!(
                close > open,
                "closer {} must come after opener {}",
                close,
                open
            );
        }
    }

    #[test]
    fn fold_pairs_single_line_blocks_excluded() {
        // Single-line `{}` and `[]` have nothing to fold — the closer
        // sits on the same line as the opener, so we don't record
        // the pair.
        let pairs = compute_json_fold_pairs("{}");
        assert!(pairs.is_empty());

        let pairs = compute_json_fold_pairs("{ \"empty\": [] }");
        assert!(pairs.is_empty());
    }

    #[test]
    fn fold_pairs_braces_inside_strings_ignored() {
        // The `{` and `]` inside the string value must NOT be parsed
        // as structure. Without string-awareness we'd mis-match the
        // brace stack and produce wrong pairs.
        let text = "{\n  \"note\": \"contains { and ] chars\"\n}";
        let pairs = compute_json_fold_pairs(text);
        assert_eq!(pairs.get(&1), Some(&3));
        assert_eq!(pairs.len(), 1);
    }

    #[test]
    fn fold_pairs_escaped_quote_does_not_close_string() {
        // `\"` inside a string must not terminate it — otherwise we'd
        // start treating subsequent `{` as structure mid-string.
        let text = "{\n  \"q\": \"he said \\\"hi\\\" then {\"\n}";
        let pairs = compute_json_fold_pairs(text);
        assert_eq!(pairs.get(&1), Some(&3));
        assert_eq!(pairs.len(), 1);
    }

    #[test]
    fn fold_pairs_empty_text() {
        let pairs = compute_json_fold_pairs("");
        assert!(pairs.is_empty());
    }

    #[test]
    fn effective_body_view_preserves_json_preference_for_json_body() {
        assert!(matches!(
            effective_body_view(BodyView::Json, true, false, false, false),
            BodyView::Json
        ));
        assert!(matches!(
            effective_body_view(BodyView::Tree, true, false, false, false),
            BodyView::Tree
        ));
    }

    #[test]
    fn effective_body_view_falls_back_to_raw_for_html_when_json_selected() {
        assert!(matches!(
            effective_body_view(BodyView::Json, false, true, false, false),
            BodyView::Raw
        ));
        assert!(matches!(
            effective_body_view(BodyView::Tree, false, true, false, false),
            BodyView::Raw
        ));
    }

    #[test]
    fn effective_body_view_falls_back_to_raw_for_unavailable_optional_views() {
        assert!(matches!(
            effective_body_view(BodyView::Preview, false, false, false, false),
            BodyView::Raw
        ));
        assert!(matches!(
            effective_body_view(BodyView::Events, false, false, false, false),
            BodyView::Raw
        ));
        assert!(matches!(
            effective_body_view(BodyView::Diff, true, false, false, false),
            BodyView::Raw
        ));
    }

    #[test]
    fn effective_body_view_falls_back_to_raw_for_sse_when_json_selected() {
        assert!(matches!(
            effective_body_view(BodyView::Json, true, false, true, false),
            BodyView::Raw
        ));
        assert!(matches!(
            effective_body_view(BodyView::Tree, true, false, true, false),
            BodyView::Raw
        ));
    }

    #[test]
    fn effective_body_view_keeps_requested_diff_when_snapshot_exists() {
        assert!(matches!(
            effective_body_view(BodyView::Diff, true, false, false, true),
            BodyView::Diff
        ));
    }

    #[test]
    fn response_summary_is_quiet_for_json_success() {
        let summary = classify_response_summary(
            "200 OK",
            &[("content-type".to_string(), "application/json".to_string())],
            "{\"ok\":true}",
            true,
            BodyView::Json,
        );
        assert!(summary.is_none());
    }

    #[test]
    fn cloudflare_fronted_page_is_not_a_challenge() {
        // jsonplaceholder's docs page: served via Cloudflare and loading
        // its email-obfuscation script, but a normal 200 HTML page.
        let summary = classify_response_summary(
            "200 OK",
            &[
                ("content-type".to_string(), "text/html".to_string()),
                ("server".to_string(), "cloudflare".to_string()),
            ],
            "<!DOCTYPE html><html><head><title>JSONPlaceholder</title></head><body>\
             <script src=\"/cdn-cgi/scripts/5c5dd728/cloudflare-static/email-decode.min.js\"></script>\
             </body></html>",
            false,
            BodyView::Raw,
        )
        .unwrap();
        assert_eq!(summary.headline, "HTML response detected");
    }

    #[test]
    fn cf_mitigated_header_marks_a_challenge() {
        let headers = [("cf-mitigated".to_string(), "challenge".to_string())];
        assert!(is_cloudflare_challenge(&headers, "<html></html>"));
    }

    #[test]
    fn response_summary_calls_out_cloudflare_challenge() {
        let summary = classify_response_summary(
            "403 Forbidden",
            &[("content-type".to_string(), "text/html".to_string())],
            "<!doctype html><title>Just a moment...</title><script src=\"/cdn-cgi/challenge-platform/h/b/orchestrate/jsch/v1\"></script>Cloudflare",
            false,
            BodyView::Json,
        )
        .unwrap();
        assert_eq!(
            summary.headline,
            "Cloudflare challenge returned instead of API data"
        );
        assert!(summary.detail.contains("official API auth"));
        assert!(summary.detail.contains("session cookies are sensitive"));
        assert!(summary.is_error);
    }

    #[test]
    fn response_summary_reports_invalid_json_view() {
        let summary = classify_response_summary(
            "200 OK",
            &[("content-type".to_string(), "text/plain".to_string())],
            "ok",
            false,
            BodyView::Json,
        )
        .unwrap();
        assert_eq!(summary.headline, "Response is not valid JSON");
        assert!(summary
            .detail
            .contains("JSON and Tree views are unavailable"));
        assert!(!summary.is_error);
    }

    #[test]
    fn response_summary_explains_plain_text_after_auto_switch() {
        let summary = classify_response_summary(
            "200 OK",
            &[("content-type".to_string(), "text/plain".to_string())],
            "ok",
            false,
            BodyView::Raw,
        )
        .unwrap();
        assert_eq!(summary.headline, "Non-JSON response");
        assert!(summary.detail.contains("Raw shows the original body"));
    }

    #[test]
    fn response_find_width_is_bounded_for_narrow_and_wide_toolbars() {
        assert_eq!(response_find_width(120.0), 120.0);
        assert_eq!(response_find_width(240.0), 240.0);
        assert_eq!(response_find_width(600.0), 360.0);
    }

    #[test]
    fn response_find_row_width_leaves_right_gutter() {
        assert_eq!(response_find_row_width(10.0), 0.0);
        assert_eq!(response_find_row_width(240.0), 228.0);
        assert_eq!(response_find_row_width(600.0), 360.0);
        assert!(response_find_row_width(240.0) <= 240.0 - 12.0);
    }

    #[test]
    fn response_find_inner_width_subtracts_frame_padding() {
        assert_eq!(response_find_inner_width(360.0, 8.0), 344.0);
        assert_eq!(response_find_inner_width(12.0, 8.0), 0.0);
    }

    #[test]
    fn response_find_outer_width_includes_frame_padding() {
        let outer_w = response_find_width(600.0);
        let content_w = response_find_inner_width(outer_w, 8.0);
        assert_eq!(content_w + 16.0, outer_w);
    }

    #[test]
    fn response_find_input_width_reserves_count_and_close_controls() {
        assert_eq!(response_find_input_width(220.0, 0.0, 22.0, 6.0), 192.0);
        assert_eq!(response_find_input_width(220.0, 42.0, 22.0, 12.0), 144.0);
        assert_eq!(response_find_input_width(90.0, 42.0, 22.0, 12.0), 14.0);
        assert_eq!(response_find_input_width(40.0, 42.0, 22.0, 12.0), 0.0);
    }

    #[test]
    fn response_find_count_text_shows_active_and_total() {
        assert_eq!(response_find_count_text("", 0, 0), "");
        assert_eq!(response_find_count_text("ok", 0, 0), "0/0");
        assert_eq!(response_find_count_text("ok", 3, 0), "1/3");
        assert_eq!(response_find_count_text("ok", 3, 2), "3/3");
    }

    #[test]
    fn response_find_active_match_line_tracks_match_position() {
        let text = "cost one\nother\nCOST two and cost three";
        assert_eq!(response_find_active_match_line(text, "cost", 0), Some(0));
        assert_eq!(response_find_active_match_line(text, "cost", 1), Some(2));
        assert_eq!(response_find_active_match_line(text, "cost", 2), Some(2));
        assert_eq!(response_find_active_match_line(text, "cost", 3), None);
        assert_eq!(response_find_active_match_line(text, "", 0), None);
    }

    #[test]
    fn response_find_scroll_target_uses_line_height() {
        let rect = egui::Rect::from_min_size(egui::pos2(20.0, 100.0), egui::vec2(300.0, 80.0));
        let target = response_find_scroll_target_rect(rect, 4, 18.0);
        assert_eq!(target.left(), 20.0);
        assert_eq!(target.top(), 172.0);
        assert_eq!(target.height(), 18.0);
    }

    #[test]
    fn response_find_enter_navigation_wraps() {
        assert_eq!(next_search_match_index(0, 0, false), 0);
        assert_eq!(next_search_match_index(0, 3, false), 1);
        assert_eq!(next_search_match_index(2, 3, false), 0);
        assert_eq!(next_search_match_index(0, 3, true), 2);
        assert_eq!(next_search_match_index(2, 3, true), 1);
    }

    // -- Per-frame cache / fingerprint tests -----------------------------
    // Each test runs on its own thread (Rust test harness default), so
    // the thread-local caches start empty per test.

    #[test]
    fn body_fingerprint_detects_in_place_content_change() {
        // Reuse one allocation (same buffer ptr, same len) with new
        // content — the edge hash must still change, otherwise a new
        // response landing in a reused buffer would show stale data.
        let mut s = String::with_capacity(64);
        s.push_str("aaaa");
        let fp1 = body_fingerprint(&s);
        s.clear();
        s.push_str("bbbb");
        let fp2 = body_fingerprint(&s);
        assert_eq!(fp1.len, fp2.len);
        assert_ne!(fp1, fp2);
    }

    #[test]
    fn body_fingerprint_detects_edge_change_in_large_body() {
        // Bodies larger than 2×4 KB only sample the edges; a change
        // in the last byte must still flip the fingerprint even when
        // ptr and len are identical.
        let n = 20_000;
        let mut s = String::with_capacity(n);
        s.push_str(&"a".repeat(n));
        let fp1 = body_fingerprint(&s);
        s.truncate(n - 1);
        s.push('b');
        let fp2 = body_fingerprint(&s);
        assert_eq!(fp1.ptr, fp2.ptr);
        assert_eq!(fp1.len, fp2.len);
        assert_ne!(fp1.edge_hash, fp2.edge_hash);
    }

    #[test]
    fn body_fingerprint_detects_middle_change_same_edges() {
        // Same len, same first/last 4 KB, difference only mid-body —
        // the recycled-allocation case where ptr+len+edges all collide
        // (fixed-shape JSON re-polled with one middle field changed).
        let n = 40_000;
        let mut s = "x".repeat(n);
        let fp1 = body_fingerprint(&s);
        s.replace_range(n / 2..n / 2 + 1, "y");
        let fp2 = body_fingerprint(&s);
        assert_eq!(fp1.ptr, fp2.ptr);
        assert_eq!(fp1.len, fp2.len);
        assert_ne!(fp1.edge_hash, fp2.edge_hash);
    }

    #[test]
    fn body_fingerprint_differs_on_length_change() {
        let s = "abc".to_string();
        let t = "abcd".to_string();
        assert_ne!(body_fingerprint(&s), body_fingerprint(&t));
    }

    #[test]
    fn cached_json_parse_hits_and_invalidates() {
        let valid = "{\"ok\":true}".to_string();
        let first = cached_json_parse(&valid).expect("valid JSON must parse");
        let second = cached_json_parse(&valid).expect("cache hit must still be Some");
        // Same Rc back = the parse was not redone.
        assert!(Rc::ptr_eq(&first, &second));
        assert_eq!(first["ok"], serde_json::Value::Bool(true));

        // A different (non-JSON) body must invalidate — and the
        // failed parse is cached as None, not retried forever.
        let invalid = "not json".to_string();
        assert!(cached_json_parse(&invalid).is_none());
        assert!(cached_json_parse(&invalid).is_none());

        // Back to the valid body: recomputed, correct again.
        let third = cached_json_parse(&valid).expect("must reparse after eviction");
        assert_eq!(third["ok"], serde_json::Value::Bool(true));
    }

    #[test]
    fn cached_json_parse_empty_body_is_none() {
        assert!(cached_json_parse("").is_none());
    }

    #[test]
    fn cached_folded_display_tracks_body_and_fold_state() {
        let body = pretty(serde_json::json!({ "a": { "b": 1 } }));
        let no_folds = std::collections::HashSet::new();

        let open = cached_folded_display(&body, &no_folds);
        assert_eq!(open.joined, body);
        let open_again = cached_folded_display(&body, &no_folds);
        assert!(Rc::ptr_eq(&open, &open_again));

        // Folding line 1 must invalidate (fold revision changed) and
        // collapse everything into the opener row.
        let mut folds = std::collections::HashSet::new();
        folds.insert(1u32);
        let closed = cached_folded_display(&body, &folds);
        assert_eq!(closed.display.len(), 1);
        assert!(closed.joined.ends_with("…}"));

        // Unfolding restores the full display.
        let reopened = cached_folded_display(&body, &no_folds);
        assert_eq!(reopened.joined, body);
    }

    #[test]
    fn fold_set_hash_changes_with_content_not_insertion_order() {
        let mut a = std::collections::HashSet::new();
        a.insert(1u32);
        a.insert(2u32);
        let mut b = std::collections::HashSet::new();
        b.insert(2u32);
        b.insert(1u32);
        assert_eq!(fold_set_hash(&a), fold_set_hash(&b));

        let mut c = std::collections::HashSet::new();
        c.insert(3u32);
        assert_ne!(fold_set_hash(&a), fold_set_hash(&c));
        assert_ne!(
            fold_set_hash(&a),
            fold_set_hash(&std::collections::HashSet::new())
        );
    }

    #[test]
    fn cached_diff_hits_and_invalidates_on_body_change() {
        let before = "a\nb".to_string();
        let after = "a\nc".to_string();
        let first = cached_diff(&before, &after);
        assert_eq!((first.added, first.removed), (1, 1));
        let second = cached_diff(&before, &after);
        assert!(Rc::ptr_eq(&first, &second));

        // New "after" body → recompute with fresh counts.
        let after2 = "a\nb".to_string();
        let third = cached_diff(&before, &after2);
        assert_eq!((third.added, third.removed), (0, 0));
    }

    #[test]
    fn count_case_insensitive_matches_is_correct_through_cache() {
        let body = "Foo bar FOO baz foo".to_string();
        assert_eq!(count_case_insensitive_matches(&body, "foo"), 3);
        // Cache hit path returns the same answer.
        assert_eq!(count_case_insensitive_matches(&body, "foo"), 3);
        // Query change invalidates the count cache.
        assert_eq!(count_case_insensitive_matches(&body, "bar"), 1);
        assert_eq!(count_case_insensitive_matches(&body, ""), 0);
        // Body change invalidates too.
        let body2 = "foo".to_string();
        assert_eq!(count_case_insensitive_matches(&body2, "foo"), 1);
    }

    fn run_central(
        ctx: &egui::Context,
        width: f32,
        mut add: impl FnMut(&mut egui::Ui),
    ) -> Vec<egui::epaint::ClippedShape> {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, 2000.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| add(ui));
        });
        out.textures_delta.clear();
        out.shapes
    }

    #[test]
    fn json_gutter_rows_line_up_with_body_text() {
        let body = serde_json::to_string_pretty(&serde_json::json!({
            "items": (0..30).map(|i| serde_json::json!({"id": i})).collect::<Vec<_>>()
        }))
        .unwrap();
        let folded = cached_folded_display(&body, &std::collections::HashSet::new());
        for theme in [Theme::Dark, Theme::Light, Theme::Postman] {
            let ctx = egui::Context::default();
            apply_style(&ctx, theme);
            let mut row_h = 0.0;
            let shapes = run_central(&ctx, 900.0, |ui| {
                row_h = response_body_line_height(ui);
                ui.horizontal_top(|ui| {
                    render_json_gutter(ui, &folded.display, 60.0, row_h);
                    let mut buf: &str = &folded.joined;
                    let mut layouter =
                        |ui: &egui::Ui, s: &dyn egui::TextBuffer, _wrap_width: f32| {
                            let mut job = build_json_layout_job_content_only_with_search_active(
                                s.as_str(),
                                "",
                                None,
                            );
                            job.wrap.max_width = f32::INFINITY;
                            ui.fonts_mut(|f| f.layout_job(job))
                        };
                    ui.add(
                        egui::TextEdit::multiline(&mut buf)
                            .frame(text_edit_no_frame())
                            .desired_width(f32::INFINITY)
                            .font(egui::TextStyle::Monospace)
                            .layouter(&mut layouter),
                    );
                });
            });
            let text_rows: Vec<f32> = shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.job.text == folded.joined => {
                        Some(t.galley.rows.iter().map(|r| t.pos.y + r.pos.y).collect())
                    }
                    _ => None,
                })
                .expect("body text drawn");
            let gutter_y = |line_no: u32| {
                let label = format!("{:>3}", line_no);
                shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        egui::Shape::Text(t) if t.galley.job.text == label => Some(t.pos.y),
                        _ => None,
                    })
                    .expect("gutter number drawn")
            };
            let last = folded.display.len() - 1;
            assert!(last > 50);
            assert_eq!(row_h, text_rows[1] - text_rows[0], "{theme:?} find pitch");
            for i in [0, 1, last] {
                let line_no = folded.display[i].line_no;
                assert!(
                    (gutter_y(line_no) - text_rows[i]).abs() < 0.5,
                    "{theme:?} line {line_no}: gutter {} vs text {}",
                    gutter_y(line_no),
                    text_rows[i]
                );
            }
        }
    }

    #[test]
    fn error_pill_wraps_and_centres_in_a_narrow_panel() {
        let ctx = egui::Context::default();
        apply_style(&ctx, Theme::Dark);
        let detail = "error sending request for url (https://api.example.com/v1/accounts): \
                      client error (Connect): tcp connect error: Connection refused (os error 61)";
        let mut area = egui::Rect::NOTHING;
        let shapes = run_central(&ctx, 500.0, |ui| {
            area = ui.max_rect();
            ui.vertical_centered(|ui| {
                render_error_pill(ui, tokens().danger, "Error:", detail);
            });
        });
        let (text_rect, rows) = shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.job.text.contains("Error:") => {
                    Some((t.visual_bounding_rect(), t.galley.rows.len()))
                }
                _ => None,
            })
            .expect("pill text drawn");
        let pill = shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Rect(r) if r.fill == tokens().danger.linear_multiply(0.22) => {
                    Some(r.rect)
                }
                _ => None,
            })
            .expect("pill background drawn");
        assert!(
            pill.contains_rect(text_rect),
            "text {text_rect:?} outside pill {pill:?}"
        );
        assert!(rows > 1, "long error should wrap");
        assert!(
            pill.right() <= area.right() && pill.left() >= area.left(),
            "pill {pill:?} outside {area:?}"
        );
        assert!(
            (pill.center().x - area.center().x).abs() <= 1.0,
            "pill centre {} vs panel centre {}",
            pill.center().x,
            area.center().x
        );
    }

    #[test]
    fn failed_request_detail_names_the_refused_connection() {
        let port = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let url = format!("http://127.0.0.1:{port}/");
        let err = crate::net::build_runtime()
            .block_on(reqwest::Client::new().get(&url).send())
            .expect_err("nothing listens on the port");
        let (detail, context) = error_detail(&crate::net::format_request_error(&err));
        assert!(
            detail.to_lowercase().contains("refused"),
            "detail should name the cause, got {detail:?}"
        );
        assert!(context.expect("url line kept").contains(&url));
    }

    #[test]
    fn cancel_message_without_cause_is_the_detail() {
        assert_eq!(
            error_detail("Request was cancelled by the user."),
            ("Request was cancelled by the user.".to_string(), None)
        );
    }
}
