use std::fs::File;
use std::io::{self, BufReader, Write};
use std::process::ExitCode;

use rust_log_analyzer::cli::{HELP, parse_args};
use rust_log_analyzer::{Command, Config, Input, Summary, analyze};

const EXIT_IO: u8 = 1;
const EXIT_USAGE: u8 = 2;

fn main() -> ExitCode {
    let command = match parse_args(std::env::args_os().skip(1)) {
        Ok(command) => command,
        Err(error) => {
            report(&format!("{error}\nTry 'rust-log-analyzer --help'."));
            return ExitCode::from(EXIT_USAGE);
        }
    };

    let output = match command {
        Command::Help => HELP.to_owned(),
        Command::Version => format!("rust-log-analyzer {}\n", env!("CARGO_PKG_VERSION")),
        Command::Run(config) => match run(&config) {
            Ok(summary) => summary.to_string(),
            Err(error) => {
                let source = match &config.input {
                    Input::Stdin => "stdin".to_owned(),
                    Input::File(path) => path.display().to_string(),
                };
                report(&format!("cannot read {source}: {error}"));
                return ExitCode::from(EXIT_IO);
            }
        },
    };

    match io::stdout().write_all(output.as_bytes()) {
        // The reader closed the pipe early, e.g. `| head -1`.
        Err(error) if error.kind() != io::ErrorKind::BrokenPipe => {
            report(&format!("cannot write output: {error}"));
            ExitCode::from(EXIT_IO)
        }
        _ => ExitCode::SUCCESS,
    }
}

/// Unlike `eprintln!`, does not panic if stderr is closed.
fn report(message: &str) {
    let _ = writeln!(io::stderr(), "error: {message}");
}

fn run(config: &Config) -> io::Result<Summary> {
    match &config.input {
        Input::Stdin => analyze(io::stdin().lock(), &config.filter),
        Input::File(path) => analyze(BufReader::new(File::open(path)?), &config.filter),
    }
}
