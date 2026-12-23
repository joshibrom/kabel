use serde::{Deserialize, Serialize};
use strum::{Display as StrDisplay, EnumString};

use crate::domain::{DbKey, Timestamps};

pub trait ConsumesSlots {
    fn slot_start(&self) -> u32;

    fn pole_count(&self) -> PoleCount;

    fn occupied_slots(&self) -> Vec<u32> {
        let slot_start = self.slot_start();
        match self.pole_count() {
            PoleCount::One => vec![slot_start],
            PoleCount::Two => vec![slot_start, slot_start + 2],
        }
    }
}

#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Breaker {
    pub id: DbKey,
    pub panel_id: DbKey,
    pub slot_start: u32,
    pub sub_slot: SubSlot,
    pub pole_count: PoleCount,
    pub rating_amps: Option<u32>,
    pub breaker_type: BreakerType,
    pub plug_on_neutral: bool,
    pub label_override: Option<String>,
    pub box_label_override: Option<String>,
    pub notes: Option<String>,
    pub timestamps: Timestamps,
}

impl Breaker {
    pub fn validate(&self) -> Result<(), BreakerValidationError> {
        validate_breaker_fields(
            self.slot_start,
            &self.sub_slot,
            &self.pole_count,
            self.rating_amps,
            &self.breaker_type,
        )
    }
}

impl ConsumesSlots for Breaker {
    fn slot_start(&self) -> u32 {
        self.slot_start
    }

    fn pole_count(&self) -> PoleCount {
        self.pole_count
    }
}

#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Eq)]
pub struct NewBreaker {
    pub panel_id: DbKey,
    pub slot_start: u32,
    pub sub_slot: SubSlot,
    pub pole_count: PoleCount,
    pub rating_amps: Option<u32>,
    pub breaker_type: BreakerType,
    pub plug_on_neutral: bool,
    pub label_override: Option<String>,
    pub box_label_override: Option<String>,
    pub notes: Option<String>,
}

impl NewBreaker {
    pub fn validate(&self) -> Result<(), BreakerValidationError> {
        validate_breaker_fields(
            self.slot_start,
            &self.sub_slot,
            &self.pole_count,
            self.rating_amps,
            &self.breaker_type,
        )
    }
}

impl ConsumesSlots for NewBreaker {
    fn slot_start(&self) -> u32 {
        self.slot_start
    }

    fn pole_count(&self) -> PoleCount {
        self.pole_count
    }
}

#[derive(
    EnumString, StrDisplay, Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case", ascii_case_insensitive)]
pub enum SubSlot {
    #[default]
    Full,
    A,
    B,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum PoleCount {
    #[default]
    One = 1,
    Two = 2,
}

impl TryFrom<u32> for PoleCount {
    type Error = BreakerValidationError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::One),
            2 => Ok(Self::Two),
            _ => Err(BreakerValidationError::InvalidPoleCount(value)),
        }
    }
}

#[derive(
    EnumString, StrDisplay, Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case", ascii_case_insensitive)]
pub enum BreakerType {
    #[default]
    Standard,
    Gfci,
    Afci,
    DualFunction,
    SubpanelFeed,
    Spd,
}

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum BreakerValidationError {
    #[error("starting slot cannot be zero")]
    ZeroSlotStart,
    #[error("tandem sub-slots ('a'/'b') require a 1-pole breaker")]
    ImpossiblePoles,
    #[error("non-SPD breaker rating amps must be greater than zero")]
    ZeroAmpsRating,
    #[error("SPD cannot have an amperage rating")]
    SpdWithAmps,
    #[error("an amperage rating must be defined")]
    MissingAmps,
    #[error("pole count may either be 1 or 2 (got {0})")]
    InvalidPoleCount(u32),
}

