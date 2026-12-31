//! Colours, fonts, text formatting and the few custom-drawn pieces.
//! Every theme is one `Palette`; the four category colours are the only strong
//! colours in any of them.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Response, RichText, Sense,
    Stroke, TextStyle, Ui, Vec2, vec2,
};
use jiff::civil::Date;

use crate::model::{Category, days_between};

pub struct Palette {
    /// What the data file stores.
    pub key: &'static str,
    pub name: &'static str,
    pub dark: bool,
    pub paper: Color32,
    pub surface: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub rule: Color32,
    pub border: Color32,
    pub track: Color32,
    pub hover: Color32,
    pub active: Color32,
    pub faint: Color32,
    pub selection: Color32,
    /// The colour things light up in under the pointer.
    pub glow: Color32,
    pub danger: Color32,
    pub success: Color32,
    /// The main buttons, and the text on them.
    pub accent: Color32,
    pub on_accent: Color32,
    /// Text on a category colour or on the danger colour.
    pub on_fill: Color32,
    /// In `Category::ALL` order.
    pub categories: [Color32; 4],
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// `percent` of the way from one colour to another.
const fn mix(from: u32, to: u32, percent: u32) -> Color32 {
    const fn part(from: u32, to: u32, percent: u32, shift: u32) -> u8 {
        let (a, b) = ((from >> shift) & 0xFF, (to >> shift) & 0xFF);
        ((a * (100 - percent) + b * percent) / 100) as u8
    }
    Color32::from_rgb(
        part(from, to, percent, 16),
        part(from, to, percent, 8),
        part(from, to, percent, 0),
    )
}

/// The first one is used until another is chosen.
pub const THEMES: [Palette; 6] = [
    Palette {
        key: "daylight",
        name: "Daylight",
        dark: false,
        paper: rgb(0xF6F7F9),
        surface: rgb(0xFFFFFF),
        ink: rgb(0x1C2433),
        muted: rgb(0x5C677A),
        rule: rgb(0xDADFE8),
        border: rgb(0xC3CAD8),
        track: rgb(0xE4E8EF),
        hover: mix(0xFFFFFF, 0x2A7DF0, 17),
        active: rgb(0xDCE1EC),
        faint: rgb(0xEEF0F5),
        selection: rgb(0xCFD6E6),
        glow: rgb(0x2A7DF0),
        danger: rgb(0xB42318),
        success: rgb(0x127334),
        accent: rgb(0x1C2433),
        on_accent: rgb(0xFFFFFF),
        on_fill: rgb(0xFFFFFF),
        categories: [rgb(0x2A66D1), rgb(0xC5177C), rgb(0x0F7A57), rgb(0xA45C00)],
    },
    Palette {
        key: "sepia",
        name: "Sepia",
        dark: false,
        paper: rgb(0xF3EAD8),
        surface: rgb(0xFBF5E8),
        ink: rgb(0x3B2F20),
        muted: rgb(0x685740),
        rule: rgb(0xE0D3B8),
        border: rgb(0xC9B894),
        track: rgb(0xE7DCC4),
        hover: mix(0xFBF5E8, 0xD08A1E, 17),
        active: rgb(0xE6D9BD),
        faint: rgb(0xEFE5CF),
        selection: rgb(0xE4D3AC),
        glow: rgb(0xD08A1E),
        danger: rgb(0xA32015),
        success: rgb(0x2F6B24),
        accent: rgb(0x5A4329),
        on_accent: rgb(0xFFF8EA),
        on_fill: rgb(0xFFFFFF),
        categories: [rgb(0x2457B0), rgb(0xB81472), rgb(0x0C6548), rgb(0x8A4D00)],
    },
    Palette {
        key: "blossom",
        name: "Blossom",
        dark: false,
        paper: rgb(0xFCF1F4),
        surface: rgb(0xFFFFFF),
        ink: rgb(0x3D1F2C),
        muted: rgb(0x7A5866),
        rule: rgb(0xF0D6DE),
        border: rgb(0xDDB8C4),
        track: rgb(0xF4E0E6),
        hover: mix(0xFFFFFF, 0xE8548F, 17),
        active: rgb(0xF3D5DE),
        faint: rgb(0xF9ECF0),
        selection: rgb(0xF4CCD9),
        glow: rgb(0xE8548F),
        danger: rgb(0xB3261E),
        success: rgb(0x1E7040),
        accent: rgb(0xA8325E),
        on_accent: rgb(0xFFFFFF),
        on_fill: rgb(0xFFFFFF),
        categories: [rgb(0x2A66D1), rgb(0xC5177C), rgb(0x0F7A57), rgb(0x9C5700)],
    },
    Palette {
        key: "dark",
        name: "Dark",
        dark: true,
        paper: rgb(0x17181C),
        surface: rgb(0x202227),
        ink: rgb(0xE8E9ED),
        muted: rgb(0xA3A8B4),
        rule: rgb(0x33363E),
        border: rgb(0x4A4E59),
        track: rgb(0x34373F),
        hover: mix(0x202227, 0x8AB4FF, 20),
        active: rgb(0x3A3E47),
        faint: rgb(0x26282E),
        selection: rgb(0x3D4A66),
        glow: rgb(0x8AB4FF),
        danger: rgb(0xFF8A80),
        success: rgb(0x6FD08C),
        accent: rgb(0xE8E9ED),
        on_accent: rgb(0x17181C),
        on_fill: rgb(0x111216),
        categories: [rgb(0x7AAAFF), rgb(0xf06cbb), rgb(0x4FD1A1), rgb(0xF2B155)],
    },
    Palette {
        key: "midnight",
        name: "Midnight",
        dark: true,
        paper: rgb(0x0D1424),
        surface: rgb(0x141D33),
        ink: rgb(0xE3E9F7),
        muted: rgb(0x9AA7C4),
        rule: rgb(0x26324F),
        border: rgb(0x3A4B72),
        track: rgb(0x26335A),
        hover: mix(0x141D33, 0xBBD3FF, 20),
        active: rgb(0x2A385A),
        faint: rgb(0x182240),
        selection: rgb(0x2F4470),
        glow: rgb(0xBBD3FF),
        danger: rgb(0xFF9088),
        success: rgb(0x6FD39A),
        accent: rgb(0x6EA0FF),
        on_accent: rgb(0x0A1020),
        on_fill: rgb(0x0A1020),
        categories: [rgb(0x7DB0FF), rgb(0xf06cbb), rgb(0x52D6A8), rgb(0xF5B85C)],
    },
    Palette {
        key: "forest",
        name: "Forest",
        dark: true,
        paper: rgb(0x0F1A15),
        surface: rgb(0x16251D),
        ink: rgb(0xE4EFE7),
        muted: rgb(0x9DB5A6),
        rule: rgb(0x263A2F),
        border: rgb(0x3B5744),
        track: rgb(0x263A2D),
        hover: mix(0x16251D, 0xC6FFD8, 20),
        active: rgb(0x2A4334),
        faint: rgb(0x1A2B22),
        selection: rgb(0x2E5740),
        glow: rgb(0xC6FFD8),
        danger: rgb(0xFF9B8F),
        success: rgb(0x7EDC92),
        accent: rgb(0x8FD3A2),
        on_accent: rgb(0x0C1712),
        on_fill: rgb(0x0C1712),
        categories: [rgb(0x82B4FF), rgb(0xf06cbb), rgb(0x55D6A5), rgb(0xF2BC60)],
    },
];

static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// The theme in use.
pub fn colors() -> &'static Palette {
    &THEMES[CURRENT.load(Ordering::Relaxed)]
}

