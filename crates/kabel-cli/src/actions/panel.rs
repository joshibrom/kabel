use kabel_core::db::{self, Connection, models::Panel};

use crate::{actions::ActionResult, cmd::PanelAddCommandArgs};

pub fn add(conn: &Connection, args: PanelAddCommandArgs) -> ActionResult {
    let panel = Panel::new(args.id, args.name)
        .with_location(args.location)
        .with_bus_rating_amps(args.bus_amps)
        .with_voltage(args.voltage)
        .with_phases(args.phases)
        .with_slot_count(args.slots)
        .with_parent_breaker(args.parent)
        .with_notes(args.notes);
    db::repositories::panel::add_panel(conn, &panel)?;

    println!("Created panel '{}' (id '{}')", panel.name, panel.id);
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
            id: Some(String::from("main")),
            name: String::from("Main Panel"),
            bus_amps: 200,
            voltage: String::from("120/240V"),
            phases: 1,
            slots: 40,
            location: Some(String::from("Shop")),
            notes: None,
        };

        add(&conn, args).expect("panel add should succeed");

        let stored = get_panel(&conn, String::from("main"))
            .expect("query should succeed")
            .expect("panel should exist");
        assert_eq!(stored.name, "Main Panel");
        assert_eq!(stored.bus_rating_amps, 200);
        assert_eq!(stored.slot_count, 40);
    }
}
