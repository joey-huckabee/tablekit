//! Parallel column assembly preserves complete file bytes across the supported settings.
use std::num::NonZeroUsize;
use tablekit::{Batch, Column, Values};
use tablekit_parquet::{ParquetOptions, ParquetWriter};

fn batch(rows: usize, all_null: bool) -> Batch {
    Batch::new(vec![
        Column::new(
            "n",
            Values::I32((0..rows).map(|i| i32::try_from(i).unwrap()).collect()),
        ),
        Column::with_missing(
            "text",
            Values::Text(
                (0..rows)
                    .map(|i| ["", "é中😀", "some value"][i % 3])
                    .collect(),
            ),
            (0..rows).map(|i| !all_null && i % 3 != 1).collect(),
        )
        .unwrap(),
        Column::with_missing(
            "wide",
            Values::U64(vec![u64::MAX; rows]),
            (0..rows).map(|i| !all_null && i % 7 != 1).collect(),
        )
        .unwrap(),
        Column::new("time", Values::TimestampMicrosUtc(vec![i64::MIN; rows])),
    ])
    .unwrap()
}

#[test]
fn parallel_groups_match_the_serial_file() {
    let groups = [batch(0, false), batch(913, false), batch(133, true)];
    for codec in ["none", "snappy", "gzip", "zstd"] {
        for dictionary in [false, true] {
            let options = ParquetOptions {
                compression: codec.parse().unwrap(),
                dictionary,
                data_page_bytes: 256,
                write_batch_rows: 31,
            };
            let export = |workers| {
                let metadata = [("dup", "first"), ("", ""), ("dup", "last")]
                    .map(|(key, value)| (key.into(), value.into()))
                    .to_vec();
                let mut writer = ParquetWriter::new_with_metadata(
                    Vec::new(),
                    groups[0].schema(),
                    &options,
                    metadata,
                )
                .unwrap()
                .with_column_workers(NonZeroUsize::new(workers).unwrap());
                for group in &groups {
                    writer.write(group).unwrap();
                }
                writer.finish().unwrap()
            };
            let serial = export(1);
            for workers in [2, 4, 99] {
                assert_eq!(serial, export(workers), "{codec}, {dictionary}, {workers}");
            }
        }
    }
}
