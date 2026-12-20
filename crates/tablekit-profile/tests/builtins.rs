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

#[test]
fn iceberg_names_and_identifier_rules_are_dialect_specific() {
    use std::num::NonZeroUsize;
    use tablekit_profile::{
        FieldIdPolicy, ICEBERG_MAX_FIELD_ID, ParquetLogicalType, ParquetPhysicalType,
    };

    let profile = Profile::lookup("iceberg-lakehouse-v1").unwrap();
    assert_eq!(profile.dialect().id(), "trino-iceberg");
    assert_eq!(
        profile.field_id_policy(),
        FieldIdPolicy::Sequential {
            max: ICEBERG_MAX_FIELD_ID
        }
    );
    let rules = profile.identifier_rules();
    assert_eq!(rules.max_bytes(None), None);
    let limit = NonZeroUsize::new(3);
    assert_eq!(rules.normalize_generated("AbC", limit).unwrap(), "abc");
    assert_eq!(rules.collision_key("ABC"), rules.collision_key("abc"));
    assert!(rules.normalize_generated("ABCD", limit).is_err());
    assert!(rules.normalize_generated("_abc", None).is_err());
    for (source, sql, physical, logical) in [
        (
            DataType::U8,
            "INTEGER",
            ParquetPhysicalType::Int32,
            ParquetLogicalType::None,
        ),
        (
            DataType::U16,
            "INTEGER",
            ParquetPhysicalType::Int32,
            ParquetLogicalType::None,
        ),
        (
            DataType::U32,
            "BIGINT",
            ParquetPhysicalType::Int64,
            ParquetLogicalType::None,
        ),
        (
            DataType::F32,
            "REAL",
            ParquetPhysicalType::Float,
            ParquetLogicalType::None,
        ),
        (
            DataType::Text,
            "VARCHAR",
            ParquetPhysicalType::ByteArray,
            ParquetLogicalType::String,
        ),
        (
            DataType::TimestampMicrosUtc,
            "TIMESTAMP(6) WITH TIME ZONE",
            ParquetPhysicalType::Int64,
            ParquetLogicalType::TimestampMicrosUtc,
        ),
    ] {
        let mapping = profile.mapping(source).unwrap();
        assert_eq!(mapping.sql_type(), sql);
        assert_eq!(mapping.parquet().physical(), physical);
        assert_eq!(mapping.parquet().logical(), logical);
    }
}
