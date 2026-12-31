use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use crate::error::Warning;
use crate::folder::files_described;
use crate::number::Hundredths;
use crate::project::Project;
use crate::text_file::texts_described;

pub const TABLE_FOLDER: &str = "tables/";
pub const TABLE_ENDING: &str = ".csv";
pub const MOST_ROWS: usize = 4_096;
pub const MOST_COLUMNS: usize = 64;
pub const MOST_TABLES: usize = 256;
pub const LONGEST_CELL: usize = 1_000;
const MOST_TOLD: usize = 20;
const SEPARATORS: [char; 3] = [',', ';', '\t'];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cell {
    Empty,
    Flag(bool),
    Whole(i64),
    Hundredths(Hundredths),
    Text(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Table {
    columns: Vec<String>,
    rows: Vec<Vec<Cell>>,
    places: BTreeMap<String, usize>,
    names: Vec<String>,
    mistakes: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tables {
    all: BTreeMap<String, Table>,
}

struct Row {
    line: usize,
    cells: Vec<String>,
}

pub fn table_file(name: &str) -> String {
    format!("{TABLE_FOLDER}{name}{TABLE_ENDING}")
}

impl Cell {
    fn read(text: &str, takes_a_comma: bool) -> Cell {
        let text = text.trim();
        match text.to_ascii_lowercase().as_str() {
            "" => return Cell::Empty,
            "true" => return Cell::Flag(true),
            "false" => return Cell::Flag(false),
            _ => {}
        }
        let with_a_point = takes_a_comma.then(|| text.replacen(',', ".", 1));
        let read = number(text).or_else(|| number(&with_a_point?));
        read.unwrap_or_else(|| Cell::Text(text.to_string()))
    }
}

impl fmt::Display for Cell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cell::Empty => Ok(()),
            Cell::Flag(flag) => write!(f, "{flag}"),
            Cell::Whole(whole) => write!(f, "{whole}"),
            Cell::Hundredths(number) => write!(f, "{number}"),
            Cell::Text(text) => f.write_str(text),
        }
    }
}

fn number(text: &str) -> Option<Cell> {
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    let sign = if text.starts_with('-') { -1 } else { 1 };
    let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
    let is_plain = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    let has_a_point = digits.len() > whole.len();
    let is_a_number = !whole.is_empty()
        && is_plain(whole)
        && is_plain(part)
        && has_a_point != part.is_empty()
        && part.len() <= 2;
    let has_zeros_before = whole.len() > 1 && whole.starts_with('0');
    if !is_a_number || has_zeros_before {
        return None;
    }
    let whole: i64 = whole.parse().ok()?;
    let part: i64 = format!("{part:0<2}").parse().ok()?;
    let count = whole.checked_mul(100)?.checked_add(part)? * sign;
    let read = Hundredths::new(count)?;
    Some(if has_a_point {
        Cell::Hundredths(read)
    } else {
        Cell::Whole(whole * sign)
    })
}

fn is_nearly_a_number(text: &str) -> bool {
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    let mut parts = digits.split('.');
    let is_plain = |part: &str| !part.is_empty() && part.bytes().all(|it| it.is_ascii_digit());
    let count = digits.split('.').count();
    let is_long = digits.len() > 1 && !digits.starts_with('0') || digits.contains('.');
    count <= 2 && is_long && parts.all(is_plain)
}

fn separator(text: &str) -> char {
    let mut is_quoted = false;
    let mut counts = [0; SEPARATORS.len()];
    for letter in text.chars() {
        match letter {
            '"' => is_quoted = !is_quoted,
            '\n' | '\r' if !is_quoted => break,
            _ if !is_quoted => {
                if let Some(at) = SEPARATORS.iter().position(|it| *it == letter) {
                    counts[at] += 1;
                }
            }
            _ => {}
        }
    }
    let most = counts.iter().copied().max().unwrap_or_default();
    let at = counts.iter().position(|count| *count == most);
    SEPARATORS[at.unwrap_or_default()]
}

