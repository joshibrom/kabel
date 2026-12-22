use rusqlite::{Connection, params};

use crate::db::{
    models::Panel,
    repositories::{ActionResult, collect_rows},
};

pub fn get_panels(conn: &Connection) -> ActionResult<Vec<Panel>> {
    let mut stmt = conn.prepare("SELECT * FROM panels")?;
    collect_rows(stmt.query([])?)
}

pub fn add_panel(conn: &Connection, panel: &Panel) -> ActionResult<()> {
    conn.execute(
        "INSERT INTO panels
        (id, name, location, bus_rating_amps, voltage, phases, slot_count, parent_breaker_id, notes)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            panel.id,
            panel.name,
            panel.location,
            panel.bus_rating_amps,
            panel.voltage,
            panel.phases,
            panel.slot_count,
            panel.parent_breaker_id,
            panel.notes
        ],
    )?;
    Ok(())
}
