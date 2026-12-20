# Parquet format

`tablekit-parquet` writes Parquet with explicit physical/logical types and nullability.
`tablekit-profile` provides two built-in Rust mappings shared with caller SQL generators.
Impala/Hive is the default, and Iceberg is selected explicitly. The bundled TOML file is
a schema version 2 example for the optional parser. See [PROFILES.md](PROFILES.md#custom-toml).

Release comparisons from v0.9.0 through v0.12.0 verify byte identity on 16 synthetic
default-profile exports spanning both schemas, four codecs and both dictionary modes.
PyArrow verifies readability. Readers must support the chosen encodings and annotations.
The release evidence includes no Impala or Hive engine reads, including UTC timestamps.

## Types

Impala has no unsigned integers, so each unsigned type is written as the next wider signed
one. A SQL generator using the same profile can declare the corresponding SQL type rather
than independently choosing a different widening.

| tablekit | Parquet physical type | Parquet logical type | Impala |
|---|---|---|---|
| `Bool` | `BOOLEAN` | | `BOOLEAN` |
| `I8` | `INT32` | `INTEGER(8, signed)` | `TINYINT` |
| `I16`, `U8` | `INT32` | `INTEGER(16, signed)` | `SMALLINT` |
| `I32`, `U16` | `INT32` | `INTEGER(32, signed)` | `INT` |
| `I64`, `U32` | `INT64` | `INTEGER(64, signed)` | `BIGINT` |
| `U64` | `FIXED_LEN_BYTE_ARRAY(9)` | `DECIMAL(20, 0)` | `DECIMAL(20,0)` |
| `F32` | `FLOAT` | | `FLOAT` |
| `F64` | `DOUBLE` | | `DOUBLE` |
| `Text` | `BYTE_ARRAY` | `STRING` | `STRING` |
| `TimestampMicrosUtc` | `INT64` | `TIMESTAMP(MICROS, isAdjustedToUTC=true)` | `TIMESTAMP` |

A `u64` is a `DECIMAL(20,0)`, exact for every value: big-endian two's complement in 9 bytes,
the first always zero. `BIGINT` would turn values from 2^63 up negative.

## The file

| | |
|---|---|
| Columns | In the table's order, with its names, which must be unique |
| Nulls | Every column is `OPTIONAL`; a missing value is a null |
| Row groups | One per batch written; one for a table written whole |
| Format version | 1.0, with data pages of version 1 and both the logical type annotations and the legacy ones (`INT_16`, `DECIMAL`, `UTF8`) older readers use |
| Compression | `Snappy` (default), `None`, `Gzip` or `Zstd`; Gzip/Zstandard use codec default levels |
| Dictionary encoding | On (option `dictionary`); see below |
| Data page size | `data_page_bytes`: approximate uncompressed limit, default 1048576; positive |
| Encoder batch | `write_batch_rows`: values per internal encoder batch, default 1024; positive |
| `created_by` | Frozen format marker `tablekit 0.8.0` for schemas without UTC timestamps, `tablekit 0.9.0` with them. Applies to both built-ins independent of crate version |
| Partition columns | No extra capture columns in the file. Calling tools use the selected profile/order in directory names; see PROFILES.md. |

`testdata/expected/parquet/schema.txt` is the schema a table of every type gives, as the
`parquet` crate prints it, and `crates/tablekit-parquet/tests/round_trip.rs` reads every value
back. Files are also read with pyarrow before each release (README).

## Dictionary encoding and older readers

A column whose values repeat is dictionary-encoded by default, which makes files smaller. The
parquet crate labels such a page `RLE_DICTIONARY`, the name Parquet format 2.0 gave the
encoding, even in a version 1.0 file. Readers of the last several years, Impala on Cloudera
CDP included, read it. A reader that knows only version 1's name, `PLAIN_DICTIONARY` (an old
Impala, as on CDH 5), may refuse the file. If one does, set `dictionary` to `false`: every
value is then written `PLAIN`, which every Parquet reader reads, in somewhat larger files.
The values are the same either way.

## Column names for Impala

Impala matches a file's columns to a table's by position by default
(`PARQUET_FALLBACK_SCHEMA_RESOLUTION=position`), and by name if that is set to `name`. So a
file meant for an Impala table should hold that table's columns, in its order, under its
names. tablekit doesn't know any table; the tool that builds the batch chooses names and
order. A caller that emits SQL should use the same column names/order and identifier policy
as its Parquet schema. Tablekit does not rename application columns to match external DDL.

