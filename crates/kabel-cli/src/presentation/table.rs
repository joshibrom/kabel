use std::fmt::Display;

pub fn print_table<const N: usize>(headers: [&str; N], rows: Vec<[impl Display; N]>) {
    let initial_widths: [usize; N] = headers
        .iter()
        .map(|&h| h.len())
        .collect::<Vec<_>>()
        .try_into()
        .expect("initial width array should be same length of headers");

    let rows = rows
        .into_iter()
        .map(|row| {
            row.into_iter()
                .map(|d| d.to_string())
                .collect::<Vec<String>>()
                .try_into()
                .expect("array should be same length of row columns")
        })
        .collect::<Vec<[String; N]>>();

    let widths: [usize; N] = rows.iter().fold(initial_widths, |mut acc, row| {
        for (idx, val) in acc.into_iter().enumerate() {
            let row_len = row[idx].len();
            acc[idx] = val.max(row_len);
        }
        acc
    });

    let mut total_width = 0usize;
    for (idx, header) in headers.into_iter().enumerate() {
        let width = widths[idx];
        total_width += width;
        print!("{header:<width$}");
        if idx < N - 1 {
            print!("  ");
            total_width += 2;
        }
    }

    println!("\n{}", "=".repeat(total_width));

    for row in rows {
        for (idx, val) in row.iter().enumerate() {
            let width = widths[idx];
            print!("{val:<width$}");
            if idx < N - 1 {
                print!("  ");
            }
        }
        println!();
    }
}