pub fn color(category: Category) -> Color32 {
    colors().categories[category.index()]
}

pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

/// Uses Segoe UI, which every supported Windows already has, so nothing extra
/// is bundled. Elsewhere the built-in font is used.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let windows = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
    let folder = std::path::PathBuf::from(windows).join("Fonts");
    let mut bold = fonts.families[&FontFamily::Proportional].clone();

    if let Ok(bytes) = std::fs::read(folder.join("segoeui.ttf")) {
        fonts
            .font_data
            .insert("segoe".into(), Arc::new(FontData::from_owned(bytes)));
        if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
            list.insert(0, "segoe".into());
        }
        bold.insert(0, "segoe".into());
    }
    if let Ok(bytes) = std::fs::read(folder.join("seguisb.ttf")) {
        fonts
            .font_data
            .insert("segoe-semibold".into(), Arc::new(FontData::from_owned(bytes)));
        bold.insert(0, "segoe-semibold".into());
    }
    fonts.families.insert(semibold(), bold);
    fonts
}

/// Fonts and spacing, which are the same in every theme.
pub fn apply(ctx: &egui::Context, theme: &str) {
    ctx.set_fonts(fonts());
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Heading, FontId::new(18.0, semibold())),
            (TextStyle::Body, FontId::proportional(14.5)),
            (TextStyle::Button, FontId::proportional(14.5)),
            (TextStyle::Small, FontId::proportional(12.5)),
            (TextStyle::Monospace, FontId::monospace(13.0)),
        ]
        .into();
        style.spacing.item_spacing = vec2(8.0, 8.0);
        style.spacing.button_padding = vec2(10.0, 4.0);
        style.spacing.interact_size.y = 28.0;
        style.interaction.selectable_labels = false;
        // Scroll bars get their own space, so they never cover buttons.
        style.spacing.scroll = egui::style::ScrollStyle::solid();
        style.spacing.scroll.fade.strength = 0.0;
    });
    choose(ctx, theme);
}

