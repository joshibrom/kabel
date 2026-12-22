use rusqlite::{Connection, OptionalExtension, params};

use crate::db::{
    models::Panel,
    repositories::{ActionResult, collect_rows},
};

pub fn get_panels(conn: &Connection) -> ActionResult<Vec<Panel>> {
    let mut stmt = conn.prepare("SELECT * FROM panels")?;
    collect_rows(stmt.query([])?)
}

pub fn get_panel(conn: &Connection, id: String) -> ActionResult<Option<Panel>> {
    Ok(conn
        .query_one("SELECT * FROM panels WHERE id = ?1", params![id], |row| {
            row.try_into()
        })
        .optional()?)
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

pub fn update_panel(conn: &Connection, panel: &Panel) -> ActionResult<()> {
    conn.execute(
        "UPDATE panels
        SET name = ?1,
            location = ?2,
            bus_rating_amps = ?3,
            voltage = ?4,
            phases = ?5,
            slot_count = ?6,
            parent_breaker_id = ?7,
            notes = ?8
        WHERE id = ?9",
        params![
            panel.name,
            panel.location,
            panel.bus_rating_amps,
            panel.voltage,
            panel.phases,
            panel.slot_count,
            panel.parent_breaker_id,
            panel.notes,
            panel.id,
        ],
    )?;
    Ok(())
}

pub fn delete_panel(conn: &Connection, panel: &Panel) -> ActionResult<()> {
    conn.execute("DELETE FROM panels WHERE id = ?1", params![panel.id])?;
    Ok(())
}
