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

pub fn list(conn: &Connection, panel_id: Option<String>) -> ActionResult {
    let summary = db::queries::panel::list_panel_summaries(conn, panel_id.as_deref())?;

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

    if !rows.is_empty() {
        presentation::table::print_table(headers, rows);
    } else {
        println!("No panels found.");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use kabel_core::db::{self, repositories::panel::get_panel};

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
}
