use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    db::{
        DatabaseError,
        repositories::{ActionResult, breaker::get_breaker_by_id, get_enum, get_opt_enum},
    },
    domain::{
        DbKey, Timestamps,
        branch_circuit::{
            BranchCircuit, CircuitWarning, NewBranchCircuit, validate_breaker_attachment,
        },
        wiring::WiringSpec,
    },
};

const CIRCUIT_COLUMNS: &str = "id, breaker_id, panel_id, tag, name, short_name, voltage, \
    wire_gauge, conductor_material, cable_type, conductor_count, raceway, \
    termination, status, zone, location, notes, created_at, updated_at";

const PREFIXED_CIRCUIT_COLUMNS: &str = "c.id, c.breaker_id, c.panel_id, c.tag, c.name, \
    c.short_name, c.voltage, c.wire_gauge, c.conductor_material, c.cable_type, \
    c.conductor_count, c.raceway, c.termination, c.status, c.zone, c.location, \
    c.notes, c.created_at, c.updated_at";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedCircuit {
    pub circuit: BranchCircuit,
    pub warnings: Vec<CircuitWarning>,
}

fn row_to_circuit(row: &Row<'_>) -> rusqlite::Result<BranchCircuit> {
    Ok(BranchCircuit {
        id: row.get(0)?,
        breaker_id: row.get(1)?,
        panel_id: row.get(2)?,
        tag: row.get(3)?,
        name: row.get(4)?,
        short_name: row.get(5)?,
        voltage: get_enum(row, 6)?,
        branch_wiring: WiringSpec {
            wire_gauge: get_opt_enum(row, 7)?,
            conductor_material: Some(get_enum(row, 8)?),
            cable_type: get_opt_enum(row, 9)?,
            conductor_count: row.get(10)?,
            raceway: row.get(11)?,
        },
        termination: row.get(12)?,
        branch_status: get_enum(row, 13)?,
        zone: row.get(14)?,
        location: row.get(15)?,
        notes: row.get(16)?,
        timestamps: Timestamps {
            created_at: row.get(17)?,
            updated_at: row.get(18)?,
        },
    })
}

pub fn get_circuits(conn: &Connection) -> ActionResult<Vec<BranchCircuit>> {
    let sql = format!("SELECT {CIRCUIT_COLUMNS} FROM branch_circuits ORDER BY panel_id, tag");
    let mut stmt = conn.prepare(&sql)?;
    let circuits = stmt
        .query_map([], row_to_circuit)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(circuits)
}

pub fn get_circuits_for_panel(
    conn: &Connection,
    panel_id: DbKey,
) -> ActionResult<Vec<BranchCircuit>> {
    let sql =
        format!("SELECT {CIRCUIT_COLUMNS} FROM branch_circuits WHERE panel_id = ?1 ORDER BY tag");
    let mut stmt = conn.prepare(&sql)?;
    let circuits = stmt
        .query_map(params![panel_id], row_to_circuit)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(circuits)
}

pub fn get_circuit_by_id(conn: &Connection, id: DbKey) -> ActionResult<Option<BranchCircuit>> {
    let sql = format!("SELECT {CIRCUIT_COLUMNS} FROM branch_circuits WHERE id = ?1");
    Ok(conn
        .query_row(&sql, params![id], row_to_circuit)
        .optional()?)
}

pub fn get_circuit_by_breaker(
    conn: &Connection,
    breaker_id: DbKey,
) -> ActionResult<Option<BranchCircuit>> {
    let sql = format!("SELECT {CIRCUIT_COLUMNS} FROM branch_circuits WHERE breaker_id = ?1");
    Ok(conn
        .query_row(&sql, params![breaker_id], row_to_circuit)
        .optional()?)
}

