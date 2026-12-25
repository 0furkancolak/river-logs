//! The colors and sizes of the window, in a light and a dark version.

use gpui::{App, Hsla, Pixels, Window, px, rgb};
use gpui_component::{ActiveTheme, Theme, ThemeMode};

use crate::entry::{Level, SourceId};
use crate::rules::MarkColor;
use crate::sources::SourceState;
use crate::timeline::Severity;

#[cfg(test)]
mod tests;

pub const TITLE_SIZE: Pixels = px(15.0);
pub const BODY_SIZE: Pixels = px(13.0);
pub const SMALL_SIZE: Pixels = px(12.0);
/// Bars with buttons.
pub const BAR_HEIGHT: Pixels = px(40.0);
/// Rows of the side panel, bars with text only, and buttons.
pub const CONTROL_HEIGHT: Pixels = px(28.0);
pub const RADIUS: Pixels = px(4.0);
/// The ready-made components write their text at 0.875 of this size, which makes it 13 pixels.
const COMPONENT_BASE_SIZE: Pixels = px(14.86);

const LINUX_FONTS: [&str; 3] = ["Inter", "Noto Sans", "DejaVu Sans"];

/// Colors that tell the sources apart, equally strong in both versions. None of them means a state.
const SOURCES: [u32; 6] = [0x5788C7, 0x9B82C9, 0x4A9AA3, 0xA86C8C, 0x7F8C99, 0x9A7B5F];

#[derive(Clone, Copy)]
pub struct Palette {
    /// Bars around the content.
    pub window: Hsla,
    /// The log, lists and menus.
    pub panel: Hsla,
    /// Below the mouse, and the selected row.
    pub hover: Hsla,
    pub border: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    /// Focus, the primary button and what was selected.
    pub accent: Hsla,
    pub on_accent: Hsla,
    pub warning: Hsla,
    pub error: Hsla,
    /// The part of a chart that needs no attention.
    pub bar: Hsla,
    /// What users can choose for their own rules in addition to the colors above.
    magenta: Hsla,
    green: Hsla,
    cyan: Hsla,
}

fn color(hex: u32) -> Hsla {
    rgb(hex).into()
}

impl Palette {
    fn dark() -> Self {
        Self {
            window: color(0x121212),
            panel: color(0x181818),
            hover: color(0x242424),
            border: color(0x2C2C2C),
            text: color(0xEDEDED),
            muted: color(0xA3A3A3),
            accent: color(0x8AB0FF),
            on_accent: color(0x121212),
            warning: color(0xE8B45A),
            error: color(0xFF8A80),
            bar: color(0x6B6B6B),
            magenta: color(0xE39BD0),
            green: color(0x8FC79A),
            cyan: color(0x7CC7D4),
        }
    }

    fn light() -> Self {
        Self {
            window: color(0xF6F6F6),
            panel: color(0xFFFFFF),
            hover: color(0xECECEC),
            border: color(0xDCDCDC),
            text: color(0x171717),
            muted: color(0x525252),
            accent: color(0x1D4FD7),
            on_accent: color(0xFFFFFF),
            warning: color(0x8A5300),
            error: color(0xB42318),
            bar: color(0xA8A8A8),
            magenta: color(0x9C2F80),
            green: color(0x2B6E3A),
            cyan: color(0x126A78),
        }
    }

    pub fn of(cx: &App) -> Self {
        if cx.theme().is_dark() { Self::dark() } else { Self::light() }
    }

    pub fn source(&self, source: SourceId) -> Hsla {
        color(SOURCES[source % SOURCES.len()])
    }

    /// Only problems have a color.
    pub fn level(&self, level: Level) -> Hsla {
        match level {
            Level::Trace | Level::Debug | Level::Info => self.muted,
            Level::Warn => self.warning,
            Level::Error | Level::Fatal => self.error,
        }
    }

    pub fn severity(&self, severity: Severity) -> Hsla {
        match severity {
            Severity::Error => self.error,
            Severity::Warning => self.warning,
            Severity::Info | Severity::Other => self.bar,
        }
    }

    pub fn mark(&self, color: MarkColor) -> Hsla {
        match color {
            MarkColor::Magenta => self.magenta,
            MarkColor::Cyan => self.cyan,
            MarkColor::Green => self.green,
            MarkColor::Yellow => self.warning,
            MarkColor::Blue => self.accent,
            MarkColor::Red => self.error,
        }
    }

    pub fn state(&self, state: SourceState) -> Hsla {
        match state {
            SourceState::Starting | SourceState::Running | SourceState::Ended => self.muted,
            SourceState::Interrupted => self.warning,
        }
    }

    /// Lies behind a found text, which stays readable on it.
    pub fn found(&self) -> Hsla {
        self.accent.opacity(0.22)
    }
}

/// Uses the colors the user chose, or those of the system.
pub fn apply(chosen_dark: Option<bool>, window: &Window, cx: &mut App) {
    let mode = match chosen_dark {
        Some(true) => ThemeMode::Dark,
        Some(false) => ThemeMode::Light,
        None => ThemeMode::from(window.appearance()),
    };
    set_mode(mode, cx);
}

/// From the system to light, to dark, and back to the system.
pub fn next_choice(chosen_dark: Option<bool>) -> (Option<bool>, &'static str) {
    match chosen_dark {
        None => (Some(false), "Appearance: light"),
        Some(false) => (Some(true), "Appearance: dark"),
        Some(true) => (None, "Appearance: as the system"),
    }
}

fn set_mode(mode: ThemeMode, cx: &mut App) {
    Theme::change(mode, None, cx);
    let palette = Palette::of(cx);
    let font = installed_font(cx);
    Theme::update(cx, |theme| {
        recolor(theme, &palette);
        if let Some(font) = font {
            theme.font_family = font.into();
        }
    });
}

/// Linux has no font of its own for programs. Elsewhere the system font is used.
fn installed_font(cx: &App) -> Option<&'static str> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let installed = cx.text_system().all_font_names();
    LINUX_FONTS.into_iter().find(|font| installed.iter().any(|name| name == font))
}

/// Gives the ready-made components the colors of this window.
fn recolor(theme: &mut Theme, palette: &Palette) {
    theme.font_size = COMPONENT_BASE_SIZE;
    theme.mono_font_size = SMALL_SIZE;
    theme.radius = RADIUS;
    theme.radius_lg = RADIUS;
    theme.shadow = false;

    theme.background = palette.panel;
    theme.foreground = palette.text;
    theme.border = palette.border;
    theme.input = palette.border;
    theme.ring = palette.accent;
    theme.caret = palette.text;
    theme.selection = palette.accent.opacity(0.25);
    theme.muted = palette.hover;
    theme.muted_foreground = palette.muted;
    theme.popover = palette.panel;
    theme.popover_foreground = palette.text;

    theme.primary = palette.accent;
    theme.primary_foreground = palette.on_accent;
    theme.button_primary = palette.accent;
    theme.button_primary_hover = palette.accent.blend(palette.text.opacity(0.15));
    theme.button_primary_active = palette.accent.blend(palette.text.opacity(0.25));
    theme.button_primary_foreground = palette.on_accent;
    theme.accent = palette.hover;
    theme.accent_foreground = palette.text;
    theme.secondary = palette.panel;
    theme.secondary_foreground = palette.text;
    theme.secondary_hover = palette.hover;
    theme.secondary_active = palette.border;
}
