use crate::parser::{LogEntry, LogLevel};

/// Conditions an entry must all meet. The default filter matches everything;
/// conditions are added by chaining:
///
/// ```
/// use rust_log_analyzer::{Filter, LogLevel};
///
/// let filter = Filter::default().min_level(LogLevel::Warn).contains("timeout");
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    min_level: Option<LogLevel>,
    /// Already lowercased, so it is not redone for every line.
    contains: Option<String>,
}

impl Filter {
    /// Requires this level or a more severe one, which rules out `Unknown`.
    pub fn min_level(mut self, level: LogLevel) -> Self {
        self.min_level = Some(level);
        self
    }

    /// Requires `text` in the message, ignoring case.
    pub fn contains(mut self, text: &str) -> Self {
        self.contains = Some(lowercase(text));
        self
    }

    pub fn matches(&self, entry: &LogEntry<'_>) -> bool {
        self.min_level.is_none_or(|min| entry.level >= min) && self.matches_text(entry)
    }

    /// Checks the substring alone, whatever the minimum level.
    pub(crate) fn matches_text(&self, entry: &LogEntry<'_>) -> bool {
        self.contains
            .as_deref()
            .is_none_or(|needle| lowercase(entry.message).contains(needle))
    }
}

/// Lowercases each character on its own, using one form of the Greek sigma.
/// `str::to_lowercase` picks the form by position in the word, which would break
/// substring search.
fn lowercase(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| if c == 'ς' { 'σ' } else { c })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(level: LogLevel, message: &str) -> LogEntry<'_> {
        LogEntry {
            timestamp: "2026-01-01T00:00:00Z",
            level,
            message,
        }
    }

    #[test]
    fn default_matches_everything() {
        assert!(Filter::default().matches(&entry(LogLevel::Trace, "x")));
    }

    #[test]
    fn min_level_is_inclusive() {
        let filter = Filter::default().min_level(LogLevel::Warn);
        assert!(!filter.matches(&entry(LogLevel::Info, "x")));
        assert!(filter.matches(&entry(LogLevel::Warn, "x")));
        assert!(filter.matches(&entry(LogLevel::Error, "x")));
    }

    #[test]
    fn any_min_level_excludes_unknown() {
        let unknown = entry(LogLevel::Unknown, "x");
        assert!(Filter::default().contains("x").matches(&unknown));
        assert!(
            !Filter::default()
                .min_level(LogLevel::Trace)
                .matches(&unknown)
        );
    }

    #[test]
    fn substring_ignores_case() {
        let filter = Filter::default().contains("TimeOut");
        assert!(filter.matches(&entry(LogLevel::Info, "DB TIMEOUT hit")));
        assert!(!filter.matches(&entry(LogLevel::Info, "time out")));
        assert!(
            Filter::default()
                .contains("È")
                .matches(&entry(LogLevel::Info, "è giù"))
        );
        assert!(
            Filter::default()
                .contains("ΟΣ")
                .matches(&entry(LogLevel::Info, "ΟΣΑ"))
        );
    }

    #[test]
    fn substring_treats_both_lowercase_sigmas_as_equal() {
        let word_final = entry(LogLevel::Info, "οδος");
        assert!(Filter::default().contains("ΟΔΟΣ").matches(&word_final));
        assert!(Filter::default().contains("οδοσ").matches(&word_final));
    }

    #[test]
    fn substring_searches_message_only() {
        assert!(
            !Filter::default()
                .contains("info")
                .matches(&entry(LogLevel::Info, "x"))
        );
        assert!(
            !Filter::default()
                .contains("2026")
                .matches(&entry(LogLevel::Info, "x"))
        );
    }

    #[test]
    fn substring_can_contain_quotes_and_spaces() {
        let filter = Filter::default().contains("\"get /health\" took");
        assert!(filter.matches(&entry(LogLevel::Info, "\"GET /health\" took 3ms")));
        assert!(!filter.matches(&entry(LogLevel::Info, "GET /health took 3ms")));
    }

    #[test]
    fn empty_substring_matches_everything() {
        assert!(
            Filter::default()
                .contains("")
                .matches(&entry(LogLevel::Info, "x"))
        );
    }

    #[test]
    fn chaining_order_does_not_matter() {
        assert_eq!(
            Filter::default().min_level(LogLevel::Warn).contains("db"),
            Filter::default().contains("db").min_level(LogLevel::Warn)
        );
    }

    #[test]
    fn conditions_are_combined_with_and() {
        let filter = Filter::default().min_level(LogLevel::Warn).contains("db");
        assert!(filter.matches(&entry(LogLevel::Error, "db down")));
        assert!(!filter.matches(&entry(LogLevel::Info, "db up")));
        assert!(!filter.matches(&entry(LogLevel::Error, "disk full")));
    }
}