/// Switches theme. A name this version doesn't know gives the first theme.
pub fn choose(ctx: &egui::Context, key: &str) {
    let index = THEMES.iter().position(|t| t.key == key).unwrap_or(0);
    CURRENT.store(index, Ordering::Relaxed);
    let p = &THEMES[index];
    ctx.set_theme(if p.dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    ctx.all_styles_mut(|style| style.visuals = visuals(p));
    ctx.request_repaint();
}

fn visuals(p: &Palette) -> egui::Visuals {
    let mut v = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = p.paper;
    v.window_fill = p.surface;
    v.window_stroke = Stroke::new(1.0_f32, p.border);
    v.extreme_bg_color = p.surface;
    v.faint_bg_color = p.faint;
    v.selection.bg_fill = p.selection;
    v.selection.stroke = Stroke::new(1.0_f32, p.ink);
    v.hyperlink_color = p.categories[0];
    v.error_fg_color = p.danger;
    v.warn_fg_color = p.categories[3];

    let w = &mut v.widgets;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.rule);
    w.noninteractive.bg_fill = p.surface;
    w.noninteractive.weak_bg_fill = p.surface;
    w.inactive.weak_bg_fill = p.surface;
    // Check boxes and scroll bar handles use this one.
    w.inactive.bg_fill = p.track;
    w.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    w.hovered.weak_bg_fill = p.hover;
    w.hovered.bg_fill = blend(p.track, p.glow, 0.45);
    w.hovered.bg_stroke = Stroke::new(1.5_f32, p.glow);
    w.hovered.expansion = 1.0;
    w.active.weak_bg_fill = p.active;
    w.active.bg_fill = p.border;
    w.active.bg_stroke = Stroke::new(1.0_f32, p.ink);
    w.open.weak_bg_fill = p.hover;
    w.open.bg_fill = p.track;
    w.open.bg_stroke = Stroke::new(1.0_f32, p.border);
    for state in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ] {
        state.fg_stroke = Stroke::new(1.0_f32, p.ink);
        state.corner_radius = CornerRadius::same(5);
    }
    v
}

fn blend(from: Color32, to: Color32, amount: f32) -> Color32 {
    from.lerp_to_gamma(to, amount)
}

/// A button's own colour, brightened for when the pointer is on it.
fn lit_in(p: &Palette, fill: Color32) -> Color32 {
    if fill == p.accent {
        blend(fill, p.glow, 0.4)
    } else {
        blend(fill, Color32::WHITE, 0.14)
    }
}

pub fn lit(fill: Color32) -> Color32 {
    lit_in(colors(), fill)
}

/// The soft ring of light around a button under the pointer.
fn halo(ui: &Ui, rect: egui::Rect) {
    ui.painter().rect_stroke(
        rect.expand(1.0),
        6.0,
        Stroke::new(3.0_f32, colors().glow.gamma_multiply(0.45)),
        egui::StrokeKind::Outside,
    );
}

/// Adds a button in its own colour, which brightens and glows under the
/// pointer. The button `add` makes must not set a fill of its own, as that
/// would keep it the same whatever the pointer does.
pub fn filled(ui: &mut Ui, fill: Color32, add: impl FnOnce(&mut Ui) -> Response) -> Response {
    let before = ui.visuals().widgets.clone();
    let lit = lit(fill);
    let w = &mut ui.visuals_mut().widgets;
    for (state, colour) in [
        (&mut w.noninteractive, fill),
        (&mut w.inactive, fill),
        (&mut w.hovered, lit),
        (&mut w.active, fill),
    ] {
        state.weak_bg_fill = colour;
        state.bg_fill = colour;
        state.bg_stroke = Stroke::NONE;
    }
    let response = add(ui);
    ui.visuals_mut().widgets = before;
    if response.hovered() && response.enabled() {
        halo(ui, response.rect);
    }
    response
}

pub fn strong(text: impl Into<String>) -> RichText {
    RichText::new(text).family(semibold())
}

pub fn muted(text: impl Into<String>) -> RichText {
    RichText::new(text).color(colors().muted)
}

/// A section title with a ruled line under it, like a notebook heading.
pub fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(text).heading());
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, colors().rule);
}

pub fn primary_button(ui: &mut Ui, enabled: bool, text: &str) -> Response {
    let button =
        egui::Button::new(strong(text).color(colors().on_accent)).min_size(vec2(120.0, 32.0));
    filled(ui, colors().accent, |ui| ui.add_enabled(enabled, button))
}