fn rows(text: &str) -> Result<Vec<Row>, String> {
    let between = separator(text);
    let mut rows = Vec::new();
    let mut row = Row {
        line: 1,
        cells: Vec::new(),
    };
    let mut cell = String::new();
    let mut quoted_from = None;
    let mut was_quoted = false;
    let mut line = 1;
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        if letter == '\n' {
            line += 1;
        }
        if quoted_from.is_some() {
            if letter != '"' {
                cell.push(letter);
            } else if letters.next_if_eq(&'"').is_some() {
                cell.push('"');
            } else {
                quoted_from = None;
            }
            continue;
        }
        match letter {
            '"' if cell.trim().is_empty() && !was_quoted => {
                cell.clear();
                was_quoted = true;
                quoted_from = Some(line);
            }
            '\r' if letters.peek() == Some(&'\n') => {}
            '\n' | '\r' => {
                row.cells.push(std::mem::take(&mut cell));
                was_quoted = false;
                let next = Row {
                    line: line + usize::from(letter == '\r'),
                    cells: Vec::new(),
                };
                line = next.line;
                rows.push(std::mem::replace(&mut row, next));
            }
            _ if letter == between => {
                row.cells.push(std::mem::take(&mut cell));
                was_quoted = false;
            }
            _ => cell.push(letter),
        }
        if row.cells.len() > MOST_COLUMNS {
            return Err(format!(
                "line {} has more than {MOST_COLUMNS} columns",
                row.line
            ));
        }
        if rows.len() > MOST_ROWS + 1 {
            return Err(format!("has more than {MOST_ROWS} rows"));
        }
    }
    if let Some(from) = quoted_from {
        return Err(format!(
            "line {from} opens a \" that is never closed, so the rest cannot be read"
        ));
    }
    row.cells.push(cell);
    rows.push(row);
    rows.retain(|row| row.cells.iter().any(|cell| !cell.trim().is_empty()));
    Ok(rows)
}

impl Table {
    pub fn read(text: &str) -> Result<Table, String> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let takes_a_comma = separator(text) == ';';
        let mut rows = rows(text)?.into_iter();
        let first = rows
            .next()
            .ok_or("is empty; its first line should name the columns")?;
        let mut columns: Vec<String> = Vec::new();
        let named = first.cells.iter().rposition(|name| !name.trim().is_empty());
        let named = named.map_or(1, |last| last + 1);
        for (at, name) in first.cells.iter().take(named).enumerate() {
            let name = name.trim();
            if name.is_empty() && at > 0 {
                return Err(format!(
                    "line {}: column {} has no name",
                    first.line,
                    at + 1
                ));
            }
            if columns.iter().any(|known| known == name) {
                return Err(format!(
                    "line {}: two columns are called {name:?}",
                    first.line
                ));
            }
            columns.push(name.to_string());
        }
        let mut table = Table {
            columns,
            ..Table::default()
        };
        let mut more = 0;
        for row in rows {
            if let Err(mistake) = table.take(&row, takes_a_comma) {
                if table.mistakes.len() < MOST_TOLD {
                    table.mistakes.push(format!("line {}: {mistake}", row.line));
                } else {
                    more += 1;
                }
            }
        }
        if more > 0 {
            table.mistakes.push(format!("and {more} more mistakes"));
        }
        Ok(table)
    }

    fn take(&mut self, row: &Row, takes_a_comma: bool) -> Result<(), String> {
        let name = row.cells[0].trim();
        if name.is_empty() {
            return Err("has no name in its first column, so it is left out".to_string());
        }
        if self.places.contains_key(name) {
            return Err(format!(
                "a row called {name:?} is there already; this one is left out"
            ));
        }
        let (count, wanted) = (row.cells.len(), self.columns.len());
        let is_more = |cell: &String| !cell.trim().is_empty();
        if count > wanted && row.cells[wanted..].iter().any(is_more) {
            return Err(format!(
                "has {count} cells where there are {wanted} columns, so it is left out"
            ));
        }
        if let Some(long) = row.cells.iter().find(|cell| cell.len() > LONGEST_CELL) {
            return Err(format!(
                "has a cell of {} letters, and up to {LONGEST_CELL} fit, so it is left out",
                long.chars().count()
            ));
        }
        let cells = row.cells.iter();
        let mut cells: Vec<Cell> = cells.map(|cell| Cell::read(cell, takes_a_comma)).collect();
        cells.resize(wanted, Cell::Empty);
        cells[0] = Cell::Text(name.to_string());
        let unread = cells.iter().zip(&self.columns).find_map(|(cell, column)| {
            let Cell::Text(text) = cell else {
                return None;
            };
            is_nearly_a_number(text).then(|| (text.clone(), column.clone()))
        });
        self.places.insert(name.to_string(), self.rows.len());
        self.names.push(name.to_string());
        self.rows.push(cells);
        match unread {
            Some((text, column)) if text != name => Err(format!(
                "{text:?} in {column:?} is kept as text: a number has up to 2 digits after its point and ends at 10,000,000"
            )),
            _ => Ok(()),
        }
    }

    pub fn columns(&self) -> &[String] {
        &self.columns
    }

    pub fn rows(&self) -> &[Vec<Cell>] {
        &self.rows
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    pub fn mistakes(&self) -> &[String] {
        &self.mistakes
    }

    pub fn has_row(&self, row: &str) -> bool {
        self.places.contains_key(row)
    }

    pub fn cell(&self, row: &str, column: &str) -> Result<&Cell, String> {
        let at = self
            .places
            .get(row)
            .ok_or_else(|| format!("has no row {row:?}"))?;
        let mut columns = self.columns.iter();
        let column = columns.position(|known| known == column).ok_or_else(|| {
            let known = self.columns.join(", ");
            format!("has no column {column:?}; it has {known}")
        })?;
        Ok(&self.rows[*at][column])
    }
}

