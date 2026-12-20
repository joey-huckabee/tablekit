//! Invented UTC-microsecond and ordered-metadata files for independent reader qualification.
use std::error::Error;
use std::fs::File;
use std::path::PathBuf;

use tablekit::{Batch, Column, Values};
use tablekit_parquet::{ParquetOptions, ParquetWriter, write_file};

fn main() -> Result<(), Box<dyn Error>> {
    let dir = std::env::args_os().nth(1).map(PathBuf::from).ok_or(
        "usage: cargo run -p tablekit-parquet --example timestamp_metadata_fixture -- OUTPUT_DIRECTORY",
    )?;
    std::fs::create_dir_all(&dir)?;
    let batch = Batch::new(vec![Column::with_missing(
        "time",
        Values::TimestampMicrosUtc(vec![
            0,
            0,
            1,
            -1,
            -86_400_000_000,
            253_402_300_799_999_999,
            i64::MIN,
            i64::MAX,
        ]),
        vec![false, true, true, true, true, true, true, true],
    )?])?;
    write_file(
        &dir.join("timestamp.parquet"),
        &batch,
        &ParquetOptions::default(),
    )?;
    let metadata = [
        ("", ""),
        ("source", "synthetic"),
        ("同", "é"),
        ("duplicate", "first"),
        ("duplicate", "last"),
        ("time_anchor", ""),
    ]
    .into_iter()
    .map(|(k, v)| (k.into(), v.into()))
    .collect();
    let mut writer = ParquetWriter::new_with_metadata(
        File::create(dir.join("timestamp-metadata.parquet"))?,
        batch.schema(),
        &ParquetOptions::default(),
        metadata,
    )?;
    writer.write(&batch)?;
    let _ = writer.finish()?;
    Ok(())
}
