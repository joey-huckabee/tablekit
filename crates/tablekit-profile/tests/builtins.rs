//! Built-in profiles work on the default dependency graph.
use tablekit::DataType;
use tablekit_profile::{BUILTIN_MAX_IDENTIFIER, BUILTIN_UINT64_TYPE, Profile, TargetProfile};

#[test]
fn impala_lookup_and_compatibility_mapping() {
    let impala = Profile::lookup("cloudera-impala-hive-v1").unwrap();
    assert!(std::ptr::eq(impala, Profile::builtin()));
    assert!(Profile::lookup("Cloudera-impala-hive-v1").is_none());
    assert_eq!(impala.dialect().id(), "impala-hive");
    assert_eq!(
        impala.identifier_rules().max_bytes(None),
        Some(BUILTIN_MAX_IDENTIFIER)
    );
    assert_eq!(
        impala.identifier_rules().collision_key("Temperature"),
        "temperature"
    );
    for (data_type, expected) in [
        (DataType::Bool, "BOOLEAN"),
        (DataType::I8, "TINYINT"),
        (DataType::I16, "SMALLINT"),
        (DataType::I32, "INT"),
        (DataType::I64, "BIGINT"),
        (DataType::U8, "SMALLINT"),
        (DataType::U16, "INT"),
        (DataType::U32, "BIGINT"),
        (DataType::U64, BUILTIN_UINT64_TYPE),
        (DataType::F32, "FLOAT"),
        (DataType::F64, "DOUBLE"),
        (DataType::Text, "STRING"),
        (DataType::TimestampMicrosUtc, "TIMESTAMP"),
    ] {
        let mapping = impala.mapping(data_type).unwrap();
        assert_eq!(mapping.sql_type(), expected);
        assert_eq!(
            TargetProfile::builtin()
                .unwrap()
                .mapping(data_type)
                .unwrap()
                .sql,
            expected
        );
        #[cfg(feature = "custom-profile")]
        assert_eq!(
            TargetProfile::parse(tablekit_profile::BUILTIN_TOML)
                .unwrap()
                .profile()
                .mapping(data_type)
                .unwrap(),
            mapping,
        );
    }
}

#[cfg(feature = "custom-profile")]
#[test]
fn v2_loader_accepts_only_generic_lossless_profiles() {
    use tablekit_profile::BUILTIN_TOML;
    for value in [
        BUILTIN_TOML.replace("schema_version = 2", "schema_version = 1"),
        BUILTIN_TOML.replace("precision = 20", "precision = 19"),
        BUILTIN_TOML.replace("[mappings.uint8]", "[mappings.unknown]"),
        BUILTIN_TOML.replace("length = 9", "length = 8"),
        BUILTIN_TOML.replace("max_identifier_bytes = 128", "max_identifier_bytes = 0"),
        BUILTIN_TOML.replace(
            "schema_version = 2",
            "schema_version = 2\ndatabase_prefix = \"app_\"",
        ),
    ] {
        assert_ne!(value, BUILTIN_TOML);
        assert!(TargetProfile::parse(&value).is_err());
    }
}
