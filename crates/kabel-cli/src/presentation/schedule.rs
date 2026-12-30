//! Formatting helpers for US 120/240V split-phase panel door schedules.

use std::{
    collections::HashMap,
    fmt::{Display, Write as _},
};

use kabel_core::{
    db::queries::panel::PanelDetails,
    domain::{
        breaker::{Breaker, BreakerType, ConsumesSlots},
        slot::Slot,
    },
};

/// Formats the two-column split-phase door schedule for `details`.
pub fn format_panel_schedule(details: &PanelDetails) -> String {
    let mut out = String::new();
    let widths = get_schedule_widths();
    let by_slot = index_breakers_by_slot(&details.breakers);

    format_schedule_row(
        &mut out,
        [
            "LEFT (ODD)",
            "AMPS",
            "SLOT",
            "LEG",
            "SLOT",
            "AMPS",
            "RIGHT (EVEN)",
        ],
        widths,
    );
    format_schedule_row(&mut out, widths.map(|w| "-".repeat(w)), widths);

    for i in (1..=details.summary.panel.slot_count).step_by(2) {
        let left_slot = Slot::new(i).expect("1-indexed slot should be non-zero");
        let has_right = i < details.summary.panel.slot_count;
        let right_slot = has_right.then_some(left_slot + 1);

        let (left_label, left_amps) = get_cell_details(&by_slot, Some(left_slot));
        let (right_label, right_amps) = get_cell_details(&by_slot, right_slot);
        let right_slot_str = right_slot.map_or_else(String::new, |s| s.to_string());

        format_schedule_row(
            &mut out,
            [
                left_label,
                left_amps,
                left_slot.to_string(),
                left_slot.leg().to_string(),
                right_slot_str,
                right_amps,
                right_label,
            ],
            widths,
        );
    }

    out
}

fn index_breakers_by_slot(breakers: &[Breaker]) -> HashMap<Slot, Vec<&Breaker>> {
    let mut map: HashMap<Slot, Vec<&Breaker>> = HashMap::new();
    for breaker in breakers {
        for slot in breaker.occupied_slots() {
            map.entry(slot).or_default().push(breaker);
        }
    }
    map
}

fn format_schedule_row(out: &mut String, data: [impl Display; 7], widths: [usize; 7]) {
    let _ = writeln!(
        out,
        "{:>w1$}  {:^w2$}  {:>w3$}  {:^w4$}  {:<w5$}  {:^w6$}  {:<w7$}",
        data[0],
        data[1],
        data[2],
        data[3],
        data[4],
        data[5],
        data[6],
        w1 = widths[0],
        w2 = widths[1],
        w3 = widths[2],
        w4 = widths[3],
        w5 = widths[4],
        w6 = widths[5],
        w7 = widths[6],
    );
}

const fn get_schedule_widths() -> [usize; 7] {
    [24, 6, 4, 3, 4, 6, 24]
}

fn get_cell_details(by_slot: &HashMap<Slot, Vec<&Breaker>>, slot: Option<Slot>) -> (String, String) {
    let Some(slot) = slot else {
        return (String::new(), String::new());
    };

    let Some(breakers) = by_slot.get(&slot) else {
        return (String::from("[empty]"), String::from("-"));
    };

    if breakers.len() > 1 {
        let summary = breakers
            .iter()
            .map(|b| match b.rating_amps {
                Some(amps) => format!("{}:{amps}A", b.sub_slot),
                None => format!("{}:{}", b.sub_slot, b.breaker_type),
            })
            .collect::<Vec<_>>()
            .join(" / ");
        return (format!("tandem ({summary})"), String::from("[TAND]"));
    }

    let breaker = breakers[0];
    if breaker.slot_start != slot {
        return (String::from("(2-pole)"), String::from("[  | ]"));
    }

    let amps = match (breaker.breaker_type, breaker.rating_amps) {
        (BreakerType::Spd, None) => String::from("[ SPD]"),
        (_, Some(amps)) => format!("[{amps:>3}A]"),
        (_, None) => String::from("-"),
    };
    let label = breaker
        .label_override
        .clone()
        .unwrap_or_else(|| format!("[{}]", breaker.breaker_type));

    (label, amps)
}

