use crate::model::{HttpMethod, Theme};
use eframe::egui;

// Dark-theme status colours, kept for call sites outside the token set.
pub const C_GREEN: egui::Color32 = egui::Color32::from_rgb(134, 172, 113); // #86AC71
pub const C_ORANGE: egui::Color32 = egui::Color32::from_rgb(245, 158, 11); // #F59E0B
pub const C_RED: egui::Color32 = egui::Color32::from_rgb(220, 38, 38); // #DC2626

/// One theme's colours, effects and type scale; read through `tokens()`.
#[allow(dead_code)] // read by the modal and sidebar restyle packages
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
    accent_text: rgb(0x2F6FCC),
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

/// The accent when it is used as text on a panel or the canvas.
#[allow(dead_code)] // read by the modal and sidebar restyle packages
pub fn accent_text() -> egui::Color32 {
    tokens().accent_text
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
#[allow(dead_code)] // read by the modal and sidebar restyle packages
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
#[allow(dead_code)] // read by the modal and sidebar restyle packages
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

/// The older surface names, mapped onto the tokens for call sites that take a `Theme`.
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: egui::Color32,
    pub panel_dark: egui::Color32,
    pub elevated: egui::Color32,
    pub border: egui::Color32,
    pub text: egui::Color32,
    #[allow(dead_code)]
    pub muted: egui::Color32,
}

pub fn palette_for(theme: Theme) -> Palette {
    let t = tokens_for(theme);
    Palette {
        bg: t.canvas,
        panel_dark: t.panel,
        elevated: t.input,
        border: t.divider,
        text: t.text,
        muted: t.muted,
    }
}

/// Active theme tracker — updated on every `apply_style` call,
/// read by `tokens()` so widgets can pull theme-aware
/// colors without threading a `Theme` arg through every function.
/// `0` = `Theme::Dark`, `1` = `Theme::Light`, `2` = `Theme::Postman`
/// (default 0).
static ACTIVE_THEME: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

fn set_active_theme(theme: Theme) {
    let val = match theme {
        Theme::Dark => 0u8,
        Theme::Light => 1u8,
        Theme::Postman => 2u8,
    };
    ACTIVE_THEME.store(val, std::sync::atomic::Ordering::Relaxed);
}

/// Current active theme, for code that must branch on all three themes.
pub(crate) fn current_theme() -> Theme {
    match ACTIVE_THEME.load(std::sync::atomic::Ordering::Relaxed) {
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
#[allow(dead_code)] // read by the modal and sidebar restyle packages
pub fn font_medium(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("medium".into()))
}

/// Inter at weight 600 (titles, section headers, method tags).
#[allow(dead_code)] // read by the modal and sidebar restyle packages
pub fn font_semibold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("semibold".into()))
}

/// A button whose fill and label follow the theme in every state; add it with `ui.add`.
#[allow(dead_code)] // read by the modal and sidebar restyle packages
pub struct ThemedButton<'a> {
    button: egui::Button<'a>,
    rest: egui::Color32,
    hover: egui::Color32,
    pressed: egui::Color32,
    label: egui::Color32,
}

#[allow(dead_code)] // read by the modal and sidebar restyle packages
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

#[allow(dead_code)] // read by the modal and sidebar restyle packages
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
#[allow(dead_code)] // read by the modal and sidebar restyle packages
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
#[allow(dead_code)] // read by the modal and sidebar restyle packages
pub fn secondary_button(label: &str) -> ThemedButton<'static> {
    let t = tokens();
    themed_button(label, t.input, t.selected, t.pressed, t.text)
}