## Iceberg target

Select `iceberg-lakehouse-v1` explicitly through the generic profile API. The table
above describes the default Impala target. Iceberg writes these physical and logical types:

| Source | Parquet representation |
|---|---|
| Bool | BOOLEAN |
| I8, I16, U8, U16, I32 | INT32 without an integer annotation |
| I64, U32 | INT64 without an integer annotation |
| U64 | FIXED_LEN_BYTE_ARRAY(9), DECIMAL(20,0) |
| F32, F64 | FLOAT and DOUBLE, respectively |
| Text | BYTE_ARRAY with STRING annotation |
| TimestampMicrosUtc | INT64 with TIMESTAMP(MICROS, true) annotation |

The Iceberg profile emits field IDs, starting at 1 in schema order by default.
Supply explicit IDs matching an existing table's schema. Tablekit checks exact name
uniqueness and writes names verbatim. Apply `IdentifierRules::normalize_generated` or
`collision_key` in the caller when preparing Trino names to catch collisions such as
`A` and `a`. See [PROFILES.md](PROFILES.md) for override validation and the Trino dialect.

Rust Parquet and PyArrow 26.0.1 verified synthetic data-file mappings, field IDs
and values, including raw INT64 UTC microsecond endpoints. Tablekit emits OPTIONAL fields.
The application owns catalog registration and partition values. The qualification did
not exercise a catalog import, field-ID resolution after schema renames or reordering,
required fields, or Trino timestamp range handling.

## Writer controls

Compression, dictionary encoding, data page size and encoder batch size belong to
`ParquetOptions`, shared by every caller. Compression names parse through
`ParquetCompression::from_str`: `snappy`, `none`, `gzip`, `zstd`. Unknown names fail.
Gzip uses the Rust flate2 backend; Zstandard uses the zstd codec enabled in the Parquet
crate. Defaults retain the previous writer settings and schema/value contract.

