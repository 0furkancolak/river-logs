//! A filter in the form that is written to the settings.

use serde::{Deserialize, Serialize};

use crate::entry::Level;
use crate::filter::{FieldRule, FilterSpec, Others, Scope, Syntax};

/// Sources are named, because their numbers differ between two runs. A time range is left out,
/// because it only makes sense for the lines of one moment.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct SavedFilter {
    include: String,
    exclude: String,
    regex: bool,
    all_fields: bool,
    keep_others: bool,
    level: Option<String>,
    fields: Vec<String>,
    template: Option<String>,
    hidden_sources: Vec<String>,
}

impl SavedFilter {
    pub fn of(spec: &FilterSpec, names: &[String]) -> Self {
        Self {
            include: spec.include.clone(),
            exclude: spec.exclude.clone(),
            regex: spec.syntax == Syntax::Regex,
            all_fields: spec.scope == Scope::AllFields,
            keep_others: spec.others == Others::Keep,
            level: spec.min_level.map(|level| level.label().into()),
            fields: spec.fields.iter().map(ToString::to_string).collect(),
            template: spec.template.clone(),
            hidden_sources: spec.hidden_sources.iter().filter_map(|id| names.get(*id).cloned()).collect(),
        }
    }

    /// Leaves out what does not fit, such as a source that is not followed this time.
    pub fn to_spec(&self, names: &[String]) -> FilterSpec {
        let source_id = |name: &String| names.iter().position(|known| known == name);
        FilterSpec {
            include: self.include.clone(),
            others: if self.keep_others { Others::Keep } else { Others::Hide },
            exclude: self.exclude.clone(),
            syntax: if self.regex { Syntax::Regex } else { Syntax::Text },
            scope: if self.all_fields { Scope::AllFields } else { Scope::Line },
            min_level: self.level.as_deref().and_then(Level::from_name),
            hidden_sources: self.hidden_sources.iter().filter_map(source_id).collect(),
            fields: self.fields.iter().filter_map(|text| FieldRule::parse(text).ok()).collect(),
            template: self.template.clone(),
            time_range: None,
        }
    }
}
