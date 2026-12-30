//! Panel and subpanel domain types and validation rules.

use serde::{Deserialize, Serialize};

use crate::domain::{
    DbKey, Timestamps,
    breaker::{Breaker, ConsumesSlots},
    slot::Slot,
    wiring::{InstallStatus, WiringSpec},
};

/// A persisted US 120/240V split-phase electrical panel or subpanel.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Panel {
    pub id: DbKey,
    pub code: String,
    pub name: String,
    pub zone: Option<String>,
    pub location: Option<String>,
    pub bus_rating_amps: u32,
    pub main_breaker_amps: Option<u32>,
    pub slot_count: u32,
    pub plug_on_neutral: bool,
    pub parent_breaker_id: Option<DbKey>,
    pub feeder_wiring: WiringSpec,
    pub feeder_status: Option<InstallStatus>,
    pub notes: Option<String>,
    pub timestamps: Timestamps,
}

/// Input payload for creating a new [`Panel`].
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Eq)]
pub struct NewPanel {
    pub code: String,
    pub name: String,
    pub zone: Option<String>,
    pub location: Option<String>,
    pub bus_rating_amps: u32,
    pub main_breaker_amps: Option<u32>,
    pub slot_count: u32,
    pub plug_on_neutral: bool,
    pub parent_breaker_id: Option<DbKey>,
    pub feeder_wiring: WiringSpec,
    pub feeder_status: Option<InstallStatus>,
    pub notes: Option<String>,
}

/// Errors produced when validating a [`Panel`] or [`NewPanel`].
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum PanelValidationError {
    #[error("panel code cannot be empty")]
    EmptyCode,
    #[error("panel name cannot be empty")]
    EmptyName,
    #[error("bus rating amps must be greater than zero")]
    ZeroBusRating,
    #[error("main breaker amps must be greater than zero")]
    ZeroMainBreaker,
    #[error("slot count must be greater than zero")]
    ZeroSlots,
    #[error("feeder fields require a parent_breaker_id (only subpanels have feeders)")]
    FeederWithoutParent,
    #[error(
        "cannot reduce slot count to {new_slots}: breaker occupies slot {occupied_slot}"
    )]
    SlotsBelowInstalledBreaker { new_slots: u32, occupied_slot: Slot },
    #[error("cannot disable Plug-on Neutral while PoN breakers are installed")]
    PlugOnNeutralInUse,
}

impl Panel {
    /// Validates domain invariants before updating a panel in the database.
    ///
    /// ## Errors
    ///
    /// Returns a [`PanelValidationError`] if required identifiers/ratings are
    /// invalid or feeder metadata is provided on a top-level panel.
    pub fn validate(&self) -> Result<(), PanelValidationError> {
        validate_panel_fields(
            &self.code,
            &self.name,
            self.bus_rating_amps,
            self.main_breaker_amps,
            self.slot_count,
            self.parent_breaker_id,
            &self.feeder_wiring,
            self.feeder_status,
        )
    }

    /// Validates that updating this panel does not orphan installed `breakers`
    /// out of slot bounds or violate Plug-on Neutral compatibility.
    ///
    /// ## Errors
    ///
    /// Returns [`PanelValidationError::SlotsBelowInstalledBreaker`] or
    /// [`PanelValidationError::PlugOnNeutralInUse`] if an installed breaker
    /// would become invalid under the updated panel configuration.
    pub fn validate_installed_breakers(
        &self,
        breakers: &[Breaker],
    ) -> Result<(), PanelValidationError> {
        for breaker in breakers {
            if !self.plug_on_neutral && breaker.plug_on_neutral {
                return Err(PanelValidationError::PlugOnNeutralInUse);
            }
            for occupied_slot in breaker.occupied_slots() {
                if occupied_slot.raw_value() > self.slot_count {
                    return Err(PanelValidationError::SlotsBelowInstalledBreaker {
                        new_slots: self.slot_count,
                        occupied_slot,
                    });
                }
            }
        }
        Ok(())
    }
}

