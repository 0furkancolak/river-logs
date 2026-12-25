//! Icons from the Lucide set that the ready-made components do not bring along.

use std::borrow::Cow;

use gpui::{AssetSource, SharedString};
use gpui_kit_assets::{Assets, icon_assets};

icon_assets!(
    ExtraIcons,
    [
        BellRing,
        Bookmark,
        Braces,
        Clock,
        Columns3,
        Download,
        Equal,
        EqualNot,
        Highlighter,
        Layers,
        Regex,
        WavesHorizontal
    ]
);

/// Three arms that become one river. The colors come from the theme.
pub const LOGO: &str = "logo.svg";
const LOGO_CONTENT: &[u8] = include_bytes!("../../assets/logo/mark.svg");

pub struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        if path == LOGO {
            return Ok(Some(Cow::Borrowed(LOGO_CONTENT)));
        }
        match ExtraIcons.load(path)? {
            Some(icon) => Ok(Some(icon)),
            None => Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        let mut paths = Assets.list(path)?;
        paths.extend(ExtraIcons.list(path)?);
        Ok(paths)
    }
}
