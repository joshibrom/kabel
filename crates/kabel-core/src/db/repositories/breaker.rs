use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    db::{
        DatabaseError,
        repositories::{ActionResult, get_enum, panel::get_panel_by_id},
    },
    domain::{
        DbKey, Timestamps,
        breaker::{Breaker, NewBreaker, PoleCount, SubSlot, validate_panel_placement},
    },
};

const BREAKER_COLUMNS: &str = "id, panel_id, slot_start, sub_slot, pole_count, \
    rating_amps, breaker_type, plug_on_neutral, label_override, \
    box_label_override, notes, created_at, updated_at";

fn row_to_breaker(row: &Row<'_>) -> rusqlite::Result<Breaker> {
    let raw_poles: u32 = row.get(4)?;
    let pole_count = PoleCount::try_from(raw_poles).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(4, rusqlite::types::Type::Integer, Box::new(err))
    })?;

    Ok(Breaker {
        id: row.get(0)?,
        panel_id: row.get(1)?,
        slot_start: row.get(2)?,
        sub_slot: get_enum(row, 3)?,
        pole_count,
        rating_amps: row.get(5)?,
        breaker_type: get_enum(row, 6)?,
        plug_on_neutral: row.get(7)?,
        label_override: row.get(8)?,
        box_label_override: row.get(9)?,
        notes: row.get(10)?,
        timestamps: Timestamps {
            created_at: row.get(11)?,
            updated_at: row.get(12)?,
        },
    })
}

/// Lists all breakers across all panels, ordered by `panel_id`, `slot_start`, and `sub_slot`.
///
/// ## Errors
///
/// Returns a [`DatabaseError`] if the query fails or stored enum values are invalid.
pub fn get_breakers(conn: &Connection) -> ActionResult<Vec<Breaker>> {
    let sql =
        format!("SELECT {BREAKER_COLUMNS} FROM breakers ORDER BY panel_id, slot_start, sub_slot");
    let mut stmt = conn.prepare(&sql)?;
    let breakers = stmt
        .query_map([], row_to_breaker)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(breakers)
}

pub fn get_breakers_for_panel(conn: &Connection, panel_id: DbKey) -> ActionResult<Vec<Breaker>> {
    let sql = format!(
        "SELECT {BREAKER_COLUMNS} FROM breakers WHERE panel_id = ?1 ORDER BY slot_start, sub_slot"
    );
    let mut stmt = conn.prepare(&sql)?;
    let breakers = stmt
        .query_map(params![panel_id], row_to_breaker)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(breakers)
}

pub fn get_breaker_by_id(conn: &Connection, id: DbKey) -> ActionResult<Option<Breaker>> {
    let sql = format!("SELECT {BREAKER_COLUMNS} FROM breakers WHERE id = ?1");
    Ok(conn
        .query_row(&sql, params![id], row_to_breaker)
        .optional()?)
}

pub fn get_breaker_by_slot(
    conn: &Connection,
    panel_id: DbKey,
    slot_start: u32,
    sub_slot: SubSlot,
) -> ActionResult<Option<Breaker>> {
    let sql = format!(
        "SELECT {BREAKER_COLUMNS} FROM breakers
         WHERE panel_id = ?1 AND slot_start = ?2 AND sub_slot = ?3"
    );
    Ok(conn
        .query_row(
            &sql,
            params![panel_id, slot_start, sub_slot.to_string()],
            row_to_breaker,
        )
        .optional()?)
}

