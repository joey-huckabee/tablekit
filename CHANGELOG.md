# Changelog

All notable changes to this repository are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and releases are tagged following
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). A change to what is written is
called out under **Format**.

Historical application benchmarks retain their measured input sizes, timings, instruction
counts and platform caveats. Application-specific harnesses and recordings are not bundled;
those results are not promises for every caller. Reproducible synthetic writer benchmarks
are recorded separately where available.

## [Unreleased]

## [0.12.1] - 2026-12-20

### Fixed

- Reserve an exclusive sibling temporary file for each atomic write. Failed or unwound
  writers clean up their own staging file. Competing successful writes each replace the
  target with a complete file. `temporary_path` still returns the legacy naming convention.
  A process killed before cleanup can leave a sibling named `.tablekit-<pid>-<counter>.tmp`,
  or `_tablekit-<pid>-<counter>.tmp` if the target name begins with a dot. The numbers
  identify the process and its staging counter. A target path with no file name returns
  an I/O error with kind `InvalidInput`.
- `CsvWriter` returns the original sink write error and rejects subsequent writes and
  finish without touching the sink. Format errors and callback cancellation remain
  recoverable.
- Correct Parquet and profile documentation and add Markdown link and heading checks.

### CSV qualification

- Two series of 30 paired runs on Linux ARM64 with Rust 1.99.1 compared v0.12.0
  with this writer on 300,000 invented rows, default options and an in-memory
  sink. Each output was byte-identical. Median times in ms (base → patch)
  were 28.81 → 29.63 and 28.74 → 29.16 for `write_row`, 23.82 → 23.85
  and 23.82 → 23.85 for `write_row_with`, and 27.93 → 27.87 and
  27.98 → 27.91 for `write` with one batch.
- The median paired `write_row` changes were +1.83% and +0.89%, with observed
  pair ranges of −2.57% to +4.16% and −2.64% to +4.18%. Both 95% bootstrap
  intervals for the paired median included zero. The wall-time result for
  that path is inconclusive.
- On Ubuntu WSL x86-64 with Rust 1.98.1 and Callgrind 3.22.0, instruction
  collection covered the render function and its callees for 900,000 rows per
  invocation. Both repeats measured 1,165,159,378 → 1,166,959,429 instructions
  for `write_row` (+0.1545%, about 2 per row), 965,824,927 → 968,525,029
  for `write_row_with` (+0.2796%, about 3 per row), and
  1,127,494,569 → 1,127,494,582 for `CsvWriter::write` (+13).
- Two x86-64 wall-time series of 40 paired `write_row` runs measured median
  changes of −3.45% [−4.74%, −1.45%] and −1.39% [−5.67%, +0.13%], with 95%
  bootstrap intervals. Results were mixed across hosts and inconclusive overall.
  These trials do not support a throughput claim.
- The release coordinator applies the README's “slower” rule to elapsed time.
  Instruction counts are a separate reporting requirement and are reported above.
  These trials did not establish an elapsed-time slowdown. No waiver was used.

## [0.12.0]

- Add `RowGroupSizer` and `RowDecision` for application-controlled row-group
  cuts before appending a row. The uncompressed estimate accounts for the
  selected profile's physical widths, definition levels and present text bytes.
- The sizer supports an optional row cap and reports oversized singleton rows.
  Existing writer calls still form one row group per batch. The Parquet crate
  advances to 0.12.0.
- See [PARQUET.md](docs/PARQUET.md) for the sizing API and its memory limits.

- In seven interleaved synthetic writes of 67,000 mixed rows, a 32 KiB estimate
  target changed 17 fixed groups to 94 groups, with median write time increasing
  from 9.03 to 11.32 ms. The text-heavy workload changed 17 groups to 324 and
  increased median write time from 12.48 to 21.58 ms. The measurements include
  batch construction and use a counting sink. Smaller groups can cost time and
  compressed bytes.

## [0.11.0]

- Add `Profile::builtin`, `Profile::lookup`, `Profile::mapping`, `Profile::dialect`,
  `Profile::identifier_rules` and `Profile::field_id_policy`. Stable built-in IDs are
  `cloudera-impala-hive-v1` and `iceberg-lakehouse-v1`. Impala remains the default.
