//! Colors taken from the theme, so that they fit light and dark windows.

use gpui::Hsla;
use gpui_component::Theme;

use crate::entry::{Level, SourceId};

pub fn source_color(theme: &Theme, source: SourceId) -> Hsla {
    let colors = [theme.cyan, theme.green, theme.magenta, theme.blue, theme.yellow];
    colors[source % colors.len()]
}

pub fn level_color(theme: &Theme, level: Level) -> Hsla {
    match level {
        Level::Trace | Level::Debug => theme.muted_foreground,
        Level::Info => theme.green,
        Level::Warn => theme.yellow,
        Level::Error | Level::Fatal => theme.red,
    }
}
