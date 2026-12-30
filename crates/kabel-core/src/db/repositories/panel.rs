use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    db::{
        DatabaseError,
        repositories::{ActionResult, breaker::get_breakers_for_panel, get_opt_enum},
    },
    domain::{
        DbKey, Timestamps,
        panel::{NewPanel, Panel},
        wiring::WiringSpec,
    },
};

const PANEL_COLUMNS: &str = "id, code, name, zone, location, bus_rating_amps, \
    main_breaker_amps, slot_count, plug_on_neutral, parent_breaker_id, \
    feeder_wire_gauge, feeder_conductor_material, feeder_cable_type, \
    feeder_conductor_count, feeder_raceway, feeder_status, notes, \
    created_at, updated_at";

fn row_to_panel(row: &Row<'_>) -> rusqlite::Result<Panel> {
    Ok(Panel {
        id: row.get(0)?,
        code: row.get(1)?,
        name: row.get(2)?,
        zone: row.get(3)?,
        location: row.get(4)?,
        bus_rating_amps: row.get(5)?,
        main_breaker_amps: row.get(6)?,
        slot_count: row.get(7)?,
        plug_on_neutral: row.get(8)?,
        parent_breaker_id: row.get(9)?,
        feeder_wiring: WiringSpec {
            wire_gauge: get_opt_enum(row, 10)?,
            conductor_material: get_opt_enum(row, 11)?,
            cable_type: get_opt_enum(row, 12)?,
            conductor_count: row.get(13)?,
            raceway: row.get(14)?,
        },
        feeder_status: get_opt_enum(row, 15)?,
        notes: row.get(16)?,
        timestamps: Timestamps {
            created_at: row.get(17)?,
            updated_at: row.get(18)?,
        },
    })
}

pub fn get_panels(conn: &Connection) -> ActionResult<Vec<Panel>> {
    let sql = format!("SELECT {PANEL_COLUMNS} FROM panels ORDER BY id");
    let mut stmt = conn.prepare(&sql)?;
    let panels = stmt
        .query_map([], row_to_panel)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(panels)
}

pub fn get_panel_by_id(conn: &Connection, id: DbKey) -> ActionResult<Option<Panel>> {
    let sql = format!("SELECT {PANEL_COLUMNS} FROM panels WHERE id = ?1");
    Ok(conn.query_row(&sql, params![id], row_to_panel).optional()?)
}

/// Looks up a panel by numeric ID, short `code`, or full `name`.
pub fn get_panel(conn: &Connection, identifier: &str) -> ActionResult<Option<Panel>> {
    if let Ok(id) = identifier.parse::<DbKey>()
        && let Some(panel) = get_panel_by_id(conn, id)?
    {
        return Ok(Some(panel));
    }

    let sql = format!("SELECT {PANEL_COLUMNS} FROM panels WHERE code = ?1 OR name = ?1");
    Ok(conn
        .query_row(&sql, params![identifier], row_to_panel)
        .optional()?)
}

pub fn add_panel(conn: &Connection, panel: &NewPanel) -> ActionResult<Panel> {
    panel.validate()?;

    let wire_gauge = panel.feeder_wiring.wire_gauge.map(|g| g.to_string());
    let conductor_material = panel
        .feeder_wiring
        .conductor_material
        .map(|m| m.to_string());
    let cable_type = panel.feeder_wiring.cable_type.map(|c| c.to_string());
    let feeder_status = panel.feeder_status.map(|s| s.to_string());

    conn.execute(
        "INSERT INTO panels (
            code, name, zone, location, bus_rating_amps, main_breaker_amps,
            slot_count, plug_on_neutral, parent_breaker_id,
            feeder_wire_gauge, feeder_conductor_material, feeder_cable_type,
            feeder_conductor_count, feeder_raceway, feeder_status, notes
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
        params![
            panel.code,
            panel.name,
            panel.zone,
            panel.location,
            panel.bus_rating_amps,
            panel.main_breaker_amps,
            panel.slot_count,
            panel.plug_on_neutral,
            panel.parent_breaker_id,
            wire_gauge,
            conductor_material,
            cable_type,
            panel.feeder_wiring.conductor_count,
            panel.feeder_wiring.raceway,
            feeder_status,
            panel.notes,
        ],
    )?;

    let id = conn.last_insert_rowid();
    get_panel_by_id(conn, id)?.ok_or_else(|| DatabaseError::NotFound {
        entity: "panel",
        key: id.to_string(),
    })
}