The validated [workspace lockfile](../Cargo.lock) uses `zstd 0.14.5`,
`zstd-safe 8.4.0` and `zstd-sys 2.2.0+zstd.1.6.0`. Consumers must inspect and audit
their own lockfiles. Pinning tablekit alone does not constrain these transitive versions. See
[the dependency policy and application lockfile guidance](CI.md#zstandard-security-update-and-consumer-lockfiles).

For incremental writes, `ParquetWriter::finish` writes the footer, flushes the sink
and returns `(sink, rows)`. The convenience functions return the row count.
For atomic replacement, use a file convenience function or finish the writer inside
`tablekit::write_atomically`. The caller owns any additional persistence steps for a
recovered sink. Atomic replacement does not guarantee crash durability.

`ParquetWriter::with_column_workers` selects an explicit positive worker limit.
The default is one. Concurrent encoding takes up to that many columns at a time
within one row group and appends the encoded chunks in schema order. Empty groups
use the serial path. The parallel path retains the caller's input batch plus the
current window of encoded chunks and workers' active scratch and codec state.
Multiple workers can take longer and increase peak memory. In nine interleaved
synthetic repetitions on Linux ARM64 with a counting sink, median uncompressed numeric
write time was 13.24, 23.45 and 17.90 ms with 1, 2 and 4 workers. Median peak process RSS
for the oversized workload was 45.81, 54.11 and 65.93 MiB at those same settings.
The serial writer can retain up to 4 MiB of conversion scratch between batches.
Parquet's footer and index metadata also accumulate during the file. A failed
row-group write prevents the writer from finalizing the file.

Page size is approximate: the encoder checks boundaries between internal batches, and
an individual value can exceed the limit. Encoder batches are internal subdivisions.
Each `ParquetWriter::write` call (or `BatchWriter::write_batch` through the trait) still
writes one row group. Callers can size their batches before passing them to the writer.
These storage settings never change the shared profile's types or
coercions. Selecting a codec does not establish acceptance by a particular cluster version.

Adding `data_page_bytes` and `write_batch_rows` extends the Rust options struct; callers
that construct every field should add them or use `..ParquetOptions::default()`.

## Byte-targeted row groups

Applications that build a batch from incoming rows can use
`RowGroupSizer::new(schema, profile, target_bytes, max_rows)` to estimate group size
before copying a row into column buffers. The target and optional row cap are positive.
Use the same profile for the estimator and the writer.

Each cell costs two bytes for its definition level. Present values add their physical
width, with one byte for a boolean and a four-byte length plus UTF-8 bytes for text.
Missing cells add no value bytes. Empty present text still costs its length prefix.
This is a checked, deterministic estimate based on nominal uncompressed value
representations. The estimate does not predict writer memory or compressed file size.

- `Accepted` counts the row. Append it to the current batch.
- `FlushBefore` leaves the estimate unchanged. Write the completed batch, call `reset`
  and retry the same row.
- `OversizedSingleRow` counts the row in an empty group. Write it alone or discard it
  and reset the estimator.

`estimate_batch` estimates a materialized batch without changing the current group.
Its result can guide caller re-batching, but the input batch is already resident.
Ordinary groups respect the estimate. Actual memory also includes caller-owned
buffer capacity, conversion and codec scratch, and accumulated indexes and footer
metadata. Existing writers keep one row group per batch, including empty batches.

In seven synthetic repetitions using the Impala profile and a counting sink, a 32 KiB
target split the 67,000-row text-heavy input from 17 to 324 groups. Median write time
including batch construction rose from 12.48 to 21.58 ms, and bytes written grew from
848,448 to 1,343,669. Median process RSS was 18.06 and 17.48 MiB respectively, with the
same materialized input already resident. These measurements show the cost of that
target on the test workload. They do not establish a memory benefit at practical targets
or an improvement in downstream query performance.

## 0.8.0 dependency migration

The 0.8.0 migration pinned Parquet 60.2.0 and required Rust 1.88. It retained the model,
column mappings and compression options and introduced the now-frozen
`created_by` marker `tablekit 0.8.0`, replacing `tablekit 0.6.0`. Compression implementations
can change encoded bytes without changing values; byte differences and independent readback
are recorded in [PARQUET-080-VALIDATION.md](PARQUET-080-VALIDATION.md). CSV output is unchanged.

Parquet 60.2.0 may dictionary-encode repeated U64 decimal values when dictionaries are
on. Its floating-column metadata uses `IEEE_754_TOTAL_ORDER`; older readers may ignore
min/max statistics for an unfamiliar order while still reading the values. In the synthetic
comparison, PyArrow 26.0.1 read every value but did not expose floating min/max statistics
that it exposed for the 59.3.0 files. This is a reader/statistics compatibility caveat, not
an assertion of unchanged physical files or database query performance.

## UTC microseconds and caller metadata (0.9.0)

`TimestampMicrosUtc` transports an already-resolved signed microsecond count since
1970-01-01T00:00:00Z. Nulls use the existing presence bitmap. Values are written as INT64
with UTC-adjusted MICROS annotation, never INT96; the full i64 range is transported without
calendar conversion. A reader or SQL engine may have a narrower calendar range. Tablekit
does not resolve acquisition clocks, ticks, anchors, leap seconds or timezones. Existing
I64 and numeric record_time columns retain their original meanings and output bytes.

`ParquetWriter::new_with_metadata` and `new_with_profile_and_metadata` accept ordered
`Vec<(String, String)>` pairs. UTF-8 keys/values, whitespace, empty keys/values and duplicate
keys are retained exactly. Every value is present (`Some`), including `Some("")` for an
empty string. No entries are interpreted, injected or deduplicated. Empty input leaves
footer metadata absent (`None`), preserving the existing constructor's bytes. Existing
`ParquetOptions` literals and constructors remain valid. Metadata belongs to the whole file,
not a batch or row group. A consumer that converts pairs to a map can lose duplicates/order.

See [UTC-TIMESTAMPS-METADATA.md](UTC-TIMESTAMPS-METADATA.md) for migration, API usage and
qualification. Old expected files are retained; the timestamp schema has its own new
expected file in `testdata/expected/parquet/timestamp-micros-schema.txt`.

A [version 2 custom profile](PROFILES.md#custom-toml) can supply the twelve legacy
mappings without a timestamp mapping. A timestamp schema then returns an explicit
error before sink output. `TargetProfile::mapping` requires an explicit mapping for
the requested type.
