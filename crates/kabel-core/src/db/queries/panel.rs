//! Read-model queries for listing and summarizing panels and subpanels.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;

use crate::{
    db::{self, DatabaseError},
    domain::{
        DbKey,
        breaker::{Breaker, ConsumesSlots, PoleCount},
        leg::Slot,
        panel::Panel,
    },
};

/// Parent feeder breaker metadata for a subpanel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParentFeedSummary {
    /// Database ID of the upstream panel containing the feeder breaker.
    pub panel_id: DbKey,
    /// Short code of the upstream panel (e.g. `MAIN`).
    pub panel_code: String,
    /// Starting 1-indexed slot number of the feeder breaker on the upstream panel.
    pub slot_start: Slot,
    /// Number of poles occupied by the feeder breaker (`1` or `2`).
    pub pole_count: PoleCount,
    /// Optional amperage rating of the feeder breaker.
    pub rating_amps: Option<u32>,
}

impl ConsumesSlots for ParentFeedSummary {
    fn slot_start(&self) -> Slot {
        self.slot_start
    }

    fn pole_count(&self) -> PoleCount {
        self.pole_count
    }
}

/// Summary view of a [`Panel`] with physical slot usage and optional parent feeder info.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelSummary {
    /// Underlying persisted panel record.
    pub panel: Panel,
    /// Number of distinct physical slots occupied on this panel (2-pole breakers
    /// count as 2; tandem `a`/`b` breakers sharing a slot count as 1).
    pub used_slots: u32,
    /// Upstream feeder details when this panel is a subpanel.
    pub parent_feed: Option<ParentFeedSummary>,
}

/// Detailed view of a [`Panel`] for `panel show`, including summary metadata,
/// installed breakers, and direct downstream subpanels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelDetails {
    /// Panel record, physical slot usage, and optional upstream feeder metadata.
    pub summary: PanelSummary,
    /// Breakers and slot-occupying devices installed in this panel, ordered by slot.
    pub breakers: Vec<Breaker>,
    /// Direct child subpanels fed by breakers in this panel.
    pub children: Vec<PanelSummary>,
}

/// Fetches detailed information for the panel identified by `identifier`
/// (numeric ID, short `code`, or full `name`).
///
/// ## Errors
///
/// Returns [`DatabaseError::NotFound`] if `identifier` does not match any panel,
/// or a [`DatabaseError`] if querying panels or breakers fails.
pub fn get_panel_details(
    conn: &Connection,
    identifier: &str,
) -> Result<PanelDetails, DatabaseError> {
    let panel = db::repositories::panel::get_panel(conn, identifier)?.ok_or_else(|| {
        DatabaseError::NotFound {
            entity: "panel",
            key: identifier.to_owned(),
        }
    })?;

    let breakers = db::repositories::breaker::get_breakers_for_panel(conn, panel.id)?;
    let used_slots = count_used_slots(&breakers);

    let parent_feed = match panel.parent_breaker_id {
        Some(breaker_id) => {
            if let Some(parent_breaker) =
                db::repositories::breaker::get_breaker_by_id(conn, breaker_id)?
                && let Some(parent_panel) =
                    db::repositories::panel::get_panel_by_id(conn, parent_breaker.panel_id)?
            {
                Some(ParentFeedSummary {
                    panel_id: parent_panel.id,
                    panel_code: parent_panel.code,
                    slot_start: parent_breaker.slot_start,
                    pole_count: parent_breaker.pole_count,
                    rating_amps: parent_breaker.rating_amps,
                })
            } else {
                None
            }
        }
        None => None,
    };

    let children = list_panel_summaries(conn, Some(&panel.id.to_string()))?
        .into_iter()
        .filter(|child| {
            child
                .parent_feed
                .as_ref()
                .is_some_and(|feed| feed.panel_id == panel.id)
        })
        .collect();

    Ok(PanelDetails {
        summary: PanelSummary {
            panel,
            used_slots,
            parent_feed,
        },
        breakers,
        children,
    })
}

