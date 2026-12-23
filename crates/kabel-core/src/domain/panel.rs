use serde::{Deserialize, Serialize};

use crate::domain::{
    DbKey, Timestamps,
    wiring::{InstallStatus, WiringSpec},
};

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
}

impl NewPanel {
    /// Validates domain invariants before inserting a panel into the database.
    ///
    /// ## Errors
    ///
    /// Returns a [`PanelValidationError`] if required identifiers/ratings are
    /// invalid or feeder metadata is provided on a top-level panel.
    pub fn validate(&self) -> Result<(), PanelValidationError> {
        if self.code.trim().is_empty() {
            return Err(PanelValidationError::EmptyCode);
        }
        if self.name.trim().is_empty() {
            return Err(PanelValidationError::EmptyName);
        }
        if self.bus_rating_amps == 0 {
            return Err(PanelValidationError::ZeroBusRating);
        }
        if matches!(self.main_breaker_amps, Some(0)) {
            return Err(PanelValidationError::ZeroMainBreaker);
        }
        if self.slot_count == 0 {
            return Err(PanelValidationError::ZeroSlots);
        }
        let has_feeder_data = self.feeder_wiring != WiringSpec::default()
            || self.feeder_status.is_some();
        if self.parent_breaker_id.is_none() && has_feeder_data {
            return Err(PanelValidationError::FeederWithoutParent);
        }
        Ok(())
    }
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
        assert_eq!(
            panel.validate(),
            Err(PanelValidationError::ZeroMainBreaker)
        );
    }
}
