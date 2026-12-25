//! The texts that are typed in the bottom row.

use std::path::Path;

use super::View;
use crate::cli::split_columns;
use crate::export::{self, Existing};
use crate::filter::FieldRule;
use crate::settings::SavedFilter;

const MAX_CHARS: usize = 200;

/// A text that is being typed.
pub struct Draft {
    pub prompt: Prompt,
    pub text: String,
}

/// What the typed text is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Prompt {
    Include,
    Exclude,
    FieldRule,
    Columns,
    Export,
    SaveFilter,
}

impl Prompt {
    pub fn label(self) -> &'static str {
        match self {
            Self::Include => "filter",
            Self::Exclude => "exclude",
            Self::FieldRule => "field (name=value, name!=value)",
            Self::Columns => "columns (name,name)",
            Self::Export => "write the shown lines to",
            Self::SaveFilter => "save the filter as",
        }
    }
}

impl View {
    pub fn draft(&self) -> Option<&Draft> {
        self.draft.as_ref()
    }

    pub fn start_editing(&mut self, prompt: Prompt) {
        let text = match prompt {
            Prompt::Include => self.spec().include.clone(),
            Prompt::Exclude => self.spec().exclude.clone(),
            Prompt::FieldRule => String::new(),
            Prompt::Columns => self.columns.join(","),
            Prompt::Export => export::suggested_name(),
            Prompt::SaveFilter => self.last_saved_filter.clone().unwrap_or_default(),
        };
        self.draft = Some(Draft { prompt, text });
    }

    pub fn type_character(&mut self, character: char) {
        if let Some(draft) = &mut self.draft
            && draft.text.chars().count() < MAX_CHARS
        {
            draft.text.push(character);
        }
    }

    pub fn erase_character(&mut self) {
        if let Some(draft) = &mut self.draft {
            draft.text.pop();
        }
    }

    /// Applies the draft, or keeps it for correction when it is invalid.
    pub fn accept_draft(&mut self) {
        let Some(draft) = self.draft.take() else {
            return;
        };
        self.apply(&draft);
        if self.error.is_some() {
            self.draft = Some(draft);
        }
    }

    pub fn cancel_draft(&mut self) {
        self.draft = None;
    }

    fn apply(&mut self, draft: &Draft) {
        let text = draft.text.clone();
        match draft.prompt {
            Prompt::Include => self.change_filter(|spec| spec.include = text),
            Prompt::Exclude => self.change_filter(|spec| spec.exclude = text),
            Prompt::FieldRule => match FieldRule::parse(text.trim()) {
                Ok(rule) => self.change_filter(|spec| spec.toggle_field(rule)),
                Err(reason) => self.error = Some(reason),
            },
            Prompt::Columns => self.columns = split_columns(&text),
            Prompt::Export => self.export(Path::new(&text)),
            Prompt::SaveFilter => self.save_filter(&text),
        }
    }

    fn export(&mut self, path: &Path) {
        let records =
            self.store.shown_entries().map(|entry| export::record_text(entry, &self.names[entry.source]));
        match export::write_file(path, records, Existing::Refuse) {
            Ok(count) => self.message = Some(format!("{count} records written to {}", path.display())),
            Err(reason) => self.error = Some(reason),
        }
    }

    fn save_filter(&mut self, name: &str) {
        match self.settings.save_filter(name, SavedFilter::of(self.spec(), &self.names)) {
            Ok(()) => {
                self.last_saved_filter = Some(name.trim().into());
                self.message =
                    Some(format!("filter saved as {}, F switches between saved ones", name.trim()));
            }
            Err(reason) => self.error = Some(reason),
        }
    }
}
