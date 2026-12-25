//! Groups records that differ only in their numbers and identifiers.

use std::collections::HashMap;

use crate::entry::timestamp::Millis;
use crate::entry::{Level, LogEntry};

#[cfg(test)]
mod tests;

/// Stands for a changing part.
const PLACEHOLDER: char = '#';
/// Characters that join changing parts to one, as in a date or an address.
const JOINTS: [char; 6] = ['.', ':', '-', '/', ',', '_'];
/// The rest of a long line does not matter for its kind.
const MAX_CHARS: usize = 200;
const MAX_GROUPS: usize = 500;

/// Replaces every word that contains a digit: `took 12 ms` becomes `took # ms`.
pub fn template_of(text: &str) -> String {
    let mut template = String::new();
    let mut word = String::new();
    for character in text.chars().take(MAX_CHARS) {
        if character.is_alphanumeric() {
            word.push(character);
        } else {
            add_word(&mut template, &word);
            word.clear();
            template.push(character);
        }
    }
    add_word(&mut template, &word);
    template
}

fn add_word(template: &mut String, word: &str) {
    if !word.contains(|character: char| character.is_ascii_digit()) {
        template.push_str(word);
        return;
    }
    let before_joint = template.strip_suffix(JOINTS);
    match before_joint.filter(|text| text.ends_with(PLACEHOLDER)).map(str::len) {
        Some(length) => template.truncate(length),
        None => template.push(PLACEHOLDER),
    }
}

/// Records with the same template.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub template: String,
    pub count: usize,
    pub worst_level: Option<Level>,
    pub latest: Millis,
}

/// The groups of `entries`, the largest first.
pub fn group<'a>(entries: impl Iterator<Item = &'a LogEntry>) -> Vec<Group> {
    let mut groups: HashMap<String, Group> = HashMap::new();
    for entry in entries.filter(|entry| !entry.is_notice()) {
        let template = template_of(entry.message());
        let group = groups.entry(template).or_insert_with_key(|template| Group {
            template: template.clone(),
            count: 0,
            worst_level: None,
            latest: entry.moment,
        });
        group.count += 1;
        group.worst_level = group.worst_level.max(entry.level);
        group.latest = group.latest.max(entry.moment);
    }
    let mut groups: Vec<Group> = groups.into_values().collect();
    groups.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.template.cmp(&b.template)));
    groups.truncate(MAX_GROUPS);
    groups
}

/// The template without the time stamp at its start, which tells nothing about the kind of line.
pub fn title_of(template: &str) -> &str {
    let title = template.trim_start_matches(['#', ' ']);
    if title.is_empty() { template } else { title }
}
