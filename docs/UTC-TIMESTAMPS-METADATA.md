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
- Every custom profile needs the new exact `timestamp_micros_utc` entry documented in
  [PROFILES.md](PROFILES.md#timestamp-mapping-migration-profile-070). All 13 canonical types
  are mandatory; other units/UTC flags, INT96, numeric aliases and decimal fields are refused.
- CSV refuses this schema with `TableError::Format` before sink output or file creation.
  Callers may render their own text into an existing Text column. No date formatting is added.

## File metadata API

Existing `ParquetWriter::new`/`new_with_profile`, `ParquetOptions`, write helpers and
`finish() -> Result<u64, TableError>` are retained. The new constructors are:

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
`tablekit::write_atomically`; no extra finish-returning-output API is introduced.

## Versions and legacy compatibility

| Package | v0.8.1 | v0.9.0 candidate |
|---|---|---|
| model/tablekit | 0.6.0 | 0.7.0 |
| tablekit-csv | 0.7.1 | 0.8.0 |
| tablekit-profile | 0.6.2 | 0.7.0 |
| tablekit-parquet | 0.8.0 | 0.9.0 |

The new public enum variants and required profile entry are breaking pre-1.0 changes.
Pin all tablekit crates to the same source revision so their model types agree. No external
package versions, features, checksums, MSRV or audit policy change. Core stays dependency-free.

Legacy schemas retain `created_by = "tablekit 0.8.0"` as their established encoding identifier,
so a package version change does not alter old footer bytes. Schemas containing the new
timestamp type use `tablekit 0.9.0`. This conditional identity is intentional and part of
the output contract; adding nonempty caller metadata changes only the supplied footer pairs.

## Qualification checkpoint

Focused native tests passed for integer timestamp boundaries/nulls/UTC schema, strict profile
refusals, CSV pre-output refusal, metadata exact pairs and original/empty constructor bytes.
Full qualification and baseline comparison are in progress. No release, Windows, PyArrow,
full-suite or package-copy result is claimed at this checkpoint.

The source is based on pinned released v0.8.1
`5fbb6b88e91d11163e00abff838d20123d6a2787`. Existing expected files remain immutable; the new
schema expectation is `testdata/expected/parquet/timestamp-micros-schema.txt`. The two fixture
examples are `compatibility_fixture` (legacy/default plus empty metadata) and
`timestamp_metadata_fixture` (new type and ordered pairs), using invented data only.
