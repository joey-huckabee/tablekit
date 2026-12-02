# Parquet, Chrono and the upstream migration

Status checked on 2026-12-02 against published crate sources and official upstream requests.
This is a technical migration brief suitable for an upstream discussion; no issue, comment
or pull request has been posted as part of this work.

## Current dependency and acceptance

Parquet 60.2.0 requires Rust 1.88 and nonoptional `chrono ^0.4.40`, with `clock` enabled and
Chrono's default features disabled. Disabling Parquet's default/Arrow features does not
remove this dependency. Tablekit does not directly use Chrono or expose its date/time types.

The repository owner accepted [RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543.html)
on **2026-12-02**: this advisory reports unmaintained status for every Chrono version, with
no patched version. Parquet 60.2.0 still requires it. The advisory-specific exception in
[deny.toml](../deny.toml) permits this transitive maintenance risk; it does not accept other
advisories, vulnerabilities or unapproved sources. Revisit at the next Parquet dependency
update, and remove the exception once a supported release drops required Chrono and the
resolved graph confirms its absence. New Chrono vulnerabilities require separate review.

## Existing upstream work: Jiff is not required here

- [Issue 12343](https://github.com/apache/arrow-rs/issues/12343) requested removal of Parquet's
  required Chrono dependency.
- [PR 12345](https://github.com/apache/arrow-rs/pull/12345) merged on 2026-11-23 at
  `6747ecda382b135ba0fb08868dd859a47c0304ad`. It replaces three private record-display helpers
  with integer civil-date formatting and moves Chrono to development dependencies. It adds
  no Jiff dependency and changes no public signatures.
- The latest published Parquet found on 2026-12-02 is **60.2.0**, released before that merge.
  Its published source still requires Chrono. The upstream `main` change is not a released
  60.2.0 feature or a verified 59.x backport.
- [Issue 9183](https://github.com/apache/arrow-rs/issues/9183) tracks the broader Arrow/Jiff
  migration. [PR 11482](https://github.com/apache/arrow-rs/pull/11482) concerns the timezone
  engine and merged on 2026-11-25; it is also newer than the published 60.2.0 crate.
  Neither is a substitute for checking the final dependency graph: optional Arrow
  features can still bring Chrono through Arrow even after Parquet's own requirement goes.

Adding Jiff to tablekit, or renaming a Cargo dependency to `chrono`, cannot implement
Chrono's APIs inside Parquet. A separate maintained fork is unnecessary if a published
upstream release containing PR 12345 meets the requirements. Adopting a Git revision or
backport would require explicit source-policy approval, ownership and validation; none is
introduced here.

## Compatibility and a bounded upstream validation strategy

Parquet 60.2.0's production Chrono usage is confined to three private functions in
`parquet/src/record/api.rs`: DATE, TIMESTAMP_MILLIS and TIMESTAMP_MICROS display/JSON
conversion. The public field payloads are integers. These are UTC conversions; the old DATE
comment claiming local time is inaccurate. They do not implement tablekit's numeric
`record_time`, input clock interpretation or timezone conversion.

Preserve and test the following when adopting dependency removal or considering Jiff:

- Proleptic Gregorian dates, year zero and leap days; dates before the epoch need floor
  division rather than truncation toward zero.
- Signed extended years (`-0001`, `+10000`), fixed three/six fractional digits, and the
  literal UTC offset and punctuation of existing display/JSON output.
- Chrono's minimum/maximum supported dates and instants immediately around the epoch.
  PR 12345 intentionally formats values outside Chrono's range that previously panicked;
  do not describe that error-behavior change as identical for every integer input.
- A true Jiff migration needs explicit range, leap-second and format-dialect decisions.
  Broader Arrow work also exposes Chrono types in public APIs and named-zone/DST behavior;
  it cannot be treated as an internal alias or silently change caller semantics.

The upstream feature matrix should include Parquet without default features (the relevant
Tablekit path), each supported compression feature, default Arrow, and the supported Arrow
and variant combinations. Compare normal dependency graphs separately from upstream tests'
development dependencies. Verify existing consumers compile, public API compatibility,
record display/JSON boundary cases and ordinary Parquet round trips. Upstream PR 12345
contains Chrono comparison tests; their existence is evidence of review scope, not a claim
that Tablekit has independently rerun every upstream test.

For a future Tablekit adoption, retain serial schema/types/nulls/float/decimal/U64 and CSV
contracts, read files independently with PyArrow, and audit the resolved consumer graphs.
The current release preparation is recorded in [PARQUET-080-VALIDATION.md](PARQUET-080-VALIDATION.md).
