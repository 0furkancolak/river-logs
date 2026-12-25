//! Jumps, bookmarks, saved filters and the pages over the log.

use super::View;
use crate::entry::LogEntry;
use crate::screen::pages::Page;
use crate::similar;
use crate::store::{Direction, Sequence, Target};

impl View {
    /// Goes to the closest target from the current record on.
    pub fn jump(&mut self, target: Target, direction: Direction) {
        let from = self.current.and_then(|sequence| self.store.position_of(sequence));
        match self.store.find_shown(target, from, direction) {
            Some(index) => self.go_to(index),
            None => {
                let kind = match target {
                    Target::Error => "error",
                    Target::Match => "match",
                    Target::Bookmark => "bookmark",
                };
                self.message = Some(format!("no further {kind} in this direction"));
            }
        }
    }

    /// Moves the current record by one row. The first step chooses the bottom row.
    pub fn move_current(&mut self, direction: Direction) {
        let current = self.current.and_then(|sequence| self.store.position_of(sequence));
        let newest = self.store.shown_len().saturating_sub(1);
        let index = match (current, direction) {
            (None, _) => self.shown_up_to_bottom().saturating_sub(1),
            (Some(current), Direction::Older) => self.store.shown_before(current).saturating_sub(1),
            (Some(current), Direction::Newer) => self.store.shown_through(current).min(newest),
        };
        self.go_to(index);
    }

    /// Makes a shown record the current one, pauses, and scrolls only when it is not visible.
    fn go_to(&mut self, index: usize) {
        let Some(position) = self.store.shown_position(index) else {
            return;
        };
        self.current = Some(position.sequence);
        if self.visible_rows().contains(&index) {
            if !self.is_paused() {
                self.pause_at_newest();
            }
            return;
        }
        let centered_end = index + self.page_height / 2 + 1;
        self.pause_at_end(centered_end.max(self.oldest_page_end()).min(self.store.shown_len()));
    }

    /// The current record, or the one in the bottom row.
    fn chosen(&self) -> Option<Sequence> {
        let bottom = || self.shown_up_to_bottom().checked_sub(1);
        self.current
            .filter(|sequence| self.store.get(*sequence).is_some())
            .or_else(|| Some(self.store.shown_position(bottom()?)?.sequence))
    }

    pub fn chosen_entry(&self) -> Option<&LogEntry> {
        self.store.get(self.chosen()?).map(AsRef::as_ref)
    }

    pub fn toggle_bookmark(&mut self) {
        if let Some(sequence) = self.chosen() {
            self.store.toggle_bookmark(sequence);
        }
    }

    pub fn open_details(&mut self) {
        if let Some(sequence) = self.chosen() {
            // The record must not change while it is read.
            if !self.is_paused() {
                self.pause_at_newest();
            }
            self.current = Some(sequence);
            self.open_page = Some(Page::Details { scroll: 0 });
        }
    }

    pub fn open_groups(&mut self) {
        let groups = similar::group(self.store.shown_entries().map(AsRef::as_ref));
        self.open_page = Some(Page::Groups { groups, chosen: 0 });
    }

    /// Shows only records like the chosen group.
    pub fn accept_page(&mut self) {
        if let Some(Page::Groups { groups, chosen }) = self.open_page.take()
            && let Some(group) = groups.into_iter().nth(chosen)
        {
            self.change_filter(|spec| spec.template = Some(group.template));
        }
    }

    /// Applies the saved filter that follows the last one by name.
    pub fn use_next_saved_filter(&mut self) {
        let filters = match self.settings.read() {
            Ok(settings) => settings.filters,
            Err(reason) => {
                self.error = Some(reason);
                return;
            }
        };
        let is_later = |name: &&String| self.last_saved_filter.as_ref().is_none_or(|last| *name > last);
        let Some(name) = filters.keys().find(is_later).or_else(|| filters.keys().next()).cloned() else {
            self.message = Some("no filter was saved yet, S saves the current one".into());
            return;
        };
        let wanted = filters[&name].to_spec(&self.names);
        self.change_filter(|spec| *spec = wanted);
        self.message = Some(format!("saved filter: {name}"));
        self.last_saved_filter = Some(name);
    }
}