- Add `ParquetWriter::new_with_target`, `ParquetProfileOptions` and `write_file_with_target`.
  Iceberg uses sequential field IDs or a complete caller override. See
  [PROFILES.md](docs/PROFILES.md) for the default-feature example and stable mapping contract.
- `tablekit-profile` advances to 0.8.0 and `tablekit-parquet` to 0.11.0.
  Existing Impala output bytes remain unchanged.

### Changed (breaking)

- `TargetProfile::parse` and `TargetProfile::load` require the non-default
  `custom-profile` feature on `tablekit-profile` or its forwarding
  feature on `tablekit-parquet`.
- The parser rejects `schema_version = 1`. Version 2 requires a nonempty `id` and
  `dialect = "impala-hive"`. Move the optional identifier limit to top-level
  `max_identifier_bytes` (1–128) and retain the existing type mapping tables.
- Removed `TargetProfile::sql()`, `TargetProfile::select_partitions()`, `SqlProfile`,
  `SqlColumn`, `CommentTemplates`, `BUILTIN_RECORD_COLUMNS` and
  `BUILTIN_PARTITION_COLUMNS`. Move database prefixes, templates, record columns
  and partition declarations to the consuming project's configuration.

Version 1 application settings, with the mapping tables omitted:

```toml
schema_version = 1
id = "example"

[sql]
database_prefix = "app_"
max_identifier = 96
```

Version 2 Tablekit settings, with the same mapping tables omitted:

```toml
schema_version = 2
id = "example"
dialect = "impala-hive"
max_identifier_bytes = 96
```

Enable parsing on the dependency you use. For a caller using the Parquet reexports:

```toml
[dependencies]
tablekit-parquet = { path = "../tablekit/crates/tablekit-parquet", features = ["custom-profile"] }
```

## [0.10.0]

- Reuse bounded conversion scratch, borrow dense primitive input and share
  owned text and decimal payloads. The serial writer preserves existing output.
- Add opt-in column workers through `ParquetWriter::with_column_workers`.
  Columns are written in schema order. The default is one worker.
- `ParquetWriter::finish()` now returns `(output, rows)`. File and stream
  convenience functions still return row counts.

- Nine interleaved synthetic repetitions on Linux ARM64 measured median mixed Zstd
  write times of 299.70, 247.20 and 166.71 ms with 1, 2 and 4 workers. Median peak
  process RSS was 22.79, 23.86 and 26.46 MiB. Four workers took 17.90 ms for the
  uncompressed numeric workload versus 13.24 ms with one worker. These measurements
  use a counting sink with input generation outside the timed interval.
- Complete exports match v0.9.0 for worker settings 1, 2, 4 and above the schema
  width across all codecs, dictionary modes, and UTC and legacy schemas. PyArrow
  verifies values and row groups in the same files.

## [0.9.0] - 2026-12-19

### UTC microseconds and Parquet file metadata

- Add `DataType::TimestampMicrosUtc`, `Values::TimestampMicrosUtc(Vec<i64>)` and row
  `Value::TimestampMicrosUtc(i64)`: already-resolved UTC microseconds with normal null/length
  validation. Parquet uses INT64/TIMESTAMP(MICROS,true), never INT96. CSV explicitly refuses
  timestamp schemas before sink/file output. No clock interpretation or calendar dependency.
- Add `ParquetWriter::new_with_metadata` and `new_with_profile_and_metadata`, accepting
  ordered UTF-8 string pairs with exact whitespace, empty values and duplicates. Empty pairs
  preserve absent footer metadata and original bytes; `ParquetOptions` is unchanged.
- Breaking enum/profile migration: model 0.7.0, CSV 0.8.0, profile 0.7.0, Parquet 0.9.0.
  Legacy 12-type custom profiles remain valid; timestamp use needs an exact optional mapping
  and otherwise returns an explicit error. `TargetProfile::mapping` now returns `Result` to
  avoid fallback/panic for absent timestamp support. Exhaustive enum matches need a new arm.
  Existing mappings and configured record columns remain unchanged.
