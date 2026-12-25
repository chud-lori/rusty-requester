//! Left sidebar: collection / folder tree, environment picker, history
//! view, and the top-level "new collection / import / export / search"
//! toolbar. All methods are `impl ApiClient` so they have direct
//! access to state.

use crate::model::*;
use crate::privacy::redact_url_query_and_fragment;
use crate::theme::*;
use crate::widgets::*;
use crate::ApiClient;
use eframe::egui;
use uuid::Uuid;

impl ApiClient {
    pub(crate) fn render_sidebar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("sidebar")
            .default_size(320.0)
            .size_range(320.0..=320.0)
            .resizable(false)
            // Re-enabled — we now paint the sidebar with `panel_dark()`
            // (elevated card) which is BRIGHTER than the central canvas
            // in both themes. That gives a visible hierarchy (card lifts
            // off the canvas) so the separator line is no longer the
            // only cue between panels.
            .show_separator_line(true)
            .frame(
                egui::Frame::NONE
                    .fill(panel_dark())
                    // On macOS, extra top padding so the traffic-light
                    // window controls — now overlaid on our chrome via
                    // `set_macos_titlebar_transparent` — don't collide
                    // with the "Rusty Requester" header row.
                    .inner_margin(egui::Margin {
                        left: 12,
                        right: 12,
                        top: if cfg!(target_os = "macos") { 32 } else { 12 },
                        bottom: 12,
                    }),
            )
            .show(ui, |ui| {
                // Defensive floor — paint the full sidebar rect before any
                // children, so scroll tracks / code editors etc. don't
                // surface with egui-default near-black fills. Uses
                // `panel_dark()` so sub-regions match the sidebar card
                // color, not the central-panel canvas.
                ui.painter()
                    .rect_filled(ui.max_rect(), egui::CornerRadius::ZERO, panel_dark());
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let icon = self.app_icon.clone();
                    // The "update available" pill stays visible for the whole session.
                    brand_header(
                        ui,
                        icon.as_ref(),
                        "Rusty Requester",
                        concat!("v", env!("CARGO_PKG_VERSION")),
                        |ui| {
                            if let Some(latest) = self.update_available.clone() {
                                // Hide the pill once the user has
                                // explicitly dismissed THIS version —
                                // avoids pill-fatigue for people who
                                // defer updates. Reappears when a
                                // newer tag shows up.
                                let suppressed =
                                    self.state.settings.dismissed_update_version.as_deref()
                                        == Some(latest.as_str());
                                if !suppressed {
                                    // Phosphor arrow glyph — egui's bundled
                                    // font lacks U+2191 (↑) and renders it
                                    // as a tofu square.
                                    let pill = egui::Button::new(
                                        egui::RichText::new(format!(
                                            "{} {}",
                                            egui_phosphor::regular::ARROW_UP,
                                            latest
                                        ))
                                        .size(tokens().fs_caption)
                                        .strong()
                                        .color(tokens().on_accent),
                                    )
                                    .fill(tokens().accent_fill)
                                    .stroke(egui::Stroke::NONE)
                                    .corner_radius(egui::CornerRadius::same(4))
                                    .min_size(egui::vec2(0.0, 18.0));
                                    let pill_resp = ui
                                        .add(pill)
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text("Click to see update instructions");
                                    paint_focus_ring(ui, &pill_resp);
                                    if pill_resp.clicked() {
                                        self.show_update_modal = true;
                                    }
                                    // Small ✕ to dismiss just this
                                    // version's pill without opening
                                    // the modal. Uses Phosphor X.
                                    let dismiss = egui::Button::new(
                                        egui::RichText::new(egui_phosphor::regular::X)
                                            .size(tokens().fs_caption)
                                            .color(muted()),
                                    )
                                    .fill(egui::Color32::TRANSPARENT)
                                    .stroke(egui::Stroke::NONE)
                                    .min_size(egui::vec2(14.0, 18.0));
                                    let dismiss_resp = ui
                                        .add(dismiss)
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text("Dismiss (reappears on next version)");
                                    paint_focus_ring(ui, &dismiss_resp);
                                    name_control(&dismiss_resp, "Dismiss update notice");
                                    if dismiss_resp.clicked() {
                                        self.state.settings.dismissed_update_version =
                                            Some(latest.clone());
                                        self.save_state();
                                    }
                                }
                            }
                        },
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_btn(
                            ui,
                            egui_phosphor::regular::GEAR,
                            "Settings (timeout, body cap, proxy, TLS)",
                        )
                        .clicked()
                        {
                            self.editing_settings = self.state.settings.clone();
                            self.show_settings_modal = true;
                        }
                    });
                });
                self.render_environment_picker(ui);
                ui.add_space(8.0);
                // Tab toggle. Use fixed-size Buttons so the width doesn't
                // shift. Active state is a bottom accent line, matching the
                // request/response tab language without a heavy filled pill.
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let v = self.sidebar_view;
                    let tab_size = egui::vec2(130.0, 24.0);
                    let coll_label = format!("Collections ({})", self.state.folders.len());
                    let coll_selected = v == SidebarView::Collections;
                    let coll_btn = egui::Button::new(
                        egui::RichText::new(coll_label)
                            .font(font_medium(tokens().fs_body))
                            .color(if coll_selected { text() } else { muted() }),
                    )
                    .stroke(egui::Stroke::NONE)
                    .min_size(tab_size);
                    let coll_resp =
                        add_ghost_button(ui, coll_btn).on_hover_cursor(egui::CursorIcon::PointingHand);
                    paint_focus_ring(ui, &coll_resp);
                    if coll_selected {
                        let y = coll_resp.rect.bottom() - 1.0;
                        ui.painter().line_segment(
                            [
                                egui::pos2(coll_resp.rect.left() + 10.0, y),
                                egui::pos2(coll_resp.rect.right() - 10.0, y),
                            ],
                            egui::Stroke::new(2.5_f32, accent()),
                        );
                    }
                    if coll_resp.clicked() {
                        self.sidebar_view = SidebarView::Collections;
                    }

                    let hist_label = format!("History ({})", self.state.history.len());
                    let hist_selected = v == SidebarView::History;
                    let hist_btn = egui::Button::new(
                        egui::RichText::new(hist_label)
                            .font(font_medium(tokens().fs_body))
                            .color(if hist_selected { text() } else { muted() }),
                    )
                    .stroke(egui::Stroke::NONE)
                    .min_size(tab_size);
                    let hist_resp =
                        add_ghost_button(ui, hist_btn).on_hover_cursor(egui::CursorIcon::PointingHand);
                    paint_focus_ring(ui, &hist_resp);
                    if hist_selected {
                        let y = hist_resp.rect.bottom() - 1.0;
                        ui.painter().line_segment(
                            [
                                egui::pos2(hist_resp.rect.left() + 10.0, y),
                                egui::pos2(hist_resp.rect.right() - 10.0, y),
                            ],
                            egui::Stroke::new(2.5_f32, accent()),
                        );
                    }
                    if hist_resp.clicked() {
                        self.sidebar_view = SidebarView::History;
                    }
                });
                ui.add_space(8.0);
                if self.sidebar_view == SidebarView::History {
                    self.render_history_view(ui);
                    return;
                }

                if ui
                    .add_sized(
                        [ui.available_width(), 28.0],
                        primary_button(&format!(
                            "{}  New Collection",
                            egui_phosphor::regular::PLUS
                        )),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    self.state.folders.push(Folder {
                        id: Uuid::new_v4().to_string(),
                        name: format!("Collection {}", self.state.folders.len() + 1),
                        requests: vec![],
                        subfolders: vec![],
                        description: String::new(),
                        sync: SyncConfig::default(),
                    });
                    self.save_state();
                }

                ui.add_space(6.0);

                let mut action_import_file = false;
                let mut action_paste_curl = false;
                let mut action_export_json = false;
                let mut action_export_yaml = false;
                let mut action_open_sync = false;

                ui.horizontal(|ui| {
                    let btn_w = (ui.available_width() - 6.0) / 2.0;
                    ui.menu_button(
                        egui::RichText::new(format!(
                            "{} Import",
                            egui_phosphor::regular::TRAY_ARROW_DOWN
                        ))
                        .size(tokens().fs_body)
                        .color(text()),
                        |ui| {
                            ui.set_min_width(200.0);
                            if ui.button("Import collection file...").clicked() {
                                action_import_file = true;
                                ui.close();
                            }
                            if ui.button("Paste cURL command...").clicked() {
                                action_paste_curl = true;
                                ui.close();
                            }
                            ui.separator();
                            if ui.button("Workspace Sync...").clicked() {
                                action_open_sync = true;
                                ui.close();
                            }
                        },
                    )
                    .response
                    .on_hover_text("Import JSON / YAML / Postman / cURL");
                    let _ = btn_w;

                    ui.menu_button(
                        egui::RichText::new(format!(
                            "{} Export",
                            egui_phosphor::regular::TRAY_ARROW_UP
                        ))
                        .size(tokens().fs_body)
                        .color(text()),
                        |ui| {
                            ui.set_min_width(200.0);
                            let enabled = !self.state.folders.is_empty();
                            if ui
                                .add_enabled(enabled, egui::Button::new("Export all as JSON..."))
                                .clicked()
                            {
                                action_export_json = true;
                                ui.close();
                            }
                            if ui
                                .add_enabled(enabled, egui::Button::new("Export all as YAML..."))
                                .clicked()
                            {
                                action_export_yaml = true;
                                ui.close();
                            }
                            ui.separator();
                            if ui.button("Workspace Sync...").clicked() {
                                action_open_sync = true;
                                ui.close();
                            }
                        },
                    );
                });

                // Defer file-dialog actions to the next frame so the menu
                // popup has a chance to close visibly before `rfd` blocks
                // the main thread. The blocking dialog otherwise freezes
                // the menu in its "open" state on screen.
                if action_import_file {
                    self.pending_import = true;
                }
                if action_paste_curl {
                    self.show_paste_modal = true;
                    self.paste_curl_text.clear();
                    self.paste_error.clear();
                }
                if action_export_json {
                    self.pending_export_json = true;
                }
                if action_export_yaml {
                    self.pending_export_yaml = true;
                }
                if action_open_sync {
                    self.open_sync_or_settings();
                }

                ui.add_space(10.0);

                let search_frame = egui::Frame::NONE
                    .fill(sunken())
                    .corner_radius(egui::CornerRadius::same(4))
                    .inner_margin(egui::Margin::symmetric(10, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(
                                egui::RichText::new(egui_phosphor::regular::MAGNIFYING_GLASS)
                                    .size(14.0)
                                    .color(muted()),
                            );

                            // Always reserve the close-button slot (visible
                            // or phantom) so the sidebar width never shifts.
                            let clear_w = 22.0;
                            let spacing = ui.spacing().item_spacing.x;
                            let search_w = (ui.available_width() - clear_w - spacing).max(80.0);
                            let search_resp = ui.add_sized(
                                [search_w, 22.0],
                                egui::TextEdit::singleline(&mut self.search_query)
                                    .hint_text(hint("Search requests"))
                                    .frame(text_edit_no_frame()),
                            );
                            if self.focus_search_next_frame {
                                self.focus_search_next_frame = false;
                                search_resp.request_focus();
                            }
                            if self.search_query.is_empty() {
                                ui.allocate_exact_size(
                                    egui::vec2(20.0, 20.0),
                                    egui::Sense::hover(),
                                );
                            } else if close_x_button(ui, "Clear search").clicked() {
                                self.search_query.clear();
                            }
                            search_resp.has_focus()
                        })
                        .inner
                    });
                if search_frame.inner {
                    ui.painter().rect_stroke(
                        search_frame.response.rect,
                        egui::CornerRadius::same(4),
                        egui::Stroke::new(1.0_f32, accent()),
                        egui::StrokeKind::Inside,
                    );
                }
                if !self.search_query.is_empty() {
                    let total =
                        count_matches(&self.state.folders, &self.search_query.to_lowercase());
                    ui.label(
                        egui::RichText::new(format!("{} match(es)", total))
                            .size(tokens().fs_caption)
                            .color(muted()),
                    );
                }

                ui.add_space(6.0);

                // Thin floating scrollbar — `floating = true` in the
                // global style (theme.rs) keeps it from reserving a
                // width column, so we can show the bar without the
                // "sidebar resizing on pointer move" jitter we used
                // to hit with `VisibleWhenNeeded` + non-floating.
                egui::ScrollArea::vertical()
                    .id_salt("sidebar_scroll")
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(
                        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                    )
                    .show(ui, |ui| {
                        if self.state.folders.is_empty() {
                            empty_state(
                                ui,
                                egui_phosphor::regular::FOLDER_SIMPLE,
                                "No collections yet",
                                "A collection groups saved requests. Create one above, or import a file or a cURL command.",
                                None,
                            );
                        }

                        let folders = self.state.folders.clone();
                        let query = self.search_query.to_lowercase();
                        for folder in &folders {
                            if !query.is_empty() && !folder_matches(folder, &query) {
                                continue;
                            }
                            self.render_folder(ui, folder, vec![folder.id.clone()], 0);
                        }
                    });
            });
    }

    fn render_environment_picker(&mut self, ui: &mut egui::Ui) {
        section_header(ui, "Environment", None);
        ui.horizontal(|ui| {
            let active_name = self
                .state
                .active_env_id
                .as_ref()
                .and_then(|id| self.state.environments.iter().find(|e| &e.id == id))
                .map(|e| e.name.clone())
                .unwrap_or_else(|| "No environment".to_string());
            egui::ComboBox::from_id_salt("env_picker")
                .selected_text(
                    egui::RichText::new(active_name)
                        .size(tokens().fs_body)
                        .color(text()),
                )
                .width(ui.available_width() - 40.0)
                .show_ui(ui, |ui| {
                    let mut new_id: Option<Option<String>> = None;
                    if ui
                        .selectable_label(self.state.active_env_id.is_none(), "No environment")
                        .clicked()
                    {
                        new_id = Some(None);
                    }
                    for env in &self.state.environments {
                        let selected = self.state.active_env_id.as_deref() == Some(&env.id);
                        if ui.selectable_label(selected, &env.name).clicked() {
                            new_id = Some(Some(env.id.clone()));
                        }
                    }
                    if let Some(v) = new_id {
                        self.state.active_env_id = v;
                        self.save_state();
                    }
                });
            if icon_btn(ui, egui_phosphor::regular::GEAR, "Manage environments").clicked() {
                self.show_env_modal = true;
                if self.selected_env_for_edit.is_none() {
                    self.selected_env_for_edit =
                        self.state.environments.first().map(|e| e.id.clone());
                }
            }
        });
    }

    fn render_history_view(&mut self, ui: &mut egui::Ui) {
        if self.state.history.is_empty() {
            empty_state(
                ui,
                egui_phosphor::regular::CLOCK_COUNTER_CLOCKWISE,
                "No requests sent yet",
                "Requests you send appear here, newest first.",
                None,
            );
            return;
        }
        let mut clear = false;
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!(
                    "{} entries (newest first)",
                    self.state.history.len()
                ))
                .size(tokens().fs_caption)
                .color(muted()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .small_button(
                        egui::RichText::new("Clear")
                            .size(tokens().fs_caption)
                            .color(danger_red()),
                    )
                    .clicked()
                {
                    clear = true;
                }
            });
        });
        ui.add_space(4.0);

        if clear {
            self.state.history.clear();
            self.save_state();
            return;
        }

        let mut reopen: Option<(HttpMethod, String)> = None;
        egui::ScrollArea::vertical()
            .id_salt("history_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let entries = self.state.history.clone();
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs() as i64);
                for entry in &entries {
                    let sc = status_color(&entry.status);
                    let (rect, resp) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 50.0),
                        egui::Sense::click(),
                    );
                    let resp = resp.on_hover_text("Open in a new tab");
                    if resp.clicked() {
                        reopen = Some((entry.method.clone(), entry.url.clone()));
                    }
                    if ui.is_rect_visible(rect) {
                        if resp.hovered() {
                            ui.painter()
                                .rect_filled(rect, egui::CornerRadius::same(4), hover());
                        }

                        let method_left = rect.left() + 8.0;
                        let method_y = rect.top() + 17.0;
                        paint_method_tag(
                            ui.painter(),
                            egui::pos2(method_left, method_y),
                            &entry.method,
                        );

                        // Status + time on the right
                        let info = format!("{}  ·  {}ms", entry.status, entry.time_ms);
                        ui.painter().text(
                            egui::pos2(method_left + METHOD_SLOT_W + 6.0, method_y),
                            egui::Align2::LEFT_CENTER,
                            info,
                            egui::FontId::proportional(tokens().fs_caption),
                            sc,
                        );
                        ui.painter().text(
                            egui::pos2(rect.right() - 8.0, method_y),
                            egui::Align2::RIGHT_CENTER,
                            age_label(now, entry.timestamp),
                            egui::FontId::proportional(tokens().fs_caption),
                            muted(),
                        );

                        // URL beneath
                        let url_font = egui::FontId::proportional(tokens().fs_body);
                        let max_w = rect.width() - 16.0;
                        let redacted_url = redact_url_query_and_fragment(&entry.url);
                        let elided = elide(&redacted_url, max_w, &url_font, ui);
                        ui.painter().text(
                            egui::pos2(rect.left() + 8.0, rect.top() + 33.0),
                            egui::Align2::LEFT_TOP,
                            elided,
                            url_font,
                            text(),
                        );
                    }
                    ui.add_space(2.0);
                }
            });
        if let Some((method, url)) = reopen {
            self.new_draft_request_with(method, url);
        }
    }

    pub(crate) fn render_folder(
        &mut self,
        ui: &mut egui::Ui,
        folder: &Folder,
        path: Vec<String>,
        depth: usize,
    ) {
        // Folder headers match the request rows below them.
        ui.spacing_mut().interact_size.y = ROW_HEIGHT;
        let is_renaming = self.renaming_folder_id.as_ref() == Some(&folder.id);
        let query = self.search_query.to_lowercase();
        let searching = !query.is_empty();

        // Visually separate collections (top-level) from folders (nested):
        //   • collections render without a folder glyph — just the chevron
        //     and a strong-weight name.
        //   • subfolders render with a small painter-drawn folder icon
        //     between the chevron and the name, so users can tell them
        //     apart at a glance (matching Postman / Insomnia).
        // A custom `.icon(...)` fn replaces CollapsingHeader's default
        // triangle too, because egui's default icon uses a glyph that
        // renders as tofu on some font setups — painter shapes are
        // always font-safe.
        let header_text = if is_renaming {
            String::new()
        } else {
            folder.name.clone()
        };
        let is_collection = depth == 0;
        let name_prefix = if is_collection || is_renaming {
            String::new()
        } else {
            // Reserve ~20px for the painter-drawn folder icon. Three
            // space chars were too narrow at 13pt, so the first letter
            // of the name overlapped the icon (see `paint_folder_icon`
            // call below — its center sits at rect.left() + 24).
            "      ".to_string()
        };
        // Open state lives in `state.collapsed_folders`, not egui memory —
        // egui memory is per-session, which reopened every collection on launch.
        let persisted_open = !self.state.collapsed_folders.contains(&folder.id);
        let right_edge = folder_row_right_edge(ui);
        let mut header = folder_header(
            ui,
            egui::RichText::new(format!("{}{}", name_prefix, header_text))
                .font(font_medium(tokens().fs_body))
                .color(text()),
            right_edge,
        )
        .id_salt(&folder.id)
        .open(Some(persisted_open))
        .icon(paint_folder_chevron);
        if searching {
            header = header.open(Some(true));
        }
        // Reveal-from-tab: if a tab click queued a sidebar reveal and
        // this folder lies on the path to that request, force the
        // header open so the row becomes visible. `path` is the chain
        // of folder ids from root to here; the request lives under
        // `reveal.0` (its folder path), so `path` must be a prefix.
        if let Some((target_path, _)) = &self.reveal_in_sidebar_pending {
            if path.len() <= target_path.len() && target_path.starts_with(path.as_slice()) {
                header = header.open(Some(true));
            }
        }
        // Buttons-as-context: use right-click on the folder header to
        // add a request, add a subfolder, rename, duplicate, delete, etc.
        // Track what was chosen so we can apply it after the header closure.
        let mut action_add_request = false;
        let header_response = header.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut to_delete: Option<String> = None;
            let mut to_duplicate: Option<String> = None;
            let mut to_move: Option<String> = None;
            for (i, req) in folder.requests.iter().enumerate() {
                if searching
                    && !request_matches(req, &query)
                    && !folder.name.to_lowercase().contains(&query)
                {
                    continue;
                }
                let is_selected = self.selected_request_id.as_ref() == Some(&req.id);
                // Shadow the outer `is_renaming` (which is for the folder
                // header) with one keyed on this request's id. Without this
                // shadow the row would fall back to the folder's flag and
                // the rename TextEdit would never appear.
                let is_renaming = !self.rename_in_tab
                    && self.renaming_request_id.as_deref() == Some(req.id.as_str());

                // Compact row, also a drag source and drop target for
                // reordering inside this folder. "Move to…" handles other folders.
                // While the row is being renamed the row itself must NOT
                // sense clicks/drags: it sits under the rename TextEdit and
                // any click landing on the parts of the row the TextEdit
                // doesn't cover (the method slot, the padding around the
                // input) would steal focus from the TextEdit and cancel the
                // rename. Hover-only here means those clicks hit nothing and
                // the input keeps focus.
                let row_sense = if is_renaming {
                    egui::Sense::hover()
                } else {
                    egui::Sense::click_and_drag()
                };
                // The rename field paints the name, so the row leaves it blank.
                let row = ListRow {
                    label: if is_renaming { "" } else { &req.name },
                    leading: RowLeading::Method(&req.method),
                    trailing: None,
                    selected: is_selected,
                    indent: 0.0,
                };
                let resp = list_row(ui, row, row_sense);
                let rect = resp.rect;

                // Reveal-from-tab: if a tab click queued a reveal and
                // this is the target row, scroll it into view and
                // clear the flag so subsequent frames stop scrolling.
                // Ancestor folders are already force-opened above, so
                // by the time we render this row the row is in the
                // layout tree.
                let is_reveal_target = self
                    .reveal_in_sidebar_pending
                    .as_ref()
                    .map(|(p, id)| p == &path && id == &req.id)
                    .unwrap_or(false);
                if is_reveal_target {
                    resp.scroll_to_me(Some(egui::Align::Center));
                    self.reveal_in_sidebar_pending = None;
                }

                // Mark this row as the drag source the moment a drag
                // starts. `dnd_set_drag_payload` carries the row's
                // identity to the eventual drop site.
                if resp.drag_started() {
                    egui::DragAndDrop::set_payload::<DragPayload>(
                        ui.ctx(),
                        DragPayload {
                            folder_path: path.clone(),
                            request_id: req.id.clone(),
                            from_index: i,
                        },
                    );
                }
                // While being dragged, paint a faint accent border so
                // users see what's moving.
                if egui::DragAndDrop::has_payload_of_type::<DragPayload>(ui.ctx()) && resp.dragged()
                {
                    ui.painter().rect_stroke(
                        rect,
                        egui::CornerRadius::same(4),
                        egui::Stroke::new(1.5_f32, accent()),
                        egui::StrokeKind::Middle,
                    );
                }
                // While *another* row is being dragged and the pointer is
                // over us, draw the drop indicator and on release, reorder.
                // Final-position semantics: dragging DOWN lands the row
                // below the hovered one, so the line goes on the bottom
                // edge there — a top line would point one slot too high.
                if resp.hovered() && egui::DragAndDrop::has_payload_of_type::<DragPayload>(ui.ctx())
                {
                    let any_dragged = ui.ctx().input(|i| i.pointer.any_down());
                    if any_dragged {
                        let moving_down = egui::DragAndDrop::payload::<DragPayload>(ui.ctx())
                            .map(|p| p.folder_path == path && p.from_index < i)
                            .unwrap_or(false);
                        let y = if moving_down {
                            rect.bottom() - 1.0
                        } else {
                            rect.top() + 1.0
                        };
                        ui.painter().line_segment(
                            [
                                egui::pos2(rect.left() + 4.0, y),
                                egui::pos2(rect.right() - 4.0, y),
                            ],
                            egui::Stroke::new(2.0_f32, accent()),
                        );
                    }
                }
                if let Some(payload) = resp.dnd_release_payload::<DragPayload>() {
                    if payload.folder_path == path && payload.from_index != i {
                        self.reorder_request_in_folder(&path, payload.from_index, i);
                    }
                }

                // Inline rename TextEdit over the name slot only
                if is_renaming {
                    // Field covers the name column, not the method badge; the
                    // row underneath senses nothing (see row_sense above), so
                    // a click on the badge area is inert rather than a cancel.
                    let edit_rect = egui::Rect::from_min_max(
                        egui::pos2(rect.left() + 8.0 + METHOD_SLOT_W, rect.top() + 2.0),
                        egui::pos2(rect.right() - 6.0, rect.bottom() - 2.0),
                    );
                    // Quiet treatment: elevated fill + low-alpha accent ring.
                    ui.painter()
                        .rect_filled(edit_rect, egui::CornerRadius::same(4), elevated());
                    ui.painter().rect_stroke(
                        edit_rect,
                        egui::CornerRadius::same(4),
                        egui::Stroke::new(1.0_f32, with_alpha(accent(), 140)),
                        egui::StrokeKind::Middle,
                    );
                    // Keep the clickable area of the input flush with the
                    // painted box (only a 2px visual gutter), so clicking
                    // anywhere that *looks* like the field places the caret
                    // instead of landing next to it.
                    let inner = edit_rect.shrink2(egui::vec2(2.0, 1.0));
                    let edit_resp = ui.put(
                        inner,
                        egui::TextEdit::singleline(&mut self.rename_request_text)
                            .desired_width(inner.width())
                            .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(4, 0)))
                            .text_color(text())
                            .align(egui::Align2::LEFT_CENTER)
                            .font(egui::FontId::proportional(tokens().fs_body)),
                    );
                    // Hold the flag until focus lands — a one-shot request can
                    // fire while the context menu is closing and be dropped (Linux).
                    if self.request_rename_focus_pending {
                        if edit_resp.has_focus() {
                            caret_at_end(ui.ctx(), edit_resp.id, &self.rename_request_text);
                            self.request_rename_focus_pending = false;
                        } else {
                            edit_resp.request_focus();
                        }
                    }
                    let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
                    // Commit on `lost_focus()`: egui's singleline TextEdit
                    // de-focuses in the SAME frame Enter fires, so an
                    // `enter && has_focus()` check would see
                    // `has_focus() == false` and silently drop the commit —
                    // the rename appeared to do nothing. (Issue #16.)
                    // Escape always discards. Enter and click-away both
                    // commit: losing focus by clicking elsewhere used to
                    // throw the edit away, which reads as "the rename did
                    // nothing" — commit instead, like Finder/Postman.
                    if escape {
                        self.renaming_request_id = None;
                    } else if edit_resp.lost_focus() {
                        let id = req.id.clone();
                        let new_name = self.rename_request_text.trim().to_string();
                        if !new_name.is_empty() {
                            self.rename_request(&id, new_name);
                        }
                        self.renaming_request_id = None;
                    }
                } else {
                    // Hand-rolled double-click: if user clicks the same
                    // request row twice within DOUBLE_CLICK_SECS, treat as
                    // a double-click and start rename. Single click opens
                    // the request after a small grace period.
                    if resp.clicked() {
                        const DOUBLE_CLICK_SECS: f64 = 0.4;
                        let now = ui.input(|i| i.time);
                        let is_double = self
                            .last_request_click
                            .as_ref()
                            .map(|(id, t)| id == &req.id && (now - t) < DOUBLE_CLICK_SECS)
                            .unwrap_or(false);
                        if is_double {
                            self.renaming_request_id = Some(req.id.clone());
                            self.rename_request_text = req.name.clone();
                            self.request_rename_focus_pending = true;
                            self.rename_in_tab = false;
                            self.last_request_click = None;
                        } else {
                            self.open_request(path.clone(), req.id.clone());
                            self.last_request_click = Some((req.id.clone(), now));
                        }
                    }
                    let req_id_for_menu = req.id.clone();
                    let req_name_for_menu = req.name.clone();
                    resp.context_menu(|ui| {
                        ui.set_min_width(170.0);
                        if menu_item(ui, egui_phosphor::regular::PENCIL_SIMPLE, "Rename").clicked()
                        {
                            self.renaming_request_id = Some(req_id_for_menu.clone());
                            self.rename_request_text = req_name_for_menu.clone();
                            self.request_rename_focus_pending = true;
                            self.rename_in_tab = false;
                            ui.close();
                        }
                        if menu_item(ui, egui_phosphor::regular::COPY, "Duplicate").clicked() {
                            to_duplicate = Some(req_id_for_menu.clone());
                            ui.close();
                        }
                        if menu_item(ui, egui_phosphor::regular::FOLDER_SIMPLE, "Move to…")
                            .clicked()
                        {
                            to_move = Some(req_id_for_menu.clone());
                            ui.close();
                        }
                        ui.separator();
                        if menu_item_danger(ui, egui_phosphor::regular::TRASH, "Delete").clicked() {
                            to_delete = Some(req_id_for_menu.clone());
                            ui.close();
                        }
                    });
                }
            }

            if let Some(dup_id) = to_duplicate {
                self.selected_folder_path = path.clone();
                let mut new_req_opt = None;
                if let Some(f) = self.get_current_folder_mut() {
                    if let Some(original) = f.requests.iter().find(|r| r.id == dup_id).cloned() {
                        let mut copy = original;
                        copy.id = Uuid::new_v4().to_string();
                        copy.name = format!("{} (copy)", copy.name);
                        new_req_opt = Some(copy.id.clone());
                        f.requests.push(copy);
                    }
                }
                self.save_state();
                if let Some(new_id) = new_req_opt {
                    let p = path.clone();
                    self.open_request(p, new_id);
                    self.show_toast("Request duplicated");
                }
            }

            if let Some(move_id) = to_move {
                self.begin_move_request(move_id, path.clone());
            }

            if let Some(del_id) = to_delete {
                let removed = self.folder_at_path_mut(&path).and_then(|f| {
                    let i = f.requests.iter().position(|r| r.id == del_id)?;
                    Some((i, f.requests.remove(i)))
                });
                self.prune_stale_tabs();
                self.save_state();
                if let Some((i, req)) = removed {
                    self.offer_undo_delete(path.clone(), i, req);
                }
            }

            for subfolder in &folder.subfolders {
                if searching && !folder_matches(subfolder, &query) {
                    continue;
                }
                let mut subpath = path.clone();
                subpath.push(subfolder.id.clone());
                self.render_folder(ui, subfolder, subpath, depth + 1);
            }
        });

        // Flip persisted state on header click; skip while search/reveal
        // force folders open or the rename overlay owns the click.
        if header_response.header_response.clicked()
            && !searching
            && self.reveal_in_sidebar_pending.is_none()
            && !is_renaming
        {
            if persisted_open {
                self.state.collapsed_folders.insert(folder.id.clone());
            } else {
                self.state.collapsed_folders.remove(&folder.id);
            }
            self.save_state();
        }

        // For nested folders, paint a small folder glyph in the leading
        // space we reserved at the front of the header label. The icon
        // goes right after the chevron (~16px wide) and the 6-char
        // prefix keeps the name from overlapping it. Collections
        // (depth == 0) intentionally get no folder icon so it's obvious
        // which rows are top-level.
        if !is_collection && !is_renaming {
            let rect = header_response.header_response.rect;
            let icon_center = egui::pos2(rect.left() + 22.0, rect.center().y);
            ui.painter_at(rect).text(
                icon_center,
                egui::Align2::CENTER_CENTER,
                egui_phosphor::regular::FOLDER_SIMPLE,
                egui::FontId::proportional(14.0),
                muted(),
            );
        }

        if is_renaming {
            // Header rect is tight to the label text. Stretch the rename
            // area to the sidebar's full width so the TextEdit + buttons
            // actually fit. Also: `✓`/`✖` unicode glyphs aren't in egui's
            // bundled font on some systems (tofu rectangles) — use
            // Phosphor CHECK / X which we already ship.
            let header_rect = header_response.header_response.rect;
            let rename_rect = egui::Rect::from_min_max(
                egui::pos2(header_rect.left() + 25.0, header_rect.top()),
                egui::pos2(right_edge - 4.0, header_rect.bottom()),
            );
            let bg = elevated();
            ui.painter()
                .rect_filled(rename_rect.expand(1.0), egui::CornerRadius::same(4), bg);
            ui.painter().rect_stroke(
                rename_rect.expand(1.0),
                egui::CornerRadius::same(4),
                egui::Stroke::new(1.0_f32, with_alpha(accent(), 140)),
                egui::StrokeKind::Middle,
            );
            let mut child_ui = ui.new_child(
                egui::UiBuilder::new().max_rect(rename_rect.shrink2(egui::vec2(6.0, 1.0))),
            );
            child_ui.horizontal(|ui| {
                let (response, confirm, cancel) =
                    folder_rename_row(ui, &mut self.rename_folder_text);
                // Same held-until-focused handoff as the request rename.
                if self.folder_rename_focus_pending {
                    if response.has_focus() {
                        caret_at_end(ui.ctx(), response.id, &self.rename_folder_text);
                        self.folder_rename_focus_pending = false;
                    } else {
                        response.request_focus();
                    }
                }
                let (enter, escape) = ui.input(|i| {
                    (
                        i.key_pressed(egui::Key::Enter),
                        i.key_pressed(egui::Key::Escape),
                    )
                });
                if response.lost_focus() && enter {
                    self.rename_folder(&folder.id, self.rename_folder_text.clone());
                    self.renaming_folder_id = None;
                } else if escape {
                    self.renaming_folder_id = None;
                }
                if confirm {
                    self.rename_folder(&folder.id, self.rename_folder_text.clone());
                    self.renaming_folder_id = None;
                }
                if cancel {
                    self.renaming_folder_id = None;
                }
            });
        } else {
            let folder_id = folder.id.clone();
            let folder_name = folder.name.clone();
            let noun = if depth == 0 { "collection" } else { "folder" };
            let mut start_rename = false;
            let mut delete_folder = false;
            let mut duplicate_folder = false;
            let mut add_subfolder = false;

            // Inline `+` (add request) and `...` (overflow menu) on the
            // right edge of the header — the toolbar pattern from Postman.
            // `header_rect` is tight to the text width, so we pin to the
            // row's right edge for the x position and use the header_rect
            // only for the y center.
            let header_rect = header_response.header_response.rect;
            let (plus_rect, dots_rect) = folder_action_rects(header_rect.center().y, right_edge);

            let plus_id = ui.scope_id().with(("folder_plus", &folder_id));
            let plus_resp = ui
                .interact(plus_rect, plus_id, egui::Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if plus_resp.hovered() {
                ui.painter()
                    .rect_filled(plus_rect, egui::CornerRadius::same(4), hover());
            }
            let plus_color = if plus_resp.hovered() { text() } else { muted() };
            ui.painter().text(
                plus_rect.center(),
                egui::Align2::CENTER_CENTER,
                egui_phosphor::regular::PLUS,
                egui::FontId::proportional(14.0),
                plus_color,
            );
            paint_focus_ring(ui, &plus_resp);
            name_control(&plus_resp, "Add request");
            plus_resp.clone().on_hover_text("Add request");
            if plus_resp.clicked() {
                action_add_request = true;
            }

            let dots_id = ui.scope_id().with(("folder_dots", &folder_id));
            let dots_resp = ui
                .interact(dots_rect, dots_id, egui::Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if dots_resp.hovered() {
                ui.painter()
                    .rect_filled(dots_rect, egui::CornerRadius::same(4), hover());
            }
            let dots_color = if dots_resp.hovered() { text() } else { muted() };
            ui.painter().text(
                dots_rect.center(),
                egui::Align2::CENTER_CENTER,
                egui_phosphor::regular::DOTS_THREE,
                egui::FontId::proportional(14.0),
                dots_color,
            );
            paint_focus_ring(ui, &dots_resp);
            name_control(&dots_resp, "More options");
            dots_resp.clone().on_hover_text("More options");

            let popup_id = ui.scope_id().with(("folder_menu", &folder_id));
            if dots_resp.clicked() {
                egui::Popup::toggle_id(ui.ctx(), popup_id);
            }
            let mut open_overview = false;
            let mut open_collection_settings = false;
            egui::Popup::from_response(&dots_resp)
                .layout(egui::Layout::top_down_justified(egui::Align::LEFT))
                .open_memory(None)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
                .id(popup_id)
                .align(egui::RectAlign::BOTTOM_START)
                .width(dots_resp.rect.width())
                .show(|ui| {
                    ui.set_min_width(ui.available_width());
                    ui.set_min_width(180.0);
                    if menu_item(ui, egui_phosphor::regular::INFO, "Open overview").clicked() {
                        open_overview = true;
                    }
                    if depth == 0
                        && menu_item(ui, egui_phosphor::regular::GEAR, "Collection settings...")
                            .clicked()
                    {
                        open_collection_settings = true;
                    }
                    ui.separator();
                    if menu_item(ui, egui_phosphor::regular::PLUS, "Add request").clicked() {
                        action_add_request = true;
                    }
                    if menu_item(
                        ui,
                        egui_phosphor::regular::FOLDER_SIMPLE_PLUS,
                        if depth == 0 {
                            "Add folder"
                        } else {
                            "Add subfolder"
                        },
                    )
                    .clicked()
                    {
                        add_subfolder = true;
                    }
                    ui.separator();
                    if menu_item(ui, egui_phosphor::regular::PENCIL_SIMPLE, "Rename").clicked() {
                        start_rename = true;
                    }
                    if menu_item(ui, egui_phosphor::regular::COPY, "Duplicate").clicked() {
                        duplicate_folder = true;
                    }
                    ui.separator();
                    if menu_item_danger(
                        ui,
                        egui_phosphor::regular::TRASH,
                        &format!("Delete {}", noun),
                    )
                    .clicked()
                    {
                        delete_folder = true;
                    }
                });

            // Keep the right-click context menu in sync.
            header_response.header_response.context_menu(|ui| {
                ui.set_min_width(180.0);
                if menu_item(ui, egui_phosphor::regular::INFO, "Open overview").clicked() {
                    open_overview = true;
                    ui.close();
                }
                if depth == 0
                    && menu_item(ui, egui_phosphor::regular::GEAR, "Collection settings...")
                        .clicked()
                {
                    open_collection_settings = true;
                    ui.close();
                }
                ui.separator();
                if menu_item(ui, egui_phosphor::regular::PLUS, "Add request").clicked() {
                    action_add_request = true;
                    ui.close();
                }
                if menu_item(
                    ui,
                    egui_phosphor::regular::FOLDER_SIMPLE_PLUS,
                    if depth == 0 {
                        "Add folder"
                    } else {
                        "Add subfolder"
                    },
                )
                .clicked()
                {
                    add_subfolder = true;
                    ui.close();
                }
                ui.separator();
                if menu_item(ui, egui_phosphor::regular::PENCIL_SIMPLE, "Rename").clicked() {
                    start_rename = true;
                    ui.close();
                }
                if menu_item(ui, egui_phosphor::regular::COPY, "Duplicate").clicked() {
                    duplicate_folder = true;
                    ui.close();
                }
                ui.separator();
                if menu_item_danger(
                    ui,
                    egui_phosphor::regular::TRASH,
                    &format!("Delete {}", noun),
                )
                .clicked()
                {
                    delete_folder = true;
                    ui.close();
                }
            });

            // "Add request" — create a new request inside THIS folder and
            // open it as a tab.
            if action_add_request {
                self.selected_folder_path = path.clone();
                let count = folder.requests.len() + 1;
                let new_req = Request {
                    id: Uuid::new_v4().to_string(),
                    name: format!("Request {}", count),
                    description: String::new(),
                    method: HttpMethod::GET,
                    url: "https://api.example.com".to_string(),
                    query_params: vec![],
                    path_params: vec![],
                    headers: vec![],
                    cookies: vec![],
                    body: String::new(),
                    body_ext: None,
                    auth: Auth::None,
                    extractors: vec![],
                    assertions: vec![],
                    source: None,
                };
                let new_id = new_req.id.clone();
                if let Some(f) = self.get_current_folder_mut() {
                    f.requests.push(new_req);
                }
                self.save_state();
                self.open_request(path.clone(), new_id);
            }
            if start_rename {
                self.renaming_folder_id = Some(folder_id.clone());
                self.rename_folder_text = folder_name;
                self.folder_rename_focus_pending = true;
            }
            if add_subfolder {
                let subcount = folder.subfolders.len() + 1;
                if let Some(f) = self.folder_at_path_mut(&path) {
                    f.subfolders.push(Folder {
                        id: Uuid::new_v4().to_string(),
                        name: format!("Folder {}", subcount),
                        requests: vec![],
                        subfolders: vec![],
                        description: String::new(),
                        sync: SyncConfig::default(),
                    });
                }
                self.save_state();
            }
            if duplicate_folder {
                self.duplicate_folder(&folder_id);
            }
            if open_overview {
                self.open_folder_overview(&folder_id);
            }
            if open_collection_settings {
                self.open_collection_settings(&folder_id);
            }
            if delete_folder {
                self.confirm_delete_folder_id = Some(folder_id.clone());
            }
        }
    }

    /// Move the request at `from_index` to `to_index` within the
    /// folder at `path`. No-op if the path doesn't resolve or the
    /// indices are out-of-bounds. Persists immediately.
    pub(crate) fn reorder_request_in_folder(
        &mut self,
        path: &[String],
        from_index: usize,
        to_index: usize,
    ) {
        let Some(folder) = self.folder_at_path_mut(path) else {
            return;
        };
        if from_index >= folder.requests.len() || to_index >= folder.requests.len() {
            return;
        }
        if from_index == to_index {
            return;
        }
        reorder_move(&mut folder.requests, from_index, to_index);
        self.save_state();
    }
}

