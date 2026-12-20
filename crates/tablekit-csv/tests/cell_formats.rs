//! Cell formats and the row writer. Every way in -- a whole batch, `CsvFormat::row`,
//! `RowWriter` and `CsvWriter::write_row_with` -- writes, byte for byte, what pandas wrote
//! after Python formatted the same values (`testdata/expected/csv/make.py`,
//! `table-formats.csv`), and the row writer writes what `CsvFormat::row` writes for any
//! values of every type.

#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    reason = "random bits are cut to every width on purpose, to cover each type's whole range"
)]

use std::path::Path;

use tablekit::{Batch, Column, DataType, Field, TableError, Value, Values};
use tablekit_csv::{
    CellFormat, CsvFormat, CsvOptions, CsvWriter, RowWriter, UnguardedRowWriter, write_to,
};

fn expected() -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/expected/csv/table-formats.csv"),
    )
    .unwrap()
}

/// `None` marks a missing value, as in `make.py`.
fn present<T: Copy + Default>(v: &[Option<T>]) -> (Vec<T>, Vec<bool>) {
    (
        v.iter().map(|x| x.unwrap_or_default()).collect(),
        v.iter().map(Option::is_some).collect(),
    )
}

const WORD: [Option<u16>; 10] = [
    Some(0x0400),
    Some(0),
    Some(0xFFFF),
    Some(0x2F),
    None,
    Some(1),
    Some(0xABCD),
    Some(0x10),
    Some(0x8000),
    Some(0x7FFF),
];
const BYTE: [Option<u8>; 10] = [
    Some(255),
    Some(0),
    Some(10),
    Some(1),
    Some(128),
    None,
    Some(15),
    Some(16),
    Some(254),
    Some(3),
];
const ADDR: [Option<u32>; 10] = [
    Some(0xDEAD_BEEF),
    Some(1),
    Some(0),
    Some(0xABC),
    Some(0xFFFF_FFFF),
    Some(0x10000),
    Some(7),
    None,
    Some(0x8000_0000),
    Some(2),
];
const BIG: [Option<u64>; 10] = [
    Some(u64::MAX),
    Some(0),
    Some(0x1234),
    Some(1 << 40),
    Some(0xFFFF),
    Some(0x10000),
    None,
    Some(5),
    Some(0x00AB_CDEF),
    Some(1),
];
const DELTA: [f64; 10] = [
    0.0,
    1.5e-05,
    123.456_789,
    -0.0,
    1.000_000_5,
    5e-07,
    -1e-09,
    1e20,
    f64::NAN,
    f64::INFINITY,
];
const LEVEL: [f32; 10] = [0.1, 1e-4, 3.4e38, -2.5, 0.0, 1.5, 7.0, 1e-3, 2.0, 0.5];
const N: [i32; 10] = [1, -2, 3, -4, 5, -6, 7, -8, 9, -10];

fn options() -> CsvOptions {
    CsvOptions {
        cell_formats: vec![
            ("word".into(), CellFormat::HexUpper(4)),
            ("byte".into(), CellFormat::HexUpper(2)),
            ("addr".into(), CellFormat::HexUpper(8)),
            ("big".into(), CellFormat::HexLower(4)),
            ("delta".into(), CellFormat::Fixed(6)),
            ("level".into(), CellFormat::Fixed(3)),
        ],
        ..CsvOptions::default()
    }
}

fn batch() -> Batch {
    let (word, word_p) = present(&WORD);
    let (byte, byte_p) = present(&BYTE);
    let (addr, addr_p) = present(&ADDR);
    let (big, big_p) = present(&BIG);
    Batch::new(vec![
        Column::with_missing("word", Values::U16(word), word_p).unwrap(),
        Column::with_missing("byte", Values::U8(byte), byte_p).unwrap(),
        Column::with_missing("addr", Values::U32(addr), addr_p).unwrap(),
        Column::with_missing("big", Values::U64(big), big_p).unwrap(),
        Column::new("delta", Values::F64(DELTA.to_vec())),
        Column::new("level", Values::F32(LEVEL.to_vec())),
        Column::new("n", Values::I32(N.to_vec())),
    ])
    .unwrap()
}

fn row_values(i: usize) -> Vec<Value<'static>> {
    fn or_missing<T>(v: Option<T>, f: impl Fn(T) -> Value<'static>) -> Value<'static> {
        v.map_or(Value::Missing, f)
    }
    vec![
        or_missing(WORD[i], Value::U16),
        or_missing(BYTE[i], Value::U8),
        or_missing(ADDR[i], Value::U32),
        or_missing(BIG[i], Value::U64),
        Value::F64(DELTA[i]),
        Value::F32(LEVEL[i]),
        Value::I32(N[i]),
    ]
}

