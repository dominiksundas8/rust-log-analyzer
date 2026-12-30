# rust-log-analyzer

A small command-line tool that summarizes a log file or stdin: how many lines, how
many per level, and how many could not be parsed. It has no dependencies beyond the
Rust standard library.

## Install

Requires Rust 1.87 or later. From a checkout of this repository:

```sh
cargo install --path .
```

## Usage

```sh
rust-log-analyzer [OPTIONS] [FILE]
```

With no `FILE`, or `-`, it reads stdin.

| Option | Meaning |
| --- | --- |
| `-l`, `--min-level <LEVEL>` | Count only entries at or above `trace`, `debug`, `info`, `warn`, `error` or `fatal` |
| `-c`, `--contains <TEXT>` | Count only entries whose message contains the text, ignoring case |
| `-h`, `--help` | Print help |
| `-V`, `--version` | Print version |

Summarize a file:

```console
$ rust-log-analyzer fixtures/sample.log
Total lines:   21
Blank lines:   3
Invalid lines: 6
Matched:       12
  FATAL    2
  ERROR    2
  WARN     2
  INFO     3
  DEBUG    1
  TRACE    1
  UNKNOWN  1
```

Combine filters; an entry must pass both:

```console
$ rust-log-analyzer --min-level warn --contains timeout fixtures/sample.log
Total lines:   21
Blank lines:   3
Invalid lines: 6
Matched:       3
  FATAL    1
  ERROR    1
  WARN     1
  INFO     0
  DEBUG    0
  TRACE    0
Excluded:      1 (unknown level, below the minimum)
```

Read from a pipe:

```sh
grep -v TRACE fixtures/sample.log | rust-log-analyzer -l error
```

Filters change only the matched, per-level and excluded counts. Total, blank and invalid
always describe the whole input.

## Log format

```text
<ISO-8601 timestamp> <LEVEL> <message>
2026-12-30T14:03:00.123+01:00 WARN connection pool exhausted
```

- **Timestamp:** `YYYY-MM-DDTHH:MM:SS`, optional fraction, optional `Z`,
  `±HH:MM` or `±HHMM`.
- **Level:** `TRACE`, `DEBUG`, `INFO`, `WARN` (or `WARNING`), `ERROR` or `FATAL` (or
  `CRITICAL`, `CRIT`), in any case.
- **Unknown levels:** `NOTICE` in any case, and any other all-capitals word, count
  as `UNKNOWN`. A minimum level always excludes them; `Excluded` then shows how
  many it left out, not counting those the text filter would have dropped anyway.
- **Whitespace:** extra spaces or tabs around fields are ignored.
- **Invalid:** any other line that is not blank.

## Exit codes

| Code | Meaning |
| --- | --- |
| `0` | Success, even if some lines were invalid |
| `1` | The input could not be read, or the output could not be written |
| `2` | Bad arguments |

Error messages go to stderr.

## Known limitations

- It prints counts only, not the matching lines.
- Each line stands alone, so every line of a stack trace counts as invalid.
- Timestamps with a space instead of `T`, or without seconds, are invalid.
- Levels wrapped in brackets or color codes are not recognized.
- If the level is missing and the message starts with an acronym, as in
  `HTTP request failed`, the line counts as `UNKNOWN` instead of invalid.
- Input should be UTF-8. Stray bad bytes are tolerated; UTF-16 is not supported.
- Case is ignored letter by letter, so `STRASSE` does not find `straße`.
- One file per run, and a line must fit in memory.
