use std::fmt::{Display, Write as _};

use kabel_core::{
    db::{
        self, Connection,
        queries::panel::{PanelDetails, ParentFeedSummary},
    },
    domain::{breaker::ConsumesSlots, leg::Leg, panel::NewPanel, slot::Slot, wiring::WiringSpec},
};

use crate::{
    actions::ActionResult,
    cmd::{PanelAddCommandArgs, PanelUpdateCommandArgs},
    presentation,
};

pub fn add(conn: &Connection, args: PanelAddCommandArgs) -> ActionResult {
    let new_panel = NewPanel {
        code: args.code,
        name: args.name,
        zone: args.zone,
        location: args.location,
        bus_rating_amps: args.bus_amps,
        main_breaker_amps: args.main_amps,
        slot_count: args.slots,
        plug_on_neutral: args.plug_on_neutral,
        parent_breaker_id: args.parent,
        feeder_wiring: WiringSpec::default(),
        feeder_status: None,
        notes: args.notes,
    };
    let panel = db::repositories::panel::add_panel(conn, &new_panel)?;

    println!(
        "Created panel '{}' [{}] (id {})",
        panel.name, panel.code, panel.id
    );
    Ok(())
}

pub fn update(conn: &Connection, args: PanelUpdateCommandArgs) -> ActionResult {
    let mut panel = db::repositories::panel::get_panel(conn, &args.panel_id)?.ok_or_else(|| {
        db::DatabaseError::NotFound {
            entity: "panel",
            key: args.panel_id,
        }
    })?;

    let mut changed = false;
    changed |= apply_required_field(&mut panel.code, args.code);
    changed |= apply_required_field(&mut panel.name, args.name);
    changed |= apply_opt_field(&mut panel.zone, args.zone, args.clear_zone);
    changed |= apply_required_field(&mut panel.bus_rating_amps, args.bus_amps);
    changed |= apply_opt_field(&mut panel.main_breaker_amps, args.main_amps, args.mlo);
    changed |= apply_required_field(&mut panel.slot_count, args.slots);
    changed |= apply_opt_field(&mut panel.location, args.location, args.clear_location);
    changed |= apply_opt_field(&mut panel.notes, args.notes, args.clear_notes);

    if args.pon {
        panel.plug_on_neutral = true;
        changed = true;
    } else if args.no_pon {
        panel.plug_on_neutral = false;
        changed = true;
    }

    if args.top_level {
        panel.parent_breaker_id = None;
        panel.feeder_wiring = WiringSpec::default();
        panel.feeder_status = None;
        changed = true;
    } else if let Some(parent_id) = args.parent {
        panel.parent_breaker_id = Some(parent_id);
        changed = true;
    }

    if !changed {
        anyhow::bail!("no update options specified; see `kabel panel update --help`");
    }

    let panel = db::repositories::panel::update_panel(conn, &panel)?;

    println!(
        "Updated panel '{}' [{}] (id {})",
        panel.name, panel.code, panel.id
    );
    Ok(())
}

fn apply_required_field<T>(target: &mut T, value: Option<T>) -> bool {
    if let Some(val) = value {
        *target = val;
        true
    } else {
        false
    }
}

fn apply_opt_field<T>(target: &mut Option<T>, value: Option<T>, clear: bool) -> bool {
    if clear {
        *target = None;
        true
    } else if let Some(val) = value {
        *target = Some(val);
        true
    } else {
        false
    }
}

pub fn delete(conn: &Connection, panel_id: String) -> ActionResult {
    let panel = db::repositories::panel::get_panel(conn, &panel_id)?.ok_or_else(|| {
        db::DatabaseError::NotFound {
            entity: "panel",
            key: panel_id,
        }
    })?;
    db::repositories::panel::delete_panel(conn, panel.id)?;

    println!(
        "Deleted panel '{}' [{}] (id {})",
        panel.name, panel.code, panel.id
    );
    Ok(())
}

