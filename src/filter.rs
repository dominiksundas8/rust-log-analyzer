use crate::parser::{Level, LogEntry};

/// Conditions an entry must all meet. The default filter matches everything.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    min_level: Option<Level>,
    /// Already lowercased, so it is not redone for every line.
    contains: Option<String>,
}

impl Filter {
    pub fn new(min_level: Option<Level>, contains: Option<&str>) -> Self {
        Filter {
            min_level,
            contains: contains.map(lowercase),
        }
    }

    /// The substring is looked for in the message only, ignoring case.
    pub fn matches(&self, entry: &LogEntry<'_>) -> bool {
        self.min_level.is_none_or(|min| entry.level >= min)
            && self
                .contains
                .as_deref()
                .is_none_or(|needle| lowercase(entry.message).contains(needle))
    }
}

/// Lowercases each character on its own. `str::to_lowercase` maps a Greek
/// sigma differently at the end of a word, which would break substring search.
fn lowercase(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(level: Level, message: &str) -> LogEntry<'_> {
        LogEntry {
            timestamp: "2026-01-01T00:00:00Z",
            level,
            message,
        }
    }

    #[test]
    fn default_matches_everything() {
        assert!(Filter::default().matches(&entry(Level::Trace, "x")));
    }

    #[test]
    fn min_level_is_inclusive() {
        let filter = Filter::new(Some(Level::Warn), None);
        assert!(!filter.matches(&entry(Level::Info, "x")));
        assert!(filter.matches(&entry(Level::Warn, "x")));
        assert!(filter.matches(&entry(Level::Error, "x")));
    }

    #[test]
    fn substring_ignores_case() {
        let filter = Filter::new(None, Some("TimeOut"));
        assert!(filter.matches(&entry(Level::Info, "DB TIMEOUT hit")));
        assert!(!filter.matches(&entry(Level::Info, "time out")));
        assert!(Filter::new(None, Some("È")).matches(&entry(Level::Info, "è giù")));
        assert!(Filter::new(None, Some("ΟΣ")).matches(&entry(Level::Info, "ΟΣΑ")));
    }

    #[test]
    fn substring_searches_message_only() {
        assert!(!Filter::new(None, Some("info")).matches(&entry(Level::Info, "x")));
        assert!(!Filter::new(None, Some("2026")).matches(&entry(Level::Info, "x")));
    }

    #[test]
    fn conditions_are_combined_with_and() {
        let filter = Filter::new(Some(Level::Warn), Some("db"));
        assert!(filter.matches(&entry(Level::Error, "db down")));
        assert!(!filter.matches(&entry(Level::Info, "db up")));
        assert!(!filter.matches(&entry(Level::Error, "disk full")));
    }
}
