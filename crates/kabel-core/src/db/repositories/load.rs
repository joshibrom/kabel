use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    db::{
        DatabaseError,
        repositories::{
            ActionResult, breaker::get_breaker_by_id, circuit::get_circuit_by_id,
        },
    },
    domain::{
        DbKey, Timestamps,
        circuit_load::{CircuitLoad, LoadWarning, NewCircuitLoad, check_circuit_capacity},
    },
};

const LOAD_COLUMNS: &str = "id, circuit_id, name, quantity, watts_each, amps_each, \
    continuous, notes, created_at, updated_at";

#[derive(Debug, Clone, PartialEq)]
pub struct SavedLoad {
    pub load: CircuitLoad,
    pub warnings: Vec<LoadWarning>,
}

fn row_to_load(row: &Row<'_>) -> rusqlite::Result<CircuitLoad> {
    Ok(CircuitLoad {
        id: row.get(0)?,
        circuit_id: row.get(1)?,
        name: row.get(2)?,
        quantity: row.get(3)?,
        watts_each: row.get(4)?,
        amps_each: row.get(5)?,
        continuous: row.get(6)?,
        notes: row.get(7)?,
        timestamps: Timestamps {
            created_at: row.get(8)?,
            updated_at: row.get(9)?,
        },
    })
}

pub fn get_loads_for_circuit(
    conn: &Connection,
    circuit_id: DbKey,
) -> ActionResult<Vec<CircuitLoad>> {
    let sql = format!("SELECT {LOAD_COLUMNS} FROM circuit_loads WHERE circuit_id = ?1 ORDER BY id");
    let mut stmt = conn.prepare(&sql)?;
    let loads = stmt
        .query_map(params![circuit_id], row_to_load)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(loads)
}

pub fn get_load_by_id(conn: &Connection, id: DbKey) -> ActionResult<Option<CircuitLoad>> {
    let sql = format!("SELECT {LOAD_COLUMNS} FROM circuit_loads WHERE id = ?1");
    Ok(conn
        .query_row(&sql, params![id], row_to_load)
        .optional()?)
}

pub fn add_load(conn: &Connection, load: &NewCircuitLoad) -> ActionResult<SavedLoad> {
    load.validate()?;

    let circuit =
        get_circuit_by_id(conn, load.circuit_id)?.ok_or_else(|| DatabaseError::NotFound {
            entity: "branch_circuit",
            key: load.circuit_id.to_string(),
        })?;
    let breaker = get_breaker_by_id(conn, circuit.breaker_id)?;

    conn.execute(
        "INSERT INTO circuit_loads (
            circuit_id, name, quantity, watts_each, amps_each, continuous, notes
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            load.circuit_id,
            load.name,
            load.quantity,
            load.watts_each,
            load.amps_each,
            load.continuous,
            load.notes,
        ],
    )?;

    let id = conn.last_insert_rowid();
    let saved = get_load_by_id(conn, id)?.ok_or_else(|| DatabaseError::NotFound {
        entity: "circuit_load",
        key: id.to_string(),
    })?;

    let loads = get_loads_for_circuit(conn, circuit.id)?;
    let warnings = check_circuit_capacity(
        &loads,
        circuit.voltage,
        breaker.and_then(|b| b.rating_amps),
    )?;

    Ok(SavedLoad {
        load: saved,
        warnings,
    })
}

pub fn update_load(conn: &Connection, load: &CircuitLoad) -> ActionResult<SavedLoad> {
    load.validate()?;

    let circuit =
        get_circuit_by_id(conn, load.circuit_id)?.ok_or_else(|| DatabaseError::NotFound {
            entity: "branch_circuit",
            key: load.circuit_id.to_string(),
        })?;
    let breaker = get_breaker_by_id(conn, circuit.breaker_id)?;

    let updated = conn.execute(
        "UPDATE circuit_loads
        SET circuit_id = ?1,
            name = ?2,
            quantity = ?3,
            watts_each = ?4,
            amps_each = ?5,
            continuous = ?6,
            notes = ?7
        WHERE id = ?8",
        params![
            load.circuit_id,
            load.name,
            load.quantity,
            load.watts_each,
            load.amps_each,
            load.continuous,
            load.notes,
            load.id,
        ],
    )?;

    if updated == 0 {
        return Err(DatabaseError::NotFound {
            entity: "circuit_load",
            key: load.id.to_string(),
        });
    }

    let saved = get_load_by_id(conn, load.id)?.ok_or_else(|| DatabaseError::NotFound {
        entity: "circuit_load",
        key: load.id.to_string(),
    })?;

    let loads = get_loads_for_circuit(conn, circuit.id)?;
    let warnings = check_circuit_capacity(
        &loads,
        circuit.voltage,
        breaker.and_then(|b| b.rating_amps),
    )?;

    Ok(SavedLoad {
        load: saved,
        warnings,
    })
}