fn write_cells(r: &mut UnguardedRowWriter<'_, '_>, i: usize) {
    match WORD[i] {
        Some(v) => r.hex::<4>(v),
        None => r.missing(),
    }
    match BYTE[i] {
        Some(v) => r.hex::<2>(v),
        None => r.missing(),
    }
    match ADDR[i] {
        Some(v) => r.hex::<8>(v),
        None => r.missing(),
    }
    match BIG[i] {
        Some(v) => r.hex_lower::<4>(v),
        None => r.missing(),
    }
    r.fixed::<6>(DELTA[i]);
    r.fixed_f32::<3>(LEVEL[i]);
    r.i32(N[i]);
}

#[test]
fn a_batch_writes_what_python_formats() {
    let mut out = Vec::new();
    write_to(&mut out, &batch(), &options()).unwrap();
    assert_eq!(out, expected());
}

#[test]
fn row_writes_what_python_formats() {
    let b = batch();
    let mut format = CsvFormat::new(b.schema(), options()).unwrap();
    let mut out = Vec::new();
    format.start(&mut out);
    for i in 0..10 {
        format.row(&mut out, &row_values(i)).unwrap();
    }
    assert_eq!(out, expected());
}

#[test]
fn the_row_writer_writes_what_python_formats() {
    let format = CsvFormat::new(batch().schema(), options()).unwrap();
    let mut out = Vec::new();
    format.start(&mut out);
    for i in 0..10 {
        let mut r = format.begin_row(&mut out);
        write_cells(&mut r, i);
        r.finish().unwrap();
    }
    assert_eq!(out, expected());
}

#[test]
fn csv_writer_rows_write_what_python_formats() {
    let mut w = CsvWriter::new(Vec::new(), batch().schema(), options()).unwrap();
    for i in 0..10 {
        w.write_row_with(|r| write_cells(r, i)).unwrap();
    }
    let (out, rows) = w.finish().unwrap();
    assert_eq!(rows, 10);
    assert_eq!(out, expected());
}

/// A small deterministic generator: the same values on every run.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[usize::try_from(self.next() % from.len() as u64).unwrap()]
    }
}

/// Floats that exercise every branch: whole units, ties, negatives, both zeros, huge, tiny,
/// subnormal, not finite, and arbitrary bits.
fn float(rng: &mut Rng) -> f64 {
    let special = [
        0.0,
        -0.0,
        0.5,
        -0.5,
        1.5,
        2.5,
        0.125,
        1e-6,
        1.5e-5,
        5e-7,
        1.000_000_5,
        123.456_789,
        -123.456_789,
        1e15,
        9_007_199_254.740_993,
        1e20,
        -1e300,
        5e-324,
        f64::MIN_POSITIVE,
        f64::MAX,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    match rng.next() % 4 {
        0 => rng.pick(&special),
        // Whole microseconds, as an interval measured in them is.
        1 => (rng.next() % 10_000_000_000) as f64 / 1e6,
        2 => f64::from_bits(rng.next()),
        _ => (rng.next() % 2_000_000) as f64 / 1e3 - 1000.0,
    }
}

const TEXTS: [&str; 7] = [
    "",
    "plain",
    "a, b",
    "say \"hi\"",
    "two\nlines",
    "cr\r",
    "\u{e9}t\u{e9}",
];

/// The columns of the random-row test: every type, then every format.
fn every_column() -> Vec<Field> {
    let field = |name: &str, data_type| Field {
        name: name.into(),
        data_type,
    };
    vec![
        field("flag", DataType::Bool),
        field("i8", DataType::I8),
        field("i16", DataType::I16),
        field("i32", DataType::I32),
        field("i64", DataType::I64),
        field("u8", DataType::U8),
        field("u16", DataType::U16),
        field("u32", DataType::U32),
        field("u64", DataType::U64),
        field("f32", DataType::F32),
        field("f64", DataType::F64),
        field("text", DataType::Text),
        field("hex16", DataType::U16),
        field("hex64", DataType::U64),
        field("hex8", DataType::U8),
        field("hex32", DataType::U32),
        field("fix6", DataType::F64),
        field("fix0", DataType::F64),
        field("fix17", DataType::F64),
        field("fix2f32", DataType::F32),
        field("built", DataType::Text),
    ]
}

/// One random row for [`every_column`], about one cell in eight missing.
fn random_row(rng: &mut Rng) -> Vec<Value<'static>> {
    let bits = rng.next();
    let wide = rng.next();
    let mut values = vec![
        Value::Bool(bits & 1 == 1),
        Value::I8(bits as i8),
        Value::I16((bits >> 8) as i16),
        Value::I32((bits >> 16) as i32),
        Value::I64(wide as i64),
        Value::U8(bits as u8),
        Value::U16((bits >> 8) as u16),
        Value::U32((bits >> 16) as u32),
        Value::U64(wide),
        Value::F32(float(rng) as f32),
        Value::F64(float(rng)),
        Value::Text(rng.pick(&TEXTS)),
        Value::U16((bits >> 24) as u16),
        Value::U64(wide.rotate_left(17)),
        Value::U8((bits >> 40) as u8),
        Value::U32((bits >> 32) as u32),
        Value::F64(float(rng)),
        Value::F64(float(rng)),
        Value::F64(float(rng)),
        Value::F32(float(rng) as f32),
        Value::Text(rng.pick(&TEXTS)),
    ];
    let missing = rng.next();
    for (col, value) in values.iter_mut().enumerate() {
        if (missing >> (col * 3)).trailing_zeros() >= 3 {
            *value = Value::Missing;
        }
    }
    values
}

