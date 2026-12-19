# Bounded older-reader float filtering check

Date: 2026-12-03. This is validation tooling and evidence, not a writer change or a claim of
compatibility with every Parquet reader. Base `af615126af2a29eb41ee9bb3610b7527dd4d7afe`
has exactly the published v0.8.0 tree (`227e25af8eb340d5e338f6926bce933301543f26`). All existing
writer/model/version/lock/policy files and expected fixtures are unchanged.

## Fixed scope and method

The scope was fixed before executing the checks: four files (none/Snappy x dictionary
off/on), two readers, eight full reads and 136 filtered reads. Each file has 24 rows, three
columns (`row_id`, `f32`, `f64`) and three eight-row groups. Full readback checks 576 value
cells in total; metadata row-group candidate selection is recorded for every filter. There
is no timing, throughput campaign, dataset growth, trial selection or retry-to-pass run.

The producer is
[`reader_filter_fixture.rs`](../crates/tablekit-parquet/examples/reader_filter_fixture.rs).
All rows are explicitly authored/invented: nulls, both signed zeros, NaNs, infinities,
smallest subnormals, smallest positive normals, finite maxima and ordinary finite numbers.
The zero placeholders for nulls are not treated as values. Row IDs are authored ordinals,
not an application identity or time rule. No production/reference data was used.

[`check_float_filters.py`](../scripts/check_float_filters.py) independently lists the
semantic inputs and literal expected row IDs. It checks signed-zero bits and NaN/null
semantics in full reads, exact filtered row IDs, and whether metadata selection drops any
true row's group. It uses the public dataset `split_by_row_group(filter=...)` API to observe
candidate groups; this does not measure physical reads, bytes, page-index use or query time.
An integer row-ID predicate is the positive control for metadata selection.

| Predicate, applied separately to F32 and F64 | Expected row IDs |
|---|---|
| `== 0` | 4, 5 |
| `> 0` | 8, 9, 10, 11, 12, 15, 20, 21 |
| `< 0` | 0, 1, 2, 3, 16, 17, 18, 19 |
| `>= 4` | 11, 12, 21 |
| `< -1` | 0, 1, 16, 17, 18 |
| `== +infinity` | 12 |
| `is_null` | 6, 13, 22 |
| `is_nan` | 7, 14, 23 |

The additional control `row_id >= 16` expects IDs 16 through 23 and only row group 2.

## Actual results

Linux aarch64, Python 3.11.2, producer built with stable Rust 1.99.1, using one Cargo worker.
Each reader checker ran **once** on the same four retained files. No failed producer/filter
execution occurred and no file was regenerated to change a result.

| Reader | Full reads | Exact filtered-ID checks | Float metadata candidates | Integer control candidates |
|---|---|---|---|---|
| Installed PyArrow 26.0.1 | 4/4 passed | 68/68 passed | 0, 1, 2 for every case/file | 2 for every file |
| Isolated PyArrow 19.0.1 | 4/4 passed | 68/68 passed | 0, 1, 2 for every case/file | 2 for every file |

Both readers report `has_min_max=false` for both float columns in all three groups of all
files, while integer min/max statistics are exposed. The retained metadata and per-filter
results are identical between readers apart from the top-level tool version. Both correctly
filter values after candidate selection. No float predicate excludes a group in this probe,
including predicates whose literal inputs show that some groups have no matching values.
The integer control excludes groups 0 and 1, demonstrating that metadata selection is active.

This extends the [0.8.0 readback evidence](PARQUET-080-VALIDATION.md): it checks an older reader,
explicit filters and multiple row groups. It supports **correct values and filtering for
these exact files/readers**, together with lack of float-statistics group elimination in
this metadata API. It does not establish general engine compatibility or quantify a
performance penalty. See the format's [statistics caveat](PARQUET.md#080-dependency-migration).

## Tools and provenance

No project dependency changed. PyArrow 26.0.1 was already installed. The original current
reader wheel archive was not retained and was not downloaded again; its installed version
and `cp311-cp311-manylinux_2_28_aarch64` tag were inspected. PyPI's published SHA-256 for that
wheel is `22a96a225de107eb9acd1ad9a818198ca832df2a4c0952412f754a7ed2105a98`;
that published digest is not a newly verified hash of the installed archive.

The owner authorized one cloud-only older-reader venv. PyArrow 19.0.1 was installed with
`--no-index --no-deps` from the official CPython 3.11 manylinux_2_28 aarch64 wheel, downloaded
from PyPI's files.pythonhosted.org URL. Its archive was hashed before installation and matched
[official PyPI 19.0.1 metadata](https://pypi.org/pypi/pyarrow/19.0.1/json):

`4982f8e2b7afd6dae8608d70ba5bd91699077323f812a0448d8b7abdff6cb5d3`

No source build, additional package install, local-PC install, old-tool shipment or audit
exception was introduced. Chrono acceptance remains exactly `RUSTSEC-2026-0543`. The old
reader is an isolated validation tool, not a supported runtime dependency or a security claim.

## Reproduction and hashes

Run the producer once, then run the checker once with each separately managed reader:

```bash
CARGO_BUILD_JOBS=1 cargo +stable run --locked -p tablekit-parquet --example reader_filter_fixture -- OUTPUT_DIRECTORY
/path/to/reader/python scripts/check_float_filters.py OUTPUT_DIRECTORY REPORT.json
```

The checker requires exactly the four named Parquet files and emits nonzero status on any
failed cell/filter/control assertion. Reports retain every per-case error rather than
silently retrying. No PyArrow installation or new CI job is added by this repository.

SHA-256 identities for the exact source and generated artifacts in this run:

| Artifact | Bytes | SHA-256 |
|---|---|---|
| producer source | 2847 | `58b05e9a7d8ea2fc7896b55f72946e38db3c9c7472a5ddb8c6fed460aa5b794e` |
| checker source | 6354 | `8117dfc10a96c9411bb3d186509f65ed1d687736ff5655916db2c329bc4f3635` |
| none-false.parquet | 1812 | `405f87577c7a3e837f68f425ba167322d8f9db5c71238d5803bc4529065547da` |
| none-true.parquet | 2092 | `448d5aedc18b4ce3640ba1baaab9b277a81b98d29a3137bdf7ad001eca5e3a58` |
| snappy-false.parquet | 1760 | `9f1e0f703bd0586f579040e9061f409d7cc52bcfff9c83ee55f37c3a08520f82` |
| snappy-true.parquet | 2067 | `8281c057b0be569a4d6d9608ce87877051146edbfa9bcd626f361608405bf6a1` |
| PyArrow 26 result JSON | 33620 | `4e4ac087da0fc79f9e6d4e157978c9e0b8fbab6ea4c97047afab7df329226582` |
| PyArrow 19 result JSON | 33620 | `9b8c8e51688c87f8c83c5e907db0708e56b1338d30a4b613f0edf8018b34dc49` |

Checks performed: producer formatting; strict stable Clippy for this example; stable build
and one fixture execution; Rust 1.88.0 example build; Python syntax parsing; the two reader
runs above; report/Markdown link/anchor/whitespace checks and protected-blob equality. There
was no writer runtime edit, so the full app/workspace suite was not rerun locally. Automatic
ordinary PR CI may run; no job was manually resubmitted. All owned commands were joined.

Limits: no Impala/Hive/Spark/DuckDB, Windows/macOS, gzip/Zstandard, encrypted files, page-level
pruning instrumentation, larger datasets, arbitrary filter expressions or benchmark was run.
The installed current reader is 26.0.1, not a claim about the latest available release.
Existing released source/tags/assets, consumer pins and frozen consumer branches are untouched.