pub fn update_panel(conn: &Connection, panel: &Panel) -> ActionResult<Panel> {
    panel.validate()?;
    let installed = get_breakers_for_panel(conn, panel.id)?;
    panel.validate_installed_breakers(&installed)?;

    let wire_gauge = panel.feeder_wiring.wire_gauge.map(|g| g.to_string());
    let conductor_material = panel
        .feeder_wiring
        .conductor_material
        .map(|m| m.to_string());
    let cable_type = panel.feeder_wiring.cable_type.map(|c| c.to_string());
    let feeder_status = panel.feeder_status.map(|s| s.to_string());

    let updated = conn.execute(
        "UPDATE panels
        SET code = ?1,
            name = ?2,
            zone = ?3,
            location = ?4,
            bus_rating_amps = ?5,
            main_breaker_amps = ?6,
            slot_count = ?7,
            plug_on_neutral = ?8,
            parent_breaker_id = ?9,
            feeder_wire_gauge = ?10,
            feeder_conductor_material = ?11,
            feeder_cable_type = ?12,
            feeder_conductor_count = ?13,
            feeder_raceway = ?14,
            feeder_status = ?15,
            notes = ?16
        WHERE id = ?17",
        params![
            panel.code,
            panel.name,
            panel.zone,
            panel.location,
            panel.bus_rating_amps,
            panel.main_breaker_amps,
            panel.slot_count,
            panel.plug_on_neutral,
            panel.parent_breaker_id,
            wire_gauge,
            conductor_material,
            cable_type,
            panel.feeder_wiring.conductor_count,
            panel.feeder_wiring.raceway,
            feeder_status,
            panel.notes,
            panel.id,
        ],
    )?;

    if updated == 0 {
        return Err(DatabaseError::NotFound {
            entity: "panel",
            key: panel.id.to_string(),
        });
    }

    get_panel_by_id(conn, panel.id)?.ok_or_else(|| DatabaseError::NotFound {
        entity: "panel",
        key: panel.id.to_string(),
    })
}