#[cfg(test)]
mod tests {
    use kabel_core::{
        db::{
            self,
            queries::panel::get_panel_details,
            repositories::{breaker::add_breaker, panel::add_panel},
        },
        domain::{
            breaker::{NewBreaker, PoleCount, SubSlot},
            panel::NewPanel,
            wiring::WiringSpec,
        },
    };

    use super::*;

    #[test]
    fn schedule_column_widths_are_equal() {
        let widths = get_schedule_widths();
        assert_eq!(widths[0], widths[6]);
        assert_eq!(widths[1], widths[5]);
        assert_eq!(widths[2], widths[4]);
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
        assert!(lines[2].contains("1   A   2"));
        assert!(lines[2].contains("[empty]"));
        assert!(lines[3].contains("3   B"));
        assert!(!lines[3].contains('4'));
    }

    #[test]
    fn format_panel_schedule_renders_installed_breakers_without_panicking() {
        let conn = db::open_in_memory().expect("in-memory db should open");
        let panel = add_panel(
            &conn,
            &NewPanel {
                code: String::from("MAIN"),
                name: String::from("Main"),
                zone: None,
                location: None,
                bus_rating_amps: 200,
                main_breaker_amps: Some(200),
                slot_count: 6,
                plug_on_neutral: true,
                parent_breaker_id: None,
                feeder_wiring: WiringSpec::default(),
                feeder_status: None,
                notes: None,
            },
        )
        .unwrap();

        add_breaker(
            &conn,
            &NewBreaker {
                panel_id: panel.id,
                slot_start: Slot::new(1).unwrap(),
                sub_slot: SubSlot::Full,
                pole_count: PoleCount::Two,
                rating_amps: Some(100),
                breaker_type: BreakerType::SubpanelFeed,
                plug_on_neutral: false,
                label_override: Some(String::from("MAIN-FEED -> SUB1")),
                box_label_override: None,
                notes: None,
            },
        )
        .unwrap();

        add_breaker(
            &conn,
            &NewBreaker {
                panel_id: panel.id,
                slot_start: Slot::new(2).unwrap(),
                sub_slot: SubSlot::Full,
                pole_count: PoleCount::Two,
                rating_amps: None,
                breaker_type: BreakerType::Spd,
                plug_on_neutral: true,
                label_override: None,
                box_label_override: None,
                notes: None,
            },
        )
        .unwrap();

        add_breaker(
            &conn,
            &NewBreaker {
                panel_id: panel.id,
                slot_start: Slot::new(5).unwrap(),
                sub_slot: SubSlot::A,
                pole_count: PoleCount::One,
                rating_amps: Some(20),
                breaker_type: BreakerType::Standard,
                plug_on_neutral: false,
                label_override: None,
                box_label_override: None,
                notes: None,
            },
        )
        .unwrap();
        add_breaker(
            &conn,
            &NewBreaker {
                panel_id: panel.id,
                slot_start: Slot::new(5).unwrap(),
                sub_slot: SubSlot::B,
                pole_count: PoleCount::One,
                rating_amps: Some(15),
                breaker_type: BreakerType::Standard,
                plug_on_neutral: false,
                label_override: None,
                box_label_override: None,
                notes: None,
            },
        )
        .unwrap();

        let details = get_panel_details(&conn, "MAIN").unwrap();
        let schedule = format_panel_schedule(&details);

        assert!(schedule.contains("MAIN-FEED -> SUB1  [100A]     1   A   2     [ SPD]  [spd]"));
        assert!(schedule.contains("(2-pole)  [  | ]     3   B   4     [  | ]  (2-pole)"));
        assert!(schedule.contains("tandem (a:20A / b:15A)  [TAND]     5   A   6       -     [empty]"));
    }
}
