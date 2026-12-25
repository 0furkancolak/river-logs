//! How many records of each severity fall into each stretch of time.

use crate::entry::Level;
use crate::entry::timestamp::{DAY, HOUR, MINUTE, Millis, SECOND};

#[cfg(test)]
mod tests;

/// Lengths of one bar that are easy to read.
const STEPS: [Millis; 18] = [
    100,
    250,
    500,
    SECOND,
    2 * SECOND,
    5 * SECOND,
    10 * SECOND,
    30 * SECOND,
    MINUTE,
    2 * MINUTE,
    5 * MINUTE,
    10 * MINUTE,
    30 * MINUTE,
    HOUR,
    3 * HOUR,
    6 * HOUR,
    12 * HOUR,
    DAY,
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Severity {
    Error,
    Warning,
    Info,
    /// Debugging and lines without a known level.
    Other,
}

impl Severity {
    pub const ALL: [Self; 4] = [Self::Error, Self::Warning, Self::Info, Self::Other];

    pub fn of(level: Option<Level>) -> Self {
        match level {
            Some(Level::Error | Level::Fatal) => Self::Error,
            Some(Level::Warn) => Self::Warning,
            Some(Level::Info) => Self::Info,
            Some(Level::Debug | Level::Trace) | None => Self::Other,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bar([usize; Severity::ALL.len()]);

impl Bar {
    pub fn count(self, severity: Severity) -> usize {
        self.0[severity as usize]
    }

    pub fn total(self) -> usize {
        self.0.iter().sum()
    }

    #[cfg(feature = "gui")]
    pub fn plus(self, other: Self) -> Self {
        Self(std::array::from_fn(|severity| self.0[severity] + other.0[severity]))
    }
}

/// Bars of equal length without gaps between them.
#[derive(Clone, Debug, PartialEq)]
pub struct Timeline {
    pub start: Millis,
    pub step: Millis,
    pub bars: Vec<Bar>,
}

impl Timeline {
    /// Uses at most `max_bars`. With a `span` only the newest part of the time is covered.
    pub fn build(
        records: impl Iterator<Item = (Millis, Severity)> + Clone,
        max_bars: usize,
        span: Option<Millis>,
    ) -> Option<Self> {
        let moments = records.clone().map(|(moment, _)| moment);
        let last = moments.clone().max()?;
        let earliest = span.map_or(Millis::MIN, |span| last.saturating_sub(span));
        let first = moments.min()?.max(earliest);
        let step = choose_step(last - first, Millis::try_from(max_bars).ok()?.max(2));
        let start = first.div_euclid(step) * step;
        let bar_at = |moment: Millis| usize::try_from((moment - start).div_euclid(step)).ok();
        let mut bars = vec![Bar::default(); bar_at(last)? + 1];
        for (moment, severity) in records {
            if let Some(bar) = bar_at(moment).and_then(|index| bars.get_mut(index)) {
                bar.0[severity as usize] += 1;
            }
        }
        Some(Self { start, step, bars })
    }

    pub fn end(&self) -> Millis {
        self.start + self.step * self.bars.len() as Millis
    }
}

/// Translates between places on the drawn timeline and moments.
#[cfg(any(feature = "gui", test))]
impl Timeline {
    /// The moment at a share of the whole length, between 0 and 1.
    pub fn moment_at(&self, share: f32) -> Millis {
        let length = (self.end() - self.start) as f64;
        self.start + (length * f64::from(share.clamp(0.0, 1.0))) as Millis
    }

    /// The reverse of [`Self::moment_at`].
    pub fn share_of(&self, moment: Millis) -> f32 {
        let length = (self.end() - self.start) as f64;
        ((moment - self.start) as f64 / length).clamp(0.0, 1.0) as f32
    }

    pub fn index_at(&self, share: f32) -> Option<usize> {
        let index = usize::try_from((self.moment_at(share) - self.start) / self.step).ok()?;
        Some(index.min(self.bars.len() - 1))
    }

    pub fn bar_at(&self, share: f32) -> Option<(Millis, Bar)> {
        let index = self.index_at(share)?;
        Some((self.start + self.step * index as Millis, self.bars[index]))
    }
}

/// One more bar than `length / step` can be needed, because the first one starts earlier.
fn choose_step(length: Millis, max_bars: Millis) -> Millis {
    let fits = |step: &Millis| length / step + 2 <= max_bars;
    let days_needed = length / DAY / (max_bars - 1).max(1) + 2;
    STEPS.into_iter().find(fits).unwrap_or(DAY * days_needed)
}
