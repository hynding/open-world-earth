//! Prints what a Parquet file holds: its columns, its row groups and its
//! first row. `cargo run -p earth-table-parquet --example describe -- FILE [COLUMN.PATH]`

use earth_table_parquet::Table;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

fn describe(path: &str, range_column: Option<&str>) -> Result<String, String> {
    let table = Table::open_file(Path::new(path)).map_err(|error| error.to_string())?;
    let mut text = format!(
        "{} rows in {} row groups\ncolumns: {}\n",
        table.row_count(),
        table.row_group_count(),
        table.columns().join(", ")
    );
    for group in 0..table.row_group_count().min(5) {
        text.push_str(&format!(
            "group {group}: {} rows, file {:?}",
            table.rows_in_group(group),
            table.group_file_path(group)
        ));
        if let Some(column) = range_column {
            text.push_str(&format!(
                ", {column} {:?}",
                table.group_range(group, column)
            ));
        }
        text.push('\n');
    }
    let columns = table.columns();
    let names: Vec<&str> = columns.iter().map(String::as_str).collect();
    if let Ok(rows) = table.read_group(0, &names)
        && let Some(row) = rows.first()
    {
        for (name, value) in row {
            let mut shown = format!("{value:?}");
            shown.truncate(300);
            text.push_str(&format!("  {name}: {shown}\n"));
        }
    }
    Ok(text)
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = arguments.first() else {
        let _ = writeln!(std::io::stderr(), "usage: describe FILE [COLUMN.PATH]");
        return ExitCode::FAILURE;
    };
    match describe(path, arguments.get(1).map(String::as_str)) {
        Ok(text) => {
            let _ = write!(std::io::stdout(), "{text}");
            ExitCode::SUCCESS
        }
        Err(problem) => {
            let _ = writeln!(std::io::stderr(), "{problem}");
            ExitCode::FAILURE
        }
    }
}