- Preserve existing CSV/Parquet expected bytes and legacy-schema byte-compatibility format
  marker `created_by = tablekit 0.8.0`, distinct from actual crate/repository versions;
  timestamp schemas use `tablekit 0.9.0`. Dependency versions/features/checksums, Rust 1.88
  and the existing Chrono0543 exception are unchanged. No performance improvement is claimed.
- [Contract and migration](docs/UTC-TIMESTAMPS-METADATA.md); final validation is recorded
  there.


## [0.8.1] - 2026-12-15

### Fixed

- `tablekit-profile` 0.6.2 builds from its package. The bundled profile moves from the
  repository's `profiles/` into `crates/tablekit-profile/profiles/`: the build script and
  `BUILTIN_TOML` read it from outside the crate, so any packaged copy (a vendored crate, a
  Python sdist built over it) failed with "read bundled target profile: NotFound". The
  profile's content is unchanged and no other crate moves. CI now builds the workspace from
  nothing but each crate's `cargo package --list` (`.github/scripts/check-packages.py`).

## [0.8.0] - Unreleased candidate (prepared 2026-12-02)

### Changed

- Require Rust 1.88 across the workspace; Linux MSRV CI now uses 1.88.0.
- Advance only `tablekit-parquet` from 0.6.0 to 0.8.0, skipping crate version 0.7.0 to
  align with the repository v0.8.0 tag planned for this candidate. Pin upstream Parquet
  60.2.0 without Arrow. Model/tablekit remains 0.6.0, CSV 0.7.1 and profile 0.6.1.
  The only external lockfile version changes are Parquet and its required Zstandard
  chain: zstd 0.14.5,
  zstd-safe 8.4.0, zstd-sys 2.2.0+zstd.1.6.0.
- Parquet fixes `RUSTSEC-2026-0595`. The repository owner accepted only the transitive
  Chrono unmaintained advisory `RUSTSEC-2026-0543` on 2026-12-02; every other advisory
  and source check remains enabled. Rationale/revisit trigger: [upstream brief](docs/CHRONO-UPSTREAM.md).

### Format and migration

- Parquet `created_by` changes from `tablekit 0.6.0` to `tablekit 0.8.0`. Types, missing
  values, float semantics and supported options remain the contract; CSV is unchanged.
  [Validation and output comparison](docs/PARQUET-080-VALIDATION.md) records actual byte
  differences without replacing expected files. Repeated U64 decimals can now use dictionary
  encoding. Floating column order metadata becomes `IEEE_754_TOTAL_ORDER`; PyArrow 26.0.1
  readback preserved values but no longer exposed those columns' min/max statistics. Query
  pruning/performance on database engines has not been validated.
- Consumers need Rust 1.88, consistent tablekit crate revisions, independent lockfile
  updates and matching direct Parquet readback dependencies. This repository's lockfile
  does not constrain consumers. No consumer pins are changed by this candidate.

### Tests

- Preserve the PR24 regression commit and its eight source-error cases: CSV and Parquet
  cancellation before/after a batch, absent/existing targets, custom error propagation
  and removal of temporary files. Add an invented all-type compatibility fixture exporter.


## [0.7.1] - 2026-11-08

### Added

- **`CsvFormat::begin_row_unguarded` and `UnguardedRowWriter`**: the row writer without the
  rollback guard. An unfinished row -- dropped, or abandoned by a panic -- leaves its cells in
  the output; finished and refused rows behave exactly as with `RowWriter`. For a caller that
  discards its whole output on any error, where the guard's cost matters: on a 2-CPU x86
  runner a historical application pipeline paid 2.5% in decoding and 5% in merging.
  `RowWriter` is unchanged and stays the default; it is now `UnguardedRowWriter` plus the guard, its cell methods reached
  through `Deref`, so existing code compiles unchanged. When each is safe, the measurements
  and the tests: [docs/ROW-WRITER-GUARD.md](docs/ROW-WRITER-GUARD.md).

### Changed