/// Right edge for folder-row widgets; `max_rect` alone grows with any over-wide row.
fn folder_row_right_edge(ui: &egui::Ui) -> f32 {
    ui.max_rect().right().min(ui.clip_rect().right())
}

/// The "+" and "⋯" button rects on a folder header, pinned to `right_edge`.
fn folder_action_rects(center_y: f32, right_edge: f32) -> (egui::Rect, egui::Rect) {
    let btn_size = egui::vec2(22.0, 22.0);
    let plus_rect = egui::Rect::from_min_size(
        egui::pos2(right_edge - btn_size.x - 4.0, center_y - btn_size.y / 2.0),
        btn_size,
    );
    let dots_rect = egui::Rect::from_min_size(
        egui::pos2(plus_rect.left() - btn_size.x - 2.0, plus_rect.top()),
        btn_size,
    );
    (plus_rect, dots_rect)
}

/// Folder header whose name is cut short with an ellipsis before the action buttons.
fn folder_header<'a>(
    ui: &egui::Ui,
    label: egui::RichText,
    right_edge: f32,
) -> egui::CollapsingHeader<'a> {
    let spacing = ui.spacing();
    let text_left = ui.cursor().left() + spacing.indent;
    let (_, dots_rect) = folder_action_rects(0.0, right_edge);
    let max_w = (dots_rect.left() - spacing.icon_spacing - text_left).max(0.0);
    egui::CollapsingHeader::new(egui::AtomExt::atom_max_width(label, max_w))
}

