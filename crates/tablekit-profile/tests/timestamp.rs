//! Timestamp mappings must be exact and complete; no numeric fallback or unit inference.
use tablekit::DataType;
#[cfg(feature = "custom-profile")]
use tablekit_profile::BUILTIN_TOML;
use tablekit_profile::{TargetProfile, type_key};

#[test]
fn timestamp_mapping_is_explicit_and_strict() {
    let profile = TargetProfile::builtin().unwrap();
    assert_eq!(
        type_key(DataType::TimestampMicrosUtc),
        "timestamp_micros_utc"
    );
    let mapping = profile.mapping(DataType::TimestampMicrosUtc).unwrap();
    assert_eq!(
        (&*mapping.sql, &*mapping.physical, &*mapping.logical),
        ("TIMESTAMP", "INT64", "TIMESTAMP(MICROS,true)")
    );
    assert_eq!(
        (mapping.length, mapping.precision, mapping.scale),
        (None, None, None)
    );
}
#[cfg(feature = "custom-profile")]
#[test]
fn custom_timestamp_mapping_validation() {
    let block = "[mappings.timestamp_micros_utc]\nsql = \"TIMESTAMP\"\nphysical = \"INT64\"\nlogical = \"TIMESTAMP(MICROS,true)\"\n";
    assert!(BUILTIN_TOML.contains(block));
    let without = BUILTIN_TOML.replace(block, "");
    let legacy = TargetProfile::parse(&without).unwrap();
    assert_eq!(legacy.mapping(DataType::I64).unwrap().sql, "BIGINT");
    assert_eq!(legacy.mapping(DataType::U64).unwrap().sql, "DECIMAL(20,0)");
    let missing = legacy.mapping(DataType::TimestampMicrosUtc).unwrap_err();
    assert!(missing.0.contains("timestamp_micros_utc"));
    for replacement in [
        block.replace("MICROS", "MILLIS"),
        block.replace("true", "false"),
        block.replace("INT64", "INT96"),
        block.replace("TIMESTAMP(MICROS,true)", "NONE"),
        block.replace("sql = \"TIMESTAMP\"", "sql = \"BIGINT\""),
        format!("{block}length = 8\n"),
        format!("{block}precision = 20\n"),
        format!("{block}scale = 0\n"),
        block.replace("timestamp_micros_utc", "unknown_timestamp"),
    ] {
        assert!(
            TargetProfile::parse(&BUILTIN_TOML.replace(block, &replacement)).is_err(),
            "{replacement}"
        );
    }
    // TIMESTAMP must not be used as a reinterpretation of an existing I64 column.
    let invalid_integer = BUILTIN_TOML.replace(
        "[mappings.int64]\nsql = \"BIGINT\"\nphysical = \"INT64\"\nlogical = \"INTEGER(64,signed)\"",
        "[mappings.int64]\nsql = \"TIMESTAMP\"\nphysical = \"INT64\"\nlogical = \"TIMESTAMP(MICROS,true)\"",
    );
    assert_ne!(invalid_integer, BUILTIN_TOML);
    assert!(TargetProfile::parse(&invalid_integer).is_err());
}
