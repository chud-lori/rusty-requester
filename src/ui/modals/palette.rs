use super::*;

impl ApiClient {
    /// Command palette (⌘P) — fuzzy-find across every request in
    /// every collection and jump to it. Modal Area-based popup with
    /// keyboard-only navigation (↑/↓, Enter to activate, Esc to
    /// dismiss). Matches VS Code / Sublime / fzf-style UX.
    pub(crate) fn render_command_palette(&mut self, ctx: &egui::Context) {
        if !self.show_command_palette {
            return;
        }
        // Build the match list — (path, request, display labels).
        let entries = collect_palette_entries(&self.state.folders);
        let query_lc = self.palette_query.to_lowercase();
        let matches: Vec<&PaletteEntry> = entries
            .iter()
            .filter(|e| {
                if query_lc.is_empty() {
                    true
                } else {
                    fuzzy_contains(&e.haystack_lc, &query_lc)
                }
            })
            .take(200)
            .collect();

        // Clamp selection to the visible matches (in case the user
        // typed and the filter shrunk the list).
        if self.palette_selected >= matches.len() {
            self.palette_selected = matches.len().saturating_sub(1);
        }

        let (enter, esc, arrow_up, arrow_down) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
            )
        });
        if esc {
            self.show_command_palette = false;
            return;
        }
        if arrow_down && !matches.is_empty() {
            self.palette_selected = (self.palette_selected + 1) % matches.len();
        }
        if arrow_up && !matches.is_empty() {
            self.palette_selected = if self.palette_selected == 0 {
                matches.len() - 1
            } else {
                self.palette_selected - 1
            };
        }
        let mut activate: Option<(Vec<String>, String)> = None;
        if enter {
            if let Some(e) = matches.get(self.palette_selected) {
                activate = Some((e.folder_path.clone(), e.request_id.clone()));
            }
        }

        let t = tokens();
        let resp = palette_modal("command_palette", ctx, |ui| {
            let query_resp = palette_search(
                ui,
                &mut self.palette_query,
                "Search requests by name, URL, or method…",
            );
            if self.palette_focus_pending {
                self.palette_focus_pending = false;
                query_resp.request_focus();
            }

            if matches.is_empty() {
                ui.label(
                    egui::RichText::new(format!("No requests match \"{}\"", self.palette_query))
                        .size(t.fs_body)
                        .color(t.muted),
                );
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("palette_scroll")
                    .max_height(PALETTE_LIST_H)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let font = egui::FontId::proportional(t.fs_caption);
                        let path_w = ui.available_width() * 0.45;
                        for (i, m) in matches.iter().enumerate() {
                            let path = elide(&m.collection, path_w, &font, ui);
                            let row = ListRow {
                                label: &m.name,
                                leading: RowLeading::Method(&m.method),
                                trailing: Some(&path),
                                selected: i == self.palette_selected,
                                indent: 0.0,
                            };
                            let resp = list_row(ui, row, egui::Sense::click())
                                .on_hover_text(&m.breadcrumb);
                            if resp.clicked() {
                                activate = Some((m.folder_path.clone(), m.request_id.clone()));
                            }
                        }
                    });
            }
            palette_hint(ui, "open");
        });
        if resp.backdrop_response.clicked() {
            self.show_command_palette = false;
        }
        if let Some((path, req_id)) = activate {
            self.show_command_palette = false;
            self.open_request(path, req_id);
        }
    }

    /// Actions palette (⇧⌘P) — the counterpart to `render_command_palette`.
    /// Same overlay chrome, but the list is `actions::PaletteAction::ALL`
    /// and Enter dispatches through `run_action` instead of opening a
    /// request.
    pub(crate) fn render_actions_palette(&mut self, ctx: &egui::Context) {
        if !self.show_actions_palette {
            return;
        }
        use crate::actions::PaletteAction;
        let query_lc = self.actions_palette_query.to_lowercase();
        let matches: Vec<&PaletteAction> = PaletteAction::ALL
            .iter()
            .filter(|a| {
                if query_lc.is_empty() {
                    true
                } else {
                    fuzzy_contains(&a.haystack_lc(), &query_lc)
                }
            })
            .collect();

        if self.actions_palette_selected >= matches.len() {
            self.actions_palette_selected = matches.len().saturating_sub(1);
        }

        let (enter, esc, arrow_up, arrow_down) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
            )
        });
        if esc {
            self.show_actions_palette = false;
            return;
        }
        if arrow_down && !matches.is_empty() {
            self.actions_palette_selected = (self.actions_palette_selected + 1) % matches.len();
        }
        if arrow_up && !matches.is_empty() {
            self.actions_palette_selected = if self.actions_palette_selected == 0 {
                matches.len() - 1
            } else {
                self.actions_palette_selected - 1
            };
        }
        let mut activate: Option<PaletteAction> = None;
        if enter {
            if let Some(a) = matches.get(self.actions_palette_selected) {
                activate = Some(**a);
            }
        }

        let t = tokens();
        let resp = palette_modal("actions_palette", ctx, |ui| {
            let query_resp = palette_search(ui, &mut self.actions_palette_query, "Run an action…");
            if self.actions_palette_focus_pending {
                self.actions_palette_focus_pending = false;
                query_resp.request_focus();
            }

            if matches.is_empty() {
                ui.label(
                    egui::RichText::new(format!(
                        "No actions match \"{}\"",
                        self.actions_palette_query
                    ))
                    .size(t.fs_body)
                    .color(t.muted),
                );
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("actions_palette_scroll")
                    .max_height(PALETTE_LIST_H)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for (i, a) in matches.iter().enumerate() {
                            let row = ListRow {
                                label: a.label(),
                                leading: RowLeading::Icon(action_icon(**a)),
                                trailing: a.shortcut(),
                                selected: i == self.actions_palette_selected,
                                indent: 0.0,
                            };
                            if list_row(ui, row, egui::Sense::click()).clicked() {
                                activate = Some(**a);
                            }
                        }
                    });
            }
            palette_hint(ui, "run");
        });
        if resp.backdrop_response.clicked() {
            self.show_actions_palette = false;
        }
        if let Some(action) = activate {
            self.show_actions_palette = false;
            self.run_action(action);
        }
    }
}