/// Writes `values` (a [`random_row`]) through the row writer's method for each column.
fn write_by_cell(cells: &mut UnguardedRowWriter<'_, '_>, values: &[Value<'_>]) {
    for (col, &value) in values.iter().enumerate() {
        match (col, value) {
            (_, Value::Missing) => cells.missing(),
            (0, Value::Bool(v)) => cells.bool(v),
            (1, Value::I8(v)) => cells.i8(v),
            (2, Value::I16(v)) => cells.i16(v),
            (3, Value::I32(v)) => cells.i32(v),
            (4, Value::I64(v)) => cells.i64(v),
            (5, Value::U8(v)) => cells.u8(v),
            (6, Value::U16(v)) => cells.u16(v),
            (7, Value::U32(v)) => cells.u32(v),
            (8, Value::U64(v)) => cells.u64(v),
            (9, Value::F32(v)) => cells.f32(v),
            (10, Value::F64(v)) => cells.f64(v),
            (11, Value::Text(v)) => cells.text(v),
            (12, Value::U16(v)) => cells.hex::<4>(v),
            (13, Value::U64(v)) => cells.hex_lower::<16>(v),
            (14, Value::U8(v)) => cells.hex::<1>(v),
            (15, Value::U32(v)) => cells.hex_lower::<3>(v),
            (16, Value::F64(v)) => cells.fixed::<6>(v),
            (17, Value::F64(v)) => cells.fixed::<0>(v),
            (18, Value::F64(v)) => cells.fixed::<17>(v),
            (19, Value::F32(v)) => cells.fixed_f32::<2>(v),
            // Built in place, quoted afterwards if it needs it.
            (20, Value::Text(v)) => cells.text_with(|t| t.push_str(v)),
            other => panic!("unexpected {other:?}"),
        }
    }
}

/// Every column type, with and without a format, against `CsvFormat::row`: the same bytes
/// for 20,000 random rows, missing values included, with an empty and a non-empty `na_rep`.
#[test]
fn the_row_writer_writes_what_row_writes() {
    for na_rep in ["", "NA"] {
        let options = CsvOptions {
            na_rep: na_rep.into(),
            cell_formats: vec![
                ("hex16".into(), CellFormat::HexUpper(4)),
                ("hex64".into(), CellFormat::HexLower(16)),
                ("hex8".into(), CellFormat::HexUpper(1)),
                ("hex32".into(), CellFormat::HexLower(3)),
                ("fix6".into(), CellFormat::Fixed(6)),
                ("fix0".into(), CellFormat::Fixed(0)),
                ("fix17".into(), CellFormat::Fixed(17)),
                ("fix2f32".into(), CellFormat::Fixed(2)),
            ],
            ..CsvOptions::default()
        };
        let mut format = CsvFormat::new(every_column(), options).unwrap();
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        let (mut by_row, mut by_cell) = (Vec::new(), Vec::new());
        for _ in 0..20_000 {
            let values = random_row(&mut rng);
            format.row(&mut by_row, &values).unwrap();
            let mut cells = format.begin_row(&mut by_cell);
            write_by_cell(&mut cells, &values);
            cells.finish().unwrap();
            assert_eq!(by_cell.len(), by_row.len(), "row {values:?}");
        }
        assert_eq!(
            String::from_utf8_lossy(&by_cell),
            String::from_utf8_lossy(&by_row),
            "na_rep {na_rep:?}"
        );
    }
}

/// Every fixed value against Rust's own `{:.N}`, which is exact.
#[test]
fn fixed_matches_core_fmt() {
    let field = |name: &str| Field {
        name: name.into(),
        data_type: DataType::F64,
    };
    let options = CsvOptions {
        cell_formats: vec![
            ("d3".into(), CellFormat::Fixed(3)),
            ("d6".into(), CellFormat::Fixed(6)),
            ("d9".into(), CellFormat::Fixed(9)),
            ("d1".into(), CellFormat::Fixed(1)),
        ],
        ..CsvOptions::default()
    };
    let format = CsvFormat::new(
        vec![field("d3"), field("d6"), field("d9"), field("d1")],
        options,
    )
    .unwrap();
    let mut rng = Rng(42);
    for _ in 0..200_000 {
        let x = float(&mut rng);
        if !x.is_finite() {
            continue;
        }
        let mut out = Vec::new();
        let mut w = format.begin_row(&mut out);
        w.fixed::<3>(x);
        w.fixed::<6>(x);
        w.fixed::<9>(x);
        w.fixed::<1>(x);
        w.finish().unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            format!("{x:.3},{x:.6},{x:.9},{x:.1}\r\n"),
            "{x:e}"
        );
    }
}

