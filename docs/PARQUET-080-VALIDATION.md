# Parquet 0.8.0 migration validation

Prepared 2026-12-02. This is a release candidate, not an existing tag or published release.

The baseline is PR24 commit `ec956f3757d8124fb3daf69ed4144cba580cb970`, with Parquet 59.3.0,
writer 0.6.0 and the Rust 1.85 contract. The candidate raises the workspace contract to
Rust 1.88, upstream Parquet to 60.2.0 and only the Parquet writer crate to 0.8.0.
Model/tablekit remains 0.6.0, CSV 0.7.1 and profile 0.6.1.

Validation is in progress; no passing result is claimed at this checkpoint. The final
record will include the exact graph diff, eight compression/dictionary combinations,
CSV bytes, Parquet values/schema/metadata, independent PyArrow readback, normal gates and
platform limits. The fixture is invented data from
[`compatibility_fixture.rs`](../crates/tablekit-parquet/examples/compatibility_fixture.rs).
