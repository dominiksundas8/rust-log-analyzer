//! Parse, filter and summarize `<ISO-8601 timestamp> <LEVEL> <message>` logs.

pub mod cli;
pub mod filter;
pub mod parser;
pub mod summary;

pub use cli::{CliError, Command, Config, Input};
pub use filter::Filter;
pub use parser::{LogEntry, LogLevel, ParseError, parse_line};
pub use summary::{Summary, analyze};
