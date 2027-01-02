#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Reading a small table written for the test.

use earth_table_parquet::{ByteRanges, Table, TableError, Value};
use parquet::data_type::{ByteArray, ByteArrayType, DoubleType, Int64Type};
use parquet::file::properties::WriterProperties;
use parquet::file::writer::SerializedFileWriter;
use parquet::schema::parser::parse_message_type;
use std::sync::Arc;

/// Bytes in memory as a source of ranges.
struct Memory(Vec<u8>);

impl ByteRanges for Memory {
    fn len(&self) -> u64 {
        self.0.len() as u64
    }

    fn read(&self, start: u64, length: usize) -> Result<Vec<u8>, String> {
        let start = usize::try_from(start).map_err(|error| error.to_string())?;
        let end = start.saturating_add(length).min(self.0.len());
        Ok(self.0.get(start..end).unwrap_or(&[]).to_vec())
    }
}

/// A table of two row groups: three places, then two.
fn table_bytes() -> Vec<u8> {
    let schema = Arc::new(
        parse_message_type(
            "message places {
                required int64 id;
                required double height;
                required binary name (UTF8);
            }",
        )
        .unwrap(),
    );
    let mut bytes = Vec::new();
    let mut writer = SerializedFileWriter::new(
        &mut bytes,
        schema,
        Arc::new(WriterProperties::builder().build()),
    )
    .unwrap();
    let groups: [(&[i64], &[f64], &[&str]); 2] = [
        (&[1, 2, 3], &[3.5, 12.0, 7.25], &["pier", "hall", "tower"]),
        (&[4, 5], &[40.0, 55.5], &["ridge", "peak"]),
    ];
    for (ids, heights, names) in groups {
        let mut group = writer.next_row_group().unwrap();
        let mut column = group.next_column().unwrap().unwrap();
        column
            .typed::<Int64Type>()
            .write_batch(ids, None, None)
            .unwrap();
        column.close().unwrap();
        let mut column = group.next_column().unwrap().unwrap();
        column
            .typed::<DoubleType>()
            .write_batch(heights, None, None)
            .unwrap();
        column.close().unwrap();
        let mut column = group.next_column().unwrap().unwrap();
        let names: Vec<ByteArray> = names.iter().map(|name| ByteArray::from(*name)).collect();
        column
            .typed::<ByteArrayType>()
            .write_batch(&names, None, None)
            .unwrap();
        column.close().unwrap();
        group.close().unwrap();
    }
    writer.close().unwrap();
    bytes
}

fn table() -> Table {
    Table::open(Arc::new(Memory(table_bytes()))).unwrap()
}

#[test]
fn a_table_describes_its_columns_groups_and_ranges() {
    let table = table();
    assert_eq!(table.columns(), ["id", "height", "name"]);
    assert_eq!(table.row_group_count(), 2);
    assert_eq!(table.row_count(), 5);
    assert_eq!(table.rows_in_group(0), 3);
    assert_eq!(table.rows_in_group(9), 0);
    assert_eq!(table.group_file_path(0), None);
    assert_eq!(table.group_range(0, "height"), Some((3.5, 12.0)));
    assert_eq!(table.group_range(1, "height"), Some((40.0, 55.5)));
    assert_eq!(table.group_range(1, "id"), Some((4.0, 5.0)));
    assert_eq!(table.group_range(0, "missing"), None);
}

#[test]
fn rows_come_back_as_plain_values_with_only_the_columns_asked_for() {
    let rows = table().read_group(1, &["name", "height"]).unwrap();
    assert_eq!(rows.len(), 2);
    let row = &rows[1];
    assert_eq!(row.len(), 2);
    let value = |name: &str| &row.iter().find(|(column, _)| column == name).unwrap().1;
    assert_eq!(value("name").as_str(), Some("peak"));
    assert_eq!(value("height").as_f64(), Some(55.5));
    assert_eq!(value("height"), &Value::Float(55.5));
}

#[test]
fn what_is_not_there_is_reported_not_guessed() {
    let table = table();
    assert!(matches!(
        table.read_group(2, &["id"]),
        Err(TableError::Missing(_))
    ));
    assert!(matches!(
        table.read_group(0, &["colour"]),
        Err(TableError::Missing(_))
    ));
    assert!(Table::open(Arc::new(Memory(b"not a table at all".to_vec()))).is_err());
    assert!(Table::open(Arc::new(Memory(Vec::new()))).is_err());
    let mut cut = table_bytes();
    cut.truncate(cut.len() / 2);
    assert!(Table::open(Arc::new(Memory(cut))).is_err());
}