- Faster row-writer cells, same bytes: `hex::<2|4|8>` writes one fixed-size array; a row
  keeps whether `na_rep` is empty instead of reloading the format for every missing cell; text
  up to 16 bytes is copied with two overlapping fixed-size copies instead of a `memcpy` call.
  On the 2-CPU x86 runner the historical application decode went from 1.065 to 1.043 of its
  custom writer's time with `RowWriter`, and to 1.014-1.016 (merge 1.005-1.006) with
  `UnguardedRowWriter`. A new test checks text of every length 0-40 against `CsvFormat::row`.
- The existing APIs are untouched: `examples/perf_existing.rs` under callgrind (200,000 rows)
  differs from 0.7.0 by only a few dozen instructions in this benchmark (row 348,324,215 against 348,324,205;
  batch 346,473,892 against 346,473,869; writer 346,473,897 against 346,473,887).

### Release scope

- Only `tablekit-csv` advances, to 0.7.1: an addition and faster cells, nothing written
  changes. tablekit and Parquet stay 0.6.0, tablekit-profile 0.6.1.

## [0.7.0] - 2026-11-06

### Release scope and migration

- `tablekit-csv` advances to 0.7.0. Model/tablekit and Parquet remain 0.6.0; tablekit-profile remains 0.6.1. Parquet `created_by` metadata is unchanged.
- Add `cell_formats: Vec::new()` or `..CsvOptions::default()` to exhaustive options literals.
  Update consumer Git pins consistently and regenerate/audit each consumer lockfile.
- Duplicate format names are rejected even when the first entry is `Default`.
- Dropping an unfinished row now rolls it back, including during unwind; only `finish()`
  commits. Existing successful rows are unchanged. Public fast-method checks remain
  debug-only; use `CsvFormat::row` for always-checked dynamic rows.
- Quoted built text uses the reusable output buffer instead of a per-cell scratch Vec.
  Both Git hooks are executable (100755).

### Added -- cell formats and the row writer (tablekit-csv)

- **`CsvOptions::cell_formats`**: a column can be written as upper- or lower-case
  hexadecimal (`CellFormat::HexUpper(w)`, `HexLower(w)`) or with a fixed number of
  decimals (`CellFormat::Fixed(d)`), for tools whose users compare raw machine words and
  measured intervals. Each matches what pandas writes after Python's own `format(v, "04X")`
  or `f"{v:.6f}"`; `testdata/expected/csv/table-formats.csv` is that file, written by pandas
  3.0.6 and NumPy 2.5.3 (`make.py`). A format the column's type cannot take is refused when
  the format is built. Every way in -- a batch, `CsvFormat::row`, the row writer -- writes
  the same bytes for it.
- **`RowWriter`** (`CsvFormat::begin_row`, `CsvWriter::write_row_with`): a row written a cell
  at a time, one method per column named for its type and format (`u16`, `text`,
  `hex::<4>`, `fixed::<6>`, `text_with` for text built from numbers through a
  `TextBuilder`). It writes the bytes `CsvFormat::row` writes for the same values (20,000
  random rows of every type and format, both `na_rep`s), quotes text wherever it needs it,
  and refuses a row with the wrong number of cells, in every build; whether each method
  suits its column is checked in debug builds.
- Historical author-head measurement, not rerun for this candidate: on x86 (GitHub-hosted
  AMD EPYC runner) on a 21 MB protocol-record benchmark input
  (460,575 records, 46 columns: a timestamp built from numbers, 32 hex words, a six-decimal
  interval), rendering only, one thread, best of 15 interleaved rounds, three runs:
  the application's custom writer 158 ns per record, `RowWriter` 154 ns (0.98x), the bytes
  identical. Integrated into the same application in place of its writer, a whole decode ran at 1.018x with
  `--threads 0`, 0.987x with one rendering thread and 0.983x with two (the default), the
  output identical. Getting there took three changes, each measured: every per-cell method
  inlined into the caller's row (`inline(always)`, with the lint's reason), the quoting check
  inlined for text cells, and `TextBuilder::digits` copying a fixed 20-byte buffer rather than
  a slice whose length is known only when running -- each such copy had been a `memcpy`
  call. Before them the same decode ran at 1.20x on aarch64.

### Changed

