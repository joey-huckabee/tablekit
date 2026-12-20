//! Timestamp schemas are refused before sink writes or temporary-file creation.
use tablekit::{Batch, Column, DataType, Field, Source, TableError, Value, Values};
use tablekit_csv::{
    CsvFormat, CsvOptions, CsvWriter, write_file, write_source, write_source_file, write_to,
};

fn schema() -> Vec<Field> {
    vec![Field {
        name: "time".into(),
        data_type: DataType::TimestampMicrosUtc,
    }]
}
fn refused<T>(result: Result<T, TableError>) {
    assert!(matches!(result, Err(TableError::Format(text)) if text.contains("TimestampMicrosUtc")));
}
struct TimestampSource;
impl Source for TimestampSource {
    type Error = TableError;
    fn schema(&self) -> Vec<Field> {
        schema()
    }
    fn next_batch(&mut self) -> Result<Option<Batch>, Self::Error> {
        panic!("a refused schema must never read a batch")
    }
}

#[test]
fn all_csv_entry_points_refuse_timestamps_without_output() {
    let batch = Batch::new(vec![Column::new(
        "time",
        Values::TimestampMicrosUtc(vec![0]),
    )])
    .unwrap();
    let options = CsvOptions::default();
    refused(CsvFormat::new(schema(), options.clone()));
    let mut out = b"prefix".to_vec();
    refused(CsvWriter::new(&mut out, schema(), options.clone()));
    refused(write_to(&mut out, &batch, &options));
    refused(write_source(&mut out, &mut TimestampSource, &options));
    assert_eq!(out, b"prefix");
    let dir = std::env::temp_dir().join(format!(
        "tablekit-csv-timestamp-refusal-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("out.csv");
    let tmp = tablekit::temporary_path(&path);
    std::fs::write(&path, b"existing target").unwrap();
    std::fs::write(&tmp, b"existing temporary sentinel").unwrap();
    refused(write_file(&path, &batch, &options));
    refused(write_source_file(&path, &mut TimestampSource, &options));
    assert_eq!(std::fs::read(&path).unwrap(), b"existing target");
    assert_eq!(std::fs::read(&tmp).unwrap(), b"existing temporary sentinel");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
    std::fs::remove_file(path).unwrap();
    std::fs::remove_file(tmp).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn row_value_does_not_reinterpret_timestamp_as_integer() {
    let mut format = CsvFormat::new(
        vec![Field {
            name: "n".into(),
            data_type: DataType::I64,
        }],
        CsvOptions::default(),
    )
    .unwrap();
    let mut out = b"prefix".to_vec();
    assert!(matches!(
        format.row(&mut out, &[Value::TimestampMicrosUtc(0)]),
        Err(TableError::ValueType { .. })
    ));
    assert_eq!(out, b"prefix");
}