pub fn list(conn: &Connection, panel_id: Option<String>) -> ActionResult {
    match format_list(conn, panel_id.as_deref())? {
        Some(table) => print!("{table}"),
        None => match panel_id {
            Some(scope) => println!("No subpanels fed by '{scope}'."),
            None => println!("No panels found."),
        },
    }

    Ok(())
}

fn format_list(conn: &Connection, panel_id: Option<&str>) -> anyhow::Result<Option<String>> {
    let summary = db::queries::panel::list_panel_summaries(conn, panel_id)?;
    if summary.is_empty() {
        return Ok(None);
    }

    const N_COLS: usize = 9;
    let headers: [&str; N_COLS] = [
        "ID", "CODE", "NAME", "ZONE", "BUS/MAIN", "SLOTS", "PON", "FED BY", "LOCATION",
    ];
    let rows: Vec<[String; N_COLS]> = summary
        .into_iter()
        .map(|ps| {
            [
                ps.panel.id.to_string(),
                ps.panel.code,
                ps.panel.name,
                s_or_nil_mark(ps.panel.zone.as_deref()).to_owned(),
                format!(
                    "{} / {}",
                    ps.panel.bus_rating_amps,
                    ps.panel
                        .main_breaker_amps
                        .map_or("MLO".into(), |amps| amps.to_string())
                ),
                format!("{}/{}", ps.used_slots, ps.panel.slot_count),
                if ps.panel.plug_on_neutral {
                    "yes".into()
                } else {
                    "no".into()
                },
                ps.parent_feed
                    .as_ref()
                    .map_or_else(|| "-".into(), format_parent_feed),
                s_or_nil_mark(ps.panel.location.as_deref()).to_owned(),
            ]
        })
        .collect();

    Ok(Some(presentation::table::format_table(headers, rows)))
}

pub fn show(conn: &Connection, panel_id: String) -> ActionResult {
    let details = db::queries::panel::get_panel_details(conn, &panel_id)?;
    print!("{}", format_show_header(&details));
    println!("\n\nSCHEDULE:");
    println!("{}", format_panel_schedule(&details));
    Ok(())
}

fn format_show_header(details: &PanelDetails) -> String {
    let panel = &details.summary.panel;
    let main_rating = panel
        .main_breaker_amps
        .map_or_else(|| String::from("MLO"), |amps| format!("{amps}A"));

    let mut out = String::new();
    let _ = writeln!(out, "{} [{}] (id {})", panel.name, panel.code, panel.id);
    let _ = writeln!(
        out,
        "Zone: {} | Location: {}",
        s_or_nil_mark(panel.zone.as_deref()),
        s_or_nil_mark(panel.location.as_deref()),
    );
    let _ = writeln!(
        out,
        "Bus: {}A | Main: {} | Slots: {}/{} used | PoN: {}",
        panel.bus_rating_amps,
        main_rating,
        details.summary.used_slots,
        panel.slot_count,
        if panel.plug_on_neutral { "yes" } else { "no" },
    );

    if let Some(ref feed) = details.summary.parent_feed {
        let mut feeder_specs = format_feeder_specs(&panel.feeder_wiring);
        if let Some(status) = panel.feeder_status {
            feeder_specs.push(format!("[{status}]"));
        }
        if feeder_specs.is_empty() {
            let _ = writeln!(out, "Fed by: {}", format_parent_feed(feed));
        } else {
            let _ = writeln!(
                out,
                "Fed by: {} — {}",
                format_parent_feed(feed),
                feeder_specs.join(" ")
            );
        }
    }

    if let Some(ref notes) = panel.notes {
        let _ = writeln!(out, "Notes: {notes}");
    }

    out
}

fn format_parent_feed(parent: &ParentFeedSummary) -> String {
    let slots = parent
        .occupied_slots()
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<String>>()
        .join("-");
    match parent.rating_amps {
        Some(amps) => format!("{}:{slots} ({amps}A)", parent.panel_code),
        None => format!("{}:{slots}", parent.panel_code),
    }
}

