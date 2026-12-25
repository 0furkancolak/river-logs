//! Source names cut and padded to one common width.

#[cfg(test)]
mod tests;

const MAX_WIDTH: usize = 20;
const CUT_MARK: char = '…';

pub fn align(names: &[String]) -> Vec<String> {
    let width = names.iter().map(|name| name.chars().count()).max().unwrap_or(0).min(MAX_WIDTH);
    names.iter().map(|name| format!("{:<width$}", shorten(name))).collect()
}

/// Keeps the end, because paths differ there.
fn shorten(name: &str) -> String {
    let length = name.chars().count();
    if length <= MAX_WIDTH {
        return name.into();
    }
    let kept = name.chars().skip(length - MAX_WIDTH + 1);
    std::iter::once(CUT_MARK).chain(kept).collect()
}