/// Folder rename field plus confirm and cancel buttons, sized to fit the row.
fn folder_rename_row(ui: &mut egui::Ui, name: &mut String) -> (egui::Response, bool, bool) {
    let btn_size = egui::vec2(22.0, 22.0);
    let edit_width =
        (ui.available_width() - 2.0 * (btn_size.x + ui.spacing().item_spacing.x)).max(80.0);
    let response = ui.add(
        egui::TextEdit::singleline(name)
            .desired_width(edit_width)
            .font(egui::TextStyle::Body)
            .text_color(text())
            .align(egui::Align2::LEFT_CENTER)
            .frame(text_edit_no_frame()),
    );
    let (confirm, cancel) = ui
        .scope(|ui| {
            ui.spacing_mut().button_padding = egui::Vec2::ZERO;
            let confirm = ui
                .add_sized(btn_size, egui::Button::new(egui_phosphor::regular::CHECK))
                .on_hover_text("Rename (Enter)");
            name_control(&confirm, "Rename");
            let cancel = ui
                .add_sized(btn_size, egui::Button::new(egui_phosphor::regular::X))
                .on_hover_text("Cancel (Esc)");
            name_control(&cancel, "Cancel rename");
            (confirm.clicked(), cancel.clicked())
        })
        .inner;
    (response, confirm, cancel)
}

