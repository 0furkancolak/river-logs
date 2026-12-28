//! Which key does what in the whole window, and the menus that offer the same commands.
//! The keys of the log itself are in [`super::log_list`].

use gpui::{Action, App, KeyBinding, Menu, MenuItem};

use super::main_view::KEY_CONTEXT;
use super::update_bar::{CHECKS_LABEL, ChangeUpdateChecks, LOOK_LABEL, LookForUpdate};
use super::{
    ChangeAppearance, Dismiss, Export, FocusExclusion, FocusFilter, OpenFiles, Quit, ShowSavedFilters, TITLE,
    ToggleGroups, ToggleLanes, ToggleOrder, TogglePause, ToggleSidePanel,
};

/// Names a key together with Cmd on macOS and Ctrl elsewhere.
macro_rules! command_key {
    ($key:literal) => {
        if cfg!(target_os = "macos") { concat!("cmd-", $key) } else { concat!("ctrl-", $key) }
    };
}
pub(super) use command_key;

/// A command as the menus show it.
pub struct MenuEntry {
    pub label: &'static str,
    pub action: Box<dyn Action>,
}

fn entry(label: &'static str, action: impl Action) -> MenuEntry {
    MenuEntry { label, action: Box::new(action) }
}

pub fn file_menu() -> Vec<MenuEntry> {
    vec![entry("Open files", OpenFiles), entry("Write the shown lines to a file", Export)]
}

pub fn view_menu() -> Vec<MenuEntry> {
    vec![
        entry("Search", FocusFilter),
        entry("Hide lines with a text", FocusExclusion),
        entry("Saved filters", ShowSavedFilters),
        entry("Pause or go live", TogglePause),
        entry("Group similar lines", ToggleGroups),
        entry("One column for each source", ToggleLanes),
        entry("Sort by arrival or by time", ToggleOrder),
        entry("Show or hide the side panel", ToggleSidePanel),
        entry("Change the appearance", ChangeAppearance),
    ]
}

pub fn update_menu() -> Vec<MenuEntry> {
    vec![entry(LOOK_LABEL, LookForUpdate), entry(CHECKS_LABEL, ChangeUpdateChecks)]
}

/// The menu bar of macOS. The window has the same commands in its own menu.
pub fn set_menus(cx: &mut App) {
    let item = |MenuEntry { label, action }| MenuItem::Action {
        name: label.into(),
        action,
        os_action: None,
        checked: false,
        disabled: false,
    };
    cx.set_menus([
        Menu::new(TITLE)
            .items(update_menu().into_iter().map(item).chain([MenuItem::action("Quit river-logs", Quit)])),
        Menu::new("File").items(file_menu().into_iter().map(item)),
        Menu::new("View").items(view_menu().into_iter().map(item)),
    ]);
}

pub fn bind_keys(cx: &mut App) {
    let view = Some(KEY_CONTEXT);
    cx.bind_keys([
        KeyBinding::new(command_key!("q"), Quit, None),
        KeyBinding::new(command_key!("w"), Quit, None),
        KeyBinding::new(command_key!("f"), FocusFilter, view),
        KeyBinding::new(command_key!("shift-f"), FocusExclusion, view),
        KeyBinding::new(command_key!("p"), TogglePause, view),
        KeyBinding::new(command_key!("o"), OpenFiles, view),
        KeyBinding::new(command_key!("shift-o"), ShowSavedFilters, view),
        KeyBinding::new(command_key!("g"), ToggleGroups, view),
        KeyBinding::new(command_key!("l"), ToggleLanes, view),
        KeyBinding::new(command_key!("shift-t"), ToggleOrder, view),
        KeyBinding::new(command_key!("b"), ToggleSidePanel, view),
        KeyBinding::new(command_key!("t"), ChangeAppearance, view),
        KeyBinding::new(command_key!("s"), Export, view),
        KeyBinding::new("escape", Dismiss, view),
    ]);
}
