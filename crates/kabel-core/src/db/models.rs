use serde::{Deserialize, Serialize};
use strum::{Display as StrumDisplay, EnumString};

#[derive(Deserialize, Serialize, Debug)]
pub struct Breaker {
    pub id: String,
    pub panel_id: String,
    pub label: String,
    pub slot_start: u32,
    pub pole_count: u8,
    pub rating_amps: u32,
    pub breaker_type: BreakerType,
    pub notes: Option<String>,
}

#[derive(StrumDisplay, EnumString, Deserialize, Serialize, Debug, Default)]
#[strum(serialize_all = "snake_case")]
pub enum BreakerType {
    #[default]
    Standard,
    Gfci,
    Afci,
    DualFunction,
    SubpanelFeed,
}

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
