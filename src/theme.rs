use crate::model::{HttpMethod, Theme};
use eframe::egui;

/// One theme's colours, effects and type scale; read through `tokens()`.
#[derive(Clone, Copy)]
pub struct Tokens {
    pub canvas: egui::Color32,
    pub panel: egui::Color32,
    pub sunken: egui::Color32,
    pub input: egui::Color32,
    pub hover: egui::Color32,
    pub selected: egui::Color32,
    pub pressed: egui::Color32,
    pub divider: egui::Color32,
    pub text: egui::Color32,
    pub muted: egui::Color32,
    pub placeholder: egui::Color32,
    pub on_accent: egui::Color32,
    pub accent: egui::Color32,
    pub accent_text: egui::Color32,
    pub accent_fill: egui::Color32,
    pub accent_fill_hover: egui::Color32,
    pub success: egui::Color32,
    pub warning: egui::Color32,
    pub danger: egui::Color32,
    pub danger_fill: egui::Color32,
    pub danger_fill_hover: egui::Color32,
    pub m_get: egui::Color32,
    pub m_post: egui::Color32,
    pub m_put: egui::Color32,
    pub m_delete: egui::Color32,
    pub m_patch: egui::Color32,
    pub backdrop: egui::Color32,
    pub shadow: egui::Shadow,
    pub fs_caption: f32,
    pub fs_body: f32,
    pub fs_section: f32,
    pub fs_title: f32,
    pub fs_heading: f32,
    pub fs_mono: f32,
}

