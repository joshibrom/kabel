//! Circuit load domain models, power conversions, and NEC capacity warnings.

use serde::{Deserialize, Serialize};

use crate::domain::{DbKey, Timestamps, branch_circuit::Voltage};

/// A persisted electrical load or group of identical fixtures on a [`BranchCircuit`](super::branch_circuit::BranchCircuit).
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
pub struct CircuitLoad {
    pub id: DbKey,
    pub circuit_id: DbKey,
    pub name: String,
    pub quantity: u32,
    pub watts_each: Option<u32>,
    pub amps_each: Option<f64>,
    pub continuous: bool,
    pub notes: Option<String>,
    pub timestamps: Timestamps,
}

impl CircuitLoad {
    /// Validates intrinsic load fields.
    ///
    /// ## Errors
    ///
    /// Returns a [`LoadValidationError`] if `name` is empty, `quantity` is 0,
    /// or `watts_each` / `amps_each` are missing, both set, or invalid.
    pub fn validate(&self) -> Result<(), LoadValidationError> {
        validate_load_fields(&self.name, self.quantity, self.watts_each, self.amps_each)
    }

    /// Computes total connected current in amps at `circuit_voltage`.
    ///
    /// ## Errors
    ///
    /// Returns a [`LoadValidationError`] if the load's draw fields are invalid.
    pub fn total_amps(&self, circuit_voltage: Voltage) -> Result<f64, LoadValidationError> {
        compute_total_amps(
            self.quantity,
            self.watts_each,
            self.amps_each,
            circuit_voltage,
        )
    }

    /// Computes NEC-weighted current in amps (`125%` when `continuous` is `true`).
    ///
    /// ## Errors
    ///
    /// Returns a [`LoadValidationError`] if the load's draw fields are invalid.
    pub fn effective_amps(&self, circuit_voltage: Voltage) -> Result<f64, LoadValidationError> {
        let amps = self.total_amps(circuit_voltage)?;
        Ok(if self.continuous { amps * 1.25 } else { amps })
    }

    /// Computes total connected apparent power in VA (watts) at `circuit_voltage`.
    ///
    /// ## Errors
    ///
    /// Returns a [`LoadValidationError`] if the load's draw fields are invalid.
    pub fn total_va(&self, circuit_voltage: Voltage) -> Result<f64, LoadValidationError> {
        compute_total_va(
            self.quantity,
            self.watts_each,
            self.amps_each,
            circuit_voltage,
        )
    }
}

/// Input payload for creating a new [`CircuitLoad`].
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
pub struct NewCircuitLoad {
    pub circuit_id: DbKey,
    pub name: String,
    pub quantity: u32,
    pub watts_each: Option<u32>,
    pub amps_each: Option<f64>,
    pub continuous: bool,
    pub notes: Option<String>,
}

impl NewCircuitLoad {
    /// Validates intrinsic load fields before insert.
    ///
    /// ## Errors
    ///
    /// Returns a [`LoadValidationError`] if `name` is empty, `quantity` is 0,
    /// or `watts_each` / `amps_each` are missing, both set, or invalid.
    pub fn validate(&self) -> Result<(), LoadValidationError> {
        validate_load_fields(&self.name, self.quantity, self.watts_each, self.amps_each)
    }
}

/// Errors produced when validating a [`CircuitLoad`] or [`NewCircuitLoad`].
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum LoadValidationError {
    #[error("load name cannot be empty")]
    EmptyName,
    #[error("load quantity must be greater than zero")]
    ZeroQuantity,
    #[error("either watts_each or amps_each must be specified")]
    MissingDraw,
    #[error("watts_each and amps_each cannot both be specified")]
    ConflictingDrawUnits,
    #[error("amps_each must be a finite, non-negative number")]
    InvalidAmps,
}

/// Non-fatal NEC capacity warnings emitted when evaluating circuit loads.
#[derive(thiserror::Error, Debug, Clone, PartialEq)]
pub enum LoadWarning {
    #[error(
        "circuit continuous-weighted demand ({effective_amps:.1}A) exceeds breaker rating ({breaker_amps}A)"
    )]
    CircuitCapacityExceeded {
        effective_amps: f64,
        breaker_amps: u32,
    },
}

fn validate_load_fields(
    name: &str,
    quantity: u32,
    watts_each: Option<u32>,
    amps_each: Option<f64>,
) -> Result<(), LoadValidationError> {
    if name.trim().is_empty() {
        return Err(LoadValidationError::EmptyName);
    }
    if quantity == 0 {
        return Err(LoadValidationError::ZeroQuantity);
    }
    match (watts_each, amps_each) {
        (None, None) => Err(LoadValidationError::MissingDraw),
        (Some(_), Some(_)) => Err(LoadValidationError::ConflictingDrawUnits),
        (None, Some(amps)) if !amps.is_finite() || amps < 0.0 => {
            Err(LoadValidationError::InvalidAmps)
        }
        _ => Ok(()),
    }
}

fn compute_total_amps(
    quantity: u32,
    watts_each: Option<u32>,
    amps_each: Option<f64>,
    circuit_voltage: Voltage,
) -> Result<f64, LoadValidationError> {
    match (watts_each, amps_each) {
        (Some(watts), None) => {
            Ok((f64::from(watts) * f64::from(quantity)) / circuit_voltage.nominal_volts())
        }
        (None, Some(amps)) if amps.is_finite() && amps >= 0.0 => Ok(amps * f64::from(quantity)),
        (None, Some(_)) => Err(LoadValidationError::InvalidAmps),
        (None, None) => Err(LoadValidationError::MissingDraw),
        (Some(_), Some(_)) => Err(LoadValidationError::ConflictingDrawUnits),
    }
}