/// A small coloured label naming a category.
pub fn chip(ui: &mut Ui, category: Category) {
    let tint = color(category);
    egui::Frame::new()
        .fill(tint)
        .corner_radius(4)
        .inner_margin(egui::Margin::symmetric(6, 1))
        .show(ui, |ui| {
            ui.label(
                RichText::new(category.name())
                    .small()
                    .color(colors().on_fill),
            );
        });
}

/// A small sample of a theme: its page colour with its four category colours.
pub fn sample(ui: &mut Ui, theme: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(36.0, 18.0), Sense::hover());
    let painter = ui.painter();
    painter.rect(
        rect,
        4.0,
        theme.paper,
        Stroke::new(1.0_f32, colors().border),
        egui::StrokeKind::Inside,
    );
    for (i, &fill) in theme.categories.iter().enumerate() {
        let left = rect.left() + 4.0 + i as f32 * 7.5;
        let bar = egui::Rect::from_min_size(egui::pos2(left, rect.top() + 4.0), vec2(5.5, 10.0));
        painter.rect_filled(bar, 1.0, fill);
    }
}

pub fn swatch(ui: &mut Ui, fill: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
    ui.painter().rect_filled(rect, 2.0, fill);
}

/// A bar filled by coloured segments. `full` is the value that fills the bar;
/// anything beyond it shrinks the segments so their proportions stay true.
pub fn segmented_bar(ui: &mut Ui, size: Vec2, parts: &[(u32, Color32)], full: u32) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let total: u32 = parts.iter().map(|p| p.0).sum();
    let scale = rect.width() / full.max(total).max(1) as f32;
    let radius = (rect.height() / 3.0).min(6.0) as u8;
    ui.painter().rect_filled(rect, radius, colors().track);

    let mut left = rect.left();
    let last = parts.iter().rposition(|p| p.0 > 0);
    let mut first = true;
    for (i, &(value, fill)) in parts.iter().enumerate() {
        if value == 0 {
            continue;
        }
        let right = (left + value as f32 * scale).min(rect.right());
        let reaches_end = Some(i) == last && total >= full;
        let corners = CornerRadius {
            nw: if first { radius } else { 0 },
            sw: if first { radius } else { 0 },
            ne: if reaches_end { radius } else { 0 },
            se: if reaches_end { radius } else { 0 },
        };
        let mut segment = rect;
        segment.min.x = left;
        segment.max.x = right;
        ui.painter().rect_filled(segment, corners, fill);
        left = right;
        first = false;
    }
    response
}

pub fn minutes(total: u32) -> String {
    match (total / 60, total % 60) {
        (0, m) => format!("{m}m"),
        (h, 0) => format!("{h}h"),
        (h, m) => format!("{h}h {m}m"),
    }
}

pub fn date(date: Date) -> String {
    date.strftime("%a %-d %b %Y").to_string()
}

/// "today", "in 3 days", "yesterday"
pub fn relative(day: Date, today: Date) -> String {
    match days_between(today, day) {
        0 => "today".into(),
        1 => "tomorrow".into(),
        -1 => "yesterday".into(),
        n if n > 0 => format!("in {n} days"),
        n => format!("{} days ago", -n),
    }
}

pub fn plural(count: usize, one: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {one}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The WCAG contrast ratio; 4.5 is the usual minimum for body text.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let light = |c: Color32| {
            let part = |v: u8| {
                let v = f32::from(v) / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * part(c.r()) + 0.7152 * part(c.g()) + 0.0722 * part(c.b())
        };
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn text_is_readable_in_every_theme() {
        for t in &THEMES {
            let mut pairs = vec![
                ("button", t.on_accent, t.accent),
                ("delete button", t.on_fill, t.danger),
                ("selection", t.ink, t.selection),
                ("hovered", t.ink, t.hover),
                ("hovered main button", t.on_accent, lit_in(t, t.accent)),
                ("hovered delete button", t.on_fill, lit_in(t, t.danger)),
            ];
            for background in [t.paper, t.surface] {
                pairs.push(("text", t.ink, background));
                pairs.push(("muted text", t.muted, background));
                pairs.push(("warning", t.danger, background));
                pairs.push(("success", t.success, background));
                for c in t.categories {
                    pairs.push(("category name", c, background));
                    pairs.push(("category button", t.on_fill, c));
                }
            }
            for (what, text, background) in pairs {
                let ratio = contrast(text, background);
                assert!(ratio >= 4.5, "{}: {what} {text:?} on {background:?} is {ratio:.2}", t.name);
            }
        }
    }
}
