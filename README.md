# rust-log-analyzer
Fast CLI tool written in Rust for parsing, filtering, and summarizing structured log files.

## Install

```sh
cargo install --path .
```

## Usage

```sh
rust-log-analyzer app.log
rust-log-analyzer --min-level warn --contains timeout app.log
journalctl -o cat -u api | rust-log-analyzer -l error
```

```text
Total lines:   7
Blank lines:   1
Invalid lines: 1
Matched:       2
  ERROR    1
  WARN     1
  INFO     0
  DEBUG    0
  TRACE    0
```

| Option | Meaning |
| --- | --- |
| `-l`, `--min-level <LEVEL>` | Count only entries at or above this level |
| `-c`, `--contains <TEXT>` | Count only entries whose message contains the text, ignoring case |
| `-h`, `--help` | Print help |
| `-V`, `--version` | Print version |

With no file, or `-`, it reads stdin. When both filters are given, an entry must
pass both. Filters affect the matched and per-level counts; total, blank
and invalid always cover the whole input.

## Line format

```text
<ISO-8601 timestamp> <LEVEL> <message>
2026-12-30T14:03:00.123+01:00 WARN connection pool exhausted
```

- **Timestamp:** `YYYY-MM-DDTHH:MM:SS`, with an optional fraction and an optional
  `Z` or `±HH:MM` offset.
- **Level:** `TRACE`, `DEBUG`, `INFO`, `WARN` (or `WARNING`) or `ERROR`, in any case.
  `FATAL`, `CRITICAL` and `NOTICE` in any case, and any other word in all capitals,
  are counted as `UNKNOWN`. That row is shown only
  when there are such entries, and never when a minimum level is set.
- Blank lines are counted separately. Anything else is invalid, including lines
  with no level or no message.

## Exit codes

- `0`: success, even if some lines were invalid
- `1`: the input could not be read, or the output could not be written
- `2`: bad arguments
