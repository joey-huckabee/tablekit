//! Native readback and field ID validation for the Iceberg profile.
use parquet::basic::{LogicalType, TimeUnit, Type};
use parquet::column::reader::ColumnReader;
use parquet::file::reader::{FileReader, SerializedFileReader};
use std::fs::File;
use tablekit::{Batch, Column, Values};
use tablekit_parquet::{ParquetOptions, ParquetProfileOptions, ParquetWriter, Profile};

fn fixture() -> Batch {
    Batch::new(vec![
        Column::new("ok", Values::Bool(vec![true, false, true])),
        Column::new("i8", Values::I8(vec![i8::MIN, 0, i8::MAX])),
        Column::new("i16", Values::I16(vec![i16::MIN, 0, i16::MAX])),
        Column::new("i32", Values::I32(vec![i32::MIN, 0, i32::MAX])),
        Column::new("i64", Values::I64(vec![i64::MIN, 0, i64::MAX])),
        Column::new("u8", Values::U8(vec![0, 1, u8::MAX])),
        Column::new("u16", Values::U16(vec![0, 1, u16::MAX])),
        Column::with_missing(
            "u32",
            Values::U32(vec![0, 1, u32::MAX]),
            vec![true, false, true],
        )
        .unwrap(),
        Column::new("u64", Values::U64(vec![0, 1, u64::MAX])),
        Column::new("f32", Values::F32(vec![0.5, 1.5, -2.])),
        Column::new("f64", Values::F64(vec![0.5, 1.5, -2.])),
        Column::with_missing(
            "label",
            Values::Text(vec!["", "ignored", "é中😀"].into()),
            vec![true, false, true],
        )
        .unwrap(),
        Column::with_missing(
            "time",
            Values::TimestampMicrosUtc(vec![i64::MIN, 0, i64::MAX]),
            vec![true, false, true],
        )
        .unwrap(),
    ])
    .unwrap()
}

fn export(path: &std::path::Path, ids: Option<&[i32]>) {
    let options = ids.map_or_else(ParquetProfileOptions::default, |ids| {
        ParquetProfileOptions::default().with_field_ids(ids)
    });
    assert_eq!(
        tablekit_parquet::write_file_with_target(
            path,
            &fixture(),
            &ParquetOptions::default(),
            Profile::lookup("iceberg-lakehouse-v1").unwrap(),
            options,
        )
        .unwrap(),
        3
    );
}

#[test]
fn iceberg_schema_and_values_use_default_or_explicit_ids() {
    let root = std::env::temp_dir().join(format!("tablekit-iceberg-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let expected_types = [
        Type::BOOLEAN,
        Type::INT32,
        Type::INT32,
        Type::INT32,
        Type::INT64,
        Type::INT32,
        Type::INT32,
        Type::INT64,
        Type::FIXED_LEN_BYTE_ARRAY,
        Type::FLOAT,
        Type::DOUBLE,
        Type::BYTE_ARRAY,
        Type::INT64,
    ];
    let explicit = [42, 1, 90, 7, 15, 29, 39, 11, 30, 13, 17, 28, 2_147_483_447];
    for ids in [None, Some(explicit.as_slice())] {
        let path = root.join(format!("ids-{}.parquet", ids.is_some()));
        export(&path, ids);
        let reader = SerializedFileReader::new(File::open(&path).unwrap()).unwrap();
        let columns = reader.metadata().file_metadata().schema_descr().columns();
        assert_eq!(columns.len(), expected_types.len());
        for (i, (column, expected)) in columns.iter().zip(expected_types).enumerate() {
            let basic = column.get_basic_info();
            assert!(basic.has_id());
            assert_eq!(
                basic.id(),
                ids.map_or_else(|| i32::try_from(i + 1).unwrap(), |ids| ids[i])
            );
            assert_eq!(column.physical_type(), expected);
            let logical = match i {
                8 => Some(LogicalType::decimal(0, 20)),
                11 => Some(LogicalType::String),
                12 => Some(LogicalType::timestamp(true, TimeUnit::MICROS)),
                _ => None,
            };
            assert_eq!(column.logical_type_ref(), logical.as_ref());
        }
        assert_eq!(columns[8].type_length(), 9);
        let group = reader.get_row_group(0).unwrap();
        for (index, expected) in [(7, [0, i64::from(u32::MAX)]), (12, [i64::MIN, i64::MAX])] {
            let ColumnReader::Int64ColumnReader(mut column) =
                group.get_column_reader(index).unwrap()
            else {
                panic!("expected INT64 at column {index}");
            };
            let (mut levels, mut values) = (Vec::new(), Vec::new());
            assert_eq!(
                column
                    .read_records(4, Some(&mut levels), None, &mut values)
                    .unwrap(),
                (3, 2, 3)
            );
            assert_eq!(levels, [1, 0, 1]);
            assert_eq!(values, expected);
        }
        if ids.is_none() {
            let mut schema = Vec::new();
            parquet::schema::printer::print_schema(
                &mut schema,
                reader.metadata().file_metadata().schema(),
            );
            assert_eq!(
                String::from_utf8(schema).unwrap(),
                include_str!("../../../testdata/expected/parquet/iceberg-schema.txt")
            );
        }
        drop(group);
        drop(reader);
        std::fs::remove_file(path).unwrap();
    }
    std::fs::remove_dir(root).unwrap();
}

#[test]
fn invalid_field_ids_fail_before_touching_the_sink() {
    let table = Batch::new(vec![
        Column::new("a", Values::U8(vec![0])),
        Column::new("b", Values::U16(vec![0])),
    ])
    .unwrap();
    let checks: [(&str, &[i32]); 9] = [
        ("iceberg-lakehouse-v1", &[]),
        ("iceberg-lakehouse-v1", &[1]),
        ("iceberg-lakehouse-v1", &[1, 2, 3]),
        ("iceberg-lakehouse-v1", &[1, 1]),
        ("iceberg-lakehouse-v1", &[0, 2]),
        ("iceberg-lakehouse-v1", &[-1, 2]),
        ("iceberg-lakehouse-v1", &[2_147_483_448, 2]),
        ("cloudera-impala-hive-v1", &[1, 2]),
        ("cloudera-impala-hive-v1", &[]),
    ];
    for (profile, ids) in checks {
        let mut out = b"prefix".to_vec();
        let target = Profile::lookup(profile).unwrap();
        let result = ParquetWriter::new_with_target(
            &mut out,
            table.schema(),
            &ParquetOptions::default(),
            target,
            ParquetProfileOptions::default().with_field_ids(ids),
        );
        assert!(result.is_err(), "{ids:?}");
        drop(result);
        assert_eq!(out, b"prefix");
    }
}