#[test]
fn built_text_is_quoted_when_it_needs_to_be() {
    let schema = vec![Field {
        name: "t".into(),
        data_type: DataType::Text,
    }];
    let format = CsvFormat::new(schema, CsvOptions::default()).unwrap();
    let built = |build: &dyn Fn(&mut tablekit_csv::TextBuilder<'_>)| {
        let mut out = Vec::new();
        let mut w = format.begin_row(&mut out);
        w.text_with(|t| build(t));
        w.finish().unwrap();
        String::from_utf8(out).unwrap()
    };
    assert_eq!(
        built(&|t| {
            t.digits(7, 3);
            t.push(b':');
            t.digits(123_456, 2);
        }),
        "007:123456\r\n"
    );
    assert_eq!(
        built(&|t| {
            t.digits(1, 0);
            t.push(b',');
            t.digits(2, 1);
        }),
        "\"1,2\"\r\n"
    );
    assert_eq!(
        built(&|t| {
            t.push(b'"');
        }),
        "\"\"\"\"\r\n"
    );
    assert_eq!(
        built(&|t| {
            t.push(b'\n');
        }),
        "\"\n\"\r\n"
    );
    assert_eq!(
        built(&|t| {
            t.push(0xE9);
        }),
        "\u{FFFD}\r\n"
    );
    assert_eq!(
        built(&|t| {
            t.digits(u64::MAX, 0);
        }),
        "18446744073709551615\r\n"
    );
    // Every branch of digits(): a number that fits its width, one wider than it, zero, a
    // width of zero, a width beyond any u64's digits, and every power of ten's edges.
    assert_eq!(built(&|t| t.digits(0, 0)), "0\r\n");
    assert_eq!(built(&|t| t.digits(0, 3)), "000\r\n");
    assert_eq!(built(&|t| t.digits(192, 1)), "192\r\n");
    assert_eq!(built(&|t| t.digits(5, 22)), format!("{:022}\r\n", 5));
    assert_eq!(
        built(&|t| t.digits(u64::MAX, 20)),
        "18446744073709551615\r\n"
    );
    assert_eq!(
        built(&|t| t.digits(u64::MAX, 25)),
        format!("{:025}\r\n", u64::MAX)
    );
    let mut n = 1_u64;
    for _ in 0..19 {
        for v in [n - 1, n, n + 1] {
            for width in [0, 1, 2, 6, 19, 20] {
                assert_eq!(
                    built(&|t| t.digits(v, width)),
                    format!("{v:0width$}\r\n"),
                    "{v} {width}"
                );
            }
        }
        n *= 10;
    }
}

#[test]
fn text_with_is_quoted_like_text() {
    let schema = vec![Field {
        name: "t".into(),
        data_type: DataType::Text,
    }];
    let format = CsvFormat::new(schema, CsvOptions::default()).unwrap();
    for s in ["plain", "a, b", "say \"hi\"", "two\nlines", "", "\"", ","] {
        let (mut a, mut b) = (Vec::new(), Vec::new());
        let mut w = format.begin_row(&mut a);
        w.text(s);
        w.finish().unwrap();
        let mut w = format.begin_row(&mut b);
        w.text_with(|t| t.push_str(s));
        w.finish().unwrap();
        assert_eq!(a, b, "{s:?}");
    }
}

fn formats_error(cell_formats: Vec<(String, CellFormat)>) -> String {
    let schema = vec![
        Field {
            name: "w".into(),
            data_type: DataType::U16,
        },
        Field {
            name: "x".into(),
            data_type: DataType::F64,
        },
        Field {
            name: "s".into(),
            data_type: DataType::I32,
        },
    ];
    let options = CsvOptions {
        cell_formats,
        ..CsvOptions::default()
    };
    match CsvFormat::new(schema, options) {
        Err(TableError::Format(message)) => message,
        other => panic!("expected a Format error, got {other:?}"),
    }
}

#[test]
fn unsuitable_cell_formats_are_refused() {
    let f = |name: &str, format| vec![(name.to_string(), format)];
    assert!(formats_error(f("nope", CellFormat::HexUpper(4))).contains("no such column"));
    assert!(
        formats_error(vec![
            ("w".into(), CellFormat::HexUpper(4)),
            ("w".into(), CellFormat::HexUpper(2)),
        ])
        .contains("twice")
    );
    for (name, format) in [
        ("x", CellFormat::HexUpper(4)), // a float
        ("s", CellFormat::HexLower(4)), // a signed integer
        ("w", CellFormat::Fixed(6)),    // an integer
        ("w", CellFormat::HexUpper(0)),
        ("w", CellFormat::HexUpper(17)),
        ("x", CellFormat::Fixed(18)),
    ] {
        assert!(
            formats_error(f(name, format)).contains("does not suit"),
            "{name} {format:?}"
        );
    }
}

fn two_columns() -> CsvFormat {
    let schema = vec![
        Field {
            name: "w".into(),
            data_type: DataType::U16,
        },
        Field {
            name: "t".into(),
            data_type: DataType::Text,
        },
    ];
    let options = CsvOptions {
        cell_formats: vec![("w".into(), CellFormat::HexUpper(4))],
        ..CsvOptions::default()
    };
    CsvFormat::new(schema, options).unwrap()
}