const fn rgb(hex: u32) -> egui::Color32 {
    egui::Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const fn shadow(alpha: u8) -> egui::Shadow {
    egui::Shadow {
        offset: [0, 6],
        blur: 20,
        spread: 0,
        color: egui::Color32::from_black_alpha(alpha),
    }
}

/// "Editor Dark": neutral charcoal, no blue cast.
const DARK_TOKENS: Tokens = Tokens {
    canvas: rgb(0x121316),
    panel: rgb(0x1B1D22),
    sunken: rgb(0x17191D),
    input: rgb(0x272B32),
    hover: rgb(0x222429),
    selected: rgb(0x2E323A),
    pressed: rgb(0x373B44),
    divider: rgb(0x404652),
    text: rgb(0xF4F7FB),
    muted: rgb(0xA4ACB9),
    placeholder: rgb(0x959AA4),
    on_accent: rgb(0xFFFFFF),
    accent: rgb(0xE25C3E),
    accent_text: rgb(0xE25C3E),
    accent_fill: rgb(0xC2482C),
    accent_fill_hover: rgb(0xB0412A),
    success: rgb(0x86AC71),
    warning: rgb(0xF59E0B),
    danger: rgb(0xF87C7C),
    danger_fill: rgb(0xC42B2B),
    danger_fill_hover: rgb(0xAE2424),
    m_get: rgb(0x86AC71),
    m_post: rgb(0xF59E0B),
    m_put: rgb(0xE8804A),
    m_delete: rgb(0xF87C7C),
    m_patch: rgb(0xCC8A60),
    backdrop: egui::Color32::from_black_alpha(160),
    shadow: shadow(96),
    fs_caption: 11.0,
    fs_body: 13.0,
    fs_section: 11.5,
    fs_title: 16.0,
    fs_heading: 18.0,
    fs_mono: 12.5,
};

/// "Paper Light": white panels on a cool grey canvas.
const LIGHT_TOKENS: Tokens = Tokens {
    canvas: rgb(0xF1F3F6),
    panel: rgb(0xFFFFFF),
    sunken: rgb(0xF3F5F8),
    input: rgb(0xEEF1F5),
    hover: rgb(0xF3F5F8),
    selected: rgb(0xE6EAF0),
    pressed: rgb(0xDDE2E9),
    divider: rgb(0xDADFE6),
    text: rgb(0x1F2937),
    muted: rgb(0x5C6472),
    placeholder: rgb(0x646B78),
    on_accent: rgb(0xFFFFFF),
    accent: rgb(0xC43C28),
    accent_text: rgb(0xC43C28),
    accent_fill: rgb(0xC43C28),
    accent_fill_hover: rgb(0xAD3422),
    success: rgb(0x2F6E3D),
    warning: rgb(0x955708),
    danger: rgb(0xA81F1F),
    danger_fill: rgb(0xA81F1F),
    danger_fill_hover: rgb(0x8F1A1A),
    m_get: rgb(0x2F6E3D),
    m_post: rgb(0x955708),
    m_put: rgb(0x933712),
    m_delete: rgb(0xA81F1F),
    m_patch: rgb(0x825228),
    backdrop: egui::Color32::from_black_alpha(90),
    shadow: shadow(32),
    fs_caption: 11.0,
    fs_body: 13.0,
    fs_section: 11.5,
    fs_title: 16.0,
    fs_heading: 18.0,
    fs_mono: 12.5,
};

/// Postman: the canvas is brighter than the panel, and the accent is the product's blue.
const POSTMAN_TOKENS: Tokens = Tokens {
    canvas: rgb(0xFFFFFF),
    panel: rgb(0xF9F9F9),
    sunken: rgb(0xF0F0F1),
    input: rgb(0xF0F0F1),
    hover: rgb(0xF1F1F1),
    selected: rgb(0xE8E8E9),
    pressed: rgb(0xE0E0E1),
    divider: rgb(0xE6E6E6),
    text: rgb(0x131313),
    muted: rgb(0x636363),
    placeholder: rgb(0x696969),
    on_accent: rgb(0xFFFFFF),
    accent: rgb(0x3A82E6),
    accent_text: rgb(0x2C6AC4),
    accent_fill: rgb(0x2F6FCC),
    accent_fill_hover: rgb(0x285FB0),
    success: rgb(0x2F6E3D),
    warning: rgb(0x955708),
    danger: rgb(0xA81F1F),
    danger_fill: rgb(0xA81F1F),
    danger_fill_hover: rgb(0x8F1A1A),
    m_get: rgb(0x2F6E3D),
    m_post: rgb(0x955708),
    m_put: rgb(0x933712),
    m_delete: rgb(0xA81F1F),
    m_patch: rgb(0x825228),
    backdrop: egui::Color32::from_black_alpha(90),
    shadow: shadow(32),
    fs_caption: 10.5,
    fs_body: 12.5,
    fs_section: 11.0,
    fs_title: 15.0,
    fs_heading: 17.0,
    fs_mono: 12.0,
};

/// Legacy constant kept as a compile-time fallback for call sites
/// that can't call a function (e.g. SVG embeds, `const` contexts).
/// Prefer `accent()` everywhere the theme can be read at render time.
#[allow(dead_code)]
pub const C_ACCENT: egui::Color32 = DARK_TOKENS.accent;

/// Branches three ways on purpose: Postman's surfaces are lighter than Light's.
pub fn tokens_for(theme: Theme) -> &'static Tokens {
    match theme {
        Theme::Dark => &DARK_TOKENS,
        Theme::Light => &LIGHT_TOKENS,
        Theme::Postman => &POSTMAN_TOKENS,
    }
}

pub fn tokens() -> &'static Tokens {
    tokens_for(current_theme())
}

/// Focus ring, caret, selection bar, tab underline.
pub fn accent() -> egui::Color32 {
    tokens().accent
}

/// Premultiplies in linear space, as egui 0.29's `from_rgba_unmultiplied` did; the
/// gamma-space version egui uses since 0.31 renders low-alpha tints much fainter.
pub fn with_alpha(color: egui::Color32, alpha: u8) -> egui::Color32 {
    use egui::ecolor::{gamma_u8_from_linear_f32, linear_f32_from_gamma_u8};
    match alpha {
        0 => egui::Color32::TRANSPARENT,
        255 => egui::Color32::from_rgb(color.r(), color.g(), color.b()),
        a => {
            let premul = |c: u8| {
                gamma_u8_from_linear_f32(linear_f32_from_gamma_u8(c) * f32::from(a) / 255.0)
            };
            egui::Color32::from_rgba_premultiplied(
                premul(color.r()),
                premul(color.g()),
                premul(color.b()),
                a,
            )
        }
    }
}

/// Placeholder text colour, at least 4.5:1 on the input fill.
pub fn hint_color() -> egui::Color32 {
    tokens().placeholder
}

/// Styled placeholder text for TextEdit hint_text — dim but legible
/// in either theme.
pub fn hint(text: &str) -> egui::RichText {
    egui::RichText::new(text).color(hint_color())
}

