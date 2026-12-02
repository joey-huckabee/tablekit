# Parquet 0.8.0 migration validation

Prepared 2026-12-02. This is a release candidate, not an existing tag or published release.

The tested code/lock/MSRV checkpoint is `4adada3419edc343ff5532f813f1a0d3b95bcf0f`. The baseline is PR24 commit
`ec956f3757d8124fb3daf69ed4144cba580cb970`, whose original commit and tests are ancestors
of the candidate. Subsequent evidence updates change Markdown only.

## Versions and dependency scope

| Package or contract | Baseline | Candidate |
|---|---|---|
| Workspace Rust minimum | 1.85 | 1.88 |
| tablekit/model | 0.6.0 | 0.6.0 |
| tablekit-csv | 0.7.1 | 0.7.1 |
| tablekit-profile | 0.6.1 | 0.6.1 |
| tablekit-parquet | 0.6.0 | 0.8.0 |
| parquet | 59.3.0 | 60.2.0 |
| zstd | 0.13.4 | 0.14.5 |
| zstd-safe | 7.4.0 | 8.4.0 |
| zstd-sys | 2.1.2+zstd.1.5.7 | 2.2.0+zstd.1.6.0 |

Only the last four external package versions/checksums change in Cargo.lock; all other
external packages are retained. Parquet remains exactly pinned, with defaults/Arrow off and
Snappy, flate2-rust_backend and Zstandard enabled. Upstream also enables Hashbrown's
`inline-more` feature. There is no new dependency family or Jiff/fork/vendor patch.

Parquet 60.2.0 fixes `RUSTSEC-2026-0595`. The only advisory exception is the owner-accepted
Chrono maintenance advisory, dated 2026-12-02, with rationale and a next-update removal/review
trigger in [CHRONO-UPSTREAM.md](CHRONO-UPSTREAM.md) and [deny.toml](../deny.toml).
All other advisory and source checks remain enabled. This exception is an acceptance of
maintenance risk, not a claim that Chrono has become maintained or disappeared.

## Independent output comparison

Both versions ran the same
[`compatibility_fixture.rs`](../crates/tablekit-parquet/examples/compatibility_fixture.rs)
with stable Rust 1.99.1 on Linux aarch64, using separate Cargo target directories. The
exporter was copied unchanged into a detached baseline worktree solely for this comparison.
No production/reference data or expected files were used as input or regenerated.

The fixture has 4096 rows, all 12 table types in 13 columns and regular nulls. It includes signed/unsigned
limits, U64 max as decimal, F32/F64 subnormals and maxima, signed zero, NaN/infinities,
quoted/multiline/Unicode text and numeric record_time. It writes none/Snappy/gzip/Zstandard,
each with dictionaries off/on, 4096-byte data pages and 127-row encoder batches.

PyArrow **26.0.1**, used only as an independent validation tool, read all 16 files and checked
every cell against independently constructed expected values, schema widths/nullability,
row count, one row group, physical types, codecs and created_by. Signed zeros were compared
by float bits; NaNs were tested as NaNs. Both sets preserve the documented lossless integer
widening and decimal128(20,0) U64 representation. No Python runtime dependency is added.

CSV is byte-identical: **315,259 bytes**, SHA-256
`0fc334ddf185ca3f34cc9a65044c380df82e0f959acbf18495e7b15e576d1e88`.

| Codec | Dictionary | Baseline bytes | Candidate bytes | Identical column payloads |
|---|---|---|---|---|
| gzip | false | 13,371 | 13,360 | 13/13 |
| gzip | true | 5,326 | 4,351 | 12/13 |
| none | false | 281,213 | 281,202 | 13/13 |
| none | true | 51,989 | 20,466 | 12/13 |
| snappy | false | 41,409 | 41,398 | 13/13 |
| snappy | true | 9,566 | 4,370 | 12/13 |
| zstd | false | 18,776 | 18,765 | 13/13 |
| zstd | true | 6,365 | 3,852 | 12/13 |

No whole Parquet file is byte-identical, even after normalizing created_by. The observed
differences are disclosed rather than concealed by replacing goldens:

- `created_by` changes from `tablekit 0.6.0` to `tablekit 0.8.0`.
- With dictionaries off, all 13 column payloads are identical for every codec; footer/index
  metadata still changes. With dictionaries on, 12 payloads match and U64's repeated decimal
  values now use RLE_DICTIONARY in addition to PLAIN/RLE.
- Parquet 60.2.0 assigns `IEEE_754_TOTAL_ORDER` to floating columns (upstream
  `parquet/src/basic.rs::ColumnOrder::column_order_for_type`). PyArrow 26.0.1 reads their
  values correctly but exposes `has_min_max=false` for all three floating columns where the
  baseline exposed min/max. Do not interpret that observation as lost values or unchanged
  statistics compatibility. Older engines may ignore unfamiliar statistics ordering;
  database predicate pruning/performance has not been tested.
- File sizes are observations for this invented fixture, not compression/performance claims.
  No performance campaign or throughput claim is part of the migration.