#[test]
fn a_row_with_the_wrong_number_of_cells_is_refused_and_taken_back() {
    let format = two_columns();
    let mut out = b"kept\r\n".to_vec();
    let mut w = format.begin_row(&mut out);
    w.hex::<4>(1_u16);
    assert!(matches!(
        w.finish(),
        Err(TableError::RowLength {
            expected: 2,
            found: 1
        })
    ));
    let mut w = format.begin_row(&mut out);
    w.hex::<4>(1_u16);
    w.text("a");
    w.text("b");
    assert!(matches!(
        w.finish(),
        Err(TableError::RowLength {
            expected: 2,
            found: 3
        })
    ));
    assert_eq!(out, b"kept\r\n");
}

/// Debug builds check each cell's method against its column, and refuse the row naming it;
/// release builds do not (`RowWriter`'s documentation).
#[test]
fn debug_builds_refuse_a_cell_that_does_not_suit_its_column() {
    let format = two_columns();
    let mut out = Vec::new();
    for (case, cells) in [
        (
            "decimal for a hex column",
            (|w: &mut RowWriter<'_, '_>| w.u16(1)) as fn(&mut RowWriter<'_, '_>),
        ),
        ("other hex width", |w| w.hex::<2>(1_u16)),
        ("other hex case", |w| w.hex_lower::<4>(1_u16)),
        ("other type", |w| w.hex::<4>(1_u32)),
    ] {
        let mut w = format.begin_row(&mut out);
        cells(&mut w);
        w.text("a");
        let result = w.finish();
        if cfg!(debug_assertions) {
            match result {
                Err(TableError::ValueType { column, .. }) => assert_eq!(column, "w", "{case}"),
                other => panic!("{case}: expected ValueType, got {other:?}"),
            }
            assert!(out.is_empty(), "{case}: the row is taken back");
        } else {
            assert!(result.is_ok(), "{case}");
            out.clear();
        }
    }
}

#[test]
fn duplicate_default_formats_are_refused() {
    for second in [CellFormat::Default, CellFormat::HexUpper(4)] {
        assert!(
            formats_error(vec![
                ("w".into(), CellFormat::Default),
                ("w".into(), second)
            ])
            .contains("twice")
        );
    }
}

#[test]
fn unfinished_rows_roll_back_including_unwinding() {
    let format = two_columns();
    let mut out = b"kept\r\n".to_vec();
    {
        let mut row = format.begin_row(&mut out);
        row.hex::<4>(1_u16);
    }
    assert_eq!(out, b"kept\r\n");
    {
        let mut row = format.begin_row(&mut out);
        row.hex::<4>(2_u16);
        row.text("complete but not committed");
    }
    assert_eq!(out, b"kept\r\n");
    let cancelled = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut row = format.begin_row(&mut out);
        row.hex::<4>(3_u16);
        row.text_with(|text| {
            text.push_str("partial,\"é");
            panic!("synthetic cancellation");
        });
    }));
    assert!(cancelled.is_err());
    assert_eq!(out, b"kept\r\n");
    let mut row = format.begin_row(&mut out);
    row.hex::<4>(4_u16);
    row.text("ok");
    row.finish().unwrap();
    assert_eq!(out, b"kept\r\n0004,ok\r\n");
}

#[test]
fn writer_reuses_buffer_after_errors_and_cancellation() {
    let mut writer = CsvWriter::new(
        Vec::new(),
        two_columns().schema().to_vec(),
        CsvOptions {
            cell_formats: vec![("w".into(), CellFormat::HexUpper(4))],
            ..CsvOptions::default()
        },
    )
    .unwrap();
    assert!(writer.write_row_with(|row| row.hex::<4>(1_u16)).is_err());
    let cancelled = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = writer.write_row_with(|row| {
            row.hex::<4>(2_u16);
            row.text_with(|text| {
                text.push_str("half,");
                panic!("synthetic cancellation");
            });
        });
    }));
    assert!(cancelled.is_err());
    writer
        .write_row_with(|row| {
            row.hex::<4>(3_u16);
            row.text("ok");
        })
        .unwrap();
    let (out, rows) = writer.finish().unwrap();
    assert_eq!(rows, 1);
    assert_eq!(out, b"w,t\r\n0003,ok\r\n");
}

#[test]
fn quoted_text_reuses_capacity_and_preserves_previous_bytes() {
    let format = CsvFormat::new(
        vec![Field {
            name: "text".into(),
            data_type: DataType::Text,
        }],
        CsvOptions::default(),
    )
    .unwrap();
    let mut out = Vec::with_capacity(4096);
    let pointer = out.as_ptr();
    let capacity = out.capacity();
    for _ in 0..2000 {
        out.clear();
        out.extend_from_slice(b"prefix\r\n");
        let mut row = format.begin_row(&mut out);
        row.text_with(|text| {
            text.push_str("é,\"quoted\"\r\n");
            text.push(b'"');
            text.digits(u64::MAX, 21);
        });
        row.finish().unwrap();
        assert_eq!(
            out,
            "prefix\r\n\"é,\"\"quoted\"\"\r\n\"\"018446744073709551615\"\r\n".as_bytes()
        );
        assert_eq!(out.as_ptr(), pointer);
        assert_eq!(out.capacity(), capacity);
    }
}

