//! Invented float/filter boundary fixture; one batch per explicitly separated row group.
use std::error::Error;
use std::fs::File;
use std::path::PathBuf;

use tablekit::{Batch, Column, Values};
use tablekit_parquet::{ParquetOptions, ParquetWriter};

fn main() -> Result<(), Box<dyn Error>> {
    let dir = std::env::args_os().nth(1).map(PathBuf::from).ok_or(
        "usage: cargo run -p tablekit-parquet --example reader_filter_fixture -- OUTPUT_DIRECTORY",
    )?;
    std::fs::create_dir_all(&dir)?;
    let doubles = [
        f64::NEG_INFINITY,
        -f64::MAX,
        -f64::MIN_POSITIVE,
        -f64::from_bits(1),
        -0.0,
        0.0,
        0.0,
        f64::NAN,
        f64::from_bits(1),
        f64::MIN_POSITIVE,
        1.0,
        f64::MAX,
        f64::INFINITY,
        0.0,
        f64::NAN,
        2.0,
        -4.0,
        -3.0,
        -2.0,
        -1.0,
        3.0,
        4.0,
        0.0,
        f64::NAN,
    ];
    let singles = [
        f32::NEG_INFINITY,
        -f32::MAX,
        -f32::MIN_POSITIVE,
        -f32::from_bits(1),
        -0.0,
        0.0,
        0.0,
        f32::NAN,
        f32::from_bits(1),
        f32::MIN_POSITIVE,
        1.0,
        f32::MAX,
        f32::INFINITY,
        0.0,
        f32::NAN,
        2.0,
        -4.0,
        -3.0,
        -2.0,
        -1.0,
        3.0,
        4.0,
        0.0,
        f32::NAN,
    ];
    let batches: Vec<_> = (0..3)
        .map(|group| {
            let start = group * 8;
            let present: Vec<_> = (start..start + 8)
                .map(|r| ![6, 13, 22].contains(&r))
                .collect();
            Batch::new(vec![
                Column::new(
                    "row_id",
                    Values::I32((0_i32..24).skip(start).take(8).collect()),
                ),
                Column::with_missing(
                    "f32",
                    Values::F32(singles[start..start + 8].to_vec()),
                    present.clone(),
                )?,
                Column::with_missing(
                    "f64",
                    Values::F64(doubles[start..start + 8].to_vec()),
                    present,
                )?,
            ])
        })
        .collect::<Result<_, _>>()?;
    for codec in ["none", "snappy"] {
        for dictionary in [false, true] {
            let options = ParquetOptions {
                compression: codec.parse()?,
                dictionary,
                ..ParquetOptions::default()
            };
            let path = dir.join(format!("{codec}-{dictionary}.parquet"));
            let mut writer =
                ParquetWriter::new(File::create(path)?, batches[0].schema(), &options)?;
            for batch in &batches {
                writer.write(batch)?;
            }
            writer.finish()?;
        }
    }
    Ok(())
}
