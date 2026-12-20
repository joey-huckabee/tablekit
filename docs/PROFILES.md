# Target profiles

The profile crate supplies validated SQL type names, Parquet mappings, and identifier rules.
Applications own their schema, SQL generation, database names, partition declarations and
catalog commits. Tablekit uses the same profile mappings to construct the Parquet schema
before writing values.

## Built-in profiles

Use `Profile::builtin()` for the default `cloudera-impala-hive-v1`.
`Profile::lookup(id)` also selects `iceberg-lakehouse-v1` and matches IDs exactly. An unknown ID returns `None`.
`Profile::mapping(DataType)` exposes the SQL name and typed Parquet representation.
It returns an error if a custom profile has no mapping for a requested type.

The Impala profile uses the `impala-hive` dialect, a 128-byte identifier limit
and no Parquet field IDs. `IdentifierRules::collision_key` folds ASCII case
for generated names. `IdentifierRules::max_bytes` uses the smaller of the profile
and deployment limits when both exist. `normalize_generated` validates generated names
and returns the dialect's spelling. The SQL generator handles keywords and quoting.

Use `ParquetWriter::new_with_target` for a generic profile and its constructor options,
or `write_file_with_target` for atomic file replacement. The existing writer constructors
keep their signatures. The default file bytes follow [PARQUET.md](PARQUET.md).

The Iceberg profile uses the `trino-iceberg` dialect and lowercase generated ASCII names.
It leaves the catalog's length limit unset, so callers can pass a deployment limit in UTF-8
bytes. It writes default Parquet field IDs starting at 1 in schema order. For an existing Iceberg
table, supply its current field IDs in the file's schema order through
`ParquetProfileOptions::with_field_ids`. An override must contain one unique positive ID
per column in the inclusive range 1 to 2,147,483,447. Impala rejects overrides before
writing a header.

```rust
use tablekit::DataType;
use tablekit_profile::Profile;

for (id, sql_name) in [
    ("cloudera-impala-hive-v1", "SMALLINT"),
    ("iceberg-lakehouse-v1", "INTEGER"),
] {
    let profile = Profile::lookup(id).ok_or("unknown target profile")?;
    let reading = profile.mapping(DataType::U8)?;
    let equipment = profile.mapping(DataType::Text)?;
    assert_eq!(reading.sql_type(), sql_name);
    let _schema = [("reading", reading.parquet()), ("equipment", equipment.parquet())];
    let _dialect = profile.dialect().id();
    let _max_bytes = profile.identifier_rules().max_bytes(None);
    let _ids = profile.field_id_policy();
}
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Custom TOML

Both crates expose a non-default `custom-profile` feature. Enable it on
`tablekit-parquet` when using its reexports, or on `tablekit-profile` when using
the profile crate directly. For a Parquet caller with a local tablekit checkout:

```toml
[dependencies]
tablekit-parquet = { path = "../tablekit/crates/tablekit-parquet", features = ["custom-profile"] }
```

The Parquet feature forwards to the profile crate. Default builds use static Rust mappings
and include no serde or TOML dependency in the runtime or build graph. Cargo unifies
features for a shared crate, so another dependency enabling `custom-profile` can
enable it for the same profile crate in the consumer's build. `BUILTIN_TOML`
and its Parquet reexport `DEFAULT_PARQUET_PROFILE` provide the schema version 2 example
as text. They are available without the parser and are independent of built-in initialization.

With the feature enabled, `TargetProfile::parse(&str)` reads a supplied configuration
and `TargetProfile::load(&Path)` reads one from disk. A custom Impala-compatible profile
provides all twelve legacy source mappings and can supply the exact UTC microsecond
mapping. It also supplies its ID and dialect, and can lower the Impala identifier limit
through `max_identifier_bytes`. Unknown settings, missing legacy mappings, lossy types
and incompatible SQL/Parquet pairs return errors.

Move database prefixes, path-flattening conventions, missing-version labels,
header and comment templates, and record and partition declarations from a version 1
profile into the consuming SQL generator's configuration. A project that needs a database
prefix can define it there. The generic profile schema accepts only mapping and dialect
policy. See the [v0.11.0 migration](../CHANGELOG.md#0110) for the removed symbols and
the version 1 to version 2 changes.
`TargetProfile::builtin`, `mapping`, `named_mapping` and the profile-taking writer
helpers continue to work. `TargetProfile::profile` exposes the generic view.

## Rendering caller-supplied templates

`render_into(template, values, &mut output)` appends single-pass substitutions to
a caller-owned buffer. Duplicate supplied keys use the first match. Inserted text is
literal. Unknown placeholders and unmatched braces are errors, and a failed append
can leave a partial prefix. Discard failed output or clear the scratch buffer
before continuing. The owned `render` API uses the same parser.
