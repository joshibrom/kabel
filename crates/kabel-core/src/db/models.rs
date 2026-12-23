use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Debug)]
pub struct BranchCircuit {
    pub id: String,
    pub breaker_id: String,
    pub name: String,
    pub wire_gauge_awg: Option<String>,
    pub circuit_type: Option<String>,
    pub location: Option<String>,
    pub notes: Option<String>,
}

#[derive(Deserialize, Serialize, Debug)]
pub struct CircuitLoad {
    pub id: String,
    pub circuit_id: String,
    pub name: String,
    pub watts: u32,
    pub continuous: bool,
    pub notes: Option<String>,
}