impl Tables {
    pub fn get(&self, name: &str) -> Option<&Table> {
        self.all.get(name)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &Table)> {
        self.all.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn known(&self, name: &str) -> Result<&Table, String> {
        self.get(name).ok_or_else(|| {
            let names: Vec<&str> = self.all.keys().map(String::as_str).collect();
            match names.len() {
                0 => format!("there is no table {name:?}; this project has none that can be read"),
                _ => format!("there is no table {name:?}; there is {}", names.join(", ")),
            }
        })
    }

    pub fn cell(&self, table: &str, row: &str, column: &str) -> Result<&Cell, String> {
        let found = self.known(table)?.cell(row, column);
        found.map_err(|reason| format!("{} {reason}", table_file(table)))
    }

    pub fn row_at(&self, table: &str, number: i64) -> Result<&str, String> {
        let names = self.known(table)?.names();
        let at = number
            .checked_sub(1)
            .and_then(|at| usize::try_from(at).ok());
        let name = at.and_then(|at| names.get(at)).ok_or_else(|| {
            let count = names.len();
            format!(
                "{} has no row number {number}; it has {count}",
                table_file(table)
            )
        })?;
        Ok(name)
    }

    pub fn add(&mut self, name: &str, text: &str) -> Result<Vec<String>, String> {
        if self.all.len() >= MOST_TABLES && !self.all.contains_key(name) {
            return Err(format!("a project has up to {MOST_TABLES} tables"));
        }
        let table = Table::read(text)?;
        let mistakes = table.mistakes.clone();
        self.all.insert(name.to_string(), table);
        Ok(mistakes)
    }

    fn take(&mut self, name: &str, bytes: &[u8]) -> Result<Vec<String>, String> {
        let text = std::str::from_utf8(bytes)
            .map_err(|_| "is not UTF-8 text; save it as \"CSV UTF-8\"".to_string())?;
        self.add(name, text)
    }
}

pub fn project_tables(root: &Path) -> (Tables, Vec<Warning>) {
    let mut tables = Tables::default();
    let take = |name: &str, bytes: &[u8]| tables.take(name, bytes);
    let warnings = files_described(root, TABLE_FOLDER, TABLE_ENDING, take);
    (tables, warnings)
}

pub fn tables_of(project: &Project) -> (Tables, Vec<Warning>) {
    let mut tables = Tables::default();
    let take = |name: &str, bytes: &[u8]| tables.take(name, bytes);
    let warnings = texts_described(project, TABLE_FOLDER, TABLE_ENDING, take);
    (tables, warnings)
}