pub fn add_breaker(conn: &Connection, breaker: &NewBreaker) -> ActionResult<Breaker> {
    breaker.validate()?;

    let panel =
        get_panel_by_id(conn, breaker.panel_id)?.ok_or_else(|| DatabaseError::NotFound {
            entity: "panel",
            key: breaker.panel_id.to_string(),
        })?;
    let existing = get_breakers_for_panel(conn, panel.id)?;
    validate_panel_placement(
        breaker,
        breaker.sub_slot,
        breaker.plug_on_neutral,
        panel.slot_count,
        panel.plug_on_neutral,
        &existing,
        None,
    )?;

    conn.execute(
        "INSERT INTO breakers (
            panel_id, slot_start, sub_slot, pole_count, rating_amps,
            breaker_type, plug_on_neutral, label_override, box_label_override, notes
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            breaker.panel_id,
            breaker.slot_start,
            breaker.sub_slot.to_string(),
            breaker.pole_count as u32,
            breaker.rating_amps,
            breaker.breaker_type.to_string(),
            breaker.plug_on_neutral,
            breaker.label_override,
            breaker.box_label_override,
            breaker.notes,
        ],
    )?;

    let id = conn.last_insert_rowid();
    get_breaker_by_id(conn, id)?.ok_or_else(|| DatabaseError::NotFound {
        entity: "breaker",
        key: id.to_string(),
    })
}

pub fn update_breaker(conn: &Connection, breaker: &Breaker) -> ActionResult<Breaker> {
    breaker.validate()?;

    let panel =
        get_panel_by_id(conn, breaker.panel_id)?.ok_or_else(|| DatabaseError::NotFound {
            entity: "panel",
            key: breaker.panel_id.to_string(),
        })?;
    let existing = get_breakers_for_panel(conn, panel.id)?;
    validate_panel_placement(
        breaker,
        breaker.sub_slot,
        breaker.plug_on_neutral,
        panel.slot_count,
        panel.plug_on_neutral,
        &existing,
        Some(breaker.id),
    )?;

    let updated = conn.execute(
        "UPDATE breakers
        SET panel_id = ?1,
            slot_start = ?2,
            sub_slot = ?3,
            pole_count = ?4,
            rating_amps = ?5,
            breaker_type = ?6,
            plug_on_neutral = ?7,
            label_override = ?8,
            box_label_override = ?9,
            notes = ?10
        WHERE id = ?11",
        params![
            breaker.panel_id,
            breaker.slot_start,
            breaker.sub_slot.to_string(),
            breaker.pole_count as u32,
            breaker.rating_amps,
            breaker.breaker_type.to_string(),
            breaker.plug_on_neutral,
            breaker.label_override,
            breaker.box_label_override,
            breaker.notes,
            breaker.id,
        ],
    )?;

    if updated == 0 {
        return Err(DatabaseError::NotFound {
            entity: "breaker",
            key: breaker.id.to_string(),
        });
    }

    get_breaker_by_id(conn, breaker.id)?.ok_or_else(|| DatabaseError::NotFound {
        entity: "breaker",
        key: breaker.id.to_string(),
    })
}