fn validate_breaker_fields(
    slot_start: u32,
    sub_slot: &SubSlot,
    pole_count: &PoleCount,
    rating_amps: Option<u32>,
    breaker_type: &BreakerType,
) -> Result<(), BreakerValidationError> {
    if slot_start == 0 {
        return Err(BreakerValidationError::ZeroSlotStart);
    }

    if !(*sub_slot == SubSlot::Full || *pole_count == PoleCount::One) {
        return Err(BreakerValidationError::ImpossiblePoles);
    }

    match (*breaker_type, rating_amps) {
        (BreakerType::Spd, None) => Ok(()),
        (BreakerType::Spd, Some(_)) => Err(BreakerValidationError::SpdWithAmps),
        (_, None) => Err(BreakerValidationError::MissingAmps),
        (_, Some(0)) => Err(BreakerValidationError::ZeroAmpsRating),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use super::*;

    fn valid_standard_breaker() -> NewBreaker {
        NewBreaker {
            panel_id: 1,
            slot_start: 1,
            sub_slot: SubSlot::Full,
            pole_count: PoleCount::One,
            rating_amps: Some(20),
            breaker_type: BreakerType::Standard,
            plug_on_neutral: false,
            label_override: None,
            box_label_override: None,
            notes: None,
        }
    }

    #[test]
    fn validate_accepts_standard_tandem_subpanel_and_spd_breakers() {
        assert_eq!(valid_standard_breaker().validate(), Ok(()));

        let mut tandem = valid_standard_breaker();
        tandem.sub_slot = SubSlot::A;
        assert_eq!(tandem.validate(), Ok(()));

        let mut two_pole = valid_standard_breaker();
        two_pole.pole_count = PoleCount::Two;
        two_pole.rating_amps = Some(100);
        two_pole.breaker_type = BreakerType::SubpanelFeed;
        assert_eq!(two_pole.validate(), Ok(()));

        let mut spd = valid_standard_breaker();
        spd.pole_count = PoleCount::Two;
        spd.rating_amps = None;
        spd.breaker_type = BreakerType::Spd;
        spd.plug_on_neutral = true;
        assert_eq!(spd.validate(), Ok(()));
    }

    #[test]
    fn validate_rejects_invalid_slot_pole_and_rating_combinations() {
        let mut zero_slot = valid_standard_breaker();
        zero_slot.slot_start = 0;
        assert_eq!(
            zero_slot.validate(),
            Err(BreakerValidationError::ZeroSlotStart)
        );

        let mut tandem_two_pole = valid_standard_breaker();
        tandem_two_pole.sub_slot = SubSlot::B;
        tandem_two_pole.pole_count = PoleCount::Two;
        assert_eq!(
            tandem_two_pole.validate(),
            Err(BreakerValidationError::ImpossiblePoles)
        );

        let mut missing_amps = valid_standard_breaker();
        missing_amps.rating_amps = None;
        assert_eq!(
            missing_amps.validate(),
            Err(BreakerValidationError::MissingAmps)
        );

        let mut zero_amps = valid_standard_breaker();
        zero_amps.rating_amps = Some(0);
        assert_eq!(
            zero_amps.validate(),
            Err(BreakerValidationError::ZeroAmpsRating)
        );

        let mut spd_with_amps = valid_standard_breaker();
        spd_with_amps.breaker_type = BreakerType::Spd;
        spd_with_amps.pole_count = PoleCount::Two;
        spd_with_amps.rating_amps = Some(50);
        assert_eq!(
            spd_with_amps.validate(),
            Err(BreakerValidationError::SpdWithAmps)
        );
    }

    #[test]
    fn occupied_slots_follow_us_split_phase_layout() {
        let single = valid_standard_breaker();
        assert_eq!(single.occupied_slots(), vec![1]);

        let mut two_pole_odd = valid_standard_breaker();
        two_pole_odd.slot_start = 1;
        two_pole_odd.pole_count = PoleCount::Two;
        assert_eq!(two_pole_odd.occupied_slots(), vec![1, 3]);

        let mut two_pole_even = valid_standard_breaker();
        two_pole_even.slot_start = 2;
        two_pole_even.pole_count = PoleCount::Two;
        assert_eq!(two_pole_even.occupied_slots(), vec![2, 4]);
    }

    #[test]
    fn enums_convert_to_and_from_database_representations() {
        assert_eq!(PoleCount::try_from(1), Ok(PoleCount::One));
        assert_eq!(PoleCount::try_from(2), Ok(PoleCount::Two));
        assert_eq!(PoleCount::One as u8, 1);
        assert_eq!(PoleCount::Two as u8, 2);
        assert_eq!(
            PoleCount::try_from(3),
            Err(BreakerValidationError::InvalidPoleCount(3))
        );

        assert_eq!(SubSlot::from_str("FULL").unwrap(), SubSlot::Full);
        assert_eq!(SubSlot::A.to_string(), "a");
        assert_eq!(
            BreakerType::from_str("subpanel_feed").unwrap(),
            BreakerType::SubpanelFeed
        );
        assert_eq!(BreakerType::Spd.to_string(), "spd");
    }
}