/// App icon beside a title-over-version column; `after_version` adds widgets on the version row.
fn brand_header(
    ui: &mut egui::Ui,
    icon: Option<&egui::TextureHandle>,
    title: &str,
    version: &str,
    after_version: impl FnOnce(&mut egui::Ui),
) {
    if let Some(tex) = icon {
        ui.add(
            egui::Image::from_texture(tex)
                .fit_to_exact_size(egui::vec2(24.0, 24.0))
                .corner_radius(egui::CornerRadius::same(5)),
        );
    }
    ui.vertical(|ui| {
        ui.label(
            egui::RichText::new(title)
                .font(font_semibold(tokens().fs_title))
                .color(text()),
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(
                egui::RichText::new(version)
                    .size(tokens().fs_caption)
                    .color(muted()),
            );
            after_version(ui);
        });
    });
}

/// Age of a history entry for its row, from Unix seconds.
fn age_label(now: i64, then: i64) -> String {
    let secs = (now - then).max(0);
    match secs {
        0..=59 => "just now".to_string(),
        60..=3599 => format!("{} min ago", secs / 60),
        3600..=86399 => format!("{} h ago", secs / 3600),
        _ => format!("{} d ago", secs / 86400),
    }
}

/// Move `items[from_index]` so it lands at `to_index`. Indices are
/// final positions in the vec — no "insert before" adjustment; the
/// old `to_index - 1` when moving right made the last slot
/// unreachable. Callers bounds-check both indices.
#[cfg(test)]
mod tests {
    use super::{age_label, reorder_move};