fn count_used_slots(breakers: &[Breaker]) -> u32 {
    let mut occupied = HashSet::new();
    for breaker in breakers {
        occupied.extend(breaker.occupied_slots());
    }
    u32::try_from(occupied.len()).unwrap_or(u32::MAX)
}

/// Lists panel summaries in database ID order, optionally scoped to downstream
/// subpanels (direct and nested descendants) of the panel identified by `scope`.
///
/// `scope` accepts a numeric panel ID, short `code`, or full `name`.
///
/// ## Errors
///
/// Returns [`DatabaseError::NotFound`] if `scope` does not match any panel, or
/// a [`DatabaseError`] if querying panels or breakers fails.
pub fn list_panel_summaries(
    conn: &Connection,
    scope: Option<&str>,
) -> Result<Vec<PanelSummary>, DatabaseError> {
    let scope_id = match scope {
        Some(identifier) => {
            let target =
                db::repositories::panel::get_panel(conn, identifier)?.ok_or_else(|| {
                    DatabaseError::NotFound {
                        entity: "panel",
                        key: identifier.to_owned(),
                    }
                })?;
            Some(target.id)
        }
        None => None,
    };

    let panels = db::repositories::panel::get_panels(conn)?;
    let breakers = db::repositories::breaker::get_breakers(conn)?;

    let panel_codes_by_id: HashMap<DbKey, String> =
        panels.iter().map(|p| (p.id, p.code.clone())).collect();
    let breakers_by_id: HashMap<DbKey, &Breaker> = breakers.iter().map(|b| (b.id, b)).collect();

    let mut occupied_by_panel: HashMap<DbKey, HashSet<u32>> = HashMap::new();
    for breaker in &breakers {
        occupied_by_panel
            .entry(breaker.panel_id)
            .or_default()
            .extend(breaker.occupied_slots());
    }

    let parent_panel_by_child: HashMap<DbKey, DbKey> = panels
        .iter()
        .filter_map(|panel| {
            let breaker = breakers_by_id.get(&panel.parent_breaker_id?)?;
            Some((panel.id, breaker.panel_id))
        })
        .collect();

    let summaries = panels
        .into_iter()
        .filter(|panel| {
            scope_id.is_none_or(|target_id| {
                is_descendant_of(panel.id, target_id, &parent_panel_by_child)
            })
        })
        .map(|panel| {
            let used_slots = occupied_by_panel
                .get(&panel.id)
                .map_or(0, |slots| u32::try_from(slots.len()).unwrap_or(u32::MAX));
            let parent_feed = panel.parent_breaker_id.and_then(|breaker_id| {
                let parent_breaker = breakers_by_id.get(&breaker_id)?;
                let parent_code = panel_codes_by_id.get(&parent_breaker.panel_id)?;
                Some(ParentFeedSummary {
                    panel_id: parent_breaker.panel_id,
                    panel_code: parent_code.clone(),
                    slot_start: parent_breaker.slot_start,
                    pole_count: parent_breaker.pole_count,
                    rating_amps: parent_breaker.rating_amps,
                })
            });

            PanelSummary {
                panel,
                used_slots,
                parent_feed,
            }
        })
        .collect();

    Ok(summaries)
}

fn is_descendant_of(
    panel_id: DbKey,
    ancestor_id: DbKey,
    parent_panel_by_child: &HashMap<DbKey, DbKey>,
) -> bool {
    let mut current = panel_id;
    // Bound steps by map size to guard against unexpected cycles.
    for _ in 0..parent_panel_by_child.len() {
        let Some(&parent_id) = parent_panel_by_child.get(&current) else {
            return false;
        };
        if parent_id == ancestor_id {
            return true;
        }
        current = parent_id;
    }
    false
}

#[cfg(test)]
mod tests {
    use crate::{
        db::{
            self,
            repositories::{breaker::add_breaker, panel::add_panel},
        },
        domain::{
            breaker::{BreakerType, NewBreaker, PoleCount, SubSlot},
            panel::NewPanel,
            wiring::WiringSpec,
        },
    };