- `CsvOptions` adds `cell_formats`; exhaustive Rust literals must include it or use the
  default update syntax. Nothing written changes for a table without cell formats.
- `True` and `False` use a constant five-byte copy, trimming the spare byte of `True`.
  This preserves bytes without a variable-size copy or conditional extra store. The existing
  unformatted `row` and `value` functions are forced inline based on the ARM comparison.
- Current synthetic ARM A/B (200,000 rows, seven columns, 21 randomized paired trials):
  median main/candidate ms: row 18.420542/18.333778 (roughly neutral), batch
  19.721945/18.439129, writer 19.766827/18.475552. All bytes match. Whole-process Callgrind
  instructions for row increase 1.12% (344,477,827/348,326,895); batch/writer decrease about
  5.35% (366,047,760/346,476,592 and 366,047,767/346,476,598). The instruction cost is
  retained with neutral row wall time and improvements in the other
  paths; not every metric improves.
- Final Windows x86 remeasurement at source `7960a9fa9defee05704cc807cdfa854659633adb`
  passed: median baseline/final ms batch 40.5565/34.1207, writer 40.6024/34.1858, row
  39.5497/35.5720. All paired trials were faster and all bytes identical. Stable/MSRV each
  passed 58 tests including doctests, and all four hosted checks passed at that source.
  [Protocol, scope and historical evidence](docs/CSV-070-VALIDATION.md).
- Warmed quoted-text probe: 10,000 rows add 10,000 allocations on the author head and zero
  on the candidate; Memcheck reports no errors. No golden files were regenerated.

### Security

- Update only the locked Zstandard wrappers: zstd 0.13.3 to 0.13.4 and zstd-safe 7.3.0
  to 7.4.0, resolving RUSTSEC-2026-0391 and RUSTSEC-2026-0395 through RUSTSEC-2026-0406
  without exceptions. Parquet remains 59.3.0, zstd-sys remains 2.1.2+zstd.1.5.7, and
  Rust 1.85 remains supported. No new dependency or manifest constraint is added.