fn compute_total_va(
    quantity: u32,
    watts_each: Option<u32>,
    amps_each: Option<f64>,
    circuit_voltage: Voltage,
) -> Result<f64, LoadValidationError> {
    match (watts_each, amps_each) {
        (Some(watts), None) => Ok(f64::from(watts) * f64::from(quantity)),
        (None, Some(amps)) if amps.is_finite() && amps >= 0.0 => {
            Ok(amps * f64::from(quantity) * circuit_voltage.nominal_volts())
        }
        (None, Some(_)) => Err(LoadValidationError::InvalidAmps),
        (None, None) => Err(LoadValidationError::MissingDraw),
        (Some(_), Some(_)) => Err(LoadValidationError::ConflictingDrawUnits),
    }
}

/// Computes total NEC continuous-weighted demand (`125%` continuous + `100%`
/// non-continuous) and emits a warning if it exceeds `breaker_amps`.
///
/// ## Errors
///
/// Returns a [`LoadValidationError`] if any load contains invalid draw fields.
pub fn check_circuit_capacity(
    loads: &[CircuitLoad],
    circuit_voltage: Voltage,
    breaker_amps: Option<u32>,
) -> Result<Vec<LoadWarning>, LoadValidationError> {
    let mut effective_amps = 0.0;
    for load in loads {
        effective_amps += load.effective_amps(circuit_voltage)?;
    }

    let mut warnings = Vec::new();
    if let Some(limit) = breaker_amps
        && effective_amps > f64::from(limit) + 1e-9
    {
        warnings.push(LoadWarning::CircuitCapacityExceeded {
            effective_amps,
            breaker_amps: limit,
        });
    }
    Ok(warnings)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_watts_load() -> CircuitLoad {
        CircuitLoad {
            id: 1,
            circuit_id: 1,
            name: String::from("LED High Bay"),
            quantity: 12,
            watts_each: Some(40),
            amps_each: None,
            continuous: true,
            notes: None,
            timestamps: Timestamps {
                created_at: String::from("2026-01-01T00:00:00Z"),
                updated_at: String::from("2026-01-01T00:00:00Z"),
            },
        }
    }

    #[test]
    fn validate_rejects_empty_name_zero_qty_and_invalid_draw_units() {
        let valid = NewCircuitLoad {
            circuit_id: 1,
            name: String::from("Table Saw"),
            quantity: 1,
            watts_each: None,
            amps_each: Some(13.8),
            continuous: false,
            notes: None,
        };
        assert_eq!(valid.validate(), Ok(()));

        let mut empty_name = valid.clone();
        empty_name.name = String::from("  ");
        assert_eq!(empty_name.validate(), Err(LoadValidationError::EmptyName));

        let mut zero_qty = valid.clone();
        zero_qty.quantity = 0;
        assert_eq!(zero_qty.validate(), Err(LoadValidationError::ZeroQuantity));

        let mut missing_draw = valid.clone();
        missing_draw.amps_each = None;
        assert_eq!(
            missing_draw.validate(),
            Err(LoadValidationError::MissingDraw)
        );

        let mut both = valid.clone();
        both.watts_each = Some(1500);
        assert_eq!(
            both.validate(),
            Err(LoadValidationError::ConflictingDrawUnits)
        );

        let mut neg = valid.clone();
        neg.amps_each = Some(-1.0);
        assert_eq!(neg.validate(), Err(LoadValidationError::InvalidAmps));

        let mut nan = valid;
        nan.amps_each = Some(f64::NAN);
        assert_eq!(nan.validate(), Err(LoadValidationError::InvalidAmps));
    }

    #[test]
    fn power_and_nec_continuous_capacity_calculations() {
        let lights = sample_watts_load(); // 12 * 40W = 480W @ 120V = 4.0A -> 5.0A continuous
        assert!((lights.total_va(Voltage::V120).unwrap() - 480.0).abs() < 1e-9);
        assert!((lights.total_amps(Voltage::V120).unwrap() - 4.0).abs() < 1e-9);
        assert!((lights.effective_amps(Voltage::V120).unwrap() - 5.0).abs() < 1e-9);

        let heater = CircuitLoad {
            id: 2,
            circuit_id: 1,
            name: String::from("Shop Heater"),
            quantity: 1,
            watts_each: None,
            amps_each: Some(12.0),
            continuous: true, // 15.0A effective
            notes: None,
            timestamps: lights.timestamps.clone(),
        };

        // 12A continuous = 15.0A effective -> fits a 15A breaker cleanly.
        assert_eq!(
            check_circuit_capacity(std::slice::from_ref(&heater), Voltage::V240, Some(15)).unwrap(),
            vec![]
        );

        // 5.0A + 15.0A = 20.0A effective -> exceeds a 15A breaker.
        let warnings = check_circuit_capacity(&[lights, heater], Voltage::V120, Some(15)).unwrap();
        assert_eq!(
            warnings,
            vec![LoadWarning::CircuitCapacityExceeded {
                effective_amps: 20.0,
                breaker_amps: 15,
            }]
        );
    }
}