pub fn delete_load(conn: &Connection, id: DbKey) -> ActionResult<()> {
    let deleted = conn.execute("DELETE FROM circuit_loads WHERE id = ?1", params![id])?;
    if deleted == 0 {
        return Err(DatabaseError::NotFound {
            entity: "circuit_load",
            key: id.to_string(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::{
        db::{
            self,
            repositories::{breaker::add_breaker, circuit::add_circuit, panel::add_panel},
        },
        domain::{
            branch_circuit::{NewBranchCircuit, Voltage},
            breaker::{BreakerType, NewBreaker, PoleCount, SubSlot},
            panel::NewPanel,
            wiring::{InstallStatus, WiringSpec},
        },
    };

    use super::*;

    fn setup_15a_120v_circuit(conn: &Connection) -> DbKey {
        let panel = add_panel(
            conn,
            &NewPanel {
                code: String::from("SUB1"),
                name: String::from("Shop Subpanel"),
                zone: Some(String::from("SHOP")),
                location: None,
                bus_rating_amps: 100,
                main_breaker_amps: None,
                slot_count: 20,
                plug_on_neutral: true,
                parent_breaker_id: None,
                feeder_wiring: WiringSpec::default(),
                feeder_status: None,
                notes: None,
            },
        )
        .unwrap();

        let breaker = add_breaker(
            conn,
            &NewBreaker {
                panel_id: panel.id,
                slot_start: 1,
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
            conn,
            &NewBranchCircuit {
                breaker_id: breaker.id,
                tag: None,
                name: String::from("15A General"),
                short_name: Some(String::from("GEN")),
                voltage: Voltage::V120,
                branch_wiring: WiringSpec::default(),
                termination: None,
                branch_status: InstallStatus::Planned,
                zone: None,
                location: None,
                notes: None,
            },
        )
        .unwrap()
        .circuit
        .id
    }

    #[test]
    fn add_get_update_delete_loads_and_warn_on_overload() {
        let conn = db::open_in_memory().unwrap();
        let circuit_id = setup_15a_120v_circuit(&conn);

        let lights = add_load(
            &conn,
            &NewCircuitLoad {
                circuit_id,
                name: String::from("LED Shop Lights"),
                quantity: 12,
                watts_each: Some(40),
                amps_each: None,
                continuous: true, // 480W @ 120V = 4A * 1.25 = 5A effective
                notes: None,
            },
        )
        .unwrap();
        assert!(lights.warnings.is_empty());

        let dust_vac = add_load(
            &conn,
            &NewCircuitLoad {
                circuit_id,
                name: String::from("Shop Vac"),
                quantity: 1,
                watts_each: None,
                amps_each: Some(11.0),
                continuous: false, // 5A + 11A = 16A effective > 15A breaker
                notes: Some(String::from("Intermittent")),
            },
        )
        .unwrap();
        assert_eq!(
            dust_vac.warnings,
            vec![LoadWarning::CircuitCapacityExceeded {
                effective_amps: 16.0,
                breaker_amps: 15,
            }]
        );

        assert_eq!(
            get_loads_for_circuit(&conn, circuit_id).unwrap(),
            vec![lights.load.clone(), dust_vac.load.clone()]
        );

        let mut modified = dust_vac.load.clone();
        modified.amps_each = Some(9.5); // 5A + 9.5A = 14.5A <= 15A
        let updated = update_load(&conn, &modified).unwrap();
        assert!(updated.warnings.is_empty());
        assert_eq!(updated.load.amps_each, Some(9.5));

        delete_load(&conn, updated.load.id).unwrap();
        assert_eq!(get_load_by_id(&conn, updated.load.id).unwrap(), None);
    }

    #[test]
    fn missing_circuit_or_load_returns_not_found() {
        let conn = db::open_in_memory().unwrap();

        let missing_circuit = add_load(
            &conn,
            &NewCircuitLoad {
                circuit_id: 9999,
                name: String::from("Orphan"),
                quantity: 1,
                watts_each: Some(100),
                amps_each: None,
                continuous: false,
                notes: None,
            },
        );
        assert!(matches!(
            missing_circuit,
            Err(DatabaseError::NotFound {
                entity: "branch_circuit",
                ..
            })
        ));

        let missing_delete = delete_load(&conn, 9999);
        assert!(matches!(
            missing_delete,
            Err(DatabaseError::NotFound {
                entity: "circuit_load",
                ..
            })
        ));
    }
}
