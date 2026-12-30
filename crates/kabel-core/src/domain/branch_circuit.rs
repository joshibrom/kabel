//! Branch circuit domain types, breaker compatibility checks, and wiring warnings.

use serde::{Deserialize, Serialize};
use strum::{Display as StrDisplay, EnumString};

use crate::domain::{
    DbKey, Timestamps,
    breaker::{Breaker, BreakerType, PoleCount},
    wiring::{InstallStatus, WiringSpec},
};

/// A persisted branch circuit fed 1:1 by a [`Breaker`].
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Eq)]
pub struct BranchCircuit {
    pub id: DbKey,
    pub breaker_id: DbKey,
    pub panel_id: DbKey,
    pub tag: String,
    pub name: String,
    pub short_name: Option<String>,
    pub voltage: Voltage,
    pub branch_wiring: WiringSpec,
    pub termination: Option<String>,
    pub branch_status: InstallStatus,
    pub zone: Option<String>,
    pub location: Option<String>,
    pub notes: Option<String>,
    pub timestamps: Timestamps,
}

impl BranchCircuit {
    /// Validates intrinsic branch circuit fields.
    ///
    /// ## Errors
    ///
    /// Returns a [`CircuitValidationError`] if `tag`, `name`, or
    /// `conductor_count` are invalid.
    pub fn validate(&self) -> Result<(), CircuitValidationError> {
        validate_circuit_fields(Some(&self.tag), &self.name, &self.branch_wiring)
    }
}

/// Nominal circuit voltage within a US 120/240V split-phase system.
#[derive(EnumString, StrDisplay, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(ascii_case_insensitive)]
pub enum Voltage {
    #[serde(rename = "120V")]
    #[strum(serialize = "120V", serialize = "120")]
    V120,
    #[serde(rename = "240V")]
    #[strum(serialize = "240V", serialize = "240")]
    V240,
    #[serde(rename = "120/240V")]
    #[strum(serialize = "120/240V", serialize = "120/240")]
    V120_240,
}

impl Voltage {
    /// Nominal line voltage used for VA <-> amps load conversions.
    pub const fn nominal_volts(self) -> f64 {
        match self {
            Self::V120 => 120.0,
            Self::V240 | Self::V120_240 => 240.0,
        }
    }
}

/// Input payload for creating a new [`BranchCircuit`].
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Eq)]
pub struct NewBranchCircuit {
    pub breaker_id: DbKey,
    pub tag: Option<String>,
    pub name: String,
    pub short_name: Option<String>,
    pub voltage: Voltage,
    pub branch_wiring: WiringSpec,
    pub termination: Option<String>,
    pub branch_status: InstallStatus,
    pub zone: Option<String>,
    pub location: Option<String>,
    pub notes: Option<String>,
}

impl NewBranchCircuit {
    /// Validates intrinsic branch circuit fields before insert.
    ///
    /// ## Errors
    ///
    /// Returns a [`CircuitValidationError`] if `name`, an explicit `tag`, or
    /// `conductor_count` are invalid.
    pub fn validate(&self) -> Result<(), CircuitValidationError> {
        validate_circuit_fields(self.tag.as_deref(), &self.name, &self.branch_wiring)
    }
}

/// Errors produced when validating a [`BranchCircuit`] or its breaker attachment.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum CircuitValidationError {
    #[error("circuit tag cannot be empty")]
    EmptyTag,
    #[error("circuit name cannot be empty")]
    EmptyName,
    #[error("conductor count must be greater than zero")]
    ZeroConductorCount,
    #[error("circuit panel_id ({actual}) does not match breaker panel_id ({expected})")]
    PanelMismatch { expected: DbKey, actual: DbKey },
    #[error("breaker of type '{0}' cannot feed a branch circuit")]
    BreakerCannotFeedCircuit(BreakerType),
    #[error("circuit voltage {0} requires a 2-pole breaker")]
    TwoPoleRequiredForVoltage(Voltage),
}

