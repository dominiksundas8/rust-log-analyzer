use std::fmt;
use std::str::FromStr;

/// Severity, ordered from least to most severe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl Level {
    pub const ALL: [Level; 5] = [
        Level::Trace,
        Level::Debug,
        Level::Info,
        Level::Warn,
        Level::Error,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Level::Trace => "TRACE",
            Level::Debug => "DEBUG",
            Level::Info => "INFO",
            Level::Warn => "WARN",
            Level::Error => "ERROR",
        }
    }
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.as_str())
    }
}

impl FromStr for Level {
    type Err = ParseError;

    /// Accepts any letter case, and `WARNING` as an alias of `WARN`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.eq_ignore_ascii_case("WARNING") {
            return Ok(Level::Warn);
        }
        Level::ALL
            .into_iter()
            .find(|level| s.eq_ignore_ascii_case(level.as_str()))
            .ok_or(ParseError::UnknownLevel)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseError {
    MissingField,
    InvalidTimestamp,
    UnknownLevel,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ParseError::MissingField => "missing timestamp, level or message",
            ParseError::InvalidTimestamp => "invalid ISO-8601 timestamp",
            ParseError::UnknownLevel => "unknown level",
        })
    }
}

impl std::error::Error for ParseError {}

/// One valid log line, borrowing from the input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogEntry<'a> {
    pub timestamp: &'a str,
    pub level: Level,
    pub message: &'a str,
}

impl<'a> LogEntry<'a> {
    /// Fields may be separated by more than one whitespace character, since
    /// many loggers pad the level column.
    pub fn parse(line: &'a str) -> Result<Self, ParseError> {
        let (timestamp, rest) = split_field(line)?;
        if !is_valid_timestamp(timestamp) {
            return Err(ParseError::InvalidTimestamp);
        }
        let (level, rest) = split_field(rest)?;
        let level = level.parse()?;
        let message = rest.trim();
        if message.is_empty() {
            return Err(ParseError::MissingField);
        }
        Ok(LogEntry {
            timestamp,
            level,
            message,
        })
    }
}

fn split_field(s: &str) -> Result<(&str, &str), ParseError> {
    let s = s.trim_start();
    if s.is_empty() {
        return Err(ParseError::MissingField);
    }
    Ok(s.split_once(char::is_whitespace).unwrap_or((s, "")))
}

/// `YYYY-MM-DDTHH:MM:SS`, optional fraction, optional `Z` or `±HH:MM`.
fn is_valid_timestamp(s: &str) -> bool {
    let Some((base, suffix)) = s.as_bytes().split_at_checked(19) else {
        return false;
    };
    is_valid_date_time(base) && is_valid_suffix(suffix)
}

fn is_valid_date_time(b: &[u8]) -> bool {
    let separators = [(4, b'-'), (7, b'-'), (10, b'T'), (13, b':'), (16, b':')];
    if separators.iter().any(|&(i, sep)| b[i] != sep) {
        return false;
    }
    let fields = (
        number(&b[0..4]),
        number(&b[5..7]),
        number(&b[8..10]),
        number(&b[11..13]),
        number(&b[14..16]),
        number(&b[17..19]),
    );
    let (Some(year), Some(month), Some(day), Some(hour), Some(minute), Some(second)) = fields
    else {
        return false;
    };
    // Second 60 is a leap second.
    (1..=days_in_month(year, month)).contains(&day) && hour <= 23 && minute <= 59 && second <= 60
}

fn is_valid_suffix(mut b: &[u8]) -> bool {
    // ISO 8601 allows either a dot or a comma before the fraction.
    if let [b'.' | b',', rest @ ..] = b {
        let digits = rest.iter().take_while(|c| c.is_ascii_digit()).count();
        if digits == 0 {
            return false;
        }
        b = &rest[digits..];
    }
    match b {
        [] | [b'Z'] => true,
        [b'+' | b'-', h1, h2, b':', m1, m2] => {
            number(&[*h1, *h2]).is_some_and(|h| h <= 23)
                && number(&[*m1, *m2]).is_some_and(|m| m <= 59)
        }
        _ => false,
    }
}

fn number(digits: &[u8]) -> Option<u32> {
    digits.iter().try_fold(0, |acc, c| {
        c.is_ascii_digit().then(|| acc * 10 + u32::from(c - b'0'))
    })
}

/// Returns 0 for a month outside 1..=12, so no day is valid in it.
fn days_in_month(year: u32, month: u32) -> u32 {
    let leap = year.is_multiple_of(4) && !year.is_multiple_of(100) || year.is_multiple_of(400);
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_line() {
        let entry = LogEntry::parse("2026-01-02T03:04:05Z ERROR db: timed  out\r").unwrap();
        assert_eq!(entry.timestamp, "2026-01-02T03:04:05Z");
        assert_eq!(entry.level, Level::Error);
        assert_eq!(entry.message, "db: timed  out");
    }

    #[test]
    fn accepts_padded_level() {
        let entry = LogEntry::parse("2026-01-02T03:04:05Z INFO  started").unwrap();
        assert_eq!(entry.message, "started");
    }

    #[test]
    fn rejects_bad_lines() {
        use ParseError::*;
        for (line, expected) in [
            ("", MissingField),
            ("   ", MissingField),
            ("2026-01-02T03:04:05Z", MissingField),
            ("2026-01-02T03:04:05Z INFO", MissingField),
            ("2026-01-02T03:04:05Z INFO  ", MissingField),
            ("2026-01-02T03:04:05Z FATAL boom", UnknownLevel),
            ("2026-01-02 03:04:05 INFO hi", InvalidTimestamp),
            ("    at com.example.Main", InvalidTimestamp),
        ] {
            assert_eq!(LogEntry::parse(line), Err(expected), "{line:?}");
        }
    }

    #[test]
    fn levels_parse_and_order() {
        assert_eq!("warning".parse(), Ok(Level::Warn));
        assert_eq!("Info".parse(), Ok(Level::Info));
        assert_eq!("".parse::<Level>(), Err(ParseError::UnknownLevel));
        assert!(Level::ALL.is_sorted());
    }

    #[test]
    fn valid_timestamps() {
        for ts in [
            "2026-12-30T14:03:00",
            "2026-12-30T14:03:00Z",
            "2026-12-30T14:03:00.123456Z",
            "2026-12-30T14:03:00,123",
            "2026-12-30T14:03:00+01:00",
            "2026-12-30T14:03:00.5-05:30",
            "2024-02-29T00:00:00Z",
            "2000-02-29T00:00:00Z",
            "2016-12-31T23:59:60Z",
        ] {
            assert!(is_valid_timestamp(ts), "{ts}");
        }
    }

    #[test]
    fn invalid_timestamps() {
        for ts in [
            "2026-12-30",
            "2026-13-01T00:00:00Z",
            "2026-00-01T00:00:00Z",
            "2026-04-31T00:00:00Z",
            "2026-01-00T00:00:00Z",
            "2026-02-29T00:00:00Z",
            "1900-02-29T00:00:00Z",
            "2026-01-01T24:00:00Z",
            "2026-01-01T00:60:00Z",
            "2026-01-01T00:00:61Z",
            "2026-01-01T00:00:00.Z",
            "2026-01-01T00:00:00+0100",
            "2026-01-01T00:00:00+24:00",
            "2026-01-01T00:00:00Zjunk",
            "2026-01-01T00:00:0é",
            "+026-01-01T00:00:00Z",
        ] {
            assert!(!is_valid_timestamp(ts), "{ts}");
        }
    }
}
