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
/// Names that announce a level, as in `level=warn` or `"level": "warn"`.
const LEVEL_KEYS: [&str; 3] = ["level", "lvl", "severity"];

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

    /// Finds the level of a plain line: one that is announced by its key wins over a mere word.
    pub fn find_in_text(text: &str) -> Option<Self> {
        Self::find_after_key(text)
            .or_else(|| Self::find_upper_case_word(text))
            .or_else(|| Self::find_set_apart(text))
    }

    /// Finds `[warn]` and `warn:`. The latter counts only where a prefix ends, because prose also
    /// has texts like `connection error: refused`.
    fn find_set_apart(text: &str) -> Option<Self> {
        let mut previous = None;
        for word in text.split_whitespace().take(WORDS_SEARCHED) {
            let bracketed = word.strip_prefix('[').and_then(|rest| rest.split_once(']'));
            let announced = word.strip_suffix(':').filter(|_| previous.is_none_or(ends_prefix));
            let name = bracketed.map(|(name, _)| name).or(announced);
            if let Some(level) = name.and_then(Self::from_name) {
                return Some(level);
            }
            previous = Some(word);
        }
        None
    }

    fn find_after_key(text: &str) -> Option<Self> {
        let lowercase = text.to_ascii_lowercase();
        LEVEL_KEYS.iter().find_map(|key| {
            let mut positions = lowercase.match_indices(key);
            positions.find_map(|(start, _)| {
                let is_whole_word = !lowercase[..start].ends_with(|before: char| before.is_alphanumeric());
                let value = value_after_key(&lowercase[start + key.len()..])?;
                if is_whole_word { Self::from_name(value) } else { None }
            })
        })
    }

    fn find_upper_case_word(text: &str) -> Option<Self> {
        text.split(|character: char| !character.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .take(WORDS_SEARCHED)
            .filter(|word| word.chars().all(|character| character.is_ascii_uppercase()))
            .find_map(Self::from_name)
    }
}

/// Whether a time, a program name or a bracket ends here: `12:00:01`, `app[7]:`, `(main)`.
fn ends_prefix(word: &str) -> bool {
    let is_time = word.contains(':') && word.starts_with(|first: char| first.is_ascii_digit());
    is_time || word == "UTC" || word.ends_with([':', ']', ')', '|'])
}

/// Reads the word after `=` or `:`, with or without quotes.
fn value_after_key(rest: &str) -> Option<&str> {
    let rest = rest.trim_start_matches(['"', '\'']).trim_start();
    let value = rest.strip_prefix(['=', ':'])?.trim_start_matches([' ', '"', '\'']);
    value.split(|character: char| !character.is_alphanumeric()).next()
}