/// Deletes a panel by ID along with any unused breakers installed in it.
///
/// ## Errors
///
/// Returns [`DatabaseError::NotFound`] if no panel exists with `id`, or
/// [`DatabaseError::DeleteRestricted`] if any breaker in the panel still feeds
/// a branch circuit or downstream subpanel.
pub fn delete_panel(conn: &Connection, id: DbKey) -> ActionResult<()> {
    let deleted = match conn.execute("DELETE FROM panels WHERE id = ?1", params![id]) {
        Ok(count) => count,
        Err(rusqlite::Error::SqliteFailure(err, _))
            if err.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            return Err(DatabaseError::DeleteRestricted {
                entity: "panel",
                key: id.to_string(),
                reason: "it still has branch circuits or feeds downstream subpanels",
            });
        }
        Err(err) => return Err(err.into()),
    };
    if deleted == 0 {
        return Err(DatabaseError::NotFound {
            entity: "panel",
            key: id.to_string(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::{
        db,
        domain::wiring::{CableType, ConductorMaterial, InstallStatus, WireGauge},
    };

    use super::*;

    fn sample_main_panel() -> NewPanel {
        NewPanel {
            code: String::from("MAIN"),
            name: String::from("Main Service"),
            zone: Some(String::from("SHOP")),
            location: Some(String::from("North Wall")),
            bus_rating_amps: 200,
            main_breaker_amps: Some(200),
            slot_count: 40,
            plug_on_neutral: true,
            parent_breaker_id: None,
            feeder_wiring: WiringSpec::default(),
            feeder_status: None,
            notes: Some(String::from("Service entrance")),
        }
    }

    #[test]
    fn add_get_update_and_delete_panel_round_trip() {
        let conn = db::open_in_memory().expect("in-memory db should open");

        let created = add_panel(&conn, &sample_main_panel()).expect("insert should succeed");
        assert_eq!(created.code, "MAIN");
        assert_eq!(created.bus_rating_amps, 200);
        assert!(created.plug_on_neutral);
        assert!(created.timestamps.created_at.ends_with('Z'));

        assert_eq!(
            get_panel(&conn, &created.id.to_string()).unwrap(),
            Some(created.clone())
        );
        assert_eq!(get_panel(&conn, "MAIN").unwrap(), Some(created.clone()));
        assert_eq!(
            get_panel(&conn, "Main Service").unwrap(),
            Some(created.clone())
        );
        assert_eq!(get_panels(&conn).unwrap(), vec![created.clone()]);

        let mut modified = created.clone();
        modified.name = String::from("Shop Main Service");
        modified.main_breaker_amps = None;
        let updated = update_panel(&conn, &modified).expect("update should succeed");
        assert_eq!(updated.name, "Shop Main Service");
        assert_eq!(updated.main_breaker_amps, None);

        delete_panel(&conn, created.id).expect("delete should succeed");
        assert!(get_panels(&conn).unwrap().is_empty());
    }

    #[test]
    fn subpanel_feeder_wiring_and_status_round_trip_through_row_mapper() {
        let conn = db::open_in_memory().expect("in-memory db should open");
        let main = add_panel(&conn, &sample_main_panel()).expect("main panel should insert");

        conn.execute(
            "INSERT INTO breakers (panel_id, slot_start, pole_count, rating_amps, breaker_type)
             VALUES (?1, 1, 2, 100, 'subpanel_feed')",
            params![main.id],
        )
        .expect("feeder breaker should insert");
        let breaker_id = conn.last_insert_rowid();

        let subpanel = NewPanel {
            code: String::from("SUB1"),
            name: String::from("Shop Subpanel"),
            zone: Some(String::from("SHOP")),
            location: Some(String::from("West Wall")),
            bus_rating_amps: 125,
            main_breaker_amps: None,
            slot_count: 24,
            plug_on_neutral: true,
            parent_breaker_id: Some(breaker_id),
            feeder_wiring: WiringSpec {
                wire_gauge: Some(WireGauge::Awg2),
                conductor_material: Some(ConductorMaterial::Aluminum),
                cable_type: Some(CableType::Se),
                conductor_count: Some(4),
                raceway: Some(String::from("1-1/4\" EMT")),
            },
            feeder_status: Some(InstallStatus::RoughedIn),
            notes: None,
        };

        let created = add_panel(&conn, &subpanel).expect("subpanel should insert");
        assert_eq!(created.parent_breaker_id, Some(breaker_id));
        assert_eq!(created.feeder_wiring, subpanel.feeder_wiring);
        assert_eq!(created.feeder_status, Some(InstallStatus::RoughedIn));
    }

    #[test]
    fn update_and_delete_missing_panel_return_not_found() {
        let conn = db::open_in_memory().expect("in-memory db should open");
        let mut missing = add_panel(&conn, &sample_main_panel()).unwrap();
        delete_panel(&conn, missing.id).unwrap();

        missing.id = 9999;
        assert!(matches!(
            update_panel(&conn, &missing),
            Err(DatabaseError::NotFound {
                entity: "panel",
                ..
            })
        ));
        assert!(matches!(
            delete_panel(&conn, 9999),
            Err(DatabaseError::NotFound {
                entity: "panel",
                ..
            })
        ));
    }

    #[test]
    fn delete_panel_cascades_unused_breakers_and_restricts_active_circuits_or_subpanels() {
        use crate::{
            db::repositories::{
                breaker::{add_breaker, get_breakers_for_panel},
                circuit::add_circuit,
            },
            domain::{
                branch_circuit::{NewBranchCircuit, Voltage},
                breaker::{BreakerType, NewBreaker, PoleCount, SubSlot},
            },
        };

        let conn = db::open_in_memory().expect("in-memory db should open");
        let main = add_panel(&conn, &sample_main_panel()).unwrap();

        // Unused breaker should cascade-delete with the panel.
        add_breaker(
            &conn,
            &NewBreaker {
                panel_id: main.id,
                slot_start: 1.try_into().expect("slot position should be valid"),
                sub_slot: SubSlot::Full,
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
        delete_panel(&conn, main.id).unwrap();
        assert!(get_breakers_for_panel(&conn, main.id).unwrap().is_empty());

        // Panel with a branch circuit is restricted.
        let with_circuit = add_panel(&conn, &sample_main_panel()).unwrap();
        let circuit_breaker = add_breaker(
            &conn,
            &NewBreaker {
                panel_id: with_circuit.id,
                slot_start: 1.try_into().expect("slot position should be valid"),
                sub_slot: SubSlot::Full,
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
        add_circuit(
            &conn,
            &NewBranchCircuit {
                breaker_id: circuit_breaker.id,
                tag: None,
                name: String::from("Lighting"),
                short_name: None,
                voltage: Voltage::V120,
                branch_wiring: WiringSpec::default(),
                termination: None,
                branch_status: InstallStatus::Planned,
                zone: None,
                location: None,
                notes: None,
            },
        )
        .unwrap();

        assert!(matches!(
            delete_panel(&conn, with_circuit.id),
            Err(DatabaseError::DeleteRestricted {
                entity: "panel",
                ..
            })
        ));
        assert!(get_panel_by_id(&conn, with_circuit.id).unwrap().is_some());

        // Panel feeding a downstream subpanel is restricted.
        let feeder = add_breaker(
            &conn,
            &NewBreaker {
                panel_id: with_circuit.id,
                slot_start: 2.try_into().expect("slot position should be valid"),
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
        let sub = add_panel(
            &conn,
            &NewPanel {
                code: String::from("SUB1"),
                name: String::from("Subpanel"),
                zone: None,
                location: None,
                bus_rating_amps: 125,
                main_breaker_amps: None,
                slot_count: 24,
                plug_on_neutral: false,
                parent_breaker_id: Some(feeder.id),
                feeder_wiring: WiringSpec::default(),
                feeder_status: None,
                notes: None,
            },
        )
        .unwrap();

        assert!(matches!(
            delete_panel(&conn, with_circuit.id),
            Err(DatabaseError::DeleteRestricted {
                entity: "panel",
                ..
            })
        ));
        delete_panel(&conn, sub.id).unwrap();
    }

    #[test]
    fn update_panel_rejects_shrinking_slots_or_disabling_pon_with_installed_breakers() {
        use crate::{
            db::repositories::breaker::add_breaker,
            domain::{
                breaker::{BreakerType, NewBreaker, PoleCount, SubSlot},
                panel::PanelValidationError,
            },
        };

        let conn = db::open_in_memory().expect("in-memory db should open");
        let panel = add_panel(&conn, &sample_main_panel()).unwrap();

        // 2-pole PoN breaker at slot 19 occupies [19, 21].
        add_breaker(
            &conn,
            &NewBreaker {
                panel_id: panel.id,
                slot_start: 19.try_into().expect("slot position should be valid"),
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

        let mut shrunk = panel.clone();
        shrunk.slot_count = 20;
        assert!(matches!(
            update_panel(&conn, &shrunk),
            Err(DatabaseError::PanelValidation(
                PanelValidationError::SlotsBelowInstalledBreaker {
                    new_slots: 20,
                    occupied_slot: 21,
                }
            ))
        ));

        let mut non_pon = panel;
        non_pon.plug_on_neutral = false;
        assert!(matches!(
            update_panel(&conn, &non_pon),
            Err(DatabaseError::PanelValidation(
                PanelValidationError::PlugOnNeutralInUse
            ))
        ));
    }
}
