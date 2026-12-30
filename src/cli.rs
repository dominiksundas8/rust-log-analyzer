use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;

use crate::filter::Filter;
use crate::parser::LogLevel;

pub const HELP: &str = "\
Summarize log lines of the form `<ISO-8601 timestamp> <LEVEL> <message>`.

Usage: rust-log-analyzer [OPTIONS] [FILE]

Arguments:
  [FILE]  Log file to read; stdin if omitted or `-`

Options:
  -l, --min-level <LEVEL>  Count only entries at or above this level
                           (trace, debug, info, warn, error, fatal)
  -c, --contains <TEXT>    Count only entries whose message contains TEXT,
                           ignoring case
  -h, --help               Print help
  -V, --version            Print version

Filters affect the level counts, not the total, blank or invalid line
counts. CRITICAL and CRIT count as FATAL. Entries with any other unrecognized
level are counted as UNKNOWN or, if a minimum level is set, as excluded.
";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    Stdin,
    File(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub input: Input,
    pub filter: Filter,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Run(Config),
    Help,
    Version,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliError {
    UnknownOption(String),
    MissingValue(&'static str),
    UnexpectedValue(&'static str),
    InvalidLevel(String),
    InvalidUnicode(&'static str),
    TooManyFiles,
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CliError::UnknownOption(option) => write!(f, "unknown option '{option}'"),
            CliError::MissingValue(option) => write!(f, "{option} needs a value"),
            CliError::UnexpectedValue(option) => write!(f, "{option} does not take a value"),
            CliError::InvalidLevel(level) => write!(
                f,
                "invalid level '{level}' (expected trace, debug, info, warn, error or fatal)"
            ),
            CliError::InvalidUnicode(option) => {
                write!(f, "the value of {option} is not valid UTF-8")
            }
            CliError::TooManyFiles => f.write_str("only one FILE can be given"),
        }
    }
}

impl std::error::Error for CliError {}

/// Parses the arguments, without the program name. If an option is repeated,
/// the last value wins.
pub fn parse_args(args: impl IntoIterator<Item = OsString>) -> Result<Command, CliError> {
    let mut args = args.into_iter();
    let mut file: Option<OsString> = None;
    let mut filter = Filter::default();
    let mut options_ended = false;

    while let Some(arg) = args.next() {
        let is_option =
            !options_ended && arg != "-" && arg.as_encoded_bytes().first() == Some(&b'-');
        if !is_option {
            if file.replace(arg).is_some() {
                return Err(CliError::TooManyFiles);
            }
            continue;
        }

        let Some(text) = arg.to_str() else {
            return Err(CliError::UnknownOption(arg.to_string_lossy().into_owned()));
        };
        // `--name=value` is accepted for long options only.
        let (name, inline) = match text.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name, Some(value)),
            _ => (text, None),
        };
        match name {
            "-l" | "--min-level" => {
                let value = option_value("--min-level", inline, &mut args)?;
                let level = LogLevel::from_name(&value).ok_or(CliError::InvalidLevel(value))?;
                filter = filter.min_level(level);
            }
            "-c" | "--contains" => {
                filter = filter.contains(&option_value("--contains", inline, &mut args)?);
            }
            "--help" if inline.is_some() => return Err(CliError::UnexpectedValue("--help")),
            "--version" if inline.is_some() => return Err(CliError::UnexpectedValue("--version")),
            "-h" | "--help" => return Ok(Command::Help),
            "-V" | "--version" => return Ok(Command::Version),
            "--" if inline.is_none() => options_ended = true,
            _ => return Err(CliError::UnknownOption(name.to_owned())),
        }
    }

    let input = match file {
        Some(path) if path != "-" => Input::File(path.into()),
        _ => Input::Stdin,
    };
    Ok(Command::Run(Config { input, filter }))
}

fn option_value(
    option: &'static str,
    inline: Option<&str>,
    args: &mut impl Iterator<Item = OsString>,
) -> Result<String, CliError> {
    if let Some(value) = inline {
        return Ok(value.to_owned());
    }
    args.next()
        .ok_or(CliError::MissingValue(option))?
        .into_string()
        .map_err(|_| CliError::InvalidUnicode(option))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Command, CliError> {
        parse_args(args.iter().map(OsString::from))
    }

    fn run(input: Input, filter: Filter) -> Command {
        Command::Run(Config { input, filter })
    }

    #[test]
    fn defaults_to_stdin() {
        assert_eq!(parse(&[]), Ok(run(Input::Stdin, Filter::default())));
        assert_eq!(parse(&["-"]), Ok(run(Input::Stdin, Filter::default())));
    }

    #[test]
    fn options_in_every_form() {
        let expected = Ok(run(
            Input::File("app.log".into()),
            Filter::default().min_level(LogLevel::Warn).contains("a=b"),
        ));
        assert_eq!(parse(&["-l", "warn", "-c", "a=b", "app.log"]), expected);
        assert_eq!(
            parse(&["app.log", "--min-level=WARN", "--contains=a=b"]),
            expected
        );
    }

    #[test]
    fn min_level_accepts_fatal() {
        assert_eq!(
            parse(&["-l", "fatal"]),
            Ok(run(
                Input::Stdin,
                Filter::default().min_level(LogLevel::Fatal)
            ))
        );
    }

    #[test]
    fn values_and_files_may_start_with_a_dash() {
        assert_eq!(
            parse(&["-c", "-x", "--", "-l"]),
            Ok(run(
                Input::File("-l".into()),
                Filter::default().contains("-x")
            ))
        );
    }

    #[test]
    fn help_and_version() {
        assert_eq!(parse(&["-h"]), Ok(Command::Help));
        assert_eq!(parse(&["--version"]), Ok(Command::Version));
    }

    #[test]
    fn errors() {
        for (args, expected) in [
            (&["--nope"][..], CliError::UnknownOption("--nope".into())),
            (&["-l"], CliError::MissingValue("--min-level")),
            (&["-l", "loud"], CliError::InvalidLevel("loud".into())),
            (&["-l", "unknown"], CliError::InvalidLevel("unknown".into())),
            (&["--help=x"], CliError::UnexpectedValue("--help")),
            (&["a", "b"], CliError::TooManyFiles),
        ] {
            assert_eq!(parse(args), Err(expected), "{args:?}");
        }
    }
}
