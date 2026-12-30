//! Formatting helpers for US 120/240V split-phase panel door schedules.

use std::fmt::{Display, Write as _};

use kabel_core::{db::queries::panel::PanelDetails, domain::slot::Slot};

/// Formats the two-column split-phase door schedule for `details`.
pub fn format_panel_schedule(details: &PanelDetails) -> String {
    let mut out = String::new();

    let widths = get_schedule_widths();
    format_schedule_row(
        &mut out,
        ["LEFT (ODD)", "SLOT", "LEG", "SLOT", "RIGHT (EVEN)"],
        widths,
    );
    format_schedule_row(&mut out, widths.map(|w| "-".repeat(w)), widths);

    for i in (1..=details.summary.panel.slot_count).step_by(2) {
        let left_slot = Slot::new(i).expect("1-indexed slot should be non-zero");
        let has_right = i < details.summary.panel.slot_count;
        let right_slot = if has_right {
            (i + 1).to_string()
        } else {
            String::new()
        };
        let right_cell = if has_right { "[empty]" } else { "" };

        format_schedule_row(
            &mut out,
            [
                "[empty]".into(),
                left_slot.to_string(),
                format!(" {} ", left_slot.leg()),
                right_slot,
                right_cell.into(),
            ],
            widths,
        );
    }

    out
}

fn format_schedule_row(out: &mut String, data: [impl Display; 5], widths: [usize; 5]) {
    let _ = writeln!(
        out,
        "{:<w1$}  {:<w2$}  {:w3$}  {:>w4$}  {:>w5$}",
        data[0],
        data[1],
        data[2],
        data[3],
        data[4],
        w1 = widths[0],
        w2 = widths[1],
        w3 = widths[2],
        w4 = widths[3],
        w5 = widths[4]
    );
}

const fn get_schedule_widths() -> [usize; 5] {
    [24, 4, 3, 4, 24]
}

#[cfg(test)]
mod tests {
    use kabel_core::{
        db::{
            self,
            queries::panel::get_panel_details,
            repositories::panel::add_panel,
        },
        domain::{panel::NewPanel, wiring::WiringSpec},
    };

    use super::*;

    #[test]
    fn schedule_column_widths_are_equal() {
        let widths = get_schedule_widths();
        assert_eq!(widths[0], widths[4]);
        assert_eq!(widths[1], widths[3]);
    }

    #[test]
    fn format_panel_schedule_handles_even_and_odd_slot_counts() {
        let conn = db::open_in_memory().expect("in-memory db should open");
        add_panel(
            &conn,
            &NewPanel {
                code: String::from("ODD3"),
                name: String::from("Three Slot"),
                zone: None,
                location: None,
                bus_rating_amps: 100,
                main_breaker_amps: None,
                slot_count: 3,
                plug_on_neutral: false,
                parent_breaker_id: None,
                feeder_wiring: WiringSpec::default(),
                feeder_status: None,
                notes: None,
            },
        )
        .unwrap();

        let details = get_panel_details(&conn, "ODD3").unwrap();
        let schedule = format_panel_schedule(&details);
        let lines: Vec<&str> = schedule.lines().collect();

        // Header + separator + 2 rows (slots 1-2 and slot 3 with blank right side)
        assert_eq!(lines.len(), 4);
        assert!(lines[2].contains("1"));
        assert!(lines[2].contains(" A "));
        assert!(lines[2].contains("2"));
        assert!(lines[3].contains("3"));
        assert!(lines[3].contains(" B "));
        assert!(!lines[3].contains('4'));
    }
}
