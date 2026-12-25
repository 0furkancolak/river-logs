//! What the screen and the window start with.

use crate::entry::Joining;
use crate::filter::Filter;
use crate::rules::{AlertWatch, Highlighter};
use crate::settings::SettingsFile;
use crate::store::{LogStore, Order};

pub struct ViewOptions {
    pub filter: Filter,
    pub max_lines: usize,
    pub order: Order,
    pub joining: Joining,
    /// JSON fields with a column of their own.
    pub columns: Vec<String>,
    pub highlighter: Highlighter,
    pub alerts: AlertWatch,
    pub settings: SettingsFile,
}

impl ViewOptions {
    pub fn create_store(&self) -> LogStore {
        let mut store = LogStore::new(self.filter.clone(), self.max_lines);
        store.set_order(self.order);
        store.set_joining(self.joining);
        store
    }

    #[cfg(test)]
    pub fn for_test(filter: Filter, max_lines: usize) -> Self {
        Self {
            filter,
            max_lines,
            order: Order::Arrival,
            joining: Joining::Records,
            columns: Vec::new(),
            highlighter: Highlighter::default(),
            alerts: AlertWatch::compile(&[]).unwrap(),
            settings: SettingsFile::default(),
        }
    }
}