    use super::*;

    fn new_panel(code: &str, name: &str, slots: u32, parent_breaker_id: Option<DbKey>) -> NewPanel {
        NewPanel {
            code: code.to_owned(),
            name: name.to_owned(),
            zone: Some(String::from("SHOP")),
            location: None,
            bus_rating_amps: 200,
            main_breaker_amps: parent_breaker_id.is_none().then_some(200),
            slot_count: slots,
            plug_on_neutral: true,
            parent_breaker_id,
            feeder_wiring: WiringSpec::default(),
            feeder_status: None,
            notes: None,
        }
    }

    fn new_breaker(
        panel_id: DbKey,
        slot_start: Slot,
        sub_slot: SubSlot,
        pole_count: PoleCount,
        rating_amps: Option<u32>,
        breaker_type: BreakerType,
    ) -> NewBreaker {
        NewBreaker {
            panel_id,
            slot_start,
            sub_slot,
            pole_count,
            rating_amps,
            breaker_type,
            plug_on_neutral: false,
            label_override: None,
            box_label_override: None,
            notes: None,
        }
    }

    #[test]
    fn list_panel_summaries_computes_slot_usage_and_parent_feeds() {
        let conn = db::open_in_memory().expect("in-memory db should open");

        let main = add_panel(&conn, &new_panel("MAIN", "Main Service", 40, None)).unwrap();
        // 2-pole subpanel feeder at slots 1 & 3 -> 2 physical slots
        let main_feed = add_breaker(
            &conn,
            &new_breaker(
                main.id,
                1.try_into().expect("slot position should be valid"),
                SubSlot::Full,
                PoleCount::Two,
                Some(100),
                BreakerType::SubpanelFeed,
            ),
        )
        .unwrap();
        // Tandem pair at slot 5 ('a' and 'b') -> 1 physical slot
        add_breaker(
            &conn,
            &new_breaker(
                main.id,
                5.try_into().expect("slot position should be valid"),
                SubSlot::A,
                PoleCount::One,
                Some(20),
                BreakerType::Standard,
            ),
        )
        .unwrap();
        add_breaker(
            &conn,
            &new_breaker(
                main.id,
                5.try_into().expect("slot position should be valid"),
                SubSlot::B,
                PoleCount::One,
                Some(15),
                BreakerType::Standard,
            ),
        )
        .unwrap();

        let sub1 = add_panel(
            &conn,
            &new_panel("SUB1", "Shop Subpanel", 24, Some(main_feed.id)),
        )
        .unwrap();
        let sub1_feed = add_breaker(
            &conn,
            &new_breaker(
                sub1.id,
                2.try_into().expect("slot position should be valid"),
                SubSlot::Full,
                PoleCount::Two,
                Some(60),
                BreakerType::SubpanelFeed,
            ),
        )
        .unwrap();

        let sub2 = add_panel(
            &conn,
            &new_panel("SUB2", "CNC Subpanel", 12, Some(sub1_feed.id)),
        )
        .unwrap();

        let all = list_panel_summaries(&conn, None).unwrap();
        assert_eq!(all.len(), 3);

        assert_eq!(all[0].panel.code, "MAIN");
        assert_eq!(all[0].used_slots, 3);
        assert_eq!(all[0].parent_feed, None);

        assert_eq!(all[1].panel.code, "SUB1");
        assert_eq!(all[1].used_slots, 2);
        assert_eq!(
            all[1].parent_feed,
            Some(ParentFeedSummary {
                panel_id: main.id,
                panel_code: String::from("MAIN"),
                slot_start: 1.try_into().expect("slot position should be valid"),
                pole_count: PoleCount::Two,
                rating_amps: Some(100),
            })
        );

        assert_eq!(all[2].panel.code, "SUB2");
        assert_eq!(all[2].used_slots, 0);
        assert_eq!(
            all[2].parent_feed,
            Some(ParentFeedSummary {
                panel_id: sub1.id,
                panel_code: String::from("SUB1"),
                slot_start: 2.try_into().expect("slot position should be valid"),
                pole_count: PoleCount::Two,
                rating_amps: Some(60),
            })
        );

        // Scoping by code or name returns downstream descendants only.
        let under_main = list_panel_summaries(&conn, Some("MAIN")).unwrap();
        let under_main_codes: Vec<&str> =
            under_main.iter().map(|s| s.panel.code.as_str()).collect();
        assert_eq!(under_main_codes, vec!["SUB1", "SUB2"]);

        let under_sub1 = list_panel_summaries(&conn, Some("Shop Subpanel")).unwrap();
        let under_sub1_codes: Vec<&str> =
            under_sub1.iter().map(|s| s.panel.code.as_str()).collect();
        assert_eq!(under_sub1_codes, vec!["SUB2"]);

        let under_sub2 = list_panel_summaries(&conn, Some(&sub2.id.to_string())).unwrap();
        assert!(under_sub2.is_empty());
    }