    #[test]
    fn history_age_reads_in_the_largest_whole_unit() {
        let now = 1_000_000;
        assert_eq!(age_label(now, now - 5), "just now");
        assert_eq!(age_label(now, now - 3 * 60 - 20), "3 min ago");
        assert_eq!(age_label(now, now - 2 * 3600), "2 h ago");
        assert_eq!(age_label(now, now - 3 * 86400), "3 d ago");
        assert_eq!(age_label(now, now + 30), "just now");
    }

    #[test]
    fn reorder_to_last_position() {
        let mut v = vec![1, 2, 3, 4];
        reorder_move(&mut v, 0, 3);
        assert_eq!(v, vec![2, 3, 4, 1]);
    }

    #[test]
    fn reorder_to_first_position() {
        let mut v = vec![1, 2, 3, 4];
        reorder_move(&mut v, 3, 0);
        assert_eq!(v, vec![4, 1, 2, 3]);
    }

    #[test]
    fn reorder_one_step_right() {
        let mut v = vec![1, 2, 3, 4];
        reorder_move(&mut v, 1, 2);
        assert_eq!(v, vec![1, 3, 2, 4]);
    }
}

/// In-flight payload during a request-row drag. Carries enough info
/// for the drop site to identify the source row + same-folder check.
/// `request_id` is informational (could be used for cross-folder
/// drops in the future); same-folder reorder uses `from_index`.
#[derive(Clone, Debug)]
pub(crate) struct DragPayload {
    pub folder_path: Vec<String>,
    #[allow(dead_code)]
    pub request_id: String,
    pub from_index: usize,
}

