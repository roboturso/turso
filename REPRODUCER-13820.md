# Reproducer: #13820 — C API: `sqlite3_column_name`, `sqlite3_column_decltype` and `sqlite3_column_table_name` leak one allocation per call

https://github.com/tursodatabase/turso/issues/13820

## Environment

- Commit: 126cffda94059052010cdc57fe90ca6299bce693
- Platform: linux x86_64
- Reproduced at: 2026-12-17T07:32:49Z

## Reproduce

```sh
cargo test -p turso_sqlite3 --test issue_13820_column_string_leak
```

Fails on the current tree; passes once the bug is fixed.

## What happens

Thank you for the report: on the current tree sqlite3_column_name, sqlite3_column_decltype and sqlite3_column_table_name each leak one CString per call (for example 740000 bytes kept after 20000 sqlite3_column_name calls on one statement).

## Observed failure

RoboTurso ran the command above and observed:

```text
Finished `test` profile [unoptimized + debuginfo] target(s) in 0.29s
     Running tests/issue_13820_column_string_leak.rs (/home/penberg/src/tursodatabase/roboturso-turso/target/debug/deps/issue_13820_column_string_leak-4348bd02ee2257de)

running 3 tests
test column_name_does_not_leak ... FAILED
test column_decltype_does_not_leak ... FAILED
test column_table_name_does_not_leak ... FAILED

failures:

---- column_name_does_not_leak stdout ----

thread 'column_name_does_not_leak' panicked at bindings/c/tests/issue_13820_column_string_leak.rs:113:5:
sqlite3_column_name kept 740000 bytes after 10000 x 2 calls on one statement
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- column_decltype_does_not_leak stdout ----

thread 'column_decltype_does_not_leak' panicked at bindings/c/tests/issue_13820_column_string_leak.rs:113:5:
sqlite3_column_decltype kept 130000 bytes after 10000 x 2 calls on one statement

---- column_table_name_does_not_leak stdout ----

thread 'column_table_name_does_not_leak' panicked at bindings/c/tests/issue_13820_column_string_leak.rs:113:5:
sqlite3_column_table_name kept 500000 bytes after 10000 x 2 calls on one statement


failures:
    column_decltype_does_not_leak
    column_name_does_not_leak
    column_table_name_does_not_leak

test result: FAILED. 0 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s

error: test failed, to rerun pass `-p turso_sqlite3 --test issue_13820_column_string_leak`
```

## Files

- `bindings/c/tests/issue_13820_column_string_leak.rs`