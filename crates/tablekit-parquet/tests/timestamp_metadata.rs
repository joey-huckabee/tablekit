//! Read timestamps as integer micros and inspect the footer without calendar conversion.
use parquet::basic::{LogicalType, TimeUnit, Type};
use parquet::column::reader::ColumnReader;
use parquet::file::reader::{FileReader, SerializedFileReader};
use std::fs::File;
use tablekit::{Batch, Column, DataType, Values};
use tablekit_parquet::{ParquetOptions, ParquetWriter, TargetProfile, write_file};

fn path(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("tablekit-090-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

#[test]
fn timestamp_round_trip_preserves_full_integer_domain_and_utc_micros_schema() {
    let micros = vec![
        0,
        0,
        1,
        -1,
        -86_400_000_000,
        253_402_300_799_999_999,
        i64::MIN,
        i64::MAX,
    ];
    let batch = Batch::new(vec![
        Column::with_missing(
            "time",
            Values::TimestampMicrosUtc(micros.clone()),
            vec![false, true, true, true, true, true, true, true],
        )
        .unwrap(),
    ])
    .unwrap();
    let file = path("timestamp.parquet");
    write_file(&file, &batch, &ParquetOptions::default()).unwrap();
    let reader = SerializedFileReader::new(File::open(&file).unwrap()).unwrap();
    assert_eq!(
        reader.metadata().file_metadata().created_by(),
        Some("tablekit 0.9.0")
    );
    let descriptor = reader.metadata().file_metadata().schema_descr().column(0);
    assert_eq!(descriptor.physical_type(), Type::INT64);
    assert_eq!(
        descriptor.logical_type_ref(),
        Some(&LogicalType::timestamp(true, TimeUnit::MICROS))
    );
    assert_eq!(
        TargetProfile::builtin()
            .unwrap()
            .mapping(DataType::TimestampMicrosUtc)
            .unwrap()
            .sql,
        "TIMESTAMP"
    );
    let mut schema = Vec::new();
    parquet::schema::printer::print_schema(&mut schema, reader.metadata().file_metadata().schema());
    assert_eq!(
        schema,
        include_bytes!("../../../testdata/expected/parquet/timestamp-micros-schema.txt")
    );
    let ColumnReader::Int64ColumnReader(mut column) = reader
        .get_row_group(0)
        .unwrap()
        .get_column_reader(0)
        .unwrap()
    else {
        panic!("timestamp must have an INT64 reader")
    };
    let (mut values, mut levels) = (Vec::new(), Vec::new());
    let (records, non_null, level_count) = column
        .read_records(100, Some(&mut levels), None, &mut values)
        .unwrap();
    assert_eq!((records, non_null, level_count), (8, 7, 8));
    assert_eq!(levels, [0, 1, 1, 1, 1, 1, 1, 1]);
    assert_eq!(values, micros[1..]);
    std::fs::remove_file(file).unwrap();
}

fn legacy_batch() -> Batch {
    Batch::new(vec![Column::new("n", Values::I64(vec![0, -1, i64::MAX]))]).unwrap()
}

#[test]
fn original_and_empty_metadata_constructors_preserve_exact_footer_bytes() {
    let batch = legacy_batch();
    let profile = TargetProfile::builtin().unwrap();
    #[cfg(feature = "custom-profile")]
    let legacy = legacy_profile();
    for codec in ["none", "snappy", "gzip", "zstd"] {
        for dictionary in [false, true] {
            let options = ParquetOptions {
                compression: codec.parse().unwrap(),
                dictionary,
                ..ParquetOptions::default()
            };
            let mut files = Vec::new();
            for variant in 0..if cfg!(feature = "custom-profile") {
                6
            } else {
                4
            } {
                let file = path(&format!("empty-{codec}-{dictionary}-{variant}.parquet"));
                let out = File::create(&file).unwrap();
                let mut writer = match variant {
                    0 => ParquetWriter::new(out, batch.schema(), &options),
                    1 => ParquetWriter::new_with_profile(out, batch.schema(), &options, profile),
                    2 => {
                        ParquetWriter::new_with_metadata(out, batch.schema(), &options, Vec::new())
                    }
                    3 => ParquetWriter::new_with_profile_and_metadata(
                        out,
                        batch.schema(),
                        &options,
                        profile,
                        Vec::new(),
                    ),
                    #[cfg(feature = "custom-profile")]
                    4 => ParquetWriter::new_with_profile(out, batch.schema(), &options, &legacy),
                    #[cfg(feature = "custom-profile")]
                    5 => ParquetWriter::new_with_profile_and_metadata(
                        out,
                        batch.schema(),
                        &options,
                        &legacy,
                        Vec::new(),
                    ),
                    _ => unreachable!(),
                }
                .unwrap();
                writer.write(&batch).unwrap();
                assert_eq!(writer.finish().unwrap().1, 3);
                let reader = SerializedFileReader::new(File::open(&file).unwrap()).unwrap();
                assert_eq!(reader.metadata().file_metadata().key_value_metadata(), None);
                assert_eq!(
                    reader.metadata().file_metadata().created_by(),
                    Some("tablekit 0.8.0")
                );
                files.push(file);
            }
            let bytes = std::fs::read(&files[0]).unwrap();
            for file in files {
                assert_eq!(std::fs::read(&file).unwrap(), bytes);
                std::fs::remove_file(file).unwrap();
            }
        }
    }
}

#[test]
fn metadata_preserves_every_string_pair_in_order_and_duplicates() {
    let metadata: Vec<(String, String)> = [
        ("", ""),
        (" same ", " é中\n"),
        ("duplicate", "first"),
        ("duplicate", ""),
        ("duplicate", "last"),
        ("nul\0key", "nul\0value"),
    ]
    .into_iter()
    .map(|(k, v)| (k.into(), v.into()))
    .collect();
    let batch = legacy_batch();
    for custom_profile in [false, true] {
        let file = path(&format!("metadata-{custom_profile}.parquet"));
        let out = File::create(&file).unwrap();
        let mut writer = if custom_profile {
            ParquetWriter::new_with_profile_and_metadata(
                out,
                batch.schema(),
                &ParquetOptions::default(),
                TargetProfile::builtin().unwrap(),
                metadata.clone(),
            )
        } else {
            ParquetWriter::new_with_metadata(
                out,
                batch.schema(),
                &ParquetOptions::default(),
                metadata.clone(),
            )
        }
        .unwrap();
        writer.write(&batch).unwrap();
        writer.write(&batch).unwrap();
        let _ = writer.finish().unwrap();
        let reader = SerializedFileReader::new(File::open(&file).unwrap()).unwrap();
        let actual = reader
            .metadata()
            .file_metadata()
            .key_value_metadata()
            .unwrap();
        let expected: Vec<_> = metadata
            .iter()
            .map(|(k, v)| (k.clone(), Some(v.clone())))
            .collect();
        assert_eq!(
            actual
                .iter()
                .map(|p| (p.key.clone(), p.value.clone()))
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(reader.metadata().num_row_groups(), 2);
        std::fs::remove_file(file).unwrap();
    }
}

#[test]
fn empty_and_all_null_timestamp_columns_remain_valid() {
    for rows in [0, 2] {
        let batch = Batch::new(vec![
            Column::with_missing(
                "time",
                Values::TimestampMicrosUtc(vec![i64::MAX; rows]),
                vec![false; rows],
            )
            .unwrap(),
        ])
        .unwrap();
        let file = path(&format!("null-timestamp-{rows}.parquet"));
        assert_eq!(
            write_file(&file, &batch, &ParquetOptions::default()).unwrap(),
            u64::try_from(rows).unwrap()
        );
        let reader = SerializedFileReader::new(File::open(&file).unwrap()).unwrap();
        assert_eq!(
            reader.metadata().file_metadata().num_rows(),
            i64::try_from(rows).unwrap()
        );
        let ColumnReader::Int64ColumnReader(mut column) = reader
            .get_row_group(0)
            .unwrap()
            .get_column_reader(0)
            .unwrap()
        else {
            panic!("INT64 required")
        };
        let (mut values, mut levels) = (Vec::new(), Vec::new());
        let (records, non_null, level_count) = column
            .read_records(100, Some(&mut levels), None, &mut values)
            .unwrap();
        assert_eq!((records, non_null, level_count), (rows, 0, rows));
        assert_eq!(levels, vec![0; rows]);
        assert_eq!(values, [] as [i64; 0]);
        std::fs::remove_file(file).unwrap();
    }
}

#[cfg(feature = "custom-profile")]
fn legacy_profile() -> TargetProfile {
    let block = "[mappings.timestamp_micros_utc]\nsql = \"TIMESTAMP\"\nphysical = \"INT64\"\nlogical = \"TIMESTAMP(MICROS,true)\"\n";
    let text = tablekit_parquet::DEFAULT_PARQUET_PROFILE.replace(block, "");
    assert_ne!(text, tablekit_parquet::DEFAULT_PARQUET_PROFILE);
    TargetProfile::parse(&text).unwrap()
}

#[cfg(feature = "custom-profile")]
#[test]
fn legacy_profile_refuses_timestamp_use_before_writing() {
    let profile = legacy_profile();
    let batch = Batch::new(vec![Column::new(
        "time",
        Values::TimestampMicrosUtc(vec![0]),
    )])
    .unwrap();
    let mut out = b"prefix".to_vec();
    let options = ParquetOptions::default();
    let Err(error) = ParquetWriter::new_with_profile_and_metadata(
        &mut out,
        batch.schema(),
        &options,
        &profile,
        vec![("source".into(), "opaque".into())],
    ) else {
        panic!("a missing timestamp mapping must not fall back")
    };
    assert!(
        matches!(error, tablekit::TableError::Format(ref text) if text.contains("timestamp_micros_utc"))
    );
    assert_eq!(out, b"prefix");
}
