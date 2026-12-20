# Target profiles

The profile crate supplies validated SQL type names, Parquet mappings, and identifier rules.
Applications own their schema, SQL generation, database names, partition declarations and
catalog commits. Tablekit uses the same profile mappings to construct the Parquet schema
before writing values.

## Built-in profiles

Use `Profile::builtin()` for the default `cloudera-impala-hive-v1` profile or
`Profile::lookup(id)` for exact, case-sensitive lookup. An unknown ID returns `None`.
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

## Custom TOML

Both crates expose a non-default `custom-profile` feature. Enable it on
`tablekit-parquet` when using its reexports, or on `tablekit-profile` when using
the profile crate directly. For a Parquet caller with a local tablekit checkout:

```toml
[dependencies]
tablekit-parquet = { path = "../tablekit/crates/tablekit-parquet", features = ["custom-profile"] }
```

The Parquet feature forwards to the profile crate. Default builds use static Rust mappings
and include no serde or TOML dependency in the runtime or build graph. `BUILTIN_TOML`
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
policy. The legacy SQL settings accessors and bundled column constants have been removed.
`TargetProfile::builtin`, `mapping`, `named_mapping` and the profile-taking writer
helpers continue to work. `TargetProfile::profile` exposes the generic view.

## Rendering caller-supplied templates

`render_into(template, values, &mut output)` appends single-pass substitutions to
a caller-owned buffer. Duplicate supplied keys use the first match. Inserted text is
literal. Unknown placeholders and unmatched braces are errors, and a failed append
can leave a partial prefix. Discard failed output or clear the scratch buffer
before continuing. The owned `render` API uses the same parser.
