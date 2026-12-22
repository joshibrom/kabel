use kabel_core::{
    db::{self, models::Panel},
    storage::config::Config,
};

use crate::{actions::ActionResult, cmd::PanelAddCommandArgs};

pub fn add(args: PanelAddCommandArgs) -> ActionResult {
    let panel = Panel::new(args.id, args.name)
        .with_location(args.location)
        .with_bus_rating_amps(args.bus_amps)
        .with_voltage(args.voltage)
        .with_phases(args.phases)
        .with_slot_count(args.slots)
        .with_parent_breaker(args.parent)
        .with_notes(args.notes);
    let conn = Config::load()?.open_database(None)?;
    db::repositories::panel::add_panel(&conn, &panel)?;

    println!("Created panel '{}' (id '{}')", panel.name, panel.id);
    Ok(())
}