    #[test]
    fn list_panel_summaries_returns_not_found_for_unknown_scope() {
        let conn = db::open_in_memory().expect("in-memory db should open");
        let err = list_panel_summaries(&conn, Some("NOPE")).unwrap_err();
        assert!(matches!(
            err,
            DatabaseError::NotFound {
                entity: "panel",
                ..
            }
        ));
    }

    #[test]
    fn get_panel_details_returns_summary_breakers_and_direct_children() {
        let conn = db::open_in_memory().expect("in-memory db should open");

        let main = add_panel(&conn, &new_panel("MAIN", "Main Service", 40, None)).unwrap();
        let main_feed = add_breaker(
            &conn,
            &new_breaker(
                main.id,
                1.try_into().expect("slot position should be valid"),
                SubSlot::Full,
                PoleCount::Two,
                Some(100),
                BreakerType::SubpanelFeed,
            ),
        )
        .unwrap();
        let sub1 = add_panel(
            &conn,
            &new_panel("SUB1", "Shop Subpanel", 24, Some(main_feed.id)),
        )
        .unwrap();
        let sub1_feed = add_breaker(
            &conn,
            &new_breaker(
                sub1.id,
                2.try_into().expect("slot position should be valid"),
                SubSlot::Full,
                PoleCount::Two,
                Some(60),
                BreakerType::SubpanelFeed,
            ),
        )
        .unwrap();
        let _sub2 = add_panel(
            &conn,
            &new_panel("SUB2", "CNC Subpanel", 12, Some(sub1_feed.id)),
        )
        .unwrap();

        // Direct children only for MAIN (SUB1, not grandchild SUB2).
        let main_details = get_panel_details(&conn, "MAIN").unwrap();
        assert_eq!(main_details.summary.panel.id, main.id);
        assert_eq!(main_details.summary.used_slots, 2);
        assert_eq!(main_details.summary.parent_feed, None);
        assert_eq!(main_details.breakers.len(), 1);
        assert_eq!(main_details.children.len(), 1);
        assert_eq!(main_details.children[0].panel.code, "SUB1");

        // Subpanel includes parent_feed + its own direct child SUB2.
        let sub1_details = get_panel_details(&conn, "Shop Subpanel").unwrap();
        assert_eq!(sub1_details.summary.used_slots, 2);
        assert_eq!(
            sub1_details.summary.parent_feed,
            Some(ParentFeedSummary {
                panel_id: main.id,
                panel_code: String::from("MAIN"),
                slot_start: 1.try_into().expect("slot position should be valid"),
                pole_count: PoleCount::Two,
                rating_amps: Some(100),
            })
        );
        assert_eq!(sub1_details.children.len(), 1);
        assert_eq!(sub1_details.children[0].panel.code, "SUB2");

        let missing = get_panel_details(&conn, "NOPE").unwrap_err();
        assert!(matches!(
            missing,
            DatabaseError::NotFound {
                entity: "panel",
                ..
            }
        ));
    }
}
