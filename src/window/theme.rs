//! The colors and sizes of the window, in a light and a dark version.

use gpui::{App, Hsla, Pixels, Window, px, rgb};
use gpui_component::{ActiveTheme, IconName, Theme, ThemeMode};

use crate::entry::{Level, SourceId};
use crate::sources::SourceState;

pub const TITLE_SIZE: Pixels = px(20.0);
pub const SECTION_SIZE: Pixels = px(14.0);
pub const BODY_SIZE: Pixels = px(13.0);
pub const SMALL_SIZE: Pixels = px(12.0);
const CONTROL_RADIUS: Pixels = px(6.0);
const CARD_RADIUS: Pixels = px(10.0);

const LINUX_FONTS: [&str; 3] = ["Inter", "Noto Sans", "DejaVu Sans"];

/// Strength of a color that lies behind text.
const TINT: f32 = 0.12;

#[derive(Clone, Copy)]
pub struct Palette {
    pub ground: Hsla,
    pub surface: Hsla,
    pub border: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub on_accent: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub error: Hsla,
    /// Dots that tell the sources apart. None of them means a state.
    sources: [Hsla; 6],
}

fn color(hex: u32) -> Hsla {
    rgb(hex).into()
}

impl Palette {
    fn light() -> Self {
        Self {
            ground: color(0xF7F8FA),
            surface: color(0xFFFFFF),
            border: color(0xE4E7EC),
            text: color(0x1A1D23),
            muted: color(0x667085),
            accent: color(0x3B6FF5),
            on_accent: color(0xFFFFFF),
            success: color(0x16A34A),
            warning: color(0xD97706),
            error: color(0xDC2626),
            sources: [0x0891B2, 0x9333EA, 0x0D9488, 0xDB2777, 0x4F46E5, 0x65A30D].map(color),
        }
    }

    fn dark() -> Self {
        Self {
            ground: color(0x15171C),
            surface: color(0x1D2027),
            border: color(0x2C313B),
            text: color(0xE8EAED),
            muted: color(0x98A1B0),
            accent: color(0x6C93FF),
            on_accent: color(0x15171C),
            success: color(0x4ADE80),
            warning: color(0xFBBF24),
            error: color(0xF87171),
            sources: [0x22D3EE, 0xC084FC, 0x2DD4BF, 0xF472B6, 0x818CF8, 0xA3E635].map(color),
        }
    }

    pub fn of(cx: &App) -> Self {
        if cx.theme().is_dark() { Self::dark() } else { Self::light() }
    }

    pub fn source(&self, source: SourceId) -> Hsla {
        self.sources[source % self.sources.len()]
    }

    pub fn level(&self, level: Level) -> Hsla {
        match level {
            Level::Trace | Level::Debug => self.muted,
            Level::Info => self.accent,
            Level::Warn => self.warning,
            Level::Error | Level::Fatal => self.error,
        }
    }

    pub fn state(&self, state: SourceState) -> Hsla {
        match state {
            SourceState::Starting | SourceState::Ended => self.muted,
            SourceState::Running => self.success,
            SourceState::Interrupted => self.warning,
        }
    }
}

/// A faint version of a color, for the area behind text of the same color.
pub fn tint(color: Hsla) -> Hsla {
    color.opacity(TINT)
}

pub fn level_icon(level: Level) -> IconName {
    match level {
        Level::Trace | Level::Debug => IconName::SquareTerminal,
        Level::Info => IconName::Info,
        Level::Warn => IconName::TriangleAlert,
        Level::Error | Level::Fatal => IconName::CircleAlert,
    }
}

pub fn follow_system(window: &mut Window, cx: &mut App) {
    set_mode(ThemeMode::from(window.appearance()), cx);
}

/// Lasts until the system changes its own setting.
pub fn toggle_mode(cx: &mut App) {
    set_mode(if cx.theme().is_dark() { ThemeMode::Light } else { ThemeMode::Dark }, cx);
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
    theme.font_size = BODY_SIZE;
    theme.mono_font_size = SMALL_SIZE;
    theme.radius = CONTROL_RADIUS;
    theme.radius_lg = CARD_RADIUS;
    theme.shadow = false;

    theme.background = palette.surface;
    theme.foreground = palette.text;
    theme.border = palette.border;
    theme.input = palette.border;
    theme.ring = palette.accent;
    theme.caret = palette.accent;
    theme.selection = palette.accent.opacity(0.25);
    theme.muted = palette.ground;
    theme.muted_foreground = palette.muted;
    theme.popover = palette.surface;
    theme.popover_foreground = palette.text;
    theme.scrollbar_thumb = palette.muted.opacity(0.4);
    theme.scrollbar_thumb_hover = palette.muted.opacity(0.7);
    theme.switch = palette.muted.opacity(0.35);

    theme.primary = palette.accent;
    theme.primary_foreground = palette.on_accent;
    theme.button_primary = palette.accent;
    theme.button_primary_hover = palette.accent.opacity(0.9);
    theme.button_primary_active = palette.accent.opacity(0.8);
    theme.button_primary_foreground = palette.on_accent;
    theme.accent = palette.muted.opacity(0.1);
    theme.accent_foreground = palette.text;
    theme.secondary = palette.surface;
    theme.secondary_foreground = palette.text;
    theme.secondary_hover = palette.muted.opacity(0.1);
    theme.secondary_active = palette.muted.opacity(0.2);
}
