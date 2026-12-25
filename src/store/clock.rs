//! Estimates when records without a time stamp happened.

use std::collections::BTreeMap;

use crate::entry::timestamp::Millis;
use crate::entry::{LogEntry, SourceId};

/// The last stamped record of each source and when it arrived.
#[derive(Default)]
pub struct Clocks(BTreeMap<SourceId, Clock>);

struct Clock {
    stamp: Millis,
    received: Millis,
}

impl Clocks {
    /// Lines without a stamp continue from the last stamped one of their source by the time that
    /// passed since. So old lines that are read at once do not all seem to happen now.
    pub fn moment_of(&mut self, entry: &LogEntry, received: Millis) -> Millis {
        if let Some(stamp) = entry.stamp {
            self.0.insert(entry.source, Clock { stamp, received });
            return stamp;
        }
        match self.0.get(&entry.source).filter(|_| !entry.is_notice()) {
            Some(clock) => clock.stamp + (received - clock.received).max(0),
            None => received,
        }
    }
}