/// Looks up a circuit by numeric ID or `<PANEL.code>-<CIRCUIT.tag>` (e.g. `SUB1-C01`).
pub fn get_circuit(conn: &Connection, identifier: &str) -> ActionResult<Option<BranchCircuit>> {
    if let Ok(id) = identifier.parse::<DbKey>()
        && let Some(circuit) = get_circuit_by_id(conn, id)?
    {
        return Ok(Some(circuit));
    }

    let sql = format!(
        "SELECT {PREFIXED_CIRCUIT_COLUMNS}
         FROM branch_circuits c
         JOIN panels p ON p.id = c.panel_id
         WHERE (p.code || '-' || c.tag) = ?1"
    );
    Ok(conn
        .query_row(&sql, params![identifier], row_to_circuit)
        .optional()?)
}

/// Computes the next sequential `C01`, `C02`, ... tag for `panel_id`.
pub fn next_circuit_tag(conn: &Connection, panel_id: DbKey) -> ActionResult<String> {
    let mut stmt = conn.prepare("SELECT tag FROM branch_circuits WHERE panel_id = ?1")?;
    let tags = stmt
        .query_map(params![panel_id], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;

    let max_num = tags
        .iter()
        .filter_map(|tag| tag.strip_prefix('C')?.parse::<u32>().ok())
        .max()
        .unwrap_or(0);

    Ok(format!("C{:02}", max_num + 1))
}

pub fn add_circuit(conn: &Connection, circuit: &NewBranchCircuit) -> ActionResult<SavedCircuit> {
    circuit.validate()?;

    let breaker =
        get_breaker_by_id(conn, circuit.breaker_id)?.ok_or_else(|| DatabaseError::NotFound {
            entity: "breaker",
            key: circuit.breaker_id.to_string(),
        })?;
    let panel_id = breaker.panel_id;
    let warnings =
        validate_breaker_attachment(None, circuit.voltage, &circuit.branch_wiring, &breaker)?;

    let tag = match &circuit.tag {
        Some(tag) => tag.clone(),
        None => next_circuit_tag(conn, panel_id)?,
    };

    let wire_gauge = circuit.branch_wiring.wire_gauge.map(|g| g.to_string());
    let conductor_material = circuit
        .branch_wiring
        .conductor_material
        .unwrap_or_default()
        .to_string();
    let cable_type = circuit.branch_wiring.cable_type.map(|c| c.to_string());

    conn.execute(
        "INSERT INTO branch_circuits (
            breaker_id, panel_id, tag, name, short_name, voltage,
            wire_gauge, conductor_material, cable_type, conductor_count, raceway,
            termination, status, zone, location, notes
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
        params![
            circuit.breaker_id,
            panel_id,
            tag,
            circuit.name,
            circuit.short_name,
            circuit.voltage.to_string(),
            wire_gauge,
            conductor_material,
            cable_type,
            circuit.branch_wiring.conductor_count,
            circuit.branch_wiring.raceway,
            circuit.termination,
            circuit.branch_status.to_string(),
            circuit.zone,
            circuit.location,
            circuit.notes,
        ],
    )?;

    let id = conn.last_insert_rowid();
    let saved = get_circuit_by_id(conn, id)?.ok_or_else(|| DatabaseError::NotFound {
        entity: "branch_circuit",
        key: id.to_string(),
    })?;

    Ok(SavedCircuit {
        circuit: saved,
        warnings,
    })
}

pub fn update_circuit(conn: &Connection, circuit: &BranchCircuit) -> ActionResult<SavedCircuit> {
    circuit.validate()?;

    let breaker =
        get_breaker_by_id(conn, circuit.breaker_id)?.ok_or_else(|| DatabaseError::NotFound {
            entity: "breaker",
            key: circuit.breaker_id.to_string(),
        })?;
    let warnings = validate_breaker_attachment(
        Some(circuit.panel_id),
        circuit.voltage,
        &circuit.branch_wiring,
        &breaker,
    )?;

    let wire_gauge = circuit.branch_wiring.wire_gauge.map(|g| g.to_string());
    let conductor_material = circuit
        .branch_wiring
        .conductor_material
        .unwrap_or_default()
        .to_string();
    let cable_type = circuit.branch_wiring.cable_type.map(|c| c.to_string());

    let updated = conn.execute(
        "UPDATE branch_circuits
        SET breaker_id = ?1,
            panel_id = ?2,
            tag = ?3,
            name = ?4,
            short_name = ?5,
            voltage = ?6,
            wire_gauge = ?7,
            conductor_material = ?8,
            cable_type = ?9,
            conductor_count = ?10,
            raceway = ?11,
            termination = ?12,
            status = ?13,
            zone = ?14,
            location = ?15,
            notes = ?16
        WHERE id = ?17",
        params![
            circuit.breaker_id,
            circuit.panel_id,
            circuit.tag,
            circuit.name,
            circuit.short_name,
            circuit.voltage.to_string(),
            wire_gauge,
            conductor_material,
            cable_type,
            circuit.branch_wiring.conductor_count,
            circuit.branch_wiring.raceway,
            circuit.termination,
            circuit.branch_status.to_string(),
            circuit.zone,
            circuit.location,
            circuit.notes,
            circuit.id,
        ],
    )?;

    if updated == 0 {
        return Err(DatabaseError::NotFound {
            entity: "branch_circuit",
            key: circuit.id.to_string(),
        });
    }

    let saved = get_circuit_by_id(conn, circuit.id)?.ok_or_else(|| DatabaseError::NotFound {
        entity: "branch_circuit",
        key: circuit.id.to_string(),
    })?;

    Ok(SavedCircuit {
        circuit: saved,
        warnings,
    })
}

pub fn delete_circuit(conn: &Connection, id: DbKey) -> ActionResult<()> {
    let deleted = conn.execute("DELETE FROM branch_circuits WHERE id = ?1", params![id])?;
    if deleted == 0 {
        return Err(DatabaseError::NotFound {
            entity: "branch_circuit",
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
            repositories::{breaker::add_breaker, panel::add_panel},
        },
        domain::{
            branch_circuit::{CircuitValidationError, Voltage},
            breaker::{BreakerType, NewBreaker, PoleCount, SubSlot},
            panel::NewPanel,
            wiring::{CableType, ConductorMaterial, InstallStatus, WireGauge},
        },
    };

    use super::*;

    fn setup_panel_and_breakers(conn: &Connection) -> (DbKey, DbKey, DbKey) {
        let panel = add_panel(
            conn,
            &NewPanel {
                code: String::from("SUB1"),
                name: String::from("Shop Subpanel"),
                zone: Some(String::from("SHOP")),
                location: None,
                bus_rating_amps: 125,
                main_breaker_amps: None,
                slot_count: 24,
                plug_on_neutral: true,
                parent_breaker_id: None,
                feeder_wiring: WiringSpec::default(),
                feeder_status: None,
                notes: None,
            },
        )
        .unwrap();

        let b1 = add_breaker(
            conn,
            &NewBreaker {
                panel_id: panel.id,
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

        let b2 = add_breaker(
            conn,
            &NewBreaker {
                panel_id: panel.id,
                slot_start: 2.try_into().expect("slot position should be valid"),
                sub_slot: SubSlot::Full,
                pole_count: PoleCount::Two,
                rating_amps: Some(30),
                breaker_type: BreakerType::Standard,
                plug_on_neutral: false,
                label_override: None,
                box_label_override: None,
                notes: None,
            },
        )
        .unwrap();

        (panel.id, b1.id, b2.id)
    }

    #[test]
    fn add_auto_tags_and_round_trips_circuits() {
        let conn = db::open_in_memory().unwrap();
        let (panel_id, b1_id, b2_id) = setup_panel_and_breakers(&conn);

        let c1 = add_circuit(
            &conn,
            &NewBranchCircuit {
                breaker_id: b1_id,
                tag: None,
                name: String::from("15A Lighting Circuit"),
                short_name: Some(String::from("LTG")),
                voltage: Voltage::V120,
                branch_wiring: WiringSpec {
                    wire_gauge: Some(WireGauge::Awg14),
                    conductor_material: Some(ConductorMaterial::Copper),
                    cable_type: Some(CableType::NmB),
                    conductor_count: Some(2),
                    raceway: Some(String::from("1/2\" EMT")),
                },
                termination: Some(String::from("hardwired")),
                branch_status: InstallStatus::Energized,
                zone: Some(String::from("SHOP")),
                location: Some(String::from("Overhead")),
                notes: None,
            },
        )
        .unwrap();

        assert_eq!(c1.circuit.panel_id, panel_id);
        assert_eq!(c1.circuit.tag, "C01");
        assert!(c1.warnings.is_empty());

        let c2 = add_circuit(
            &conn,
            &NewBranchCircuit {
                breaker_id: b2_id,
                tag: None,
                name: String::from("Table Saw"),
                short_name: Some(String::from("SAW")),
                voltage: Voltage::V240,
                branch_wiring: WiringSpec {
                    wire_gauge: Some(WireGauge::Awg12),
                    conductor_material: Some(ConductorMaterial::Copper),
                    cable_type: Some(CableType::Thhn),
                    conductor_count: Some(3),
                    raceway: Some(String::from("3/4\" EMT")),
                },
                termination: Some(String::from("6-20R")),
                branch_status: InstallStatus::Planned,
                zone: None,
                location: None,
                notes: None,
            },
        )
        .unwrap();

        assert_eq!(c2.circuit.panel_id, panel_id);
        assert_eq!(c2.circuit.tag, "C02");
        assert_eq!(
            c2.warnings,
            vec![CircuitWarning::AmpacityExceeded {
                breaker_amps: 30,
                max_wire_amps: 20
            }]
        );

        assert_eq!(
            get_circuit(&conn, "SUB1-C01").unwrap(),
            Some(c1.circuit.clone())
        );
        assert_eq!(
            get_circuit_by_breaker(&conn, b2_id).unwrap(),
            Some(c2.circuit.clone())
        );
        assert_eq!(
            get_circuits_for_panel(&conn, panel_id).unwrap(),
            vec![c1.circuit.clone(), c2.circuit.clone()]
        );

        let mut updated = c2.circuit.clone();
        updated.branch_wiring.wire_gauge = Some(WireGauge::Awg10);
        let saved = update_circuit(&conn, &updated).unwrap();
        assert!(saved.warnings.is_empty());
        assert_eq!(
            saved.circuit.branch_wiring.wire_gauge,
            Some(WireGauge::Awg10)
        );

        delete_circuit(&conn, saved.circuit.id).unwrap();
        assert_eq!(get_circuits(&conn).unwrap(), vec![c1.circuit]);
    }

    #[test]
    fn add_circuit_rejects_underpoled_240v_and_missing_breaker() {
        let conn = db::open_in_memory().unwrap();
        let (_panel_id, b1_id, _) = setup_panel_and_breakers(&conn);

        let err = add_circuit(
            &conn,
            &NewBranchCircuit {
                breaker_id: b1_id,
                tag: None,
                name: String::from("Invalid 240V"),
                short_name: None,
                voltage: Voltage::V240,
                branch_wiring: WiringSpec::default(),
                termination: None,
                branch_status: InstallStatus::Planned,
                zone: None,
                location: None,
                notes: None,
            },
        );
        assert!(matches!(
            err,
            Err(DatabaseError::CircuitValidation(
                CircuitValidationError::TwoPoleRequiredForVoltage(Voltage::V240)
            ))
        ));

        let missing = delete_circuit(&conn, 9999);
        assert!(matches!(
            missing,
            Err(DatabaseError::NotFound {
                entity: "branch_circuit",
                ..
            })
        ));
    }
}
