use std::fmt;
use std::io::{self, BufRead};

use crate::filter::Filter;
use crate::parser::{Level, LogEntry};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summary {
    /// Every line read, including invalid and filtered-out ones.
    pub total: u64,
    /// Lines that could not be parsed, whatever the filter.
    pub invalid: u64,
    /// Matching entries, indexed by `Level as usize`.
    by_level: [u64; Level::ALL.len()],
}

impl Summary {
    /// Entries of this level that passed the filter.
    pub fn count(&self, level: Level) -> u64 {
        self.by_level[level as usize]
    }

    /// Entries of any level that passed the filter.
    pub fn matched(&self) -> u64 {
        self.by_level.iter().sum()
    }

    fn record(&mut self, line: &str, filter: &Filter) {
        self.total += 1;
        match LogEntry::parse(line) {
            Ok(entry) if filter.matches(&entry) => self.by_level[entry.level as usize] += 1,
            Ok(_) => {}
            Err(_) => self.invalid += 1,
        }
    }
}

impl fmt::Display for Summary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Total lines:   {}", self.total)?;
        writeln!(f, "Invalid lines: {}", self.invalid)?;
        writeln!(f, "Matched:       {}", self.matched())?;
        for level in Level::ALL.into_iter().rev() {
            writeln!(f, "  {level:<5}  {}", self.count(level))?;
        }
        Ok(())
    }
}

/// Reads to the end, holding one line in memory at a time. Bytes that are not
/// UTF-8 are replaced rather than treated as an error.
pub fn analyze(mut reader: impl BufRead, filter: &Filter) -> io::Result<Summary> {
    let mut summary = Summary::default();
    let mut line = Vec::new();
    while reader.read_until(b'\n', &mut line)? > 0 {
        summary.record(&String::from_utf8_lossy(&line), filter);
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
        2026-01-01T00:00:02Z ERROR db \xff down";

    #[test]
    fn counts_without_filter() {
        let summary = analyze(LOG, &Filter::default()).unwrap();
        assert_eq!(
            (summary.total, summary.invalid, summary.matched()),
            (5, 2, 3)
        );
        assert_eq!(summary.count(Level::Error), 1);
        assert_eq!(summary.count(Level::Debug), 0);
    }

    #[test]
    fn filter_leaves_total_and_invalid_alone() {
        let filter = Filter::new(Some(Level::Error), Some("DOWN"));
        let summary = analyze(LOG, &filter).unwrap();
        assert_eq!(
            (summary.total, summary.invalid, summary.matched()),
            (5, 2, 1)
        );
        assert_eq!(summary.count(Level::Warn), 0);
    }

    #[test]
    fn empty_input() {
        assert_eq!(
            analyze(&b""[..], &Filter::default()).unwrap(),
            Summary::default()
        );
    }
}
