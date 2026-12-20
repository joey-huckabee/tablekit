//! Writes invented boundary values for independent release readback and version comparisons.
use std::error::Error;
use std::path::PathBuf;

use tablekit::{Batch, Column, Values};
use tablekit_parquet::{ParquetOptions, ParquetWriter, write_file};

fn main() -> Result<(), Box<dyn Error>> {
    let dir = std::env::args_os().nth(1).map(PathBuf::from).ok_or(
        "usage: cargo run -p tablekit-parquet --example compatibility_fixture -- OUTPUT_DIRECTORY",
    )?;
    std::fs::create_dir_all(&dir)?;
    let batch = boundary_batch()?;
    tablekit_csv::write_file(
        &dir.join("table.csv"),
        &batch,
        &tablekit_csv::CsvOptions::default(),
    )?;
    let empty_dir = dir.join("empty-metadata");
    std::fs::create_dir_all(&empty_dir)?;
    for codec in ["none", "snappy", "gzip", "zstd"] {
        for dictionary in [false, true] {
            let options = ParquetOptions {
                compression: codec.parse()?,
                dictionary,
                data_page_bytes: 4096,
                write_batch_rows: 127,
            };
            write_file(
                &dir.join(format!("{codec}-{dictionary}.parquet")),
                &batch,
                &options,
            )?;
            write_empty_metadata(
                &empty_dir.join(format!("{codec}-{dictionary}.parquet")),
                &batch,
                &options,
            )?;
        }
    }
    Ok(())
}

fn write_empty_metadata(
    path: &std::path::Path,
    batch: &Batch,
    options: &ParquetOptions,
) -> Result<(), Box<dyn Error>> {
    let mut writer = ParquetWriter::new_with_metadata(
        std::fs::File::create(path)?,
        batch.schema(),
        options,
        Vec::new(),
    )?;
    writer.write(batch)?;
    let _ = writer.finish()?;
    Ok(())
}

fn boundary_batch() -> Result<Batch, tablekit::TableError> {
    let texts = ["", "plain", "comma,quote\"", "line\r\nbreak", "é中😀"];
    let rows = 4096;
    let present: Vec<_> = (0..rows).map(|r| r % 7 != 1).collect();
    macro_rules! column {
        ($name:literal, $kind:ident, $values:expr) => {
            Column::with_missing($name, Values::$kind($values), present.clone())?
        };
    }
    macro_rules! integers {
        ($ty:ty) => {
            (0..rows)
                .map(|r| [<$ty>::MIN, 0, <$ty>::MAX][r % 3])
                .collect()
        };
    }
    let f32s = [
        0.1_f32,
        -0.0,
        f32::MIN_POSITIVE,
        f32::from_bits(1),
        f32::MAX,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ];
    let f64s = [
        0.1_f64,
        -0.0,
        f64::MIN_POSITIVE,
        f64::from_bits(1),
        f64::MAX,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    Batch::new(vec![
        column!("flag", Bool, (0..rows).map(|r| r % 2 == 0).collect()),
        column!("i8", I8, integers!(i8)),
        column!("i16", I16, integers!(i16)),
        column!("i32", I32, integers!(i32)),
        column!("i64", I64, integers!(i64)),
        column!("u8", U8, integers!(u8)),
        column!("u16", U16, integers!(u16)),
        column!("u32", U32, integers!(u32)),
        column!("u64", U64, integers!(u64)),
        column!(
            "f32",
            F32,
            (0..rows).map(|r| f32s[r % f32s.len()]).collect()
        ),
        column!(
            "f64",
            F64,
            (0..rows).map(|r| f64s[r % f64s.len()]).collect()
        ),
        column!(
            "record_time",
            F64,
            (0..rows).map(|r| [0.0, 0.5, 1e-5, 1e16][r % 4]).collect()
        ),
        column!(
            "text",
            Text,
            (0..rows)
                .map(|r| texts[r % texts.len()])
                .collect::<Vec<_>>()
                .into()
        ),
    ])
}