/// Selected-surface fill — one step above hover so resting < hover <
/// selected holds on all three themes.
pub fn selection_fill() -> egui::Color32 {
    tokens().selected
}

/// List-row and ghost-button hover fill.
pub fn hover() -> egui::Color32 {
    tokens().hover
}

/// Sunken surface (search field, code and response wells).
pub fn sunken() -> egui::Color32 {
    tokens().sunken
}

/// Destructive-action red readable on the active theme's surfaces.
pub fn danger_red() -> egui::Color32 {
    tokens().danger
}

/// Success green readable on the active theme (pass badges, valid states).
pub fn success_green() -> egui::Color32 {
    tokens().success
}

/// Warning amber readable on panels and selected rows.
pub fn warning() -> egui::Color32 {
    tokens().warning
}

pub fn method_color(m: &HttpMethod) -> egui::Color32 {
    let t = tokens();
    match m {
        HttpMethod::GET => t.m_get,
        HttpMethod::POST | HttpMethod::QUERY => t.m_post,
        HttpMethod::PUT => t.m_put,
        HttpMethod::DELETE => t.m_delete,
        HttpMethod::PATCH => t.m_patch,
        _ => t.muted, // HEAD / OPTIONS
    }
}

pub fn status_color(status: &str) -> egui::Color32 {
    let t = tokens();
    if status.starts_with('2') {
        t.success
    } else if status.starts_with('3') {
        t.warning
    } else if status.starts_with('4') || status.starts_with('5') {
        t.danger
    } else {
        t.muted
    }
}

/// The canvas colour for call sites that hold a `Theme` rather than the active one.
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: egui::Color32,
}

pub fn palette_for(theme: Theme) -> Palette {
    Palette {
        bg: tokens_for(theme).canvas,
    }
}

/// Active theme tracker — updated on every `apply_style` call,
/// read by `tokens()` so widgets can pull theme-aware
/// colors without threading a `Theme` arg through every function.
/// `0` = `Theme::Dark`, `1` = `Theme::Light`, `2` = `Theme::Postman`
/// (default 0).
#[cfg(not(test))]
static ACTIVE_THEME: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

#[cfg(not(test))]
fn with_active_theme<R>(f: impl FnOnce(&std::sync::atomic::AtomicU8) -> R) -> R {
    f(&ACTIVE_THEME)
}

// Per test thread, so a test that switches to Light can't recolour a test running beside it.
#[cfg(test)]
thread_local! {
    static ACTIVE_THEME: std::sync::atomic::AtomicU8 = const { std::sync::atomic::AtomicU8::new(0) };
}

#[cfg(test)]
fn with_active_theme<R>(f: impl FnOnce(&std::sync::atomic::AtomicU8) -> R) -> R {
    ACTIVE_THEME.with(f)
}

fn set_active_theme(theme: Theme) {
    let val = match theme {
        Theme::Dark => 0u8,
        Theme::Light => 1u8,
        Theme::Postman => 2u8,
    };
    with_active_theme(|t| t.store(val, std::sync::atomic::Ordering::Relaxed));
}

/// Current active theme, for code that must branch on all three themes.
pub(crate) fn current_theme() -> Theme {
    match with_active_theme(|t| t.load(std::sync::atomic::Ordering::Relaxed)) {
        1 => Theme::Light,
        2 => Theme::Postman,
        _ => Theme::Dark,
    }
}

/// `true` when a light-based theme (Light or Postman) is active.
/// Syntax-highlight call sites use this to branch palettes (Monokai on
/// dark, GitHub-ish on light/Postman). Chrome colours branch three ways
/// through `tokens()` instead.
pub fn is_light() -> bool {
    !matches!(current_theme(), Theme::Dark)
}

pub fn text() -> egui::Color32 {
    tokens().text
}

pub fn muted() -> egui::Color32 {
    tokens().muted
}

/// Central panel floor.
#[allow(dead_code)]
pub fn bg() -> egui::Color32 {
    tokens().canvas
}

/// Input and secondary-button fill.
pub fn elevated() -> egui::Color32 {
    tokens().input
}

/// Divider and hairline colour.
pub fn border() -> egui::Color32 {
    tokens().divider
}