/// Non-fatal electrical warnings emitted for a branch circuit.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum CircuitWarning {
    #[error(
        "breaker rating ({breaker_amps}A) exceeds maximum NEC conductor rating ({max_wire_amps}A)"
    )]
    AmpacityExceeded {
        breaker_amps: u32,
        max_wire_amps: u32,
    },
}

fn validate_circuit_fields(
    tag: Option<&str>,
    name: &str,
    wiring: &WiringSpec,
) -> Result<(), CircuitValidationError> {
    if let Some(tag) = tag
        && tag.trim().is_empty()
    {
        return Err(CircuitValidationError::EmptyTag);
    }
    if name.trim().is_empty() {
        return Err(CircuitValidationError::EmptyName);
    }
    if matches!(wiring.conductor_count, Some(0)) {
        return Err(CircuitValidationError::ZeroConductorCount);
    }
    Ok(())
}

/// Validates attaching a branch circuit to `breaker` and returns any soft
/// electrical warnings (such as breaker rating exceeding conductor ampacity).
///
/// ## Errors
///
/// Returns a [`CircuitValidationError`] if `expected_panel_id` does not match
/// `breaker.panel_id`, the breaker cannot feed a branch circuit (`spd` or
/// `subpanel_feed`), or it has too few poles for the circuit voltage.
pub fn validate_breaker_attachment(
    expected_panel_id: Option<DbKey>,
    voltage: Voltage,
    wiring: &WiringSpec,
    breaker: &Breaker,
) -> Result<Vec<CircuitWarning>, CircuitValidationError> {
    if let Some(panel_id) = expected_panel_id
        && breaker.panel_id != panel_id
    {
        return Err(CircuitValidationError::PanelMismatch {
            expected: breaker.panel_id,
            actual: panel_id,
        });
    }

    if matches!(
        breaker.breaker_type,
        BreakerType::Spd | BreakerType::SubpanelFeed
    ) {
        return Err(CircuitValidationError::BreakerCannotFeedCircuit(
            breaker.breaker_type,
        ));
    }

    if matches!(voltage, Voltage::V240 | Voltage::V120_240) && breaker.pole_count != PoleCount::Two
    {
        return Err(CircuitValidationError::TwoPoleRequiredForVoltage(voltage));
    }

    let mut warnings = Vec::new();
    if let Some(breaker_amps) = breaker.rating_amps
        && let Some(max_wire_amps) = wiring.exceeds_ampacity(breaker_amps)
    {
        warnings.push(CircuitWarning::AmpacityExceeded {
            breaker_amps,
            max_wire_amps,
        });
    }

    Ok(warnings)
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use crate::domain::breaker::SubSlot;
    use crate::domain::slot::Slot;
    use crate::domain::wiring::{CableType, ConductorMaterial, WireGauge};

    use super::*;

    fn sample_breaker(
        breaker_type: BreakerType,
        pole_count: PoleCount,
        amps: Option<u32>,
    ) -> Breaker {
        Breaker {
            id: 10,
            panel_id: 1,
            slot_start: Slot::new(1).unwrap(),
            sub_slot: SubSlot::Full,
            pole_count,
            rating_amps: amps,
            breaker_type,
            plug_on_neutral: false,
            label_override: None,
            box_label_override: None,
            notes: None,
            timestamps: Timestamps {
                created_at: String::from("2026-01-01T00:00:00Z"),
                updated_at: String::from("2026-01-01T00:00:00Z"),
            },
        }
    }

    fn sample_new_circuit() -> NewBranchCircuit {
        NewBranchCircuit {
            breaker_id: 10,
            tag: None,
            name: String::from("15A Lighting Circuit"),
            short_name: Some(String::from("LTG")),
            voltage: Voltage::V120,
            branch_wiring: WiringSpec {
                wire_gauge: Some(WireGauge::Awg14),
                cable_type: Some(CableType::NmB),
                conductor_material: Some(ConductorMaterial::Copper),
                conductor_count: Some(2),
                raceway: None,
            },
            termination: Some(String::from("hardwired")),
            branch_status: InstallStatus::Planned,
            zone: None,
            location: Some(String::from("Ceiling")),
            notes: None,
        }
    }

    #[test]
    fn validate_checks_name_tag_and_conductor_count() {
        assert_eq!(sample_new_circuit().validate(), Ok(()));

        let mut empty_name = sample_new_circuit();
        empty_name.name = String::from("  ");
        assert_eq!(
            empty_name.validate(),
            Err(CircuitValidationError::EmptyName)
        );

        let mut empty_tag = sample_new_circuit();
        empty_tag.tag = Some(String::from(" "));
        assert_eq!(empty_tag.validate(), Err(CircuitValidationError::EmptyTag));

        let mut zero_cond = sample_new_circuit();
        zero_cond.branch_wiring.conductor_count = Some(0);
        assert_eq!(
            zero_cond.validate(),
            Err(CircuitValidationError::ZeroConductorCount)
        );
    }

    #[test]
    fn breaker_attachment_rejects_spd_subpanel_mismatch_and_underpoled_240v() {
        let circuit = sample_new_circuit();

        let wrong_panel = Breaker {
            panel_id: 99,
            ..sample_breaker(BreakerType::Standard, PoleCount::One, Some(15))
        };
        assert_eq!(
            validate_breaker_attachment(
                Some(1),
                circuit.voltage,
                &circuit.branch_wiring,
                &wrong_panel
            ),
            Err(CircuitValidationError::PanelMismatch {
                expected: 99,
                actual: 1
            })
        );

        let spd = sample_breaker(BreakerType::Spd, PoleCount::Two, None);
        assert_eq!(
            validate_breaker_attachment(None, circuit.voltage, &circuit.branch_wiring, &spd),
            Err(CircuitValidationError::BreakerCannotFeedCircuit(
                BreakerType::Spd
            ))
        );

        let subpanel = sample_breaker(BreakerType::SubpanelFeed, PoleCount::Two, Some(100));
        assert_eq!(
            validate_breaker_attachment(None, circuit.voltage, &circuit.branch_wiring, &subpanel),
            Err(CircuitValidationError::BreakerCannotFeedCircuit(
                BreakerType::SubpanelFeed
            ))
        );

        let one_pole = sample_breaker(BreakerType::Standard, PoleCount::One, Some(20));
        assert_eq!(
            validate_breaker_attachment(None, Voltage::V240, &circuit.branch_wiring, &one_pole),
            Err(CircuitValidationError::TwoPoleRequiredForVoltage(
                Voltage::V240
            ))
        );
    }

    #[test]
    fn breaker_attachment_warns_when_breaker_exceeds_wire_ampacity() {
        let circuit = sample_new_circuit(); // 14 AWG NM-B Cu (max 15A)
        let twenty_amp = sample_breaker(BreakerType::Standard, PoleCount::One, Some(20));

        let warnings =
            validate_breaker_attachment(None, circuit.voltage, &circuit.branch_wiring, &twenty_amp)
                .expect("oversized breaker should warn, not fail");

        assert_eq!(
            warnings,
            vec![CircuitWarning::AmpacityExceeded {
                breaker_amps: 20,
                max_wire_amps: 15,
            }]
        );
    }

    #[test]
    fn voltage_parses_aliases_case_insensitively() {
        assert_eq!(Voltage::from_str("120").unwrap(), Voltage::V120);
        assert_eq!(Voltage::from_str("240v").unwrap(), Voltage::V240);
        assert_eq!(Voltage::from_str("120/240").unwrap(), Voltage::V120_240);
        assert_eq!(Voltage::V120_240.to_string(), "120/240V");
    }
}