#[cfg(test)]
mod rename_caret_tests {
    use eframe::egui;

    #[test]
    fn caret_uses_theme_accent_on_every_theme() {
        // egui's default dark-mode caret vanished on the light rename fields.
        let ctx = egui::Context::default();
        for theme in [
            crate::model::Theme::Light,
            crate::model::Theme::Postman,
            crate::model::Theme::Dark,
        ] {
            crate::theme::apply_style(&ctx, theme);
            let caret = ctx.global_style().visuals.text_cursor.stroke;
            assert_eq!(caret.color, crate::theme::accent());
            assert!(caret.width >= 2.0);
        }
    }

    #[test]
    fn rename_caret_sits_at_end_without_selection() {
        let ctx = egui::Context::default();
        let mut text = "http://127.0.0.1:6000/api/v1/web/neighbourhoods/bedok".to_string();
        let mut id = egui::Id::NULL;
        for frame in 0..2 {
            ctx.run_ui(egui::RawInput::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let resp = ui.text_edit_singleline(&mut text);
                    id = resp.id;
                    if frame == 0 {
                        resp.request_focus();
                    } else {
                        crate::widgets::caret_at_end(ui.ctx(), resp.id, &text);
                    }
                });
            })
            .textures_delta
            .clear();
        }
        let range = egui::text_edit::TextEditState::load(&ctx, id)
            .and_then(|s| s.cursor.char_range())
            .expect("cursor range stored");
        let len = text.chars().count();
        assert_eq!(range.primary.index.0, len);
        assert_eq!(range.secondary.index.0, len);
    }
}

