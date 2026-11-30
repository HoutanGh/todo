//! The app's look: a warm papyrus palette for light and dark mode, Source
//! Serif for text, and the accent color chosen in System Settings.

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontFamily, FontId, FontInsert, FontPriority,
    InsertFontFamily, Margin, Shadow, Stroke, TextStyle, Theme, vec2,
};

/// Colors for one appearance (light or dark).
///
/// Text colors meet 4.5:1 contrast on their backgrounds: secondary text is
/// #6B5D45 on papyrus #F2E8D0 (5.3:1) and #A89B82 on #221E17 (6.1:1).
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// The list's background.
    pub content: Color32,
    pub sidebar: Color32,
    /// Menus, dialogs and messages, which sit above the content.
    pub elevated: Color32,
    pub text: Color32,
    /// Labels, notes, section titles, done todos.
    pub secondary: Color32,
    /// Placeholders and hints.
    pub tertiary: Color32,
    pub separator: Color32,
    /// The outline of an open todo's circle (3:1 against the background).
    pub circle: Color32,
    pub hover: Color32,
    /// The selected screen in the sidebar, and the selected row.
    pub selected: Color32,
    pub accent: Color32,
    /// Late deadlines.
    pub danger: Color32,
    pub shadow: Color32,
}

impl Palette {
    pub fn new(dark: bool, accent: Accent) -> Self {
        let accent_color = accent.color(dark);
        if dark {
            Palette {
                content: hex(0x221E17),
                sidebar: hex(0x2A251D),
                elevated: hex(0x312B22),
                text: hex(0xF0E6D0),
                secondary: hex(0xA89B82),
                tertiary: hex(0x7A6E5A),
                separator: hex(0x3A3328),
                circle: hex(0x7F7360),
                hover: Color32::from_white_alpha(12),
                selected: Color32::from_white_alpha(22),
                accent: accent_color,
                danger: hex(0xFF6961),
                shadow: Color32::from_black_alpha(110),
            }
        } else {
            Palette {
                content: hex(0xF2E8D0),
                sidebar: hex(0xE9DDC0),
                elevated: hex(0xF7EFDB),
                text: hex(0x2B2418),
                secondary: hex(0x6B5D45),
                tertiary: hex(0x8A7B60),
                separator: hex(0xDDD0B0),
                circle: hex(0x8F7F62),
                hover: Color32::from_black_alpha(9),
                selected: Color32::from_black_alpha(17),
                accent: accent_color,
                danger: hex(0xB3261E),
                shadow: Color32::from_black_alpha(40),
            }
        }
    }

    /// The palette for the appearance being shown.
    pub fn of(ui: &egui::Ui) -> Self {
        let accent = ui
            .ctx()
            .data(|d| d.get_temp(egui::Id::NULL))
            .unwrap_or_default();
        Palette::new(ui.visuals().dark_mode, accent)
    }
}

/// The accent color set in System Settings › Appearance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Accent {
    #[default]
    Blue,
    Purple,
    Pink,
    Red,
    Orange,
    Yellow,
    Green,
    Graphite,
}

impl Accent {
    /// Reads the accent color from the system settings. Multicolor (no
    /// setting) means blue.
    pub fn from_system() -> Self {
        let value = read_default("AppleAccentColor").and_then(|text| text.parse::<i32>().ok());
        match value {
            Some(-1) => Accent::Graphite,
            Some(0) => Accent::Red,
            Some(1) => Accent::Orange,
            Some(2) => Accent::Yellow,
            Some(3) => Accent::Green,
            Some(5) => Accent::Purple,
            Some(6) => Accent::Pink,
            _ => Accent::Blue,
        }
    }

    /// Apple's system colors for each accent, light and dark.
    fn color(self, dark: bool) -> Color32 {
        let (light, dark_value) = match self {
            Accent::Blue => (0x007AFF, 0x0A84FF),
            Accent::Purple => (0xAF52DE, 0xBF5AF2),
            Accent::Pink => (0xFF2D55, 0xFF375F),
            Accent::Red => (0xFF3B30, 0xFF453A),
            Accent::Orange => (0xFF9500, 0xFF9F0A),
            Accent::Yellow => (0xFFCC00, 0xFFD60A),
            Accent::Green => (0x28CD41, 0x32D74B),
            Accent::Graphite => (0x8C8C8C, 0x989898),
        };
        hex(if dark { dark_value } else { light })
    }
}

