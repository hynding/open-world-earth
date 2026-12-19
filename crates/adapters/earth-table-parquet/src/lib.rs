//! The Parquet adapter.
//!
//! Open map data is published as Parquet tables, often tens of gigabytes
//! each and sorted by place. This adapter reads a table through any source
//! of byte ranges, so a pipeline can fetch only the row groups that cover
//! its region, and hands rows back as plain values. No Parquet type appears
//! in the public interface of this crate.

mod source;
mod value;

pub use source::{ByteRanges, FileRanges};
pub use value::Value;

use parquet::file::reader::{FileReader, SerializedFileReader};
use parquet::file::statistics::Statistics;
use parquet::record::Field;
use parquet::schema::types::Type;
use source::Chunks;
use std::fmt;
use std::path::Path;
use std::sync::Arc;

/// Why a table could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableError {
    /// The bytes could not be fetched; the text says why.
    Source(String),
    /// The bytes are not a valid Parquet table; the text says why.
    Malformed(String),
    /// A row group or column that was asked for does not exist.
    Missing(String),
}

impl fmt::Display for TableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(why) => write!(f, "table could not be fetched: {why}"),
            Self::Malformed(why) => write!(f, "table is not valid Parquet: {why}"),
            Self::Missing(what) => write!(f, "table has no {what}"),
        }
    }
}

impl std::error::Error for TableError {}

/// One row: its columns by name, in the order they were asked for.
pub type Record = Vec<(String, Value)>;

/// A Parquet table opened for reading.
pub struct Table {
    reader: SerializedFileReader<Chunks>,
}

impl Table {
    /// Opens a table over any source of byte ranges. Only the table's footer
    /// is read here.
    pub fn open(source: Arc<dyn ByteRanges>) -> Result<Self, TableError> {
        let reader = SerializedFileReader::new(Chunks::new(source))
            .map_err(|error| TableError::Malformed(error.to_string()))?;
        Ok(Self { reader })
    }

    /// Opens a table that is a file on disk.
    pub fn open_file(path: &Path) -> Result<Self, TableError> {
        Self::open(Arc::new(
            FileRanges::open(path).map_err(TableError::Source)?,
        ))
    }

    /// The names of the table's top-level columns.
    pub fn columns(&self) -> Vec<String> {
        self.schema()
            .get_fields()
            .iter()
            .map(|field| field.name().to_owned())
            .collect()
    }

    fn schema(&self) -> &Type {
        self.reader.metadata().file_metadata().schema()
    }

    /// The number of row groups. A row group is the unit that can be read
    /// on its own.
    pub fn row_group_count(&self) -> usize {
        self.reader.metadata().num_row_groups()
    }

    /// The total number of rows.
    pub fn row_count(&self) -> u64 {
        u64::try_from(self.reader.metadata().file_metadata().num_rows()).unwrap_or(0)
    }

    /// The number of rows in a row group, or 0 if there is no such group.
    pub fn rows_in_group(&self, group: usize) -> u64 {
        self.reader
            .metadata()
            .row_groups()
            .get(group)
            .map_or(0, |meta| u64::try_from(meta.num_rows()).unwrap_or(0))
    }

    /// The file a row group's data lives in, for a metadata-only table that
    /// describes a folder of files. `None` when the data is in this file.
    pub fn group_file_path(&self, group: usize) -> Option<String> {
        self.reader
            .metadata()
            .row_groups()
            .get(group)?
            .columns()
            .first()?
            .file_path()
            .map(str::to_owned)
    }

    /// The smallest and largest value of a numeric column within a row
    /// group, from the table's own statistics. `column` is a dotted path
    /// such as `bbox.xmin`. `None` when the table records no statistics for
    /// it, in which case the group has to be read to find out.
    pub fn group_range(&self, group: usize, column: &str) -> Option<(f64, f64)> {
        let meta = self.reader.metadata().row_groups().get(group)?;
        let chunk = meta
            .columns()
            .iter()
            .find(|chunk| chunk.column_path().string() == column)?;
        match chunk.statistics()? {
            Statistics::Float(stats) => {
                Some((f64::from(*stats.min_opt()?), f64::from(*stats.max_opt()?)))
            }
            Statistics::Double(stats) => Some((*stats.min_opt()?, *stats.max_opt()?)),
            Statistics::Int32(stats) => {
                Some((f64::from(*stats.min_opt()?), f64::from(*stats.max_opt()?)))
            }
            Statistics::Int64(stats) => Some((*stats.min_opt()? as f64, *stats.max_opt()? as f64)),
            _ => None,
        }
    }

    /// Reads the named top-level columns of every row in a row group.
    pub fn read_group(&self, group: usize, columns: &[&str]) -> Result<Vec<Record>, TableError> {
        if group >= self.row_group_count() {
            return Err(TableError::Missing(format!("row group {group}")));
        }
        let mut fields = Vec::with_capacity(columns.len());
        for name in columns {
            let field = self
                .schema()
                .get_fields()
                .iter()
                .find(|field| field.name() == *name)
                .ok_or_else(|| TableError::Missing(format!("column {name}")))?;
            fields.push(Arc::clone(field));
        }
        let malformed =
            |error: parquet::errors::ParquetError| TableError::Malformed(error.to_string());
        let projection = Type::group_type_builder(self.schema().name())
            .with_fields(fields)
            .build()
            .map_err(malformed)?;
        let rows = self.reader.get_row_group(group).map_err(malformed)?;
        let mut records = Vec::new();
        for row in rows.get_row_iter(Some(projection)).map_err(malformed)? {
            let row = row.map_err(malformed)?;
            records.push(
                row.get_column_iter()
                    .map(|(name, field)| (name.clone(), plain(field)))
                    .collect(),
            );
        }
        Ok(records)
    }
}

/// Converts a Parquet value to a plain one.
fn plain(field: &Field) -> Value {
    match field {
        Field::Null => Value::Null,
        Field::Bool(value) => Value::Bool(*value),
        Field::Byte(value) => Value::Int(i64::from(*value)),
        Field::Short(value) => Value::Int(i64::from(*value)),
        Field::Int(value) | Field::Date(value) | Field::TimeMillis(value) => {
            Value::Int(i64::from(*value))
        }
        Field::Long(value)
        | Field::TimeMicros(value)
        | Field::TimestampMillis(value)
        | Field::TimestampMicros(value) => Value::Int(*value),
        Field::UByte(value) => Value::Int(i64::from(*value)),
        Field::UShort(value) => Value::Int(i64::from(*value)),
        Field::UInt(value) => Value::Int(i64::from(*value)),
        Field::ULong(value) => Value::Int(i64::try_from(*value).unwrap_or(i64::MAX)),
        Field::Float16(value) => Value::Float(f64::from(*value)),
        Field::Float(value) => Value::Float(f64::from(*value)),
        Field::Double(value) => Value::Float(*value),
        Field::Decimal(_) => Value::Text(field.to_string()),
        Field::Str(text) => Value::Text(text.clone()),
        Field::Bytes(bytes) => Value::Bytes(bytes.data().to_vec()),
        Field::Group(row) => Value::Record(
            row.get_column_iter()
                .map(|(name, field)| (name.clone(), plain(field)))
                .collect(),
        ),
        Field::ListInternal(list) => Value::List(list.elements().iter().map(plain).collect()),
        Field::MapInternal(map) => Value::Map(
            map.entries()
                .iter()
                .map(|(key, value)| (plain(key), plain(value)))
                .collect(),
        ),
    }
}
