//! Whether a source is working at the moment.

use std::sync::{Arc, Mutex, PoisonError};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SourceState {
    #[default]
    Starting,
    Running,
    /// A lost file or an ended command. It is tried again.
    Interrupted,
    /// Nothing more can come.
    Ended,
}

/// Written by the thread of the source, read by the window.
#[derive(Clone, Default)]
pub struct SharedState(Arc<Mutex<SourceState>>);

impl SharedState {
    pub fn set(&self, state: SourceState) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = state;
    }

    #[cfg(any(feature = "gui", test))]
    pub fn get(&self) -> SourceState {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