fn fixed_precision_boundary<const D: u8>() {
    let mut format = CsvFormat::new(
        vec![
            Field {
                name: "x".into(),
                data_type: DataType::F64,
            },
            Field {
                name: "y".into(),
                data_type: DataType::F32,
            },
        ],
        CsvOptions {
            cell_formats: vec![
                ("x".into(), CellFormat::Fixed(D)),
                ("y".into(), CellFormat::Fixed(D)),
            ],
            ..CsvOptions::default()
        },
    )
    .unwrap();
    let mut rng = Rng(739);
    for x in [
        0.0,
        -0.0,
        0.5,
        1.5,
        2.5,
        0.125,
        -0.125,
        f64::MIN_POSITIVE,
        f64::from_bits(1),
        f64::MAX,
        9_007_199_254.740_991,
    ]
    .into_iter()
    .chain(
        (0..1000)
            .map(|_| f64::from_bits(rng.next()))
            .filter(|x| x.is_finite()),
    ) {
        let y = x as f32;
        let expected = format!("{x:.d$},{:.d$}\r\n", f64::from(y), d = usize::from(D));
        let mut out = Vec::new();
        format
            .row(&mut out, &[Value::F64(x), Value::F32(y)])
            .unwrap();
        assert_eq!(out, expected.as_bytes(), "dynamic precision {D}, {x:e}");
        out.clear();
        let mut row = format.begin_row(&mut out);
        row.fixed::<D>(x);
        row.fixed_f32::<D>(y);
        row.finish().unwrap();
        assert_eq!(out, expected.as_bytes(), "const precision {D}, {x:e}");
    }
}

#[test]
fn every_supported_fixed_precision_matches_binary_value_formatting() {
    fixed_precision_boundary::<0>();
    fixed_precision_boundary::<1>();
    fixed_precision_boundary::<2>();
    fixed_precision_boundary::<3>();
    fixed_precision_boundary::<4>();
    fixed_precision_boundary::<5>();
    fixed_precision_boundary::<6>();
    fixed_precision_boundary::<7>();
    fixed_precision_boundary::<8>();
    fixed_precision_boundary::<9>();
    fixed_precision_boundary::<10>();
    fixed_precision_boundary::<11>();
    fixed_precision_boundary::<12>();
    fixed_precision_boundary::<13>();
    fixed_precision_boundary::<14>();
    fixed_precision_boundary::<15>();
    fixed_precision_boundary::<16>();
    fixed_precision_boundary::<17>();
}

fn hex_width_boundary<const W: u8>() {
    let mut format = CsvFormat::new(
        vec![
            Field {
                name: "upper".into(),
                data_type: DataType::U64,
            },
            Field {
                name: "lower".into(),
                data_type: DataType::U64,
            },
        ],
        CsvOptions {
            cell_formats: vec![
                ("upper".into(), CellFormat::HexUpper(W)),
                ("lower".into(), CellFormat::HexLower(W)),
            ],
            ..CsvOptions::default()
        },
    )
    .unwrap();
    for value in [0, 1, 15, 16, 255, 256, u64::from(u16::MAX), u64::MAX] {
        let expected = format!(
            "{value:0width$X},{value:0width$x}\r\n",
            width = usize::from(W)
        );
        let mut out = Vec::new();
        format
            .row(&mut out, &[Value::U64(value), Value::U64(value)])
            .unwrap();
        assert_eq!(out, expected.as_bytes());
        out.clear();
        let mut row = format.begin_row(&mut out);
        row.hex::<W>(value);
        row.hex_lower::<W>(value);
        row.finish().unwrap();
        assert_eq!(out, expected.as_bytes());
    }
}

#[test]
fn every_supported_hex_width_is_minimum_not_truncation() {
    hex_width_boundary::<1>();
    hex_width_boundary::<2>();
    hex_width_boundary::<3>();
    hex_width_boundary::<4>();
    hex_width_boundary::<5>();
    hex_width_boundary::<6>();
    hex_width_boundary::<7>();
    hex_width_boundary::<8>();
    hex_width_boundary::<9>();
    hex_width_boundary::<10>();
    hex_width_boundary::<11>();
    hex_width_boundary::<12>();
    hex_width_boundary::<13>();
    hex_width_boundary::<14>();
    hex_width_boundary::<15>();
    hex_width_boundary::<16>();
}

