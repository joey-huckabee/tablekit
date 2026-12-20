# UTC microseconds and Parquet file metadata

The 0.9.0 candidate adds a distinct resolved-UTC timestamp type and caller-owned footer
pairs. It does not change any existing column's meaning or interpret source clocks.

## Types and strict profiles

- `DataType::TimestampMicrosUtc`, `Values::TimestampMicrosUtc(Vec<i64>)` and
  `Value::TimestampMicrosUtc(i64)` represent signed microseconds since 1970-01-01T00:00:00Z.
- Existing presence/row-count validation applies. All signed i64 values are transported;
  tablekit does not impose a calendar range or apply tick, anchor, timezone or leap-second
  conversion. Consumers must check their reader/database's supported range.
- Parquet physical INT64, logical TIMESTAMP with MICROS and `isAdjustedToUTC=true`, never
  INT96. The profile SQL type is TIMESTAMP. Existing I64 and record_time mappings stay put.
- Since v0.11.0, parsing custom profiles requires the non-default `custom-profile`
  feature and schema version 2. Migrated profiles supply the 12 legacy mappings.
  Timestamp use requires the optional exact `timestamp_micros_utc` entry.
  See [Custom TOML](PROFILES.md#custom-toml). A missing entry returns an explicit
  error. A supplied timestamp entry with other units/UTC flags,
  INT96, numeric aliases or decimal fields is refused at profile parsing.
- CSV refuses this schema with `TableError::Format` before sink output or file creation.
  Callers may render their own text into an existing Text column. No date formatting is added.

## File metadata API

The 0.9.0 metadata constructors extend `ParquetWriter::new` and `new_with_profile`:

```text
ParquetWriter::new_with_metadata(out, schema, &options, Vec<(String, String)>)
ParquetWriter::new_with_profile_and_metadata(out, schema, &options, &profile, Vec<(String, String)>)
```

Pairs are caller-owned arbitrary UTF-8, retained in their original order, including duplicate
keys, whitespace and empty strings. Every value is `Some(value)`, including `Some("")`.
No key is special or injected. Empty input does not set `Some(empty)` footer metadata:
it takes the original `None` path and preserves existing file bytes. All rows/groups share
the same file metadata. Consumers using a dictionary/map can lose pair order/duplicates.
The constructor's Rustdoc has a runnable example. For atomic files, create the writer inside
`tablekit::write_atomically` and finish it inside the callback. Since v0.10.0,
`ParquetWriter::finish()` returns `(sink, rows)`. The file helpers return the row count.

## Versions and legacy compatibility

| Package | v0.8.1 | v0.9.0 candidate |
|---|---|---|
| model/tablekit | 0.6.0 | 0.7.0 |
| tablekit-csv | 0.7.1 | 0.8.0 |
| tablekit-profile | 0.6.2 | 0.7.0 |
| tablekit-parquet | 0.8.0 | 0.9.0 |

The new public enum variants and the fallible profile resolution API are breaking pre-1.0
changes. `TargetProfile::mapping(type)` now returns `Result<&TypeMapping, ProfileError>`;
callers should propagate its error with `?`. This avoids a panic or fabricated mapping when
an existing 12-type profile is asked to resolve the optional timestamp type.
Pin all tablekit crates to the same source revision so their model types agree. No external
package versions, features, checksums, MSRV or audit policy change. Core stays dependency-free.

Legacy schemas retain `created_by = "tablekit 0.8.0"` as their byte-compatibility format marker,
distinct from the actual crate/repository version, so a version bump does not alter old
footer bytes. Schemas containing the new
timestamp type use `tablekit 0.9.0`. This conditional identity is intentional and part of
the output contract; adding nonempty caller metadata changes only the supplied footer pairs.

## Qualification at the refined frozen code checkpoint

Tested source: `c8b17614bc46648cdfca613bfb14bca7ff1578e0`, based on pinned released
v0.8.1 `5fbb6b88e91d11163e00abff838d20123d6a2787`. The following evidence describes that
preserved checkpoint; later review followups are recorded separately below. All data is
invented; no reference XML, captures or production inputs used.

Linux aarch64, installed stable Rust 1.99.1 and exact installed Rust 1.88.0, one owned Cargo
build worker and serialized builds. No toolchain, project dependency or reader was installed.

| Check | Actual result |
|---|---|
| Formatting; strict workspace/all-target Clippy; warning-free docs | Passed |
| Native stable debug tests including doctests | 78 passed |
| Stable release tests including doctests | 78 passed |
| Rust 1.88.0 all-target build; debug tests including doctests | Passed; 78 passed |
| Package-listed workspace copy, `.github/scripts/check-packages.py` | Built successfully |
| Synthetic Git hook tests | 12 passed |
| cargo-deny 0.20.2 advisories/sources | Passed with only unchanged Chrono0543 acceptance |
| Existing expected files | All eight prior blobs byte-identical; one new timestamp schema added |

Hosted stable Linux, stable Windows, Rust 1.88 Linux and dependency results are recorded for
the latest source-equivalent head in [PR28](https://github.com/joey-huckabee/tablekit/pull/28).
Superseded or canceled runs are not counted as passes; the inert handoff records the actual
final head and completed check results. The worker did not merge, tag, publish or change any
consumer pin. Package-copy evidence is a workspace build from package-listed files and
original manifests, not a crates.io publication or a consumer wheel installation.

### Existing file byte protection

Both baseline and candidate ran the legacy all-type fixture, 4096 rows in 13 columns,
covering all 12 existing types, nulls, signed zeros, NaN/infinities, limits/subnormals,
Unicode and quoted/multiline text. The baseline used its own unchanged exporter and an
isolated target directory. The candidate exports its default files and empty-metadata
constructor variants separately. No old golden was regenerated.

All 16 Parquet comparisons (four codecs x dictionary off/on x default/empty metadata) and
the CSV comparison are **whole-file byte-identical** to the baseline. CSV is 315259 bytes,
SHA-256 `0fc334ddf185ca3f34cc9a65044c380df82e0f959acbf18495e7b15e576d1e88`.
Each SHA below identifies the baseline, candidate default and candidate empty-metadata file:

| File | Bytes | SHA-256, equal in all three paths |
|---|---|---|
| gzip-false.parquet | 13360 | `3ce66e01fd729e06b38182a97a9fea89818ca87ee1a51f5f2663cc3a564716ab` |
| gzip-true.parquet | 4351 | `4a5d2754cd8b8d88c555f0eab86b471efd136d5b4094857c9a6f1f89ab52c5d6` |
| none-false.parquet | 281202 | `7a79197de1df318af147753cb68e77de2478a942a91ea42f6a8113144d7d37c8` |
| none-true.parquet | 20466 | `aed8f96fa8cfb74fe7185a34a285efe4864889ddd25cbb93413c3cd273725625` |
| snappy-false.parquet | 41398 | `d7fc0cedcd91d6b33549a5dea1a10e00caf094549c4e075edb5dbb41122fd2ed` |
| snappy-true.parquet | 4370 | `9abef3d3f37f50456e2b03613013e418b2fd1281d0259d033acde4761bf29351` |
| zstd-false.parquet | 18765 | `cd81ca1efb1eda690ca113a4217a72e02901047454631ed87d0c4f55cf9a36ad` |
| zstd-true.parquet | 3852 | `dd4d12d7871cbe5ddfe7d5ab9116950b9be7401d9e8897515129cba51cc3f1b5` |

### Timestamp and metadata evidence

Native tests inspect physical INT64 and logical UTC/MICROS directly, read integers/definition
levels without datetime formatting, and cover null, epoch, +/-1us, pre-1970, year9999's last
microsecond, i64 MIN/MAX, empty and all-null columns. The new independently authored expected
schema is `testdata/expected/parquet/timestamp-micros-schema.txt`. Profile tests accept legacy-only profiles, explicitly refuse timestamp use without its
mapping, and reject unknown mappings, INT96, wrong units/UTC flags, SQL numeric aliases and
decimal fields.

CSV tests verify schema/sink/source refusal, no source batch read, no target replacement or
temporary-file opening, and rejection of timestamp row values as I64. Native footer tests
inspect every ordered pair, including duplicate/empty/Unicode/whitespace/NUL strings and
`Some("")` versus `None`. Original, profile, metadata-empty and profile-metadata-empty
constructors emit identical bytes across all eight compression/dictionary settings, including
both builtin 13-type and existing legacy-only 12-type profiles.

Existing PyArrow **26.0.1** independently read the two timestamp fixtures, checked INT64 and
`timestamp[us, tz=UTC]`, and cast to integer arrays before comparison. Both returned exactly:
`[null, 0, 1, -1, -86400000000, 253402300799999999, -9223372036854775808, 9223372036854775807]`.
This avoids Python datetime range limits. Unique UTF-8/empty metadata values were checked;
PyArrow's dictionary metadata view cannot qualify duplicate order, which is covered by the
native pair-vector tests above. No reader dependency is added to the Rust project.

| Invented timestamp fixture | Bytes | SHA-256 |
|---|---|---|
| timestamp-metadata.parquet | 421 | `7e1b497fd44bf69f2fed4436831140228dd17c564a915971b184550778a508a5` |
| timestamp.parquet | 331 | `8572052258a14bec7345b6f1f514dc8414d8138ee732d6f259d80fecea446d43` |

Reproduce fixture export and optional existing-reader verification with:

```bash
cargo +stable run --locked -p tablekit-parquet --example compatibility_fixture -- LEGACY_OUTPUT_DIRECTORY
cargo +stable run --locked -p tablekit-parquet --example timestamp_metadata_fixture -- TIMESTAMP_OUTPUT_DIRECTORY
/path/to/existing-reader/python scripts/check_timestamp_metadata.py TIMESTAMP_OUTPUT_DIRECTORY REPORT.json
```

Keep baseline/candidate build directories separate. Do not convert endpoint timestamps to
Python datetime objects when checking raw transport values. The legacy exporter adds only
empty-metadata exports in its subdirectory; it does not change legacy input values.

### Failures and limits

Initial development checks found an incorrect TimeUnit enum spelling and test API mistakes;
new-code Clippy findings concerned duplicate length arms, fixture function length, a test
helper's ownership and an empty-vector assertion. These were corrected without a lint waiver,
MSRV change or unrelated loop tuning. The inert handoff retains the original failed logs
as well as final command/exit records. No observed output mismatch was retried or concealed.

The installed native compiler is recorded above, not claimed to be the latest published
Rust release. No database/Impala/Hive integration, clock interpretation, leap-second policy,
calendar rendering, reader-wide compatibility or performance result is claimed. Full i64
transport does not guarantee every reader's calendar range. No PR26 experiment is included.
The source-only v0.9.0 release and downstream qualification/repins remain maintainer-owned.

## Legacy-profile compatibility refinement and prior checkpoints

The refined code preserves valid 12-type custom profiles for legacy schemas. The builtin
still supplies all 13 mappings. A timestamp entry, when present, remains strictly validated;
it is never silently inserted. Mapping resolution is fallible, and Parquet propagates a
missing timestamp mapping before writing sink bytes. Native tests compare default and empty
metadata outputs with legacy profiles, then verify explicit timestamp refusal. The source,
lock/versions and old goldens otherwise retain the approved contracts above.

The original `7860866fd5bbb701208c37a4113cd6353835225c` / Markdown head
`f30a676fce17279b456f37f71c77259fe70726d5` qualification had 77 tests per mode and required the
new mapping globally. Those sealed handoff archives remain preserved as prior evidence;
they are superseded for release by this refined checkpoint's fallible API and 78-test runs.
The refinement reused the original exact baseline files after verifying their recorded hashes;
it did not regenerate baseline outputs or retry a failed byte comparison. Only one new-test
Clippy let-else style diagnostic occurred during this refinement and was corrected without
waiver; that original diagnostic is retained with the new final command/exit records.

## Ordinary-review followups

Final source checkpoint: `6e255709a010e00f6182208d28725a7dcf143461`. The fallible lookup,
optional strict timestamp mapping, legacy-profile success and timestamp-refusal regressions
above are retained unchanged. The only new Rust change names both fixed `created_by`
byte-format markers. Neither marker derives from the actual crate/repository version;
unrelated version bumps must not alter either footer string.

The assertion-based PyArrow checker now explicitly refuses optimized Python (`-O` or `-OO`)
before importing PyArrow or accessing files. A subprocess regression checks both modes fail
with an explicit diagnostic, no success output and an existing report preserved. Normal
PyArrow 26.0.1 verification of both actual-writer files passed.

At this source, all 13 recorded qualification commands passed: the same installed-toolchain
fmt/strict Clippy/docs, stable debug/release and exact Rust 1.88 debug suites (78 tests/doctests
each), MSRV all-target build, packaged-copy check, dependency audit, and Python tests. The
Python suite now has 13 tests: the 12 existing hook tests plus the optimized-checker test.
All 17 fresh legacy baseline comparisons and both prior timestamp-file byte comparisons
passed; the timestamp hashes above remain unchanged. No manifest, lock, version, policy or
expected-file bytes changed in this followup, and no performance work was rerun. Earlier
logs and hosted results retain their original source attribution; final hosted evidence is
recorded separately in the PR and inert handoff. Any later Markdown-only evidence commit
does not require another runtime-suite execution.