fn format_feeder_specs(wiring: &WiringSpec) -> Vec<String> {
    let mut parts = Vec::new();
    if let Some(gauge) = wiring.wire_gauge {
        parts.push(format!("{gauge} AWG"));
    }
    if let Some(material) = wiring.conductor_material {
        parts.push(material.to_string());
    }
    if let Some(cable) = wiring.cable_type {
        parts.push(cable.to_string());
    }
    if let Some(count) = wiring.conductor_count {
        parts.push(format!("{count}-cond"));
    }
    if let Some(ref raceway) = wiring.raceway {
        parts.push(raceway.clone());
    }
    parts
}

fn format_panel_schedule(details: &PanelDetails) -> String {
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
                format!(" {} ", Leg::from(left_slot)),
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

fn s_or_nil_mark(s: Option<&str>) -> &str {
    s.unwrap_or("-")
}

#[cfg(test)]
mod tests {
    use kabel_core::{
        db::{
            self,
            repositories::{breaker::add_breaker, panel::get_panel},
        },
        domain::breaker::{BreakerType, NewBreaker, PoleCount, SubSlot},
    };

    use super::*;

    #[test]
    fn add_inserts_panel_into_in_memory_database() {
        let conn = db::open_in_memory().expect("in-memory db should open");
        let args = PanelAddCommandArgs {
            parent: None,
            code: String::from("MAIN"),
            name: String::from("Main Panel"),
            zone: Some(String::from("SHOP")),
            bus_amps: 200,
            main_amps: Some(200),
            slots: 40,
            plug_on_neutral: true,
            location: Some(String::from("North Wall")),
            notes: None,
        };

        add(&conn, args).expect("panel add should succeed");

        let stored = get_panel(&conn, "MAIN")
            .expect("query should succeed")
            .expect("panel should exist");
        assert_eq!(stored.name, "Main Panel");
        assert_eq!(stored.bus_rating_amps, 200);
        assert_eq!(stored.main_breaker_amps, Some(200));
        assert_eq!(stored.slot_count, 40);
        assert!(stored.plug_on_neutral);
    }

    #[test]
    fn format_list_handles_empty_and_scoped_panel_tables() {
        let conn = db::open_in_memory().expect("in-memory db should open");
        assert_eq!(format_list(&conn, None).unwrap(), None);

        add(
            &conn,
            PanelAddCommandArgs {
                parent: None,
                code: String::from("MAIN"),
                name: String::from("Main Service"),
                zone: None,
                bus_amps: 200,
                main_amps: Some(200),
                slots: 40,
                plug_on_neutral: true,
                location: Some(String::from("North Wall")),
                notes: None,
            },
        )
        .unwrap();
        let main = get_panel(&conn, "MAIN").unwrap().unwrap();
        assert_eq!(format_list(&conn, Some("MAIN")).unwrap(), None);

        let feeder = add_breaker(
            &conn,
            &NewBreaker {
                panel_id: main.id,
                slot_start: Slot::new(1).unwrap(),
                sub_slot: SubSlot::Full,
                pole_count: PoleCount::Two,
                rating_amps: Some(100),
                breaker_type: BreakerType::SubpanelFeed,
                plug_on_neutral: false,
                label_override: None,
                box_label_override: None,
                notes: None,
            },
        )
        .unwrap();

        add(
            &conn,
            PanelAddCommandArgs {
                parent: Some(feeder.id),
                code: String::from("SUB1"),
                name: String::from("Shop Subpanel"),
                zone: Some(String::from("SHOP")),
                bus_amps: 125,
                main_amps: None,
                slots: 24,
                plug_on_neutral: false,
                location: None,
                notes: None,
            },
        )
        .unwrap();

        let all_table = format_list(&conn, None).unwrap().unwrap();
        assert!(all_table.contains("MAIN  Main Service"));
        assert!(all_table.contains("200 / 200"));
        assert!(all_table.contains("2/40"));
        assert!(all_table.contains("125 / MLO"));
        assert!(all_table.contains("MAIN:1-3 (100A)"));

        let scoped_table = format_list(&conn, Some("MAIN")).unwrap().unwrap();
        assert!(!scoped_table.contains("Main Service"));
        assert!(scoped_table.contains("Shop Subpanel"));
    }

    #[test]
    fn delete_removes_unused_panel_and_rejects_missing_or_restricted_panel() {
        let conn = db::open_in_memory().expect("in-memory db should open");

        let missing = delete(&conn, String::from("NOPE")).unwrap_err();
        assert!(
            missing
                .downcast_ref::<db::DatabaseError>()
                .is_some_and(|err| matches!(
                    err,
                    db::DatabaseError::NotFound {
                        entity: "panel",
                        ..
                    }
                ))
        );

        add(
            &conn,
            PanelAddCommandArgs {
                parent: None,
                code: String::from("MAIN"),
                name: String::from("Main Service"),
                zone: None,
                bus_amps: 200,
                main_amps: Some(200),
                slots: 40,
                plug_on_neutral: true,
                location: None,
                notes: None,
            },
        )
        .unwrap();
        let main = get_panel(&conn, "MAIN").unwrap().unwrap();

        let feeder = add_breaker(
            &conn,
            &NewBreaker {
                panel_id: main.id,
                slot_start: Slot::new(1).unwrap(),
                sub_slot: SubSlot::Full,
                pole_count: PoleCount::Two,
                rating_amps: Some(100),
                breaker_type: BreakerType::SubpanelFeed,
                plug_on_neutral: false,
                label_override: None,
                box_label_override: None,
                notes: None,
            },
        )
        .unwrap();

        add(
            &conn,
            PanelAddCommandArgs {
                parent: Some(feeder.id),
                code: String::from("SUB1"),
                name: String::from("Shop Subpanel"),
                zone: None,
                bus_amps: 125,
                main_amps: None,
                slots: 24,
                plug_on_neutral: false,
                location: None,
                notes: None,
            },
        )
        .unwrap();

        let restricted = delete(&conn, String::from("MAIN")).unwrap_err();
        assert!(
            restricted
                .downcast_ref::<db::DatabaseError>()
                .is_some_and(|err| matches!(
                    err,
                    db::DatabaseError::DeleteRestricted {
                        entity: "panel",
                        ..
                    }
                ))
        );

        // Deleting SUB1 leaves only the unused feeder breaker in MAIN, which cascades cleanly.
        delete(&conn, String::from("SUB1")).unwrap();
        assert_eq!(get_panel(&conn, "SUB1").unwrap(), None);

        delete(&conn, main.id.to_string()).unwrap();
        assert_eq!(get_panel(&conn, "MAIN").unwrap(), None);
    }

    fn base_update_args(panel_id: &str) -> PanelUpdateCommandArgs {
        PanelUpdateCommandArgs {
            panel_id: panel_id.to_owned(),
            parent: None,
            top_level: false,
            code: None,
            name: None,
            zone: None,
            clear_zone: false,
            bus_amps: None,
            main_amps: None,
            mlo: false,
            slots: None,
            pon: false,
            no_pon: false,
            location: None,
            clear_location: false,
            notes: None,
            clear_notes: false,
        }
    }

    #[test]
    fn update_modifies_and_clears_panel_fields() {
        use kabel_core::domain::{panel::NewPanel, wiring::InstallStatus};

        let conn = db::open_in_memory().expect("in-memory db should open");

        add(
            &conn,
            PanelAddCommandArgs {
                parent: None,
                code: String::from("MAIN"),
                name: String::from("Main Service"),
                zone: Some(String::from("HOME")),
                bus_amps: 200,
                main_amps: Some(200),
                slots: 40,
                plug_on_neutral: true,
                location: Some(String::from("Garage")),
                notes: Some(String::from("Primary")),
            },
        )
        .unwrap();
        let main = get_panel(&conn, "MAIN").unwrap().unwrap();
        let feeder = add_breaker(
            &conn,
            &NewBreaker {
                panel_id: main.id,
                slot_start: Slot::new(1).unwrap(),
                sub_slot: SubSlot::Full,
                pole_count: PoleCount::Two,
                rating_amps: Some(100),
                breaker_type: BreakerType::SubpanelFeed,
                plug_on_neutral: false,
                label_override: None,
                box_label_override: None,
                notes: None,
            },
        )
        .unwrap();

        let sub = db::repositories::panel::add_panel(
            &conn,
            &NewPanel {
                code: String::from("SUB1"),
                name: String::from("Shop Sub"),
                zone: Some(String::from("SHOP")),
                location: Some(String::from("West Wall")),
                bus_rating_amps: 125,
                main_breaker_amps: Some(125),
                slot_count: 24,
                plug_on_neutral: true,
                parent_breaker_id: Some(feeder.id),
                feeder_wiring: WiringSpec::default(),
                feeder_status: Some(InstallStatus::Planned),
                notes: Some(String::from("Old note")),
            },
        )
        .unwrap();

        update(
            &conn,
            PanelUpdateCommandArgs {
                code: Some(String::from("SUB2")),
                name: Some(String::from("CNC Sub")),
                clear_zone: true,
                bus_amps: Some(150),
                mlo: true,
                slots: Some(30),
                no_pon: true,
                clear_location: true,
                clear_notes: true,
                top_level: true,
                ..base_update_args("SUB1")
            },
        )
        .unwrap();

        let updated = db::repositories::panel::get_panel_by_id(&conn, sub.id)
            .unwrap()
            .unwrap();
        assert_eq!(updated.code, "SUB2");
        assert_eq!(updated.name, "CNC Sub");
        assert_eq!(updated.zone, None);
        assert_eq!(updated.bus_rating_amps, 150);
        assert_eq!(updated.main_breaker_amps, None);
        assert_eq!(updated.slot_count, 30);
        assert!(!updated.plug_on_neutral);
        assert_eq!(updated.location, None);
        assert_eq!(updated.notes, None);
        assert_eq!(updated.parent_breaker_id, None);
        assert_eq!(updated.feeder_status, None);

        // Re-attaching to feeder and enabling PoN works too.
        update(
            &conn,
            PanelUpdateCommandArgs {
                parent: Some(feeder.id),
                pon: true,
                main_amps: Some(100),
                zone: Some(String::from("CNC")),
                location: Some(String::from("Bay 2")),
                notes: Some(String::from("Updated")),
                ..base_update_args("SUB2")
            },
        )
        .unwrap();

        let reattached = get_panel(&conn, "SUB2").unwrap().unwrap();
        assert_eq!(reattached.parent_breaker_id, Some(feeder.id));
        assert!(reattached.plug_on_neutral);
        assert_eq!(reattached.main_breaker_amps, Some(100));
        assert_eq!(reattached.zone.as_deref(), Some("CNC"));
        assert_eq!(reattached.location.as_deref(), Some("Bay 2"));
        assert_eq!(reattached.notes.as_deref(), Some("Updated"));
    }

    #[test]
    fn update_rejects_noop_and_missing_panel() {
        let conn = db::open_in_memory().expect("in-memory db should open");

        let missing = update(
            &conn,
            PanelUpdateCommandArgs {
                name: Some(String::from("Test")),
                ..base_update_args("NOPE")
            },
        )
        .unwrap_err();
        assert!(
            missing
                .downcast_ref::<db::DatabaseError>()
                .is_some_and(|err| matches!(
                    err,
                    db::DatabaseError::NotFound {
                        entity: "panel",
                        ..
                    }
                ))
        );

        add(
            &conn,
            PanelAddCommandArgs {
                parent: None,
                code: String::from("MAIN"),
                name: String::from("Main"),
                zone: None,
                bus_amps: 200,
                main_amps: Some(200),
                slots: 40,
                plug_on_neutral: true,
                location: None,
                notes: None,
            },
        )
        .unwrap();

        let noop = update(&conn, base_update_args("MAIN")).unwrap_err();
        assert!(noop.to_string().contains("no update options specified"));
    }

    #[test]
    fn format_show_header_renders_top_level_and_subpanel_headers() {
        use kabel_core::domain::{
            panel::NewPanel,
            wiring::{CableType, ConductorMaterial, InstallStatus, WireGauge},
        };

        let conn = db::open_in_memory().expect("in-memory db should open");

        add(
            &conn,
            PanelAddCommandArgs {
                parent: None,
                code: String::from("MAIN"),
                name: String::from("Main Service"),
                zone: None,
                bus_amps: 200,
                main_amps: Some(200),
                slots: 40,
                plug_on_neutral: true,
                location: Some(String::from("Garage")),
                notes: None,
            },
        )
        .unwrap();
        let main = get_panel(&conn, "MAIN").unwrap().unwrap();
        let feeder = add_breaker(
            &conn,
            &NewBreaker {
                panel_id: main.id,
                slot_start: Slot::new(1).unwrap(),
                sub_slot: SubSlot::Full,
                pole_count: PoleCount::Two,
                rating_amps: Some(100),
                breaker_type: BreakerType::SubpanelFeed,
                plug_on_neutral: false,
                label_override: None,
                box_label_override: None,
                notes: None,
            },
        )
        .unwrap();

        let sub = db::repositories::panel::add_panel(
            &conn,
            &NewPanel {
                code: String::from("SUB1"),
                name: String::from("Shop Subpanel"),
                zone: Some(String::from("SHOP")),
                location: Some(String::from("West Wall")),
                bus_rating_amps: 125,
                main_breaker_amps: None,
                slot_count: 24,
                plug_on_neutral: false,
                parent_breaker_id: Some(feeder.id),
                feeder_wiring: WiringSpec {
                    wire_gauge: Some(WireGauge::Awg2),
                    conductor_material: Some(ConductorMaterial::Aluminum),
                    cable_type: Some(CableType::Se),
                    conductor_count: Some(4),
                    raceway: Some(String::from("1-1/4\" EMT")),
                },
                feeder_status: Some(InstallStatus::RoughedIn),
                notes: Some(String::from("Shop feed")),
            },
        )
        .unwrap();

        let main_details = db::queries::panel::get_panel_details(&conn, "MAIN").unwrap();
        let main_header = format_show_header(&main_details);
        assert_eq!(
            main_header,
            format!(
                "Main Service [MAIN] (id {})\n\
                 Zone: - | Location: Garage\n\
                 Bus: 200A | Main: 200A | Slots: 2/40 used | PoN: yes\n",
                main.id
            )
        );

        let sub_details = db::queries::panel::get_panel_details(&conn, "SUB1").unwrap();
        let sub_header = format_show_header(&sub_details);
        assert_eq!(
            sub_header,
            format!(
                "Shop Subpanel [SUB1] (id {})\n\
                 Zone: SHOP | Location: West Wall\n\
                 Bus: 125A | Main: MLO | Slots: 0/24 used | PoN: no\n\
                 Fed by: MAIN:1-3 (100A) — 2 AWG aluminum SER 4-cond 1-1/4\" EMT [roughed_in]\n\
                 Notes: Shop feed\n",
                sub.id
            )
        );
    }

    #[test]
    fn schedule_column_widths_are_equal() {
        let widths = get_schedule_widths();
        assert_eq!(widths[0], widths[4]);
        assert_eq!(widths[1], widths[3]);
    }

    #[test]
    fn format_panel_schedule_handles_even_and_odd_slot_counts() {
        let conn = db::open_in_memory().expect("in-memory db should open");
        add(
            &conn,
            PanelAddCommandArgs {
                parent: None,
                code: String::from("ODD3"),
                name: String::from("Three Slot"),
                zone: None,
                bus_amps: 100,
                main_amps: None,
                slots: 3,
                plug_on_neutral: false,
                location: None,
                notes: None,
            },
        )
        .unwrap();

        let details = db::queries::panel::get_panel_details(&conn, "ODD3").unwrap();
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
