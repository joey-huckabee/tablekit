# Architecture

Tablekit separates application data from file encoding. Applications supply typed columns
or rows; the library writes a documented CSV or Parquet representation. The crate inventory
and extension boundaries are in [PROJECT-MAP.md](PROJECT-MAP.md).

## Why one table model

A shared table model lets batch exporters, streaming converters and reporting tools use the
same writers. CSV quoting, numeric formatting, null handling and Parquet type mappings are
specified once in [CSV-FORMAT.md](CSV-FORMAT.md) and [PARQUET.md](PARQUET.md).
Applications keep responsibility for parsing, decoding and interpreting their input.
Tablekit has no dependency on an application that uses it.

## How source files and interfaces interact

Arrows follow data from application input to the encoded output. Each crate box groups
interfaces implemented in that crate's `src/lib.rs`.

```mermaid
flowchart TB
  subgraph APP["Application"]
    INPUT["Input files or records"] --> DECODE["Parse and interpret input"]
  end

  subgraph CORE["tablekit"]
    BATCH["Batch<br/>Field, Column, Values"]
    SOURCE["Source::schema<br/>Source::next_batch"]
    COPY["copy<br/>BatchWriter::write_batch"]
    SOURCE -->|supplies batches| COPY
    COPY -->|forwards each batch| BATCH
  end

  subgraph CSV["tablekit-csv"]
    CSV_BATCH["CsvWriter::write"]
    CSV_ROW["CsvFormat::row<br/>RowWriter and UnguardedRowWriter"]
  end

  subgraph PARQUET["tablekit-parquet"]
    SCHEMA["column_type"]
    PQ_BATCH["ParquetWriter::write"]
    SCHEMA -->|file schema| PQ_BATCH
  end

  TOML["Built-in Rust mappings or custom TOML"]
  PROFILE["tablekit-profile/src/lib.rs<br/>Profile::mapping"]
  BUFFER["Caller-owned CSV buffer"]
  SINK["Write sink<br/>or a temporary file via write_atomically"]

  DECODE -->|builds| BATCH
  DECODE -->|implements| SOURCE
  DECODE -->|passes borrowed values or writes cells| CSV_ROW
  BATCH --> CSV_BATCH
  BATCH --> PQ_BATCH
  TOML -->|supplies mappings| PROFILE
  PROFILE -->|physical and logical types| SCHEMA
  CSV_BATCH --> SINK
  PQ_BATCH --> SINK
  CSV_ROW --> BUFFER
```

