//! Caller-controlled boundaries follow the estimator without losing rows.
use std::fs::File;
use std::num::NonZeroUsize;
use tablekit::{Batch, Column, Value, Values};
use tablekit_parquet::{ParquetOptions, ParquetWriter, Profile, RowDecision, RowGroupSizer};

fn batch(first: usize, texts: &[Option<&str>]) -> Batch {
    Batch::new(vec![
        Column::new(
            "reading",
            Values::I32(
                (first..first + texts.len())
                    .map(|n| i32::try_from(n).unwrap())
                    .collect(),
            ),
        ),
        Column::with_missing(
            "equipment",
            Values::Text(
                texts
                    .iter()
                    .map(|text| text.unwrap_or("ignored placeholder"))
                    .collect(),
            ),
            texts.iter().map(Option::is_some).collect(),
        )
        .unwrap(),
    ])
    .unwrap()
}

#[test]
fn streamed_estimates_match_batch_totals_and_preserve_order() {
    use parquet::file::reader::{FileReader, SerializedFileReader};
    let long = "abc".repeat(40);
    let texts = [Some("é"), None, Some(""), Some(long.as_str()), Some("x")];
    let input = batch(0, &texts);
    for id in ["cloudera-impala-hive-v1", "iceberg-lakehouse-v1"] {
        let profile = Profile::lookup(id).unwrap();
        let mut sizer = RowGroupSizer::new(
            &input.schema(),
            profile,
            NonZeroUsize::new(22).unwrap(),
            None,
        )
        .unwrap();
        let mut group_starts = vec![0];
        let mut start = 0;
        for i in 0..input.rows() {
            let row = [input.columns()[0].value(i), input.columns()[1].value(i)];
            let mut decision = sizer.consider(&row).unwrap();
            if decision == RowDecision::FlushBefore {
                assert_eq!(
                    sizer.estimated_bytes(),
                    sizer
                        .estimate_batch(&batch(start, &texts[start..i]))
                        .unwrap()
                );
                group_starts.push(i);
                sizer.reset();
                start = i;
                decision = sizer.consider(&row).unwrap();
            }
            if i == 3 {
                assert_eq!(decision, RowDecision::OversizedSingleRow);
            } else {
                assert_eq!(decision, RowDecision::Accepted);
            }
        }
        assert_eq!(sizer.rows(), 1);
        assert_eq!(group_starts, [0, 2, 3, 4]);

        group_starts.push(texts.len());
        let path = std::env::temp_dir().join(format!(
            "tablekit-sizing-{id}-{}.parquet",
            std::process::id()
        ));
        let mut writer = ParquetWriter::new_with_target(
            File::create(&path).unwrap(),
            input.schema(),
            &ParquetOptions::default(),
            profile,
            tablekit_parquet::ParquetProfileOptions::default(),
        )
        .unwrap();
        for range in group_starts.windows(2) {
            writer
                .write(&batch(range[0], &texts[range[0]..range[1]]))
                .unwrap();
        }
        assert_eq!(writer.finish().unwrap().1, 5);
        let output = SerializedFileReader::new(File::open(&path).unwrap()).unwrap();
        let group_sizes: Vec<_> = output
            .metadata()
            .row_groups()
            .iter()
            .map(parquet::file::metadata::RowGroupMetaData::num_rows)
            .collect();
        assert_eq!(group_sizes, [2, 1, 1, 1]);
        let readings: Vec<_> = output
            .get_row_iter(None)
            .unwrap()
            .map(|record| {
                use parquet::record::RowAccessor;
                record.unwrap().get_int(0).unwrap()
            })
            .collect();
        assert_eq!(readings, [0, 1, 2, 3, 4]);
        drop(output);
        std::fs::remove_file(path).unwrap();
    }
}

#[test]
fn limits_validate_rows_without_changing_the_accepted_group() {
    let input = batch(0, &[None, Some("é")]);
    let target = NonZeroUsize::new(100).unwrap();
    let mut sizer = RowGroupSizer::new(
        &input.schema(),
        Profile::builtin(),
        target,
        NonZeroUsize::new(2),
    )
    .unwrap();
    assert_eq!(sizer.estimate_batch(&batch(0, &[])).unwrap(), 0);
    assert_eq!(
        sizer.consider(&[Value::I32(0), Value::Missing]).unwrap(),
        RowDecision::Accepted
    );
    assert!(sizer.consider(&[Value::U32(0), Value::Missing]).is_err());
    assert!(sizer.consider(&[Value::I32(0)]).is_err());
    assert_eq!((sizer.rows(), sizer.estimated_bytes()), (1, 8));
    assert_eq!(
        sizer.consider(&[Value::I32(1), Value::Text("é")]).unwrap(),
        RowDecision::Accepted
    );
    assert_eq!(sizer.estimate_batch(&input).unwrap(), 22);
    assert_eq!(
        sizer.consider(&[Value::I32(2), Value::Text("")]).unwrap(),
        RowDecision::FlushBefore
    );
    assert_eq!((sizer.rows(), sizer.estimated_bytes()), (2, 22));
    sizer.reset();
    assert_eq!((sizer.rows(), sizer.estimated_bytes()), (0, 0));
}

#[test]
fn every_physical_width_has_the_same_batch_and_row_estimate() {
    let input = Batch::new(vec![
        Column::new("b", Values::Bool(vec![true])),
        Column::new("i8", Values::I8(vec![i8::MIN])),
        Column::new("i16", Values::I16(vec![i16::MIN])),
        Column::new("i32", Values::I32(vec![i32::MIN])),
        Column::new("i64", Values::I64(vec![i64::MIN])),
        Column::new("u8", Values::U8(vec![u8::MAX])),
        Column::new("u16", Values::U16(vec![u16::MAX])),
        Column::new("u32", Values::U32(vec![u32::MAX])),
        Column::new("u64", Values::U64(vec![u64::MAX])),
        Column::new("f32", Values::F32(vec![f32::NAN])),
        Column::new("f64", Values::F64(vec![f64::INFINITY])),
        Column::new("text", Values::Text(vec!["é中😀"].into())),
        Column::new("time", Values::TimestampMicrosUtc(vec![i64::MIN])),
    ])
    .unwrap();
    let row = input
        .columns()
        .iter()
        .map(|c| c.value(0))
        .collect::<Vec<_>>();
    let bytes = 2 * 13 + 1 + 6 * 4 + 4 * 8 + 9 + 4 + "é中😀".len();
    for profile in [
        Profile::builtin(),
        Profile::lookup("iceberg-lakehouse-v1").unwrap(),
    ] {
        let mut sizer = RowGroupSizer::new(
            &input.schema(),
            profile,
            NonZeroUsize::new(bytes).unwrap(),
            None,
        )
        .unwrap();
        assert_eq!(sizer.estimate_batch(&input).unwrap(), bytes);
        assert_eq!(sizer.consider(&row).unwrap(), RowDecision::Accepted);
        assert_eq!(sizer.estimated_bytes(), bytes);
    }
}
