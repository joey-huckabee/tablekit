"""Check invented timestamp fixtures with an independently installed PyArrow.

Use integer casts, never Python datetime conversion, so the full i64 domain is checked.
Exact duplicate/order footer semantics are qualified by the Rust native-reader tests:
PyArrow's dictionary metadata interface cannot represent those semantics.
"""
import argparse
import hashlib
import json
from pathlib import Path

if not __debug__:
    raise SystemExit("Timestamp validation requires assertions; do not run Python with -O or -OO")

import pyarrow as pa
import pyarrow.parquet as pq


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("report", type=Path)
    args = parser.parse_args()
    expected = [None, 0, 1, -1, -86_400_000_000, 253_402_300_799_999_999,
                -(2**63), 2**63 - 1]
    records = []
    for name in ("timestamp.parquet", "timestamp-metadata.parquet"):
        path = args.directory / name
        record = {"name": name, "sha256": hashlib.sha256(path.read_bytes()).hexdigest()}
        try:
            file = pq.ParquetFile(path)
            assert file.schema.column(0).physical_type == "INT64"
            assert file.schema_arrow.field("time").type == pa.timestamp("us", tz="UTC")
            actual = file.read()["time"].cast(pa.int64()).to_pylist()
            assert actual == expected, actual
            assert file.metadata.created_by == "tablekit 0.9.0"
            metadata = file.metadata.metadata
            if name == "timestamp.parquet":
                assert metadata is None, metadata
            else:
                assert metadata[b""] == b"" and metadata[b"time_anchor"] == b""
                assert metadata["同".encode()] == "é".encode()
                assert metadata[b"source"] == b"synthetic"
            record.update(status="pass", integer_micros=actual,
                          logical_type=str(file.schema.column(0).logical_type))
        except Exception as error:
            record.update(status="fail", error=repr(error))
        records.append(record)
    report = {"pyarrow": pa.__version__, "files": records,
              "passed": all(r["status"] == "pass" for r in records)}
    args.report.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report))
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