The application provides column names, types and missing-value information when it builds a
`Batch`. Streaming helpers call `Source::schema` to open the writer, then `tablekit::copy`
pulls each `Batch` through `Source::next_batch` and calls `BatchWriter::write_batch`.
`CsvWriter` and `ParquetWriter` each delegate that trait method to their own `write` method.
The helper finishes the writer after the source is exhausted. Parquet producers can use
[RowGroupSizer](PARQUET.md#byte-targeted-row-groups) before building each batch to choose
where to cut it.

## Crates and boundaries

| Source file | Responsibility |
|---|---|
| [tablekit/src/lib.rs](../crates/tablekit/src/lib.rs) | Owns the shared table model, the streaming interfaces and the atomic file helper. |
| [tablekit-csv/src/lib.rs](../crates/tablekit-csv/src/lib.rs) | Validates the schema, formats cells and emits CSV through batch and row APIs. |
| [tablekit-csv/src/float.rs](../crates/tablekit-csv/src/float.rs) | Implements the finite float formatting helpers called by the CSV encoder. |
| [tablekit-parquet/src/lib.rs](../crates/tablekit-parquet/src/lib.rs) | Builds the file schema from `Field`s and profile mappings, then encodes each batch as one row group. |
| [tablekit-profile/src/lib.rs](../crates/tablekit-profile/src/lib.rs) | Loads and validates profiles. The Parquet writer uses the type mappings, and an application SQL generator can also use the SQL types and templates. See [PROFILES.md](PROFILES.md). |
| [Optional TOML loader](../crates/tablekit-profile/src/custom.rs) | Validates caller-provided Impala-compatible mappings when enabled with `custom-profile`. The bundled TOML is an example. Built-ins are Rust data. |

The model crate has no dependencies. The CSV writer uses the model. The Parquet writer uses
the model and the profile crate, and the profile crate uses the model's `DataType`. The
Parquet writer encodes through the Parquet column API. Application code owns input decoding,
clock interpretation and SQL statement generation. The [workspace manifest](../Cargo.toml)
forbids unsafe Rust, and the [CI checks](CI.md) validate the documented file formats with
expected-file tests. See [AGENTS.md](../AGENTS.md) for the repository rules.

## Where bytes go

Both `write_file` and `write_source_file` use `tablekit::write_atomically`. It gives the
writer a buffered temporary file, then drains the buffer, syncs the file and renames it
after the writer finishes successfully. Callers using a raw `Write` sink are responsible for any bytes
already delivered if an error occurs.

## Rows or batches

`CsvWriter` consumes whole batches. `CsvFormat::row` writes borrowed `Value`s into a reused
buffer and checks each value's type in every build. Both follow the same CSV contract.
In a historical streaming-export benchmark, gathering batches before CSV formatting was
5–20% slower than formatting records as they arrived. That is workload-specific: measure
the application's data and buffering pattern. Parquet consumes columns in batches.

For fixed-schema caller code, `RowWriter` names each cell's type and format in its method.
Method/type/format agreement is checked in debug builds only; cell counts and quoting are
checked in every build. Release callers must use the right methods for their declared
schema. Use `CsvFormat::row` when the method sequence or schema is data-dependent.
Historical 46-column ARM application measurements reached 0.97 times the application's custom
writer time with identical bytes; this is evidence for that workload, not a general speed
promise. [CSV-070-VALIDATION.md](CSV-070-VALIDATION.md) records reproducible synthetic A/B
results, including a disclosed increase in row instructions despite neutral wall time.

`RowWriter` rolls back an unfinished row during drop or unwind. `UnguardedRowWriter` leaves
those cells in the buffer. It is appropriate only if incomplete output is discarded or the
caller explicitly restores the buffer. A historical two-CPU x86 application benchmark
measured guard overhead of 2.5% in decoding and 5% in merging; ARM results were within noise.
See [ROW-WRITER-GUARD.md](ROW-WRITER-GUARD.md) for the full safety boundary and evidence.
Quoted `text_with` cells expand backwards within the reusable output allocation, avoiding a
per-cell scratch allocation once capacity is warm.

## Format decisions

| Topic | Contract |
|---|---|
| CSV defaults | pandas `to_csv(index=False)` on Windows, with documented differences |
| Booleans | `True` / `False` in CSV; `BOOLEAN` in Parquet |
| Line endings | CRLF by default on every platform; LF is an option |
| Encoding | UTF-8 by default; `utf-8-sig` adds a byte-order mark |
| Missing values | Empty CSV cells by default, configurable through `na_rep`; Parquet nulls |
| Unsigned integers | Lossless widening for the bundled SQL target; full-range u64 as `DECIMAL(20,0)` |
| File replacement | Temporary file beside the target, renamed on successful completion |

Compression, dictionaries, data-page size and encoder-batch size are Parquet writer
options, separate from profile mappings. Tablekit does not create partition directories,
register tables in a database or interpret timestamps. See [PARQUET.md](PARQUET.md).

## Planned concurrency

The implemented driver remains single-threaded. A concurrent engine, tentatively called
`tablekit-run`, is a roadmap proposal, not an existing crate or API. Its proposed boundary
is jobs made from application sources and writers, without application-specific parsing.

Before implementation, profile reading, transformation, batch construction and writing.
Candidate requirements are bounded batches, bounded job count, cancellation between
batches, whole-file completion and byte-identical serial/parallel output. Account for
thread startup, scheduling and queue costs, especially for small tables. Applications with
shared input scans must design their own routing and ordering requirements rather than
assuming one independent scan per output is efficient. See [ROADMAP.md](../ROADMAP.md).
