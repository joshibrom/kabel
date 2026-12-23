use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Debug)]
pub struct CircuitLoad {
    pub id: String,
    pub circuit_id: String,
    pub name: String,
    pub watts: u32,
    pub continuous: bool,
    pub notes: Option<String>,
}