/// One row in the command palette result list.
struct PaletteEntry {
    folder_path: Vec<String>,
    request_id: String,
    name: String,
    method: HttpMethod,
    /// "Personal / api-v2 · https://…", the row's hover text.
    breadcrumb: String,
    /// "Personal / api-v2", the row's trailing caption.
    collection: String,
    /// Lowercased haystack used by the fuzzy matcher (name + URL +
    /// method + breadcrumb concatenated). Cached so we don't
    /// re-allocate per keystroke.
    haystack_lc: String,
}

fn collect_palette_entries(folders: &[Folder]) -> Vec<PaletteEntry> {
    let mut out = Vec::new();
    for folder in folders {
        walk_palette(
            folder,
            vec![folder.id.clone()],
            folder.name.clone(),
            &mut out,
        );
    }
    out
}

fn walk_palette(
    folder: &Folder,
    path: Vec<String>,
    breadcrumb: String,
    out: &mut Vec<PaletteEntry>,
) {
    for r in &folder.requests {
        let haystack = format!("{} {} {} {}", r.name, r.url, r.method, breadcrumb).to_lowercase();
        out.push(PaletteEntry {
            folder_path: path.clone(),
            request_id: r.id.clone(),
            name: r.name.clone(),
            method: r.method.clone(),
            breadcrumb: format!("{} · {}", breadcrumb, r.url),
            collection: breadcrumb.clone(),
            haystack_lc: haystack,
        });
    }
    for sub in &folder.subfolders {
        let mut sub_path = path.clone();
        sub_path.push(sub.id.clone());
        let sub_breadcrumb = format!("{} / {}", breadcrumb, sub.name);
        walk_palette(sub, sub_path, sub_breadcrumb, out);
    }
}

/// Tiny "subsequence" fuzzy matcher — every char of `needle` (already
/// lowercase) must appear somewhere in `haystack` in order. Same
/// algorithm fzf falls back to. Cheap, no scoring, good enough for
/// palette filtering.
fn fuzzy_contains(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let mut chars = needle.chars();
    let mut want = match chars.next() {
        Some(c) => c,
        None => return true,
    };
    for c in haystack.chars() {
        if c == want {
            match chars.next() {
                Some(next) => want = next,
                None => return true,
            }
        }
    }
    false
}

// Ten whole rows before the result list scrolls, so no row is cut off.
const PALETTE_LIST_H: f32 = 10.0 * ROW_HEIGHT;