/// Sidebar, modal and popup surface.
pub fn panel_dark() -> egui::Color32 {
    tokens().panel
}

/// Inter at weight 500 (buttons).
pub fn font_medium(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("medium".into()))
}

/// Inter at weight 600 (titles, section headers, method tags).
pub fn font_semibold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("semibold".into()))
}

/// A button whose fill and label follow the theme in every state; add it with `ui.add`.
pub struct ThemedButton<'a> {
    button: egui::Button<'a>,
    rest: egui::Color32,
    hover: egui::Color32,
    pressed: egui::Color32,
    label: egui::Color32,
}

impl ThemedButton<'_> {
    pub fn min_size(mut self, min_size: egui::Vec2) -> Self {
        self.button = self.button.min_size(min_size);
        self
    }
}

impl egui::Widget for ThemedButton<'_> {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        ui.scope(|ui| {
            let v = ui.visuals_mut();
            v.override_text_color = Some(self.label);
            v.widgets.inactive.weak_bg_fill = self.rest;
            v.widgets.hovered.weak_bg_fill = self.hover;
            v.widgets.active.weak_bg_fill = self.pressed;
            ui.add(self.button)
        })
        .inner
    }
}

fn themed_button(
    label: &str,
    rest: egui::Color32,
    hover: egui::Color32,
    pressed: egui::Color32,
    text: egui::Color32,
) -> ThemedButton<'static> {
    let label = egui::RichText::new(label).font(font_medium(tokens().fs_body));
    ThemedButton {
        button: egui::Button::new(label),
        rest,
        hover,
        pressed,
        label: text,
    }
}

/// The one main action of a view: accent fill, white label.
pub fn primary_button(label: &str) -> ThemedButton<'static> {
    let t = tokens();
    themed_button(
        label,
        t.accent_fill,
        t.accent_fill_hover,
        t.accent_fill_hover,
        t.on_accent,
    )
}

/// A button that must read as a button at rest: input fill, text label.
pub fn secondary_button(label: &str) -> ThemedButton<'static> {
    let t = tokens();
    themed_button(label, t.input, t.selected, t.pressed, t.text)
}

/// A destructive action: danger fill, white label.
pub fn danger_button(label: &str) -> ThemedButton<'static> {
    let t = tokens();
    themed_button(
        label,
        t.danger_fill,
        t.danger_fill_hover,
        t.danger_fill_hover,
        t.on_accent,
    )
}

/// Inter variable at 400/500/600, each family falling back to phosphor icons, then egui's fonts.
fn install_fonts(ctx: &egui::Context) {
    use egui::FontFamily;
    let mut fonts = egui::FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    let fallback: Vec<String> = fonts.families[&FontFamily::Proportional]
        .iter()
        .filter(|name| *name != "phosphor")
        .cloned()
        .collect();
    // PUA codepoints are stripped from the bundled TTF so Inter can't shadow phosphor's icons.
    let inter: &'static [u8] = include_bytes!("../assets/InterVariable.ttf");
    for (name, family, weight) in [
        ("Inter", FontFamily::Proportional, 400.0),
        ("Inter Medium", FontFamily::Name("medium".into()), 500.0),
        ("Inter SemiBold", FontFamily::Name("semibold".into()), 600.0),
    ] {
        let tweak = egui::FontTweak {
            coords: egui::epaint::text::VariationCoords::new([(b"wght", weight)]),
            ..Default::default()
        };
        fonts.font_data.insert(
            name.to_owned(),
            std::sync::Arc::new(egui::FontData::from_static(inter).tweak(tweak)),
        );
        // Phosphor sits right after Inter: egui's default sans draws U+E1FE as an "M".
        let mut list = vec![name.to_owned(), "phosphor".to_owned()];
        list.extend(fallback.iter().cloned());
        fonts.families.insert(family, list);
    }
    ctx.set_fonts(fonts);
}

