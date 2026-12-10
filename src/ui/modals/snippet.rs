use super::*;

impl ApiClient {
    pub(crate) fn render_snippet_panel(&mut self, ui: &mut egui::Ui) {
        if !self.show_snippet_panel {
            return;
        }
        let req = match self.get_current_request() {
            Some(r) => r,
            None => {
                self.show_snippet_panel = false;
                return;
            }
        };
        let snippet = render_snippet_redacted(&req, self.snippet_lang);
        let raw_snippet = render_snippet(&req, self.snippet_lang);
        let mut copy_clicked = false;
        let mut copy_raw_clicked = false;
        let mut close_clicked = false;

        egui::Panel::right("snippet_panel")
            .resizable(true)
            .default_size(380.0)
            .size_range(SNIPPET_MIN_W..=snippet_max_width(ui.available_width()))
            .frame(
                egui::Frame::NONE
                    .fill(bg())
                    .inner_margin(egui::Margin::symmetric(10, 10)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Code snippet")
                            .font(font_semibold(tokens().fs_section))
                            .color(text()),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if close_x_button(ui, "Close panel").clicked() {
                            close_clicked = true;
                        }
                        // In the title row: the toolbar below has no spare width at the minimum panel size.
                        if let Some(t0) = self.snippet_copied_at {
                            let now = ui.ctx().input(|i| i.time);
                            let age = now - t0;
                            if age < 1.5 {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} Copied",
                                        egui_phosphor::regular::CHECK
                                    ))
                                    .color(tokens().success)
                                    .size(12.0),
                                );
                                ui.ctx().request_repaint();
                            } else {
                                self.snippet_copied_at = None;
                            }
                        }
                    });
                });
                ui.add_space(6.0);
                (copy_clicked, copy_raw_clicked) = snippet_toolbar(ui, &mut self.snippet_lang);
                ui.add_space(8.0);
                egui::Frame::NONE
                    .fill(panel_dark())
                    .stroke(egui::Stroke::new(1.0_f32, border()))
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(10.0)
                    .show(ui, |ui| {
                        let avail_h = ui.available_height();
                        egui::ScrollArea::vertical()
                            .id_salt("snippet_scroll")
                            .auto_shrink([false, false])
                            .max_height(avail_h)
                            .show(ui, |ui| {
                                let gutter_w = 32.0;
                                ui.horizontal_top(|ui| {
                                    let (gutter, _) = ui.allocate_exact_size(
                                        egui::vec2(gutter_w, 0.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.add_space(6.0);
                                    let mut text = snippet.clone();
                                    let lang = self.snippet_lang;
                                    let mut layouter =
                                        move |ui: &egui::Ui, s: &dyn egui::TextBuffer, wrap_width: f32| {
 let s = s.as_str();
                                            let mut job =
                                                build_snippet_layout_job_content_only(s, lang);
                                            job.wrap.max_width = wrap_width;
                                            ui.fonts_mut(|f| f.layout_job(job))
                                        };
                                    let out = egui::TextEdit::multiline(&mut text)
                                        .code_editor()
                                        .frame(text_edit_no_frame())
                                        .interactive(false)
                                        .desired_width(f32::INFINITY)
                                        .layouter(&mut layouter)
                                        .show(ui);
                                    for (i, top) in line_tops(&out.galley).into_iter().enumerate() {
                                        ui.painter().text(
                                            egui::pos2(gutter.right(), out.galley_pos.y + top),
                                            egui::Align2::RIGHT_TOP,
                                            (i + 1).to_string(),
                                            egui::FontId::monospace(12.5),
                                            muted(),
                                        );
                                    }
                                });
                            });
                    });
            });

        if copy_clicked {
            ui.ctx().copy_text(snippet);
            self.snippet_copied_at = Some(ui.ctx().input(|i| i.time));
        }
        if copy_raw_clicked {
            ui.ctx().copy_text(raw_snippet);
            self.snippet_copied_at = Some(ui.ctx().input(|i| i.time));
        }
        if close_clicked {
            self.show_snippet_panel = false;
        }
    }
}