pub fn delete_breaker(conn: &Connection, id: DbKey) -> ActionResult<()> {
    let deleted = conn.execute("DELETE FROM breakers WHERE id = ?1", params![id])?;
    if deleted == 0 {
        return Err(DatabaseError::NotFound {
            entity: "breaker",
            key: id.to_string(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::{
        db::{self, repositories::panel::add_panel},
        domain::{
            breaker::{BreakerType, BreakerValidationError},
            panel::NewPanel,
            wiring::WiringSpec,
        },
    };

    use super::*;

    fn create_test_panel(conn: &Connection, plug_on_neutral: bool, slot_count: u32) -> DbKey {
        add_panel(
            conn,
            &NewPanel {
                code: String::from("MAIN"),
                name: String::from("Main Panel"),
                zone: Some(String::from("SHOP")),
                location: None,
                bus_rating_amps: 200,
                main_breaker_amps: Some(200),
                slot_count,
                plug_on_neutral,
                parent_breaker_id: None,
                feeder_wiring: WiringSpec::default(),
                feeder_status: None,
                notes: None,
            },
        )
        .expect("panel insert should succeed")
        .id
    }

    #[test]
    fn add_get_update_and_delete_breaker_round_trip() {
        let conn = db::open_in_memory().expect("in-memory db should open");
        let panel_id = create_test_panel(&conn, true, 20);

        let standard = add_breaker(
            &conn,
            &NewBreaker {
                panel_id,
                slot_start: 1.try_into().expect("slot position should be valid"),
                sub_slot: SubSlot::Full,
                pole_count: PoleCount::One,
                rating_amps: Some(20),
                breaker_type: BreakerType::DualFunction,
                plug_on_neutral: true,
                label_override: None,
                box_label_override: None,
                notes: Some(String::from("Bench outlets")),
            },
        )
        .expect("standard breaker should insert");

        let spd = add_breaker(
            &conn,
            &NewBreaker {
                panel_id,
                slot_start: 2.try_into().expect("slot position should be valid"),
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
        .expect("SPD should insert");

        assert_eq!(spd.rating_amps, None);
        assert_eq!(spd.breaker_type, BreakerType::Spd);
        assert_eq!(
            get_breaker_by_slot(&conn, panel_id, 2, SubSlot::Full).unwrap(),
            Some(spd.clone())
        );
        assert_eq!(
            get_breakers_for_panel(&conn, panel_id).unwrap(),
            vec![standard.clone(), spd.clone()]
        );
        assert_eq!(
            get_breakers(&conn).unwrap(),
            vec![standard.clone(), spd.clone()]
        );

        let mut updated = standard.clone();
        updated.rating_amps = Some(15);
        updated.breaker_type = BreakerType::Standard;
        let saved = update_breaker(&conn, &updated).expect("update should succeed");
        assert_eq!(saved.rating_amps, Some(15));
        assert_eq!(saved.breaker_type, BreakerType::Standard);

        delete_breaker(&conn, saved.id).expect("delete should succeed");
        assert_eq!(get_breaker_by_id(&conn, saved.id).unwrap(), None);
    }

    #[test]
    fn add_breaker_enforces_slot_overlaps_tandems_and_pon() {
        let conn = db::open_in_memory().expect("in-memory db should open");
        let panel_id = create_test_panel(&conn, false, 12);

        add_breaker(
            &conn,
            &NewBreaker {
                panel_id,
                slot_start: 1.try_into().expect("slot position should be valid"),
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

        let overlap = add_breaker(
            &conn,
            &NewBreaker {
                panel_id,
                slot_start: 3.try_into().expect("slot position should be valid"),
                sub_slot: SubSlot::Full,
                pole_count: PoleCount::One,
                rating_amps: Some(20),
                breaker_type: BreakerType::Standard,
                plug_on_neutral: false,
                label_override: None,
                box_label_override: None,
                notes: None,
            },
        );
        assert!(matches!(
            overlap,
            Err(DatabaseError::BreakerValidation(
                BreakerValidationError::SlotOverlap { slot: 3, .. }
            ))
        ));

        let pon_rejected = add_breaker(
            &conn,
            &NewBreaker {
                panel_id,
                slot_start: 2.try_into().expect("slot position should be valid"),
                sub_slot: SubSlot::Full,
                pole_count: PoleCount::Two,
                rating_amps: None,
                breaker_type: BreakerType::Spd,
                plug_on_neutral: true,
                label_override: None,
                box_label_override: None,
                notes: None,
            },
        );
        assert!(matches!(
            pon_rejected,
            Err(DatabaseError::BreakerValidation(
                BreakerValidationError::PlugOnNeutralNotSupported
            ))
        ));
    }

    #[test]
    fn update_and_delete_missing_breaker_return_not_found() {
        let conn = db::open_in_memory().expect("in-memory db should open");
        let panel_id = create_test_panel(&conn, true, 12);
        let mut breaker = add_breaker(
            &conn,
            &NewBreaker {
                panel_id,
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
        delete_breaker(&conn, breaker.id).unwrap();

        breaker.id = 9999;
        assert!(matches!(
            update_breaker(&conn, &breaker),
            Err(DatabaseError::NotFound {
                entity: "breaker",
                ..
            })
        ));
        assert!(matches!(
            delete_breaker(&conn, 9999),
            Err(DatabaseError::NotFound {
                entity: "breaker",
                ..
            })
        ));
    }
}