Existing expected schema/row files remain unchanged. The release gate uses the existing
Rust readback/compression/profile tests and the independent cell-by-cell comparison above.
The data formats' types, missing values and numeric/float values are preserved; physical
encoding and metadata changes are called out in [PARQUET.md](PARQUET.md) and the changelog.

Reproduce exports with:

```bash
cargo +stable run --locked -p tablekit-parquet --example compatibility_fixture -- OUTPUT_DIRECTORY
```

Use the same exporter with the baseline in a separate checkout and target directory. Compare
CSV bytes directly; read every Parquet combination independently rather than assuming
compressed bytes are equal. The complete per-file SHA-256 values for this run are:

| File | Baseline SHA-256 | Candidate SHA-256 |
|---|---|---|
| gzip-false.parquet | `916570d8d4cb4a7510376fbfdf6a18804070bf7378bc2eb102a965d5c87aa94f` | `3ce66e01fd729e06b38182a97a9fea89818ca87ee1a51f5f2663cc3a564716ab` |
| gzip-true.parquet | `43a3639aece5e877a1e58ef66b4544e480eba3794fa105993253aadfc5f93040` | `4a5d2754cd8b8d88c555f0eab86b471efd136d5b4094857c9a6f1f89ab52c5d6` |
| none-false.parquet | `ba7ddbfe3d347ed4150c24f6782312839f7277800765300eb611f8b5b8456212` | `7a79197de1df318af147753cb68e77de2478a942a91ea42f6a8113144d7d37c8` |
| none-true.parquet | `2a9571caa69bc988a3948d4eb6a25c64cb150b0c93c0fcc273bebd7afaf33a0c` | `aed8f96fa8cfb74fe7185a34a285efe4864889ddd25cbb93413c3cd273725625` |
| snappy-false.parquet | `4c0c50350b6322a70d9ca54f22102355ff73e7ae8b6b43edf0e016ab27810659` | `d7fc0cedcd91d6b33549a5dea1a10e00caf094549c4e075edb5dbb41122fd2ed` |
| snappy-true.parquet | `f1d38f6ba72d5c2976914dcada9cff0e45e656465bc28b4ea3a2f1609fb35b83` | `9abef3d3f37f50456e2b03613013e418b2fd1281d0259d033acde4761bf29351` |
| zstd-false.parquet | `3a158501f66ad339d651d16e9f3586d473bef3056840bd69fe8dc16f05fdce63` | `cd81ca1efb1eda690ca113a4217a72e02901047454631ed87d0c4f55cf9a36ad` |
| zstd-true.parquet | `7b52f16a5846fb96ad85ed5b85cd312efca3f673d235ca6fb80b0816ea43721e` | `dd4d12d7871cbe5ddfe7d5ab9116950b9be7401d9e8897515129cba51cc3f1b5` |

## Checks and limits

Final local checks on the code checkpoint above passed on Linux aarch64:

- Stable Rust 1.99.1: formatting, strict workspace/all-target Clippy, warning-free Rustdoc,
  and release tests including doctests: **67 passed**.
- Rust 1.88.0: workspace all-target build and debug tests including doctests: **67 passed**.
- All **12** synthetic hook tests, LF/whitespace checks and Markdown relative links/tables.
- cargo-deny **0.20.2**: advisories and sources passed using RustSec database
  `9f3c50ad6a9b0dd1c74c5a15e16df52c7e29604c`. A negative control audited the baseline
  graph under the candidate policy: Parquet 59.3.0 was still rejected for
  `RUSTSEC-2026-0595`, with source checks passing. The exception is not a blanket waiver.

Hosted stable Linux, stable Windows, Rust 1.88.0 Linux and dependency checks all passed at
`4adada3419edc343ff5532f813f1a0d3b95bcf0f` in
[PR25](https://github.com/joey-huckabee/tablekit/pull/25). Later commits update Markdown
only; their hosted status remains visible on the PR. No local full-suite rerun is needed
for those prose-only evidence updates. There are no macOS, Windows MSRV or database-engine
performance claims.

The minimum-Rust increase activates two Clippy let-chain style suggestions in existing CSV
loops. Two narrowly scoped `collapsible_if` allowances preserve the measured loop source;
there is no CSV logic/format change or global Clippy relaxation. All other compiler/lint
and security gates remain active.

Consumer migration is separate. A library Cargo.lock does not constrain downstream
resolutions. Consumers must adopt consistent tablekit revisions, matching direct Parquet
readback dependencies and Rust 1.88, review each independent lockfile (including tooling
workspaces), and run their own format checks. No consumer working branch or pin is changed
here. In particular, this preparation is independent of already scheduled consumer releases.

The broader Arrow/Jiff migration and future removal of Chrono are described in
[CHRONO-UPSTREAM.md](CHRONO-UPSTREAM.md). No upstream issue/comment/PR has been posted.
Root/maintainers own final review, merge, tagging and release; nothing is published here.