pub fn apply_style(ctx: &egui::Context, theme: Theme) {
    use egui::{CornerRadius, FontFamily, FontId, Stroke, TextStyle};
    // Record the active theme so widget code can pull theme-aware
    // colors via `tokens()` without threading `Theme` args.
    set_active_theme(theme);
    let t = tokens_for(theme);
    let dark = matches!(theme, Theme::Dark);
    let mut style = (*ctx.global_style()).clone();

    let v = &mut style.visuals;
    v.dark_mode = dark;
    v.panel_fill = t.canvas;
    v.window_fill = t.panel;
    // Reaches popups, menus and tooltips; modals draw their own frame.
    v.window_stroke = Stroke::new(1.0, t.divider);
    v.window_corner_radius = CornerRadius::same(6);
    v.menu_corner_radius = CornerRadius::same(6);
    v.window_shadow = t.shadow;
    v.popup_shadow = t.shadow;
    v.extreme_bg_color = t.sunken;
    v.text_edit_bg_color = Some(t.input);
    v.faint_bg_color = t.hover;
    v.code.bg_color = t.sunken;
    v.override_text_color = Some(t.text);
    v.weak_text_color = Some(t.muted);
    v.hyperlink_color = t.accent_text;
    v.warn_fg_color = t.warning;
    v.error_fg_color = t.danger;
    v.selection.bg_fill = with_alpha(t.accent, if dark { 92 } else { 46 });
    v.selection.stroke = Stroke::new(1.0, t.accent);
    // egui's default caret is a dark-mode light blue, invisible on light fields.
    v.text_cursor.stroke = Stroke::new(2.0, t.accent);
    v.indent_has_left_vline = false;
    v.resize_corner_size = 0.0;

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = t.canvas;
    w.noninteractive.weak_bg_fill = t.canvas;
    // Doubles as the panel divider and `separator()` line.
    w.noninteractive.bg_stroke = Stroke::new(1.0, t.divider);
    w.noninteractive.fg_stroke = Stroke::new(1.0, t.text);
    w.inactive.bg_fill = t.input;
    // Plain buttons rest unfilled; `secondary_button` is the filled one.
    w.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
    w.inactive.bg_stroke = Stroke::NONE;
    w.hovered.bg_fill = t.selected;
    w.hovered.weak_bg_fill = t.hover;
    // No hover stroke: it shifted layout along the sidebar's resize edge.
    w.hovered.bg_stroke = Stroke::NONE;
    w.hovered.expansion = 2.0;
    w.active.bg_fill = t.pressed;
    w.active.weak_bg_fill = t.pressed;
    // egui maps keyboard focus to `active`, so this is also the focus ring.
    w.active.bg_stroke = Stroke::new(1.0, t.accent);
    w.active.expansion = 2.0;
    w.open.bg_fill = t.selected;
    w.open.weak_bg_fill = t.hover;
    w.open.bg_stroke = Stroke::NONE;
    w.open.expansion = 2.0;
    // Icons (window X, combo arrow, check mark) use fg_stroke; egui's dark defaults vanish on light themes.
    w.inactive.fg_stroke.color = t.muted;
    w.hovered.fg_stroke.color = t.text;
    w.active.fg_stroke.color = t.text;
    w.open.fg_stroke.color = t.text;
    for state in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ] {
        state.corner_radius = CornerRadius::same(4);
    }

    let s = &mut style.spacing;
    s.item_spacing = egui::vec2(8.0, 8.0);
    s.button_padding = egui::vec2(10.0, 4.0);
    s.interact_size.y = 24.0;
    s.window_margin = egui::Margin::same(12);
    s.menu_margin = egui::Margin::same(6);
    s.indent = 14.0;
    // Floats over content (no reserved column), 2px at rest and 6px under the pointer.
    s.scroll = egui::style::ScrollStyle {
        bar_width: 6.0,
        floating_width: 2.0,
        handle_min_length: 20.0,
        bar_inner_margin: 2.0,
        bar_outer_margin: 0.0,
        ..egui::style::ScrollStyle::floating()
    };

    style.animation_time = 0.18;

    let proportional = |size| FontId::new(size, FontFamily::Proportional);
    style.text_styles = [
        (TextStyle::Small, proportional(t.fs_caption)),
        (TextStyle::Body, proportional(t.fs_body)),
        (TextStyle::Button, font_medium(t.fs_body)),
        (TextStyle::Heading, font_semibold(t.fs_heading)),
        (
            TextStyle::Monospace,
            FontId::new(t.fs_mono, FontFamily::Monospace),
        ),
        (
            TextStyle::Name("section".into()),
            font_semibold(t.fs_section),
        ),
        (TextStyle::Name("title".into()), font_semibold(t.fs_title)),
    ]
    .into();

    ctx.set_global_style(style);

    // apply_style runs every frame; set_fonts compares every font byte, so install once.
    let fonts_installed = egui::Id::unique("theme_fonts_installed");
    if !ctx.data(|d| d.get_temp::<bool>(fonts_installed).unwrap_or(false)) {
        install_fonts(ctx);
        ctx.data_mut(|d| d.insert_temp(fonts_installed, true));
    }
}