#[test]
fn file_and_source_writers_honour_formats_byte_for_byte() {
    struct Once {
        fields: Vec<Field>,
        batch: Option<Batch>,
    }
    impl tablekit::Source for Once {
        type Error = TableError;
        fn schema(&self) -> Vec<Field> {
            self.fields.clone()
        }
        fn next_batch(&mut self) -> Result<Option<Batch>, TableError> {
            Ok(self.batch.take())
        }
    }
    let source = || {
        let batch = batch();
        Once {
            fields: batch.schema(),
            batch: Some(batch),
        }
    };
    let mut out = Vec::new();
    assert_eq!(
        tablekit_csv::write_source(&mut out, &mut source(), &options()).unwrap(),
        10
    );
    assert_eq!(out, expected());
    let dir = std::env::temp_dir().join(format!("tablekit-formats-paths-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, stream) in [("batch.csv", false), ("source.csv", true)] {
        let path = dir.join(name);
        let count = if stream {
            tablekit_csv::write_source_file(&path, &mut source(), &options())
        } else {
            tablekit_csv::write_file(&path, &batch(), &options())
        };
        assert_eq!(count.unwrap(), 10);
        assert_eq!(std::fs::read(&path).unwrap(), expected());
        std::fs::remove_file(path).unwrap();
        assert!(std::fs::read_dir(&dir).unwrap().next().is_none());
    }
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn dynamic_rows_are_checked_even_when_fast_row_methods_are_not() {
    let mut format = two_columns();
    let mut out = b"kept\r\n".to_vec();
    assert!(matches!(
        format.row(&mut out, &[Value::U32(1), Value::Text("ok")]),
        Err(TableError::ValueType { .. })
    ));
    assert_eq!(out, b"kept\r\n");
    if !cfg!(debug_assertions) {
        let mut row = format.begin_row(&mut out);
        row.u32(47); // Deliberately violates U16/HexUpper(4), as documented for the fast API.
        row.text("ok");
        row.finish().unwrap();
        assert_eq!(out, b"kept\r\n47,ok\r\n");
    }
}

#[test]
fn boolean_fixed_copy_handles_empty_and_warm_buffers_without_scratch_bytes() {
    let mut format = CsvFormat::new(
        vec![Field {
            name: "flag".into(),
            data_type: DataType::Bool,
        }],
        CsvOptions::default(),
    )
    .unwrap();
    for capacity in [0, 4, 5, 64] {
        let mut out = Vec::with_capacity(capacity);
        for flag in [true, false, true, false] {
            out.clear();
            format.row(&mut out, &[Value::Bool(flag)]).unwrap();
            assert_eq!(
                out,
                if flag {
                    b"True\r\n".as_slice()
                } else {
                    b"False\r\n".as_slice()
                }
            );
            out.clear();
            let mut row = format.begin_row(&mut out);
            row.bool(flag);
            row.finish().unwrap();
            assert_eq!(
                out,
                if flag {
                    b"True\r\n".as_slice()
                } else {
                    b"False\r\n".as_slice()
                }
            );
        }
        let pointer = out.as_ptr();
        let warm = out.capacity();
        for i in 0..1000 {
            out.clear();
            let mut row = format.begin_row(&mut out);
            row.bool(i % 2 == 0);
            row.finish().unwrap();
            assert!(!out.contains(&0));
            assert_eq!(out.capacity(), warm);
            assert_eq!(out.as_ptr(), pointer);
        }
    }
    let mut out = Vec::new();
    tablekit_csv::write_to(
        &mut out,
        &Batch::new(vec![Column::new("flag", Values::Bool(Vec::new()))]).unwrap(),
        &CsvOptions::default(),
    )
    .unwrap();
    assert_eq!(out, b"flag\r\n");
}

/// Text of every length from 0 to 40 -- the short copy's every branch and the long path --
/// through `text` and `text_with`'s `push_str`, against `CsvFormat::row`.
#[test]
fn text_of_every_length_matches_row() {
    let schema = vec![
        Field {
            name: "a".into(),
            data_type: DataType::Text,
        },
        Field {
            name: "b".into(),
            data_type: DataType::Text,
        },
    ];
    let mut format = CsvFormat::new(schema, CsvOptions::default()).unwrap();
    let alphabet = "abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGHIJ";
    for len in 0..=40 {
        for s in [&alphabet[..len], &alphabet[alphabet.len() - len..]] {
            let (mut by_row, mut by_cell) = (Vec::new(), Vec::new());
            format
                .row(&mut by_row, &[Value::Text(s), Value::Text(s)])
                .unwrap();
            let mut cells = format.begin_row(&mut by_cell);
            cells.text(s);
            cells.text_with(|t| t.push_str(s));
            cells.finish().unwrap();
            assert_eq!(by_cell, by_row, "length {len}: {s:?}");
        }
    }
}

// ---- The unguarded row writer (CsvFormat::begin_row_unguarded) ----------------------

/// The unguarded writer writes, for finished rows, exactly what the guarded one writes: the
/// Python-formatted fixture.
#[test]
fn unguarded_rows_write_what_python_formats() {
    let format = CsvFormat::new(batch().schema(), options()).unwrap();
    let mut out = Vec::new();
    format.start(&mut out);
    for i in 0..10 {
        let mut r = format.begin_row_unguarded(&mut out);
        write_cells(&mut r, i);
        r.finish().unwrap();
    }
    assert_eq!(
        String::from_utf8_lossy(&out),
        String::from_utf8_lossy(&expected())
    );
}

/// Every type and format, 20,000 random rows, both `na_rep`s: the unguarded writer, the
/// guarded one and `CsvFormat::row` write the same bytes.
#[test]
fn unguarded_guarded_and_row_write_the_same_bytes() {
    for na_rep in ["", "NA"] {
        let options = CsvOptions {
            na_rep: na_rep.into(),
            cell_formats: vec![
                ("hex16".into(), CellFormat::HexUpper(4)),
                ("hex64".into(), CellFormat::HexLower(16)),
                ("hex8".into(), CellFormat::HexUpper(1)),
                ("hex32".into(), CellFormat::HexLower(3)),
                ("fix6".into(), CellFormat::Fixed(6)),
                ("fix0".into(), CellFormat::Fixed(0)),
                ("fix17".into(), CellFormat::Fixed(17)),
                ("fix2f32".into(), CellFormat::Fixed(2)),
            ],
            ..CsvOptions::default()
        };
        let mut format = CsvFormat::new(every_column(), options).unwrap();
        let mut rng = Rng(0x5851_F42D_4C95_7F2D);
        let (mut by_row, mut guarded, mut unguarded) = (Vec::new(), Vec::new(), Vec::new());
        for _ in 0..20_000 {
            let values = random_row(&mut rng);
            format.row(&mut by_row, &values).unwrap();
            let mut cells = format.begin_row(&mut guarded);
            write_by_cell(&mut cells, &values);
            cells.finish().unwrap();
            let mut cells = format.begin_row_unguarded(&mut unguarded);
            write_by_cell(&mut cells, &values);
            cells.finish().unwrap();
        }
        assert_eq!(guarded, by_row, "guarded, na_rep {na_rep:?}");
        assert_eq!(unguarded, by_row, "unguarded, na_rep {na_rep:?}");
    }
}

/// What the unguarded writer documents: an unfinished row -- dropped, or abandoned by a
/// panic -- leaves its cells, separators included and no line ending; truncating to the
/// length before the row undoes it; a refused row is still taken back.
#[test]
fn unguarded_unfinished_rows_leave_their_cells() {
    let format = two_columns();
    let mut out = b"kept\r\n".to_vec();

    let before = out.len();
    {
        let mut row = format.begin_row_unguarded(&mut out);
        row.hex::<4>(1_u16);
    }
    assert_eq!(out, b"kept\r\n0001,");
    out.truncate(before);

    let cancelled = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut row = format.begin_row_unguarded(&mut out);
        row.hex::<4>(2_u16);
        row.text_with(|text| {
            text.push_str("half");
            panic!("synthetic cancellation");
        });
    }));
    assert!(cancelled.is_err());
    assert_eq!(
        out, b"kept\r\n0002,half",
        "the cells written before the panic stay"
    );
    out.truncate(before);

    // Refused rows are taken back by the unguarded writer too.
    let mut row = format.begin_row_unguarded(&mut out);
    row.hex::<4>(3_u16);
    assert!(matches!(row.finish(), Err(TableError::RowLength { .. })));
    let mut row = format.begin_row_unguarded(&mut out);
    row.hex::<4>(3_u16);
    row.text("a");
    row.text("b");
    assert!(matches!(row.finish(), Err(TableError::RowLength { .. })));
    assert_eq!(out, b"kept\r\n");

    let mut row = format.begin_row_unguarded(&mut out);
    row.hex::<4>(4_u16);
    row.text("ok");
    row.finish().unwrap();
    assert_eq!(out, b"kept\r\n0004,ok\r\n");
}

