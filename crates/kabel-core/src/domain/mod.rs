//! Electrical domain models, validation rules, and NEC-inspired calculations.

use serde::{Deserialize, Serialize};

pub mod branch_circuit;
pub mod breaker;
pub mod circuit_load;
pub mod leg;
pub mod panel;
pub mod slot;
pub mod wiring;

/// SQLite primary/foreign key identifier type.
pub type DbKey = i64;

/// ISO-8601 UTC timestamps maintained by database defaults and update triggers.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Timestamps {
    pub created_at: String,
    pub updated_at: String,
}