/// WCAG 2.x contrast ratio between two opaque colours.
#[cfg(test)]
pub(crate) fn contrast_ratio(a: egui::Color32, b: egui::Color32) -> f32 {
    let luminance = |c: egui::Color32| {
        let channel = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    };
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_and_controls_meet_wcag_aa_on_every_theme() {
        for theme in [Theme::Dark, Theme::Light, Theme::Postman] {
            let t = tokens_for(theme);
            let surfaces = [
                ("canvas", t.canvas),
                ("panel", t.panel),
                ("sunken", t.sunken),
                ("input", t.input),
                ("hover", t.hover),
                ("selected", t.selected),
            ];
            let check = |fg_name: &str, fg, bg_name: &str, bg, min: f32| {
                let ratio = contrast_ratio(fg, bg);
                assert!(
                    ratio >= min,
                    "{theme:?}: {fg_name} on {bg_name} is {ratio:.2}:1, needs {min}:1"
                );
            };
            let body = [
                ("text", t.text),
                ("muted", t.muted),
                ("success", t.success),
                ("warning", t.warning),
                ("danger", t.danger),
                ("m_get", t.m_get),
                ("m_post", t.m_post),
                ("m_put", t.m_put),
                ("m_delete", t.m_delete),
                ("m_patch", t.m_patch),
            ];
            for (fg_name, fg) in body {
                for (bg_name, bg) in surfaces {
                    check(fg_name, fg, bg_name, bg, 4.5);
                }
            }
            // Placeholders only sit on input fills; links and accent text on the three resting surfaces.
            check("placeholder", t.placeholder, "input", t.input, 4.5);
            for (bg_name, bg) in &surfaces[..3] {
                check("accent_text", t.accent_text, bg_name, *bg, 4.5);
            }
            for (bg_name, bg) in [
                ("accent_fill", t.accent_fill),
                ("accent_fill_hover", t.accent_fill_hover),
                ("danger_fill", t.danger_fill),
                ("danger_fill_hover", t.danger_fill_hover),
            ] {
                check("on_accent", t.on_accent, bg_name, bg, 4.5);
            }
            // The accent as a focus ring, caret and selection bar is a UI component: 3:1.
            for (bg_name, bg) in surfaces {
                check("accent", t.accent, bg_name, bg, 3.0);
            }
        }
    }

    #[test]
    fn a_theme_switch_stays_on_its_own_test_thread() {
        std::thread::spawn(|| set_active_theme(Theme::Light))
            .join()
            .unwrap();
        assert_eq!(current_theme(), Theme::Dark);
    }

    #[test]
    fn weights_and_buttons_render() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        for _ in 0..2 {
            ctx.run_ui(egui::RawInput::default(), |ui| {
                let width = |font: egui::FontId| {
                    let galley = ui.painter().layout_no_wrap(
                        "Rusty Requester".to_owned(),
                        font,
                        egui::Color32::WHITE,
                    );
                    galley.size().x
                };
                let regular = width(egui::FontId::proportional(13.0));
                assert!(regular < width(font_medium(13.0)));
                assert!(width(font_medium(13.0)) < width(font_semibold(13.0)));
                ui.add(primary_button("Save"));
                ui.add(secondary_button("Cancel").min_size(egui::vec2(72.0, 28.0)));
                ui.add_enabled(false, danger_button("Delete"));
            })
            .textures_delta
            .clear();
        }
    }

    #[test]
    fn selected_row_differs_from_hover_on_every_theme() {
        for theme in [Theme::Dark, Theme::Light, Theme::Postman] {
            let t = tokens_for(theme);
            assert_ne!(t.selected, t.hover);
            assert_ne!(t.selected, t.panel);
        }
    }
}
