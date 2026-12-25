use kabel_core::{
    db::{self, Connection},
    domain::{breaker::ConsumesSlots, panel::NewPanel, wiring::WiringSpec},
};

use crate::{actions::ActionResult, cmd::PanelAddCommandArgs, presentation};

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
                ps.panel.zone.unwrap_or_else(|| "-".into()),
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
                if let Some(parent) = ps.parent_feed {
                    let amps = match parent.rating_amps {
                        Some(n) => format!(" ({n})"),
                        None => String::new(),
                    };
                    format!(
                        "{}:{}{}",
                        parent.panel_code,
                        parent
                            .occupied_slots()
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<String>>()
                            .join("-"),
                        amps
                    )
                } else {
                    "-".into()
                },
                ps.panel.location.unwrap_or_else(|| "-".into()),
            ]
        })
        .collect();

    Ok(Some(presentation::table::format_table(headers, rows)))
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
                slot_start: 1,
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
        assert!(all_table.contains("MAIN:1-3 (100)"));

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
                slot_start: 1,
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
}
