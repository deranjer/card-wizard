//! UTF-8 CSV files and quoted spreadsheet clipboard blocks.
pub fn parse(input: &str, delimiter: char) -> Result<Vec<Vec<String>>, String> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut chars = input.trim_start_matches('\u{feff}').chars().peekable();
    let mut quoted = false;
    let mut closed = false;
    while let Some(ch) = chars.next() {
        if quoted {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cell.push('"');
                } else {
                    quoted = false;
                    closed = true;
                }
            } else {
                cell.push(ch);
            }
        } else if ch == delimiter || matches!(ch, '\n' | '\r') {
            row.push(std::mem::take(&mut cell));
            closed = false;
            if ch != delimiter {
                if ch == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                rows.push(std::mem::take(&mut row));
            }
        } else if closed {
            return Err(format!(
                "Unexpected character after quoted field on row {}",
                rows.len() + 1
            ));
        } else if ch == '"' && cell.is_empty() {
            quoted = true;
        } else {
            cell.push(ch);
        }
    }
    if quoted {
        return Err(format!("Unclosed quote on row {}", rows.len() + 1));
    }
    if !row.is_empty() || !cell.is_empty() || closed {
        row.push(cell);
        rows.push(row);
    }
    if rows.is_empty() {
        return Err("No rows to import".into());
    }
    Ok(rows)
}
pub fn encode(rows: impl IntoIterator<Item = Vec<String>>, delimiter: char) -> String {
    let mut output = String::new();
    for (i, row) in rows.into_iter().enumerate() {
        if i > 0 {
            output.push_str("\r\n");
        }
        for (j, cell) in row.iter().enumerate() {
            if j > 0 {
                output.push(delimiter);
            }
            if cell.is_empty() || cell.contains([delimiter, '\n', '\r', '"']) {
                output.push('"');
                output.push_str(&cell.replace('"', "\"\""));
                output.push('"');
            } else {
                output.push_str(cell);
            }
        }
    }
    output
}
#[test]
fn quoted_values_round_trip() {
    let rows = vec![
        vec!["001".into(), "a,b\tc".into(), "x\r\ny\n\"hi\"".into()],
        vec![String::new(); 3],
    ];
    for sep in [',', '\t'] {
        assert_eq!(
            parse(&(encode(rows.clone(), sep) + "\r\n"), sep).unwrap(),
            rows
        );
        assert!(parse("\"unfinished", sep).is_err());
    }
}