/// Shared ⌘P / ⇧⌘P shell: no dim backdrop, so the shadow carries the depth.
fn palette_modal(
    id_salt: &str,
    ctx: &egui::Context,
    content: impl FnOnce(&mut egui::Ui),
) -> egui::ModalResponse<()> {
    let t = tokens();
    let id = egui::Id::unique(id_salt);
    let width = 560.0_f32.min(ctx.content_rect().width() - 48.0);
    egui::Modal::new(id)
        .backdrop_color(egui::Color32::TRANSPARENT)
        .area(egui::Modal::default_area(id).anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 80.0)))
        .frame(
            egui::Frame::new()
                .fill(t.panel)
                .stroke(egui::Stroke::new(1.0_f32, t.divider))
                .corner_radius(egui::CornerRadius::same(6))
                .shadow(t.shadow)
                .inner_margin(egui::Margin::same(8)),
        )
        .show(ctx, |ui| {
            ui.set_width(width);
            content(ui);
        })
}

/// Search field with a leading magnifier on the `input` fill.
fn palette_search(ui: &mut egui::Ui, query: &mut String, placeholder: &str) -> egui::Response {
    let t = tokens();
    egui::Frame::new()
        .fill(t.input)
        .corner_radius(egui::CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(egui_phosphor::regular::MAGNIFYING_GLASS)
                        .size(16.0)
                        .color(t.muted),
                );
                ui.add(
                    egui::TextEdit::singleline(query)
                        .hint_text(hint(placeholder))
                        .frame(text_edit_no_frame())
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Body),
                )
            })
            .inner
        })
        .inner
}

fn palette_hint(ui: &mut egui::Ui, enter_verb: &str) {
    // Phosphor arrows: the bundled Inter lacks U+2191 / U+2193.
    ui.label(
        egui::RichText::new(format!(
            "{} {}  navigate    Enter  {}    Esc  dismiss",
            egui_phosphor::regular::ARROW_UP,
            egui_phosphor::regular::ARROW_DOWN,
            enter_verb,
        ))
        .size(tokens().fs_caption)
        .color(tokens().muted),
    );
}

fn action_icon(action: crate::actions::PaletteAction) -> &'static str {
    use crate::actions::PaletteAction as A;
    use egui_phosphor::regular as icon;
    match action {
        A::NewRequest => icon::PLUS,
        A::DuplicateTab => icon::COPY,
        A::CloseTab => icon::X,
        A::TogglePin => icon::PUSH_PIN,
        A::SaveDraft => icon::FLOPPY_DISK,
        A::CopyAsCurl => icon::TERMINAL,
        A::ToggleSnippetPanel => icon::CODE,
        A::NextEnvironment => icon::ARROWS_LEFT_RIGHT,
        A::OpenEnvironments => icon::GLOBE_SIMPLE,
        A::OpenSettings => icon::GEAR,
        A::PasteCurl => icon::CLIPBOARD_TEXT,
        A::OpenCollectionRunner => icon::PLAY,
        A::OpenSync => icon::ARROWS_CLOCKWISE,
        A::ImportCollection => icon::DOWNLOAD_SIMPLE,
        A::CreateBackup => icon::ARCHIVE,
        A::OpenBackups => icon::CLOCK_COUNTER_CLOCKWISE,
        A::ExportJson | A::ExportYaml => icon::EXPORT,
        A::ClearHistory => icon::TRASH,
        A::ToggleSidebarHistory => icon::SIDEBAR,
        A::LoadSample => icon::BOOK_OPEN,
        A::RemoveSample => icon::TRASH_SIMPLE,
        A::ShowAbout => icon::INFO,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_shows_whole_rows() {
        let ctx = egui::Context::default();
        let (mut view_h, mut row_h) = (0.0, 0.0);
        for _ in 0..2 {
            ctx.run_ui(egui::RawInput::default(), |ui| {
                view_h = egui::ScrollArea::vertical()
                    .max_height(PALETTE_LIST_H)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for _ in 0..20 {
                            let row = ListRow {
                                label: "request",
                                leading: RowLeading::None,
                                trailing: None,
                                selected: false,
                                indent: 0.0,
                            };
                            row_h = list_row(ui, row, egui::Sense::click()).rect.height();
                        }
                    })
                    .inner_rect
                    .height();
            })
            .textures_delta
            .clear();
        }
        assert_eq!(view_h, PALETTE_LIST_H);
        assert_eq!(view_h % row_h, 0.0, "{view_h}px list cuts a {row_h}px row");
    }
}