/// Whether the Mac shows 12-hour time (9:00 AM) rather than 24-hour (9:00),
/// from System Settings › General › Date & Time, or the region's usual way.
/// `TODO_CLOCK=12` or `TODO_CLOCK=24` overrides it, for checking both.
pub fn uses_12_hour() -> bool {
    match std::env::var("TODO_CLOCK").as_deref() {
        Ok("12") => return true,
        Ok("24") => return false,
        _ => {}
    }
    if read_default("AppleICUForce24HourTime").as_deref() == Some("1") {
        return false;
    }
    if read_default("AppleICUForce12HourTime").as_deref() == Some("1") {
        return true;
    }
    // "en_GB", or "en_US@rg=gbzzzz" when the region differs from the language.
    let locale = read_default("AppleLocale").unwrap_or_default();
    let region = match locale.split_once("@rg=") {
        Some((_, rg)) => rg.get(..2).unwrap_or_default().to_uppercase(),
        None => locale
            .split(['_', '@'])
            .nth(1)
            .unwrap_or_default()
            .to_uppercase(),
    };
    matches!(
        region.as_str(),
        "US" | "CA" | "AU" | "NZ" | "IN" | "PH" | "PK" | "EG" | "SA" | "BD" | "MY" | "CO"
    )
}

fn read_default(key: &str) -> Option<String> {
    let out = std::process::Command::new("defaults")
        .args(["read", "-g", key])
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// Source Serif 4, built into the app (SIL Open Font License, see
/// `assets/SourceSerif-LICENSE.md`).
const SOURCE_SERIF: &[u8] = include_bytes!("../assets/SourceSerif4-Regular.ttf");

/// Sets up fonts and both appearances.
pub fn install(ctx: &egui::Context) {
    // The system font first, so it's there for any character Source Serif
    // lacks; Source Serif then goes in front of it.
    match std::fs::read("/System/Library/Fonts/SFNS.ttf") {
        Ok(bytes) => ctx.add_font(FontInsert::new(
            "SF",
            FontData::from_owned(bytes),
            vec![InsertFontFamily {
                family: FontFamily::Proportional,
                priority: FontPriority::Highest,
            }],
        )),
        Err(e) => eprintln!("The system font couldn't be read, so it isn't a fallback: {e}"),
    }
    ctx.add_font(FontInsert::new(
        "Source Serif",
        FontData::from_static(SOURCE_SERIF),
        vec![InsertFontFamily {
            family: FontFamily::Proportional,
            priority: FontPriority::Highest,
        }],
    ));

    // For checking both appearances without changing the system setting.
    match std::env::var("TODO_APPEARANCE").as_deref() {
        Ok("light") => ctx.set_theme(Theme::Light),
        Ok("dark") => ctx.set_theme(Theme::Dark),
        _ => {}
    }

    let accent = Accent::from_system();
    ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, accent));
    for theme in [Theme::Light, Theme::Dark] {
        let palette = Palette::new(theme == Theme::Dark, accent);
        ctx.style_mut_of(theme, |style| apply(style, &palette));
    }
}

fn apply(style: &mut egui::Style, p: &Palette) {
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(14.0));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(13.5));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::proportional(11.5));
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::proportional(26.0));
    style.spacing.item_spacing = vec2(8.0, 4.0);
    style.spacing.button_padding = vec2(10.0, 5.0);
    style.spacing.menu_margin = Margin::same(5);
    style.interaction.selectable_labels = false;

    let v = &mut style.visuals;
    v.panel_fill = p.content;
    v.window_fill = p.elevated;
    v.window_stroke = Stroke::new(1.0, p.separator);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(8);
    v.window_shadow = Shadow {
        offset: [0, 10],
        blur: 30,
        spread: 0,
        color: p.shadow,
    };
    v.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 16,
        spread: 0,
        color: p.shadow,
    };
    v.faint_bg_color = p.hover;
    v.extreme_bg_color = p.content;
    v.text_edit_bg_color = Some(Color32::TRANSPARENT);
    v.weak_text_color = Some(p.secondary);
    v.hyperlink_color = p.accent;
    v.warn_fg_color = p.danger;
    v.error_fg_color = p.danger;
    v.selection.bg_fill = p.accent.gamma_multiply(if p.content.r() > 128 {
        0.2
    } else {
        0.35
    });
    v.selection.stroke = Stroke::new(1.0, p.text);
    v.text_cursor.stroke = Stroke::new(1.5, p.accent);

    let radius = CornerRadius::same(6);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.content;
    w.noninteractive.weak_bg_fill = p.content;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.separator);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    w.noninteractive.corner_radius = radius;
    for (state, fill) in [
        (&mut w.inactive, p.hover),
        (&mut w.hovered, p.selected),
        (&mut w.active, p.selected),
        (&mut w.open, p.selected),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::NONE;
        state.fg_stroke = Stroke::new(1.0, p.text);
        state.corner_radius = radius;
        state.expansion = 0.0;
    }
}