impl NewPanel {
    /// Validates domain invariants before inserting a panel into the database.
    ///
    /// ## Errors
    ///
    /// Returns a [`PanelValidationError`] if required identifiers/ratings are
    /// invalid or feeder metadata is provided on a top-level panel.
    pub fn validate(&self) -> Result<(), PanelValidationError> {
        validate_panel_fields(
            &self.code,
            &self.name,
            self.bus_rating_amps,
            self.main_breaker_amps,
            self.slot_count,
            self.parent_breaker_id,
            &self.feeder_wiring,
            self.feeder_status,
        )
    }

    /// Validates that updating this panel does not orphan installed `breakers`
    /// out of slot bounds or violate Plug-on Neutral compatibility.
    ///
    /// ## Errors
    ///
    /// Returns [`PanelValidationError::SlotsBelowInstalledBreaker`] or
    /// [`PanelValidationError::PlugOnNeutralInUse`] if an installed breaker
    /// would become invalid under the updated panel configuration.
    pub fn validate_installed_breakers(
        &self,
        breakers: &[Breaker],
    ) -> Result<(), PanelValidationError> {
        for breaker in breakers {
            if !self.plug_on_neutral && breaker.plug_on_neutral {
                return Err(PanelValidationError::PlugOnNeutralInUse);
            }
            for occupied_slot in breaker.occupied_slots() {
                if occupied_slot.raw_value() > self.slot_count {
                    return Err(PanelValidationError::SlotsBelowInstalledBreaker {
                        new_slots: self.slot_count,
                        occupied_slot,
                    });
                }
            }
        }
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
fn validate_panel_fields(
    code: &str,
    name: &str,
    bus_rating_amps: u32,
    main_breaker_amps: Option<u32>,
    slot_count: u32,
    parent_breaker_id: Option<DbKey>,
    feeder_wiring: &WiringSpec,
    feeder_status: Option<InstallStatus>,
) -> Result<(), PanelValidationError> {
    if code.trim().is_empty() {
        return Err(PanelValidationError::EmptyCode);
    }
    if name.trim().is_empty() {
        return Err(PanelValidationError::EmptyName);
    }
    if bus_rating_amps == 0 {
        return Err(PanelValidationError::ZeroBusRating);
    }
    if matches!(main_breaker_amps, Some(0)) {
        return Err(PanelValidationError::ZeroMainBreaker);
    }
    if slot_count == 0 {
        return Err(PanelValidationError::ZeroSlots);
    }
    let has_feeder_data = *feeder_wiring != WiringSpec::default() || feeder_status.is_some();
    if parent_breaker_id.is_none() && has_feeder_data {
        return Err(PanelValidationError::FeederWithoutParent);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_top_level_panel() -> NewPanel {
        NewPanel {
            code: String::from("MAIN"),
            name: String::from("Main Service"),
            zone: Some(String::from("SHOP")),
            location: None,
            bus_rating_amps: 200,
            main_breaker_amps: Some(200),
            slot_count: 40,
            plug_on_neutral: true,
            parent_breaker_id: None,
            feeder_wiring: WiringSpec::default(),
            feeder_status: None,
            notes: None,
        }
    }

    #[test]
    fn new_panel_validate_accepts_valid_top_level_panel() {
        assert_eq!(valid_top_level_panel().validate(), Ok(()));
    }

    #[test]
    fn new_panel_validate_rejects_feeder_fields_without_parent_breaker() {
        let mut panel = valid_top_level_panel();
        panel.feeder_status = Some(InstallStatus::Planned);
        assert_eq!(
            panel.validate(),
            Err(PanelValidationError::FeederWithoutParent)
        );
    }

    #[test]
    fn new_panel_validate_rejects_zero_ratings_and_empty_code() {
        let mut panel = valid_top_level_panel();
        panel.code = String::from("   ");
        assert_eq!(panel.validate(), Err(PanelValidationError::EmptyCode));

        let mut panel = valid_top_level_panel();
        panel.bus_rating_amps = 0;
        assert_eq!(panel.validate(), Err(PanelValidationError::ZeroBusRating));

        let mut panel = valid_top_level_panel();
        panel.main_breaker_amps = Some(0);
        assert_eq!(panel.validate(), Err(PanelValidationError::ZeroMainBreaker));
    }
}