const SNIPPET_MIN_W: f32 = 280.0;
const SNIPPET_MAX_W: f32 = 600.0;
/// URL bar with Send and Code (468) plus the editor's 10 + 16 side margins.
const EDITOR_MIN_W: f32 = 494.0;

/// Widest the panel may get in `available` width and still leave the editor its minimum.
fn snippet_max_width(available: f32) -> f32 {
    (available - EDITOR_MIN_W).clamp(SNIPPET_MIN_W, SNIPPET_MAX_W)
}

/// Language picker and copy buttons; the picker gives up width so the buttons always fit.
fn snippet_toolbar(ui: &mut egui::Ui, lang: &mut SnippetLang) -> (bool, bool) {
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let copy =
                icon_btn(ui, egui_phosphor::regular::COPY, "Copy redacted snippet").clicked();
            let copy_raw = ui
                .button("Copy raw")
                .on_hover_text("Copy snippet with original values")
                .clicked();
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                egui::ComboBox::from_id_salt("snippet_lang")
                    .selected_text(lang.label())
                    .width(ui.available_width().min(160.0))
                    .show_ui(ui, |ui| {
                        for &l in &[
                            SnippetLang::Curl,
                            SnippetLang::Python,
                            SnippetLang::JavaScript,
                            SnippetLang::HttpieShell,
                        ] {
                            ui.selectable_value(lang, l, l.label());
                        }
                    });
            });
            (copy, copy_raw)
        })
        .inner
    })
    .inner
}

/// Top of each logical line, so a wrapped line pushes the numbers below it down.
fn line_tops(galley: &egui::Galley) -> Vec<f32> {
    let mut tops = vec![];
    let mut starts_line = true;
    for row in &galley.rows {
        if starts_line {
            tops.push(row.pos.y);
        }
        starts_line = row.ends_with_newline;
    }
    tops
}

#[cfg(test)]
mod tests {
    use super::*;

    fn galley(text: &str, wrap_width: f32) -> std::sync::Arc<egui::Galley> {
        let ctx = egui::Context::default();
        let mut galley = None;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let mut job = build_snippet_layout_job_content_only(text, SnippetLang::Curl);
            job.wrap.max_width = wrap_width;
            galley = Some(ui.fonts_mut(|f| f.layout_job(job)));
        })
        .textures_delta
        .clear();
        galley.unwrap()
    }

    #[test]
    fn gutter_pitch_matches_text_rows() {
        let text = vec!["curl -X GET"; 30].join("\n");
        let g = galley(&text, f32::INFINITY);
        let tops = line_tops(&g);
        assert_eq!(tops.len(), 30);
        let pitch = g.rows[1].pos.y - g.rows[0].pos.y;
        assert_eq!(tops[29] - tops[0], 29.0 * pitch);
    }

    #[test]
    fn gutter_skips_wrapped_rows() {
        let text = format!("{}\nnext", "x".repeat(200));
        let g = galley(&text, 100.0);
        let tops = line_tops(&g);
        assert_eq!(tops.len(), 2);
        assert!(g.rows.len() > 2);
        assert_eq!(tops[1], g.rows.last().unwrap().pos.y);
    }

    #[test]
    fn snippet_panel_leaves_the_editor_its_minimum_width() {
        assert_eq!(snippet_max_width(1200.0), 600.0);
        assert_eq!(snippet_max_width(900.0), 900.0 - EDITOR_MIN_W);
        assert_eq!(snippet_max_width(580.0), SNIPPET_MIN_W);
    }

    #[test]
    fn toolbar_fits_minimum_panel_width() {
        let ctx = egui::Context::default();
        crate::theme::apply_style(&ctx, crate::model::Theme::Dark);
        let mut lang = SnippetLang::HttpieShell;
        let mut rect = egui::Rect::NOTHING;
        for _ in 0..3 {
            ctx.run_ui(egui::RawInput::default(), |ui| {
                rect = ui
                    .vertical(|ui| {
                        ui.set_width(260.0);
                        snippet_toolbar(ui, &mut lang);
                    })
                    .response
                    .rect;
            })
            .textures_delta
            .clear();
        }
        assert_eq!(rect.width(), 260.0);
    }
}
