use tickora_project::{Cell, Hundredths, MOST_COLUMNS, MOST_ROWS, Table, Tables};

const PRICES: &str = "\u{feff}name,cost,sold,about\r\nlamp,12.5,true,\"old, but \"\"bright\"\"\"\r\nrope,3,false,\r\ncode,007,-0.05,\"two\nlines\"\r\n\r\n";

fn text(text: &str) -> Cell {
    Cell::Text(text.to_string())
}

fn hundredths(count: i64) -> Cell {
    Cell::Hundredths(Hundredths::new(count).unwrap())
}

#[test]
fn a_table_is_read_by_the_names_of_its_rows_and_columns() {
    let table = Table::read(PRICES).unwrap();
    assert_eq!(table.columns(), ["name", "cost", "sold", "about"]);
    assert_eq!(table.names(), ["lamp", "rope", "code"]);
    assert_eq!(table.mistakes(), Vec::<String>::new());
    for (row, column, wanted) in [
        ("lamp", "name", text("lamp")),
        ("lamp", "cost", hundredths(1_250)),
        ("lamp", "sold", Cell::Flag(true)),
        ("lamp", "about", text("old, but \"bright\"")),
        ("rope", "cost", Cell::Whole(3)),
        ("rope", "about", Cell::Empty),
        ("code", "cost", text("007")),
        ("code", "sold", hundredths(-5)),
        ("code", "about", text("two\nlines")),
    ] {
        assert_eq!(table.cell(row, column), Ok(&wanted), "{row} {column}");
    }
    assert!(table.has_row("rope") && !table.has_row("Rope"));
}

#[test]
fn a_table_saved_where_a_comma_parts_a_number_is_read_the_same() {
    let table = Table::read("name;cost;more\nlamp;12,5;1\nrope;3;a, b\n").unwrap();
    assert_eq!(table.cell("lamp", "cost"), Ok(&hundredths(1_250)));
    assert_eq!(table.cell("rope", "more"), Ok(&text("a, b")));
    let table = Table::read("name\tcost\rlamp\t2\r").unwrap();
    assert_eq!(table.cell("lamp", "cost"), Ok(&Cell::Whole(2)));
}

#[test]
fn a_mistake_is_told_by_its_line_and_the_other_rows_stay() {
    let table = Table::read(
        "name,cost,,\nlamp,1\nlamp,2\n,3\nrope,1,2\n\"a\nb\",4\nfar,99999999999\nfine,1.234\n",
    )
    .unwrap();
    assert_eq!(table.columns(), ["name", "cost"]);
    assert_eq!(table.names(), ["lamp", "a\nb", "far", "fine"]);
    let told = table.mistakes();
    let wanted = ["line 3", "line 4", "line 5", "line 8", "line 9"];
    assert_eq!(told.len(), wanted.len(), "{told:?}");
    for (told, wanted) in told.iter().zip(wanted) {
        assert!(told.starts_with(wanted), "{told}");
    }
}

#[test]
fn a_table_that_cannot_be_read_says_why() {
    let wide = "a,".repeat(MOST_COLUMNS + 2);
    let long = format!("name\n{}", "x\n".repeat(MOST_ROWS + 2));
    for (bad, wanted) in [
        ("", "empty"),
        (" \n,,\n", "empty"),
        ("name,cost,cost\n", "two columns"),
        ("name,,cost\n", "column 2 has no name"),
        ("name\n\"lamp\n", "line 2 opens"),
        (wide.as_str(), "columns"),
        (long.as_str(), "rows"),
    ] {
        let reason = Table::read(bad).unwrap_err();
        assert!(reason.contains(wanted), "{bad:.20?}: {reason}");
    }
}

#[test]
fn a_question_about_a_table_is_answered_or_says_what_there_is() {
    let mut tables = Tables::default();
    tables.add("prices", PRICES).unwrap();
    assert_eq!(tables.row_at("prices", 1), Ok("lamp"));
    assert_eq!(tables.row_at("prices", 3), Ok("code"));
    for (reason, wanted) in [
        (tables.row_at("prices", 0).unwrap_err(), "it has 3"),
        (tables.row_at("prices", i64::MIN).unwrap_err(), "it has 3"),
        (tables.row_at("price", 1).unwrap_err(), "there is prices"),
        (
            tables.cell("prices", "oil", "cost").unwrap_err(),
            "tables/prices.csv has no row \"oil\"",
        ),
        (
            tables.cell("prices", "lamp", "price").unwrap_err(),
            "it has name, cost",
        ),
    ] {
        assert!(reason.contains(wanted), "{reason}");
    }
}

#[test]
fn cut_and_scrambled_tables_never_stop_the_program() {
    for (end, _) in PRICES.char_indices() {
        let _ = Table::read(&PRICES[..end]);
    }
    let mut state = 3_u32;
    let mut next = |below: usize| {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (state >> 16) as usize % below
    };
    let letters: Vec<char> = ",;\t\"\r\n0123456789.-+ aé".chars().collect();
    for _ in 0..5_000 {
        let length = next(60);
        let text: String = (0..length).map(|_| letters[next(letters.len())]).collect();
        let _ = Table::read(&text);
    }
}
