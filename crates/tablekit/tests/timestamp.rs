//! UTC microseconds are a distinct transport type, with ordinary table validation.
use tablekit::{Batch, Column, DataType, Field, TableError, Value, Values};

#[test]
fn timestamp_values_keep_type_nulls_boundaries_and_schema() {
    let values = Values::TimestampMicrosUtc(vec![i64::MIN, 0, i64::MAX]);
    assert_eq!(values.len(), 3);
    assert!(!values.is_empty());
    assert_eq!(values.data_type(), DataType::TimestampMicrosUtc);
    assert_eq!(values.clone(), values);
    let column = Column::with_missing("time", values, vec![true, false, true]).unwrap();
    assert_eq!(column.value(0), Value::TimestampMicrosUtc(i64::MIN));
    assert_eq!(column.value(1), Value::Missing);
    assert_eq!(column.value(2), Value::TimestampMicrosUtc(i64::MAX));
    assert_eq!(column.value(3), Value::Missing);
    assert_eq!(
        Value::TimestampMicrosUtc(0).data_type(),
        Some(DataType::TimestampMicrosUtc)
    );
    assert_ne!(
        Value::TimestampMicrosUtc(0).data_type(),
        Value::I64(0).data_type()
    );
    let batch = Batch::new(vec![column]).unwrap();
    assert_eq!(batch.rows(), 3);
    assert_eq!(
        batch.schema(),
        vec![Field {
            name: "time".into(),
            data_type: DataType::TimestampMicrosUtc
        }]
    );
    assert!(Values::TimestampMicrosUtc(Vec::new()).is_empty());
}

#[test]
fn timestamp_columns_use_existing_length_validation() {
    assert!(Column::with_missing("time", Values::TimestampMicrosUtc(vec![0]), vec![]).is_err());
    assert!(matches!(
        Batch::new(vec![
            Column::new("time", Values::TimestampMicrosUtc(vec![0])),
            Column::new("id", Values::I32(vec![])),
        ]),
        Err(TableError::RowCount { .. })
    ));
}
