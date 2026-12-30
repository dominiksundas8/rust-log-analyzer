use std::fmt;
use std::io::{self, BufRead};

use crate::filter::Filter;
use crate::parser::{LogLevel, parse_line};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summary {
    /// Every line read, including blank, invalid and filtered-out ones.
    pub total: u64,
    /// Empty or whitespace-only lines, whatever the filter.
    pub blank: u64,
    /// Other lines that could not be parsed, whatever the filter.
    pub invalid: u64,
    /// Entries with an unknown level that only the minimum level kept out.
    pub excluded_unknown: u64,
    /// Matching entries, indexed by `Level as usize`.
    by_level: [u64; LogLevel::ALL.len()],
}

impl Summary {
    /// Entries of this level that passed the filter.
    pub fn count(&self, level: LogLevel) -> u64 {
        self.by_level[level as usize]
    }

    /// Entries of any level that passed the filter.
    pub fn matched(&self) -> u64 {
        self.by_level.iter().sum()
    }

    fn record(&mut self, line: &str, filter: &Filter) {
        self.total += 1;
        if line.trim().is_empty() {
            self.blank += 1;
            return;
        }
        match parse_line(line) {
            Ok(entry) if filter.matches(&entry) => self.by_level[entry.level as usize] += 1,
            // Not a match although the text is, so the minimum level excluded it.
            Ok(entry) if entry.level == LogLevel::Unknown && filter.matches_text(&entry) => {
                self.excluded_unknown += 1;
            }
            Ok(_) => {}
            Err(_) => self.invalid += 1,
        }
    }
}

impl fmt::Display for Summary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Total lines:   {}", self.total)?;
        writeln!(f, "Blank lines:   {}", self.blank)?;
        writeln!(f, "Invalid lines: {}", self.invalid)?;
        writeln!(f, "Matched:       {}", self.matched())?;
        for level in LogLevel::ALL.into_iter().rev() {
            let count = self.count(level);
            // Always zero when a minimum level is set.
            if level == LogLevel::Unknown && count == 0 {
                continue;
            }
            writeln!(f, "  {level:<7}  {count}")?;
        }
        if self.excluded_unknown > 0 {
            writeln!(
                f,
                "Excluded:      {} (unknown level, below the minimum)",
                self.excluded_unknown
            )?;
        }
        Ok(())
    }
}

const UTF8_BOM: &[u8] = b"\xef\xbb\xbf";

/// Reads to the end, holding one line in memory at a time. Bytes that are not
/// UTF-8 are replaced rather than treated as an error, and a leading byte order
/// mark is skipped.
pub fn analyze(mut reader: impl BufRead, filter: &Filter) -> io::Result<Summary> {
    let mut summary = Summary::default();
    let mut line = Vec::new();
    while reader.read_until(b'\n', &mut line)? > 0 {
        let mut bytes = line.as_slice();
        if summary.total == 0 {
            bytes = bytes.strip_prefix(UTF8_BOM).unwrap_or(bytes);
            if bytes.is_empty() {
                // The input was only a byte order mark.
                break;
            }
        }
        summary.record(&String::from_utf8_lossy(bytes), filter);
        line.clear();
    }
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &[u8] = b"2026-01-01T00:00:00Z INFO started\r\n\
        2026-01-01T00:00:01Z WARN db slow\n\
        \n\
        garbage\n\
        2026-01-01T00:00:02Z AUDIT db gone\n\
        2026-01-01T00:00:02Z ERROR db \xff down";

    #[test]
    fn counts_without_filter() {
        let summary = analyze(LOG, &Filter::default()).unwrap();
        assert_eq!(
            (
                summary.total,
                summary.blank,
                summary.invalid,
                summary.matched()
            ),
            (6, 1, 1, 4)
        );
        assert_eq!(summary.count(LogLevel::Error), 1);
        assert_eq!(summary.count(LogLevel::Debug), 0);
        assert_eq!(summary.count(LogLevel::Unknown), 1);
        assert!(summary.to_string().contains("UNKNOWN"));
    }

    #[test]
    fn filter_leaves_total_and_invalid_alone() {
        let filter = Filter::default()
            .min_level(LogLevel::Error)
            .contains("DOWN");
        let summary = analyze(LOG, &filter).unwrap();
        assert_eq!(
            (
                summary.total,
                summary.blank,
                summary.invalid,
                summary.matched()
            ),
            (6, 1, 1, 1)
        );
        assert_eq!(summary.count(LogLevel::Warn), 0);
        assert!(!summary.to_string().contains("UNKNOWN"));
    }

    #[test]
    fn counts_unknown_entries_excluded_by_min_level() {
        let excluded = |filter| analyze(LOG, &filter).unwrap().excluded_unknown;
        let min_level = Filter::default().min_level(LogLevel::Trace);
        assert_eq!(excluded(min_level.clone()), 1);
        assert_eq!(excluded(min_level.clone().contains("gone")), 1);
        assert_eq!(excluded(min_level.contains("slow")), 0);
        assert_eq!(excluded(Filter::default().contains("slow")), 0);
        assert_eq!(excluded(Filter::default()), 0);
    }

    #[test]
    fn leading_byte_order_mark_is_ignored() {
        let log = b"\xef\xbb\xbf2026-01-01T00:00:00Z INFO a\n2026-01-01T00:00:01Z INFO b\n";
        let summary = analyze(&log[..], &Filter::default()).unwrap();
        assert_eq!(
            (summary.total, summary.invalid, summary.matched()),
            (2, 0, 2)
        );

        let only_mark = analyze(&b"\xef\xbb\xbf"[..], &Filter::default()).unwrap();
        assert_eq!(only_mark, Summary::default());
    }

    #[test]
    fn empty_input() {
        assert_eq!(
            analyze(&b""[..], &Filter::default()).unwrap(),
            Summary::default()
        );
    }
}
