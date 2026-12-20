//! A source's own cancellation error must not publish a partial file.

use tablekit::{Batch, Column, Field, Source, TableError, Values};
use tablekit_parquet::{ParquetOptions, write_source_file};

#[derive(Debug)]
enum SourceError {
    Cancelled(u64),
    Table(TableError),
}

impl From<TableError> for SourceError {
    fn from(error: TableError) -> Self {
        Self::Table(error)
    }
}

struct CancelledSource {
    batch: Option<Batch>,
    calls: usize,
}

impl Source for CancelledSource {
    type Error = SourceError;

    fn schema(&self) -> Vec<Field> {
        sample().schema()
    }

    fn next_batch(&mut self) -> Result<Option<Batch>, Self::Error> {
        self.calls += 1;
        match self.batch.take() {
            Some(batch) => Ok(Some(batch)),
            None => Err(SourceError::Cancelled(73)),
        }
    }
}

fn sample() -> Batch {
    Batch::new(vec![Column::new("value", Values::I32(vec![1, 2, 3]))]).unwrap()
}

#[test]
fn source_cancellation_preserves_target_and_removes_temporary_file() {
    let dir = std::env::temp_dir().join(format!(
        "tablekit-parquet-source-cancellation-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("out.parquet");

    for existing in [false, true] {
        for after_batch in [false, true] {
            if existing {
                std::fs::write(&path, b"previous complete output").unwrap();
            }
            let mut source = CancelledSource {
                batch: after_batch.then(sample),
                calls: 0,
            };
            let error =
                write_source_file(&path, &mut source, &ParquetOptions::default()).unwrap_err();
            match error {
                SourceError::Cancelled(73) => {}
                SourceError::Table(error) => panic!("writer error replaced cancellation: {error}"),
                SourceError::Cancelled(other) => panic!("cancellation payload changed: {other}"),
            }
            assert_eq!(source.calls, if after_batch { 2 } else { 1 });
            if existing {
                assert_eq!(std::fs::read(&path).unwrap(), b"previous complete output");
                std::fs::remove_file(&path).unwrap();
            } else {
                assert!(!path.exists());
            }
            assert!(std::fs::read_dir(&dir).unwrap().next().is_none());
        }
    }
    std::fs::remove_dir(&dir).unwrap();
}
