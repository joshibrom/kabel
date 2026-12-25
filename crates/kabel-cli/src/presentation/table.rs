use std::fmt::{Display, Write as _};

/// Formats an aligned plain-text table with a `=` separator rule under `headers`.
pub fn format_table<const N: usize>(headers: [&str; N], rows: Vec<[impl Display; N]>) -> String {
    let initial_widths: [usize; N] = headers.map(|h| h.chars().count());
    let rows: Vec<[String; N]> = rows
        .into_iter()
        .map(|row| row.map(|d| d.to_string()))
        .collect();

    let widths: [usize; N] = rows.iter().fold(initial_widths, |mut acc, row| {
        for (idx, val) in acc.iter_mut().enumerate() {
            *val = (*val).max(row[idx].chars().count());
        }
        acc
    });

    let mut out = String::new();
    let total_width = write_padded_row(&mut out, &headers, &widths);
    let _ = writeln!(out, "\n{}", "=".repeat(total_width));

    for row in &rows {
        let row_refs: [&str; N] = std::array::from_fn(|idx| row[idx].as_str());
        write_padded_row(&mut out, &row_refs, &widths);
        out.push('\n');
    }

    out
}

/// Formats and prints an aligned plain-text table to stdout.
pub fn print_table<const N: usize>(headers: [&str; N], rows: Vec<[impl Display; N]>) {
    print!("{}", format_table(headers, rows));
}

fn write_padded_row<const N: usize>(
    out: &mut String,
    cells: &[&str; N],
    widths: &[usize; N],
) -> usize {
    let mut total_width = 0usize;
    for (idx, cell) in cells.iter().enumerate() {
        let width = widths[idx];
        let char_len = cell.chars().count();
        let padding = width.saturating_sub(char_len);
        out.push_str(cell);
        for _ in 0..padding {
            out.push(' ');
        }
        total_width += width;
        if idx < N - 1 {
            out.push_str("  ");
            total_width += 2;
        }
    }
    total_width
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_table_aligns_columns_and_handles_utf8_characters() {
        let out = format_table(
            ["CODE", "NAME", "AMPS"],
            vec![
                ["MAIN".to_owned(), "Main".to_owned(), "200".to_owned()],
                [
                    "└─SUB1".to_owned(),
                    "Shop Subpanel".to_owned(),
                    "125".to_owned(),
                ],
            ],
        );

        let expected = "\
CODE    NAME           AMPS
===========================
MAIN    Main           200 
└─SUB1  Shop Subpanel  125 
";
        assert_eq!(out, expected);
    }

    #[test]
    fn format_table_preserves_header_widths_when_rows_are_empty() {
        let rows: Vec<[String; 3]> = Vec::new();
        let out = format_table(["ID", "CODE", "SLOTS"], rows);

        let expected = "\
ID  CODE  SLOTS
===============
";
        assert_eq!(out, expected);
    }
}
