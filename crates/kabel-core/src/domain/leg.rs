use serde::{Deserialize, Serialize};
use strum::{Display as StrDisplay, EnumString};

use crate::domain::slot::Slot;

/// Bus leg (`A` or `B`) in a US 120/240V split-phase panel.
#[derive(EnumString, StrDisplay, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(ascii_case_insensitive)]
pub enum Leg {
    A,
    B,
}

impl From<Slot> for Leg {
    fn from(value: Slot) -> Self {
        if ((value.raw_value() - 1) / 2).is_multiple_of(2) {
            Self::A
        } else {
            Self::B
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leg_alternates_every_two_slots_in_split_phase_order() {
        let expected = [
            (1, Leg::A),
            (2, Leg::A),
            (3, Leg::B),
            (4, Leg::B),
            (5, Leg::A),
            (6, Leg::A),
            (7, Leg::B),
            (8, Leg::B),
        ];

        for (raw, leg) in expected {
            let slot = Slot::new(raw).unwrap();
            assert_eq!(Leg::from(slot), leg, "slot {raw}");
        }
    }
}
