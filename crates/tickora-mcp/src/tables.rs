use serde_json::{Map, Value, json};
use tickora_core::path::AssetPath;
use tickora_project::{Cell, Command, Edit, Table, table_file, tables_of};

use crate::desk::{Desk, OpenProject};
use crate::editing::unsaved;
use crate::tools::{Args, only, required, tool, typed};

const MOST_ROWS_TOLD: usize = 200;

pub fn definitions() -> Vec<Value> {
    let text = |about: &str| json!({ "type": "string", "description": about });
    vec![
        tool(
            "tickora_read_table",
            "Read a table of the project, the text file tables/<name>.csv: its columns, its rows as a script reads them, and what is wrong with it, by line. Without a name, list the tables. A script reads one with cell(\"prices\", \"lamp\", \"cost\"), has_row(\"prices\", \"lamp\"), count_rows(\"prices\") and row_at(\"prices\", 1).",
            json!({ "name": text("The name of the table, such as \"prices\".") }),
            &[],
        ),
        tool(
            "tickora_write_table",
            "Write a whole table as CSV text, as one step that can be undone. The first line names the columns and the first column names the rows. Numbers have up to 2 digits after the point.",
            json!({
                "name": text("The name of the table; a table that has no file yet gets one."),
                "text": text("The whole text, such as \"name,cost\\nlamp,12.5\\n\"."),
            }),
            &["name", "text"],
        ),
    ]
}

pub fn call(desk: &mut Desk, name: &str, args: &Args) -> Option<Result<Value, String>> {
    Some(match name {
        "tickora_read_table" => read(desk, args),
        "tickora_write_table" => write(desk, args),
        _ => return None,
    })
}

fn shown(cell: &Cell) -> Value {
    match cell {
        Cell::Flag(flag) => json!(flag),
        Cell::Whole(whole) => json!(whole),
        Cell::Hundredths(number) => json!(number.to_f64()),
        Cell::Empty | Cell::Text(_) => json!(cell.to_string()),
    }
}

fn rows(table: &Table) -> Vec<Value> {
    let rows = table.rows().iter().take(MOST_ROWS_TOLD);
    rows.map(|row| {
        let cells = table.columns().iter().zip(row);
        let cells = cells.map(|(column, cell)| (column.clone(), shown(cell)));
        Value::Object(cells.collect::<Map<String, Value>>())
    })
    .collect()
}

fn told(open: &OpenProject, file: &str) -> Vec<String> {
    let (_, warnings) = tables_of(&open.project);
    let reasons = warnings.into_iter().map(|it| it.reason);
    reasons.filter(|it| it.starts_with(file)).collect()
}

fn read(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["name"])?;
    let open = desk.project()?;
    let name: Option<String> = typed(args, "name")?;
    let (tables, warnings) = tables_of(&open.project);
    let Some(name) = name else {
        let names: Vec<&String> = tables.iter().map(|(name, _)| name).collect();
        let warnings: Vec<String> = warnings.into_iter().map(|it| it.reason).collect();
        return Ok(json!({ "tables": names, "warnings": warnings }));
    };
    let file = table_file(&name);
    let table = match tables.known(&name) {
        Ok(table) => table,
        Err(reason) => {
            let own = told(open, &file).into_iter().next();
            return Err(own.unwrap_or(reason));
        }
    };
    Ok(json!({
        "file": file,
        "columns": table.columns(),
        "rows": rows(table),
        "count": table.names().len(),
        "warnings": told(open, &file),
    }))
}

fn write(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["name", "text"])?;
    let open = desk.project()?;
    let name: String = required(args, "name")?;
    let text: String = required(args, "text")?;
    let file = AssetPath::new(&table_file(&name))?;
    Table::read(&text).map_err(|reason| format!("{file} {reason}"))?;
    let is_new = open.project.text(&file).is_none();
    let word = if is_new { "New" } else { "Write" };
    let step = format!("{word} table {name}");
    let commands = vec![Command::new(&file, Edit::Text(Some(text.clone())))];
    let changed = open.run(&step, commands)?;
    Ok(json!({
        "step": changed.then_some(step),
        "file": file.as_str(),
        "text": text,
        "warnings": told(open, file.as_str()),
        "unsaved": unsaved(open),
    }))
}
