use rusqlite::Row;
use serde::{Deserialize, Serialize};
use strum::{Display as StrumDisplay, EnumString};

#[derive(Deserialize, Serialize, Debug, Default)]
pub struct Panel {
    pub id: String,
    pub name: String,
    pub location: Option<String>,
    pub bus_rating_amps: u32,
    pub voltage: String, // TODO: Make `voltage` type
    pub phases: u8,
    pub slot_count: u32,
    pub parent_breaker_id: Option<String>,
    pub notes: Option<String>,
}

impl Panel {
    pub fn new(id: Option<impl Into<String>>, name: impl Into<String>) -> Self {
        let name = name.into();

        match id {
            Some(id) => Self {
                id: id.into(),
                name,
                ..Default::default()
            },
            None => Self {
                id: name.replace(" ", "-").to_lowercase(),
                name,
                ..Default::default()
            },
        }
    }

    pub fn with_location(mut self, loc: Option<impl Into<String>>) -> Self {
        self.location = loc.map(Into::into);
        self
    }

    pub fn with_bus_rating_amps(mut self, amps: u32) -> Self {
        self.bus_rating_amps = amps;
        self
    }

    pub fn with_voltage(mut self, voltage: impl Into<String>) -> Self {
        self.voltage = voltage.into();
        self
    }

    pub fn with_phases(mut self, phases: u8) -> Self {
        self.phases = phases;
        self
    }

    pub fn with_slot_count(mut self, slots: u32) -> Self {
        self.slot_count = slots;
        self
    }

    pub fn with_parent_breaker(mut self, parent_id: Option<impl Into<String>>) -> Self {
        self.parent_breaker_id = parent_id.map(Into::into);
        self
    }

    pub fn with_notes(mut self, notes: Option<impl Into<String>>) -> Self {
        self.notes = notes.map(Into::into);
        self
    }
}

impl TryFrom<&Row<'_>> for Panel {
    type Error = rusqlite::Error;

    fn try_from(value: &Row<'_>) -> Result<Self, Self::Error> {
        let model = Self {
            id: value.get(0)?,
            name: value.get(1)?,
            location: value.get(2)?,
            bus_rating_amps: value.get(3)?,
            voltage: value.get(4)?,
            phases: value.get(5)?,
            slot_count: value.get(6)?,
            parent_breaker_id: value.get(7)?,
            notes: value.get(8)?,
        };
        Ok(model)
    }
}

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
