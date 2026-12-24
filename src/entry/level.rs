#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
    Fatal,
}

/// How far into a plain line a level name is searched, so that prose is not mistaken for one.
const WORDS_SEARCHED: usize = 16;

impl Level {
    pub const ALL: [Self; 6] = [Self::Trace, Self::Debug, Self::Info, Self::Warn, Self::Error, Self::Fatal];

    pub fn label(self) -> &'static str {
        match self {
            Self::Trace => "TRACE",
            Self::Debug => "DEBUG",
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
            Self::Fatal => "FATAL",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "trace" => Some(Self::Trace),
            "debug" => Some(Self::Debug),
            "info" | "notice" => Some(Self::Info),
            "warn" | "warning" => Some(Self::Warn),
            "error" | "err" => Some(Self::Error),
            "fatal" | "critical" | "crit" | "panic" | "alert" | "emergency" | "emerg" => Some(Self::Fatal),
            _ => None,
        }
    }

    /// Reads the numbers of pino and bunyan. Smaller scales such as syslog run the other way,
    /// so they are left unknown instead of guessed.
    pub fn from_number(number: u64) -> Option<Self> {
        match number {
            0..10 => None,
            10..20 => Some(Self::Trace),
            20..30 => Some(Self::Debug),
            30..40 => Some(Self::Info),
            40..50 => Some(Self::Warn),
            50..60 => Some(Self::Error),
            _ => Some(Self::Fatal),
        }
    }

    /// Finds an upper case level name near the start of a plain line.
    pub fn find_in_text(text: &str) -> Option<Self> {
        text.split(|character: char| !character.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .take(WORDS_SEARCHED)
            .filter(|word| word.chars().all(|character| character.is_ascii_uppercase()))
            .find_map(Self::from_name)
    }
}
