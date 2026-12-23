use serde::{Deserialize, Serialize};

pub mod branch_circuit;
pub mod breaker;
pub mod circuit_load;
pub mod panel;
pub mod wiring;

pub type DbKey = i64;

#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Timestamps {
    pub created_at: String,
    pub updated_at: String,
}