#[cfg(test)]
mod brand_header_tests {
    use eframe::egui;

    #[test]
    fn version_left_edge_matches_title() {
        let ctx = egui::Context::default();
        crate::theme::apply_style(&ctx, crate::model::Theme::Dark);
        let icon = ctx.load_texture(
            "icon",
            egui::ColorImage::filled([24, 24], egui::Color32::WHITE),
            egui::TextureOptions::default(),
        );
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.horizontal(|ui| {
                    super::brand_header(ui, Some(&icon), "Rusty Requester", "v0.30.0", |_| {});
                });
            });
        });
        out.textures_delta.clear();
        let text_x = |needle: &str| {
            out.shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.job.text == needle => Some(t.pos.x),
                    _ => None,
                })
                .expect(needle)
        };
        let (title, version) = (text_x("Rusty Requester"), text_x("v0.30.0"));
        assert!(title > 24.0, "title should sit right of the icon");
        assert!(
            (title - version).abs() <= 1.0,
            "title {title} vs version {version}"
        );
    }
}

#[cfg(test)]
mod folder_row_tests {
    use eframe::egui;

    fn run(
        ctx: &egui::Context,
        mut add: impl FnMut(&mut egui::Ui),
    ) -> Vec<egui::epaint::ClippedShape> {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 600.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            egui::Panel::left("sidebar")
                .exact_size(296.0)
                .resizable(false)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| add(ui));
                });
        });
        out.textures_delta.clear();
        out.shapes
    }

    #[test]
    fn folder_buttons_stay_inside_sidebar_with_long_name() {
        let ctx = egui::Context::default();
        crate::theme::apply_style(&ctx, crate::model::Theme::Dark);
        let long = "Customer onboarding and identity verification endpoints v2 (staging)";
        let names = [long, "Billing"];
        let mut rows = Vec::new();
        let mut shapes = Vec::new();
        for _ in 0..2 {
            rows.clear();
            shapes = run(&ctx, |ui| {
                for name in names {
                    let right_edge = super::folder_row_right_edge(ui);
                    let label = egui::RichText::new(name)
                        .font(crate::theme::font_medium(crate::theme::tokens().fs_body));
                    let header = super::folder_header(ui, label, right_edge)
                        .id_salt(name)
                        .show(ui, |_| {});
                    let (plus, dots) = super::folder_action_rects(
                        header.header_response.rect.center().y,
                        right_edge,
                    );
                    rows.push((plus, dots, ui.clip_rect()));
                }
            });
        }
        for (i, (plus, dots, clip)) in rows.iter().enumerate() {
            assert!(
                plus.right() <= clip.right() && dots.left() >= clip.left(),
                "folder {i}: plus {plus:?} dots {dots:?} clip {clip:?}"
            );
        }
        let name_right = shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.job.text.starts_with("Customer") => {
                    Some(t.visual_bounding_rect().right())
                }
                _ => None,
            })
            .expect("long folder name drawn");
        assert!(
            name_right <= rows[0].1.left(),
            "name ends at {name_right}, dots start at {}",
            rows[0].1.left()
        );
    }

    #[test]
    fn folder_rename_row_fits_its_rect() {
        let ctx = egui::Context::default();
        crate::theme::apply_style(&ctx, crate::model::Theme::Dark);
        let mut name = "Customer onboarding".to_string();
        let mut row = egui::Rect::NOTHING;
        let mut bounds = egui::Rect::NOTHING;
        run(&ctx, |ui| {
            let rect = egui::Rect::from_min_size(
                ui.cursor().min + egui::vec2(25.0, 0.0),
                egui::vec2(240.0, 26.0),
            );
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            row = child
                .horizontal(|ui| super::folder_rename_row(ui, &mut name))
                .response
                .rect;
            bounds = rect;
        });
        assert!(
            row.right() <= bounds.right(),
            "rename row right {} overshoots {}",
            row.right(),
            bounds.right()
        );
    }
}
