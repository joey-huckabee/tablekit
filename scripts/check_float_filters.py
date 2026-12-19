"""Bounded read/filter/statistics probe; requires a separately installed PyArrow.

No files are written by the checker except the requested JSON report. The producer's
literal rows and expected filter IDs are specified independently below. Candidate row
groups come from metadata selection, not physical I/O instrumentation or a timing test.
"""
import argparse
import hashlib
import json
import math
from pathlib import Path
import struct
import sys

import pyarrow as pa
import pyarrow.dataset as ds
import pyarrow.parquet as pq


# These arrays describe semantic rows, not Parquet writer implementation details.
F64 = [
    -math.inf, -float.fromhex("0x1.fffffffffffffp1023"), -2.0**-1022, -2.0**-1074,
    -0.0, 0.0, None, math.nan,
    2.0**-1074, 2.0**-1022, 1.0, float.fromhex("0x1.fffffffffffffp1023"),
    math.inf, None, math.nan, 2.0,
    -4.0, -3.0, -2.0, -1.0, 3.0, 4.0, None, math.nan,
]
F32 = [
    -math.inf, -float.fromhex("0x1.fffffep127"), -2.0**-126, -2.0**-149,
    -0.0, 0.0, None, math.nan,
    2.0**-149, 2.0**-126, 1.0, float.fromhex("0x1.fffffep127"),
    math.inf, None, math.nan, 2.0,
    -4.0, -3.0, -2.0, -1.0, 3.0, 4.0, None, math.nan,
]
EXPECTED_IDS = {
    "zero": [4, 5],
    "positive": [8, 9, 10, 11, 12, 15, 20, 21],
    "negative": [0, 1, 2, 3, 16, 17, 18, 19],
    "at_least_four": [11, 12, 21],
    "below_minus_one": [0, 1, 16, 17, 18],
    "positive_infinity": [12],
    "null": [6, 13, 22],
    "nan": [7, 14, 23],
}


def same_float(actual, expected):
    if expected is None:
        return actual is None
    if actual is None:
        return False
    if math.isnan(expected):
        return math.isnan(actual)
    return struct.pack("!d", actual) == struct.pack("!d", expected)


def predicates(name):
    field = ds.field(name)
    return {
        "zero": field == 0.0,
        "positive": field > 0.0,
        "negative": field < 0.0,
        "at_least_four": field >= 4.0,
        "below_minus_one": field < -1.0,
        "positive_infinity": field == math.inf,
        "null": field.is_null(),
        "nan": field.is_nan(),
    }


def candidates(fragment, expression):
    return sorted(group.id for piece in fragment.split_by_row_group(filter=expression)
                  for group in piece.row_groups)


def check_file(path):
    result = {"file": path.name, "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
              "checks": [], "statistics": []}
    errors = []
    try:
        file = pq.ParquetFile(path)
        table = file.read()
        assert table.column_names == ["row_id", "f32", "f64"]
        assert [field.type for field in table.schema] == [pa.int32(), pa.float32(), pa.float64()]
        assert table.num_rows == 24 and file.metadata.num_row_groups == 3
        assert table["row_id"].to_pylist() == list(range(24))
        for name, expected in [("f32", F32), ("f64", F64)]:
            actual = table[name].to_pylist()
            for row, (got, want) in enumerate(zip(actual, expected)):
                assert same_float(got, want), (name, row, got, want)
        result["full_read"] = "pass"
        for group in range(3):
            for column in range(3):
                stats = file.metadata.row_group(group).column(column).statistics
                result["statistics"].append({"group": group, "column": table.column_names[column],
                    "has_min_max": stats.has_min_max if stats is not None else None,
                    "min": repr(stats.min) if stats is not None else None,
                    "max": repr(stats.max) if stats is not None else None,
                    "null_count": stats.null_count if stats is not None else None})
        dataset = ds.dataset(path, format="parquet")
        fragment, = dataset.get_fragments()
        cases = [(name + ":" + case, expr, EXPECTED_IDS[case])
                 for name in ("f32", "f64") for case, expr in predicates(name).items()]
        cases.append(("row_id:at_least_16", ds.field("row_id") >= 16, list(range(16, 24))))
        for label, expression, expected in cases:
            record = {"case": label, "expected_ids": expected}
            try:
                selected = candidates(fragment, expression)
                ids = dataset.to_table(columns=["row_id"], filter=expression)["row_id"].to_pylist()
                record.update(candidate_groups=selected, actual_ids=ids)
                assert ids == expected, (label, ids, expected)
                # Every true row must survive candidate selection. Extra groups are valid.
                assert {row // 8 for row in expected}.issubset(selected), (label, selected)
                if label.startswith("row_id:"):
                    assert selected == [2], selected
                record["status"] = "pass"
            except Exception as error:
                record.update(status="fail", error=repr(error))
                errors.append(label + ": " + repr(error))
            result["checks"].append(record)
    except Exception as error:
        result.update(full_read="fail", error=repr(error))
        errors.append(repr(error))
    result["errors"] = errors
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("report", type=Path)
    args = parser.parse_args()
    expected = {f"{codec}-{dictionary}.parquet" for codec in ("none", "snappy")
                for dictionary in ("false", "true")}
    files = sorted(args.directory.glob("*.parquet"))
    if {path.name for path in files} != expected:
        parser.error("expected exactly the fixed four Parquet fixture files")
    report = {"pyarrow": pa.__version__, "python": sys.version, "files": [check_file(p) for p in files]}
    report["passed"] = not any(file["errors"] for file in report["files"])
    args.report.write_text(json.dumps(report, indent=2, allow_nan=False) + "\n", encoding="utf-8")
    print(json.dumps({"pyarrow": pa.__version__, "files": len(files),
                      "full_reads_passed": sum(f.get("full_read") == "pass" for f in report["files"]),
                      "filter_checks_passed": sum(c["status"] == "pass" for f in report["files"] for c in f["checks"]),
                      "passed": report["passed"]}))
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