- CSV and all eight codec/dictionary Parquet variants are byte-identical in a 131,072-row
  synthetic before/after comparison; golden files remain unchanged. Sixteen measured Zstd
  writes after warm-up gave median 39.750/39.532 ms before/after without dictionaries and
  37.740/37.740 ms with dictionaries. See [comparison scope and limits](docs/CI.md#zstandard-output-compatibility).
- Consumers must update their own lockfiles: tablekit's lockfile is not used when resolving
  it as a Git/path dependency. See [application lockfile update guidance](docs/CI.md#zstandard-security-update-and-consumer-lockfiles).

### Added

- GitHub Actions checks stable Linux/Windows and Rust 1.85 Linux, including formatting,
  warning-free Clippy/docs and locked tests/doctests. A separate scheduled dependency audit
  checks RustSec advisories and source provenance. Action SHAs, permissions and scope
  are documented in docs/CI.md.

### Documentation

- Reconcile project maps and workflow status with implemented direct ASCII Parquet,
  canonical convert/load routes, source-versus-release boundaries and deferred binary UTC.
  Documentation only; no runtime, dependency, schema or specification change.


## [0.6.1] - 2026-10-29

### Added

- `tablekit-profile::render_into`: append template substitutions into caller-owned capacity.
  Existing `render`, substitution rules, first-key selection and error text are preserved.
  Frozen-parser regression tests cover errors, Unicode, inserted literal braces and reuse.
- A synthetic wide-schema SQL-generation prototype removes 130944 generation allocation
  events and 3274880 cumulative requested bytes versus its owned-comment implementation.
  Caller measurements and peak-memory limits belong in its SQL comment-buffer report.

### Release scope

- Only `tablekit-profile` advances to 0.6.1. Model/CSV/Parquet remain at 0.6.0 to preserve
  existing writer version metadata. No mappings, profile files, CSV/Parquet bytes or
  external dependencies change. Appending can leave partial output on a template error;
  callers must discard that output. Scratch capacity persists until the caller drops it.

## [0.6.0] - 2026-10-25

### Added

- Ordered partition projection in the shared profile, preserving configured types/comments.
  Profiles can select/reorder known capture fields or declare no partitions; record columns
  and type mappings retain their existing validation.

- Shared Parquet compression selection: Snappy, none, Gzip and Zstandard; strict string
  parsing and explicit positive data-page/encoder-batch controls. Dictionary selection
  remains shared. Defaults preserve the previous schema, values and writer settings.
- Codec round trips check schema, values, nulls and the declared column compression.

### Changed

- `ParquetOptions` adds `data_page_bytes` and `write_batch_rows`; exhaustive Rust literals
  must include these or use the default update syntax.

## [0.5.0] - 2026-10-24

### Added

- `tablekit-profile`: a validated TOML contract shared by SQL generation and the Parquet
  writer. The bundled `cloudera-impala-hive-v1` profile preserves existing schemas, values
  and comments. Missing or lossy mappings and unknown settings are refused.
- Explicit-profile Parquet writer, batch and streaming APIs. The existing APIs use the
  bundled profile. Profile parsing is outside the value-writing loops, which are unchanged.
- Local A/B validation against the previous writer: 500,000 synthetic rows in six columns,
  Snappy and dictionaries enabled, 16 measured encodes per version after warm-up. Median
  wall time was 0.2104 s before and 0.2062 s with profiles; the 9,606,127-byte files were
  identical. This shows no measured regression, not a claim of a speedup. Callgrind instruction counts
  were not collected on that validation host.

## [0.4.2] - 2026-10-19

### Changed — the CSV batch loop compiles the same everywhere

- `CsvWriter::write` formats rows in a function of its own (`fill`), kept out of line, with
  the buffer moved out of the writer while it runs. Before, the loop was inlined into each
  caller and compiled worse where the writer was not a local variable: a batched exporter
  that keeps its writer in a closure ran 3% more instructions writing a
  million rows than when the writer was local. Now it is the same, and the writer itself runs
  fewer: 51.80 G against 53.31 G instructions (callgrind) for the row and batch benchmark
  of 738,433 dump rows, 2.8% fewer. The bytes written are unchanged (every expected-file
  test passes).

## [0.4.1] - 2026-10-18

### Added

- `Text::from_parts(buffer, ends)`: a text column from text already in one buffer, without
  copying it, checked (`None` if an end goes backward, past the buffer, or into a
  character). Applications can use it to transfer existing packed text columns into a batch.

## [0.4.0] - 2026-10-18

Includes what was prepared as 0.3.2 (never released): zmij and faster rows, below.

### Changed (breaking)

- `Values::Text` holds a `Text`: every row's text in one buffer, with where each row ends,
  instead of a `Vec<String>`. A source fills a text column (`Text::push`, `Text::push_hex`)
  without allocating a string per row. `Text` converts from `Vec<String>` and `Vec<&str>`
  and collects from any iterator of strings.
- `write_atomically` is generic over its error, which must take a `TableError`, so a source's
  own error type passes through it.

### Added

- `Source` (a table produced a batch at a time, with its own error type), `BatchWriter`
  (implemented by `CsvWriter` and `ParquetWriter`) and `copy`, which drives one into the
  other with one batch in memory at a time.
- `tablekit_csv::write_source` and `write_source_file`, and the same in `tablekit_parquet`.

### Changed

- Floats are formatted by `zmij` (Victor Zverovich's Żmij algorithm, ported by David
  Tolnay) instead of `ryu`: about twice as fast for doubles (21.6 ms against 44.5 ms for a
  million record times) and 1.35 times for floats. It too takes the even digit on a tie.
  `ryu` is no longer a dependency. zmij is pinned exactly, since a new version could change
  digits; the NumPy corpus test must pass before moving it.
- `CsvWriter` formats each cell straight from its column's values, one dispatch on the
  column's type instead of two through `Value`.
- A row is checked and written in one pass (a refused row is still taken back whole), its
  room is reserved once, and a float zmij already writes in
  NumPy's layout (the common case: `0.000921`, `123.0`) is copied as it is. With a historical
  streaming exporter writing rows a megabyte at a time, a 738,433-record input (original
  harness setting `--hex 8`) takes 0.473 s
  (best of nine), against 0.594 s with zmij alone and 0.633 s for the exporter's custom CSV
  before tablekit.

### Measured against 0.3.0

- **The CSV writer:** a 300,000-row decoded-style table (floats, booleans, integers, `u64`,
  enum text, missing values) is written in 84.5 ms against 415 ms (best of 15, three
  alternating rounds), with 0.69 against 2.90 billion instructions (callgrind). The output is
  byte-identical.
- **Historical streaming export** (738,433 records; original harness setting `--hex 8`): a median of 0.474 s against
  0.629 s for the application's custom CSV before tablekit; 134.6 against 243.2 million
  instructions on a 40 MiB capture.

### Format

- Unchanged: the NumPy corpus, the pandas expected files, and a 738,433-record streaming export
  are byte-identical to 0.3.1's. `created_by` is `tablekit 0.4.0`.

## [0.3.1] - 2026-10-18

### Changed

- CSV numbers are formatted by `ryu` (floats) and `itoa` (integers) on the stack, instead of
  through Rust's formatting machinery: a historical streaming-export row is formatted about
  as fast as its custom CSV writer was (0.640 s against 0.648 s for a 738,433-record capture,
  best of seven), where 0.3.0 took about half as long again. Ryu also takes the even digit
  when two shortest forms are equally close, as NumPy does, so 0.3.0's second formatting
  pass for that case is gone.

### Format

- Unchanged: the same bytes for every value, checked against the NumPy corpus and against
  0.3.0's output for the capture above.

## [0.3.0] - 2026-10-18

### Changed (breaking)

- `CsvOptions::bom` is replaced by `CsvOptions::encoding`, an `Encoding`: `Utf8` (the
  default) or `Utf8Sig`, parsed from Python's names (`"utf-8"`, `"utf-8-sig"`) as pandas'
  `encoding` takes them. Other encodings can be added without another interface change.

### Added

- `tablekit::Value`, one borrowed value of a row, and `Column::value(row)`.
- `CsvFormat`: formats the header and each row (a slice of `Value`s, checked against the
  columns) into the caller's buffer, for a tool that writes each record as it reads it with
  no allocation per row. `CsvWriter` is built on it, and gains `write_row`.
- `TableError::RowLength` and `TableError::ValueType`.

### Format

- Unchanged. The expected file `table-bom.csv` is now `table-utf-8-sig.csv`.

## [0.2.0] - 2026-10-18

### Added

- `ParquetOptions::dictionary` (default `true`, as before): `false` writes every value
  `PLAIN`, with no dictionary pages, for a reader that refuses the `RLE_DICTIONARY` label the
  parquet crate gives dictionary pages even in a version 1.0 file (an old Impala).

### Format

- Unchanged by default. `created_by` is now `tablekit 0.2.0`.

## [0.1.0] - 2026-10-18

The first release: single-threaded.

### Added

- `tablekit`: the table model. `Column` (a name, `Values` of one `DataType`, which rows are
  missing), `Batch` (equally long columns), `TableError`, and `write_atomically` (a file
  written whole or not at all).
- `tablekit-csv`: `write_file`, `write_to` and `CsvWriter` (a table in several batches).
  `CsvOptions`: `na_rep`, `line_ending`, `bom`.
- `tablekit-parquet`: `write_file`, `write_to` and `ParquetWriter` (a row group per batch).
  `ParquetOptions`: `compression`.
- `docs/ARCHITECTURE.md`, `docs/CSV-FORMAT.md`, `docs/PARQUET.md`.

### Format

- CSV is what pandas 3 writes with `to_csv(path, index=False)` on Windows: CRLF, no
  byte-order mark, `True`/`False`, empty for a missing value or NaN, minimal quoting, and
  floats as NumPy writes them. Checked byte for byte against files pandas wrote, and against
  about 16,000 floats NumPy formatted. Whole numbers stay whole when some are missing, where
  pandas would write `5.0`.
- Parquet has Impala's types: unsigned integers widened to the next signed type, `u64` as
  `DECIMAL(20,0)`, every column optional, Snappy compression.
