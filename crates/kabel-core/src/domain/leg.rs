use serde::{Deserialize, Serialize};
use strum::{Display as StrDisplay, EnumString};

#[derive(EnumString, StrDisplay, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leg {
    A,
    B,
}

impl From<u32> for Leg {
    fn from(value: u32) -> Self {
        if ((value - 1) / 2).is_multiple_of(2) {
            Self::A
        } else {
            Self::B
        }
    }
}