/// The guarded writer keeps its 0.7.0 behaviour when used through the shared methods: the
/// same sequence as above leaves nothing behind.
#[test]
fn guarded_rows_still_roll_back_what_unguarded_rows_leave() {
    let format = two_columns();
    let mut out = b"kept\r\n".to_vec();
    {
        let mut row = format.begin_row(&mut out);
        row.hex::<4>(1_u16);
    }
    let cancelled = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut row = format.begin_row(&mut out);
        row.hex::<4>(2_u16);
        row.text_with(|text| {
            text.push_str("half");
            panic!("synthetic cancellation");
        });
    }));
    assert!(cancelled.is_err());
    assert_eq!(out, b"kept\r\n");
}

/// A debug build refuses a cell that does not suit its column in the unguarded writer too,
/// and takes the row back.
#[test]
fn debug_builds_check_unguarded_cells() {
    let format = two_columns();
    let mut out = Vec::new();
    let mut row = format.begin_row_unguarded(&mut out);
    row.u16(1);
    row.text("a");
    let result = row.finish();
    if cfg!(debug_assertions) {
        assert!(
            matches!(result, Err(TableError::ValueType { .. })),
            "{result:?}"
        );
        assert_eq!(out, b"");
    } else {
        assert!(result.is_ok());
    }
}
