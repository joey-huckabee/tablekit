//! Atomic publication uses an independently owned sibling for each write.

use std::fs;
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use tablekit::{TableError, temporary_path, write_atomically};

struct TestDir(PathBuf);

impl TestDir {
    fn new(case: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("tablekit-atomic-{}-{case}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn assert_contents(&self, files: &[&Path]) {
        let mut actual = fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect::<Vec<_>>();
        let mut expected = files
            .iter()
            .map(|file| file.to_path_buf())
            .collect::<Vec<_>>();
        actual.sort();
        expected.sort();
        assert_eq!(actual, expected);
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn overlapping_writes_publish_whole_files_in_completion_order() {
    let dir = TestDir::new("overlap");
    let target = dir.0.join("output");
    write_atomically::<_, TableError>(&target, |outer| {
        outer.write_all(b"AAAA")?;
        outer.flush()?;
        write_atomically::<_, TableError>(&target, |inner| {
            inner.write_all(b"BBBBBBBB")?;
            Ok(())
        })?;
        assert_eq!(fs::read(&target)?, b"BBBBBBBB");
        outer.write_all(b"AAAA")?;
        Ok(())
    })
    .unwrap();
    assert_eq!(fs::read(&target).unwrap(), b"AAAAAAAA");
    dir.assert_contents(&[&target]);
}

#[test]
fn failed_write_preserves_the_target_and_an_unrelated_legacy_temp_file() {
    let dir = TestDir::new("failure");
    let target = dir.0.join("output");
    let unrelated = temporary_path(&target);
    fs::write(&target, b"previous").unwrap();
    fs::write(&unrelated, b"unrelated").unwrap();

    let error = write_atomically(&target, |out| {
        out.write_all(b"partial")?;
        out.flush()?;
        Err::<(), _>(TableError::NoColumns)
    })
    .unwrap_err();
    assert!(matches!(error, TableError::NoColumns));
    assert_eq!(fs::read(&target).unwrap(), b"previous");
    assert_eq!(fs::read(&unrelated).unwrap(), b"unrelated");
    dir.assert_contents(&[&target, &unrelated]);
}

#[test]
fn unwinding_cleans_up_after_a_competing_writer_publishes() {
    let dir = TestDir::new("unwind");
    let target = dir.0.join("output");
    fs::write(&target, b"previous").unwrap();
    let result = catch_unwind(AssertUnwindSafe(|| {
        write_atomically::<(), TableError>(&target, |outer| {
            outer.write_all(b"partial")?;
            outer.flush()?;
            write_atomically::<_, TableError>(&target, |inner| {
                inner.write_all(b"complete")?;
                Ok(())
            })?;
            outer.write_all(b"more partial output")?;
            outer.flush()?;
            panic!("callback unwound");
        })
    }));
    assert!(result.is_err());
    assert_eq!(fs::read(&target).unwrap(), b"complete");
    dir.assert_contents(&[&target]);
}

#[test]
fn unwinding_removes_the_owned_stage_and_preserves_the_target() {
    let dir = TestDir::new("single-unwind");
    let target = dir.0.join("output");
    fs::write(&target, b"previous").unwrap();
    let result = catch_unwind(AssertUnwindSafe(|| {
        write_atomically::<(), TableError>(&target, |out| {
            out.write_all(b"partial")?;
            out.flush()?;
            panic!("callback unwound");
        })
    }));
    assert!(result.is_err());
    assert_eq!(fs::read(&target).unwrap(), b"previous");
    dir.assert_contents(&[&target]);
}
