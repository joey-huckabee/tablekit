//! A partial sink write must never be replayed by a later write or finish call.

use std::io::{self, Write};
use tablekit::{Batch, BatchWriter, Column, TableError, Value, Values};
use tablekit_csv::{CsvOptions, CsvWriter};

const HEADER: &[u8] = b"value\r\n";
const FAILURE: &str = "synthetic sink error after partial write";

struct FailOnce {
    bytes: Vec<u8>,
    remaining: usize,
    attempts: usize,
    flushes: usize,
    failed: bool,
}

impl Write for FailOnce {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.attempts += 1;
        if self.remaining == 0 && !self.failed {
            self.failed = true;
            return Err(io::Error::new(io::ErrorKind::BrokenPipe, FAILURE));
        }
        let count = if self.failed {
            bytes.len()
        } else {
            let count = bytes.len().min(self.remaining);
            self.remaining -= count;
            count
        };
        self.bytes.extend_from_slice(&bytes[..count]);
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flushes += 1;
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum Entry {
    Batch,
    Row,
    Cells,
}

fn write_entry<W: Write>(
    writer: &mut CsvWriter<W>,
    entry: Entry,
    batch: &Batch,
    text: &str,
) -> Result<(), TableError> {
    match entry {
        Entry::Batch => writer.write(batch),
        Entry::Row => writer.write_row(&[Value::Text(text)]),
        Entry::Cells => writer.write_row_with(|row| row.text(text)),
    }
}

#[test]
fn a_partial_sink_failure_rejects_all_later_writer_calls() {
    let text = "x".repeat(2 * 1024 * 1024);
    let batch = Batch::new(vec![Column::new(
        "value",
        Values::Text(vec![text.as_str()].into()),
    )])
    .unwrap();
    for entry in [Entry::Batch, Entry::Row, Entry::Cells] {
        let mut sink = FailOnce {
            bytes: Vec::new(),
            remaining: HEADER.len() + 5,
            attempts: 0,
            flushes: 0,
            failed: false,
        };
        let mut writer = CsvWriter::new(&mut sink, batch.schema(), CsvOptions::default()).unwrap();
        let error = write_entry(&mut writer, entry, &batch, &text).unwrap_err();
        assert!(matches!(error, TableError::Io(error)
            if error.kind() == io::ErrorKind::BrokenPipe && error.to_string() == FAILURE));

        let batch_result = writer.write_batch(&batch);
        let row_result = writer.write_row(&[Value::Text("extra")]);
        let mut called = false;
        let cell_result = writer.write_row_with(|row| {
            called = true;
            row.text("extra");
        });
        let finish_result = writer.finish().map(|(_, rows)| rows);
        for result in [
            batch_result,
            row_result,
            cell_result,
            finish_result.map(|_| ()),
        ] {
            assert!(matches!(result, Err(TableError::Format(_))));
        }
        assert!(!called);
        assert_eq!(sink.attempts, 3);
        assert_eq!(sink.flushes, 0);
        assert_eq!(sink.bytes, [HEADER, b"xxxxx"].concat());
    }
}

#[test]
fn successful_writer_entries_keep_the_same_bytes_across_buffer_flushes() {
    let text = "x".repeat(2 * 1024 * 1024);
    let batch = Batch::new(vec![Column::new(
        "value",
        Values::Text(vec![text.as_str()].into()),
    )])
    .unwrap();
    let expected = [HEADER, text.as_bytes(), b"\r\ntail\r\n"].concat();
    for entry in [Entry::Batch, Entry::Row, Entry::Cells] {
        let mut writer = CsvWriter::new(Vec::new(), batch.schema(), CsvOptions::default()).unwrap();
        write_entry(&mut writer, entry, &batch, &text).unwrap();
        writer.write_row(&[Value::Text("tail")]).unwrap();
        let (bytes, rows) = writer.finish().unwrap();
        assert_eq!(rows, 2);
        assert_eq!(bytes, expected);
    }
}

#[test]
fn finish_reports_the_first_sink_error_when_draining_pending_rows() {
    let table = Batch::new(vec![Column::new(
        "value",
        Values::Text(vec!["text"].into()),
    )])
    .unwrap();
    let mut sink = FailOnce {
        bytes: Vec::new(),
        remaining: HEADER.len() + 2,
        attempts: 0,
        flushes: 0,
        failed: false,
    };
    let mut writer = CsvWriter::new(&mut sink, table.schema(), CsvOptions::default()).unwrap();
    writer.write(&table).unwrap();
    assert!(matches!(writer.finish(), Err(TableError::Io(error))
        if error.kind() == io::ErrorKind::BrokenPipe && error.to_string() == FAILURE));
    assert_eq!(sink.attempts, 3);
    assert_eq!(sink.flushes, 0);
    assert_eq!(sink.bytes, [HEADER, b"te"].concat());
}