/// A destructive action: danger fill, white label.
#[allow(dead_code)] // read by the modal and sidebar restyle packages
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
    use egui::{FontFamily, FontId, TextStyle};
    // Record the active theme so widget code can pull theme-aware
    // colors via `active_palette()` without threading `Theme` args.
    set_active_theme(theme);
    let p = palette_for(theme);
    let a = accent();
    let mut style = (*ctx.global_style()).clone();
    style.visuals.window_fill = p.bg;
    style.visuals.panel_fill = p.bg;
    // Every background-colour field egui exposes, coerced into our palette.
    // Leaving any of these on their dark-default can surface as pure-black
    // strips behind scroll bars, code editors, or grid zebra stripes.
    style.visuals.extreme_bg_color = p.panel_dark;
    style.visuals.faint_bg_color = p.elevated;
    style.visuals.code.bg_color = p.panel_dark;
    style.visuals.override_text_color = Some(p.text);
    style.visuals.selection.bg_fill =
        with_alpha(a, if matches!(theme, Theme::Dark) { 92 } else { 46 });
    style.visuals.selection.stroke = egui::Stroke::new(1.0_f32, a);
    // egui's default caret is a dark-mode light blue, invisible on light fields.
    style.visuals.text_cursor.stroke = egui::Stroke::new(2.0_f32, a);
    style.visuals.hyperlink_color = a;
    style.visuals.widgets.noninteractive.bg_fill = p.bg;
    style.visuals.widgets.noninteractive.weak_bg_fill = p.bg;
    // `noninteractive.bg_stroke` doubles as the panel divider — keep it,
    // it's load-bearing for panel separation.
    style.visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, p.border);
    style.visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    style.visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(5);
    style.visuals.widgets.inactive.bg_fill = p.elevated;
    style.visuals.widgets.inactive.weak_bg_fill = p.elevated;
    // Flat surfaces — no border on resting widgets. Depth comes from the
    // background-color steps (bg → panel_dark → elevated), not strokes;
    // the border-on-everything look is what read as dated.
    style.visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
    style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(5);
    style.visuals.widgets.hovered.bg_fill = if matches!(theme, Theme::Dark) {
        egui::Color32::from_rgb(48, 54, 63)
    } else {
        egui::Color32::from_rgb(236, 240, 245)
    };
    style.visuals.widgets.hovered.weak_bg_fill = style.visuals.widgets.hovered.bg_fill;
    // No hover stroke — a 1px stroke on hover was causing the sidebar
    // right-edge (SidePanel resize zone) to cascade 1-pixel layout shifts
    // as the pointer moved, making the whole panel visibly "jitter".
    style.visuals.widgets.hovered.bg_stroke = egui::Stroke::NONE;
    style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(5);
    style.visuals.widgets.active.bg_fill =
        with_alpha(a, if matches!(theme, Theme::Dark) { 56 } else { 28 });
    style.visuals.widgets.active.weak_bg_fill = style.visuals.widgets.active.bg_fill;
    // Active keeps its accent stroke — the one border that earns its
    // place, marking the pressed/focused widget.
    style.visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, a);
    style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(5);
    // `widgets.open.bg_fill` is what egui uses for the title-bar
    // band on open Windows. Previously set to `p.border` which made
    // the band darker than the window body — looked like a separate
    // "header section" in light mode. Keep it aligned with the
    // window body so the modal reads as a single surface.
    style.visuals.widgets.open.bg_fill = p.bg;
    style.visuals.widgets.open.corner_radius = egui::CornerRadius::same(5);
    // Radii on the Rerun scale — widgets 5px (set above), menus 6px,
    // windows 8px. The previous 8–12px range read bubbly/dated.
    style.visuals.menu_corner_radius = egui::CornerRadius::same(6);
    style.visuals.window_corner_radius = egui::CornerRadius::same(8);
    // 1px subtle window outline — kept; it defines floating surfaces.
    style.visuals.window_stroke = egui::Stroke::new(1.0_f32, p.border);
    // One soft, low drop shadow for windows and popups alike — egui's
    // defaults are heavier and differ per surface. Same across themes;
    // ~25% black stays subtle on light surfaces without vanishing on dark.
    let shadow = egui::epaint::Shadow {
        offset: [0, 4],
        blur: 16,
        spread: 0,
        color: egui::Color32::from_black_alpha(64),
    };
    style.visuals.window_shadow = shadow;
    style.visuals.popup_shadow = shadow;
    // Light-based themes (Light, Postman) want dark widgets on a light
    // panel — flip `dark_mode` so egui's internal defaults pick sensible
    // colors for things we don't override (scroll thumbs, tooltips, etc).
    style.visuals.dark_mode = matches!(theme, Theme::Dark);

    // Slightly longer animations — softer fades on hover, panel collapse,
    // tab switches, etc. egui default is ~0.083s (snappy but abrupt).
    style.animation_time = 0.18;

    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.window_margin = egui::Margin::same(12);
    style.spacing.menu_margin = egui::Margin::same(6);
    // Floating scrollbar — overlays content semi-transparently, so:
    //   1. It doesn't reserve its own width column (prevents the sidebar
    //      "auto-resizing" when the pointer enters its scroll area and
    //      the `VisibleWhenNeeded` scrollbar fades in).
    //   2. There's no visible darker "track" strip between the panels
    //      (the track was using `extreme_bg_color`).
    // Thin floating scrollbar — floats over content so it doesn't
    // reserve its own width column (otherwise toggling visibility
    // shifts layout). ~4px bar matches Postman/VS Code aesthetics.
    style.spacing.scroll.bar_width = 4.0;
    style.spacing.scroll.floating = true;
    style.spacing.scroll.handle_min_length = 20.0;
    style.spacing.scroll.bar_inner_margin = 2.0;
    style.spacing.scroll.bar_outer_margin = 0.0;

    // Per-theme text sizes. The Postman theme is tuned a step smaller
    // than Dark/Light to match the reading density of the Postman web
    // UI (12-13px body, 17px headings). Weight is handled separately
    // by shipping `Inter-Light.ttf` for the font itself — this block
    // is purely about point-size, not weight compensation.
    let (heading, body, mono, button, small) = if matches!(theme, Theme::Postman) {
        (17.0, 12.5, 12.0, 12.0, 10.5)
    } else {
        (20.0, 13.5, 12.5, 13.0, 11.0)
    };
    style.text_styles = [
        (
            TextStyle::Heading,
            FontId::new(heading, FontFamily::Proportional),
        ),
        (TextStyle::Body, FontId::new(body, FontFamily::Proportional)),
        (
            TextStyle::Monospace,
            FontId::new(mono, FontFamily::Monospace),
        ),
        (
            TextStyle::Button,
            FontId::new(button, FontFamily::Proportional),
        ),
        (
            TextStyle::Small,
            FontId::new(small, FontFamily::Proportional),
        ),
    ]
    .into();

    ctx.set_global_style(style);

    install_fonts(ctx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weights_and_buttons_render_on_every_theme() {
        let ctx = egui::Context::default();
        for theme in [Theme::Dark, Theme::Light, Theme::Postman] {
            apply_style(&ctx, theme);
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
