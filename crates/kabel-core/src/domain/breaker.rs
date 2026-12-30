//! Breaker and slot-consuming panel device models and placement rules.

use serde::{Deserialize, Serialize};
use strum::{Display as StrDisplay, EnumString};

use crate::domain::{
    DbKey, Timestamps,
    leg::{Slot, SlotValidationError},
};

/// Models any panel-mounted device that occupies one or more US split-phase breaker slots.
pub trait ConsumesSlots {
    /// Returns the 1-indexed starting breaker slot on the panel.
    fn slot_start(&self) -> Slot;

    /// Returns whether the device occupies 1 or 2 poles.
    fn pole_count(&self) -> PoleCount;

    /// Returns all physical panel slots occupied by this device (`[s]` for 1-pole, `[s, s + 2]` for 2-pole).
    fn occupied_slots(&self) -> Vec<u32> {
        let slot_start = self.slot_start();
        match self.pole_count() {
            PoleCount::One => vec![slot_start.raw_value()],
            PoleCount::Two => vec![slot_start.raw_value(), slot_start.raw_value() + 2],
        }
    }
}

/// A persisted breaker or panel-mounted slot device (such as a PoN SPD).
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Breaker {
    pub id: DbKey,
    pub panel_id: DbKey,
    pub slot_start: Slot,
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
    /// Validates intrinsic breaker fields before updating in the database.
    ///
    /// ## Errors
    ///
    /// Returns a [`BreakerValidationError`] if slot, pole, or amperage rules are violated.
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
    fn slot_start(&self) -> Slot {
        self.slot_start
    }

    fn pole_count(&self) -> PoleCount {
        self.pole_count
    }
}

/// Input payload for creating a new [`Breaker`].
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Eq)]
pub struct NewBreaker {
    pub panel_id: DbKey,
    pub slot_start: Slot,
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
    /// Validates intrinsic breaker fields before inserting into the database.
    ///
    /// ## Errors
    ///
    /// Returns a [`BreakerValidationError`] if slot, pole, or amperage rules are violated.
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
    fn slot_start(&self) -> Slot {
        self.slot_start
    }

    fn pole_count(&self) -> PoleCount {
        self.pole_count
    }
}

/// Position within a panel slot (`Full` for standard breakers, `A`/`B` for tandem halves).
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

/// Number of bus poles occupied by a breaker on a US 120/240V split-phase panel.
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

/// Functional category of a panel-mounted breaker or device.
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

/// Errors produced when validating a [`Breaker`] or its placement in a panel.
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
    #[error("slot {slot} exceeds panel capacity of {panel_slots} slots")]
    SlotOutOfBounds { slot: u32, panel_slots: u32 },
    #[error("slot {slot} ({sub_slot}) conflicts with an existing breaker")]
    SlotOverlap { slot: u32, sub_slot: SubSlot },
    #[error("panel does not support Plug-on Neutral (PoN) devices")]
    PlugOnNeutralNotSupported,
}

impl From<SlotValidationError> for BreakerValidationError {
    fn from(value: SlotValidationError) -> Self {
        match value {
            SlotValidationError::ZeroSlotStart => Self::ZeroSlotStart,
        }
    }
}

/// Validates that a breaker fits within `panel_slots`, respects PoN support,
/// and does not overlap any `existing` breakers on the same panel.
///
/// ## Errors
///
/// Returns a [`BreakerValidationError`] if any occupied slot is out of bounds,
/// overlaps an existing breaker, or requires PoN on a non-PoN panel.
pub fn validate_panel_placement<B>(
    candidate: &B,
    candidate_sub_slot: SubSlot,
    candidate_pon: bool,
    panel_slots: u32,
    panel_pon: bool,
    existing: &[Breaker],
    ignore_breaker_id: Option<DbKey>,
) -> Result<(), BreakerValidationError>
where
    B: ConsumesSlots,
{
    if candidate_pon && !panel_pon {
        return Err(BreakerValidationError::PlugOnNeutralNotSupported);
    }

    let candidate_slots = candidate.occupied_slots();
    for &slot in &candidate_slots {
        if slot > panel_slots {
            return Err(BreakerValidationError::SlotOutOfBounds { slot, panel_slots });
        }
    }

    for other in existing {
        if ignore_breaker_id == Some(other.id) {
            continue;
        }
        let other_slots = other.occupied_slots();
        for &slot in &candidate_slots {
            if other_slots.contains(&slot) && sub_slots_conflict(candidate_sub_slot, other.sub_slot)
            {
                return Err(BreakerValidationError::SlotOverlap {
                    slot,
                    sub_slot: candidate_sub_slot,
                });
            }
        }
    }

    Ok(())
}

const fn sub_slots_conflict(a: SubSlot, b: SubSlot) -> bool {
    matches!(
        (a, b),
        (SubSlot::Full, _)
            | (_, SubSlot::Full)
            | (SubSlot::A, SubSlot::A)
            | (SubSlot::B, SubSlot::B)
    )
}

fn validate_breaker_fields(
    slot_start: Slot,
    sub_slot: &SubSlot,
    pole_count: &PoleCount,
    rating_amps: Option<u32>,
    breaker_type: &BreakerType,
) -> Result<(), BreakerValidationError> {
    if slot_start.raw_value() == 0 {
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
            slot_start: 1.try_into().expect("non-zero slot start should be valid"),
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
        assert_eq!(
            Slot::try_from(0).map_err(|err| err.into()),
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
        two_pole_odd.slot_start = 1.try_into().expect("slot position should be valid");
        two_pole_odd.pole_count = PoleCount::Two;
        assert_eq!(two_pole_odd.occupied_slots(), vec![1, 3]);

        let mut two_pole_even = valid_standard_breaker();
        two_pole_even.slot_start = 2.try_into().expect("slot position should be valid");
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

    #[test]
    fn panel_placement_checks_bounds_pon_tandems_and_two_pole_overlaps() {
        let existing_two_pole = Breaker {
            id: 1,
            panel_id: 1,
            slot_start: 1.try_into().expect("slot position should be valid"),
            sub_slot: SubSlot::Full,
            pole_count: PoleCount::Two,
            rating_amps: Some(100),
            breaker_type: BreakerType::SubpanelFeed,
            plug_on_neutral: false,
            label_override: None,
            box_label_override: None,
            notes: None,
            timestamps: Timestamps {
                created_at: String::from("2026-01-01T00:00:00Z"),
                updated_at: String::from("2026-01-01T00:00:00Z"),
            },
        };
        let existing_tandem_a = Breaker {
            id: 2,
            panel_id: 1,
            slot_start: 5.try_into().expect("slot position should be valid"),
            sub_slot: SubSlot::A,
            pole_count: PoleCount::One,
            rating_amps: Some(20),
            breaker_type: BreakerType::Standard,
            plug_on_neutral: false,
            label_override: None,
            box_label_override: None,
            notes: None,
            timestamps: Timestamps {
                created_at: String::from("2026-01-01T00:00:00Z"),
                updated_at: String::from("2026-01-01T00:00:00Z"),
            },
        };
        let existing = vec![existing_two_pole, existing_tandem_a];

        // Slot 3 is occupied by the 2-pole breaker at slot 1 ([1, 3]).
        let mut collides_two_pole = valid_standard_breaker();
        collides_two_pole.slot_start = 3.try_into().expect("slot position should be valid");
        assert_eq!(
            validate_panel_placement(
                &collides_two_pole,
                collides_two_pole.sub_slot,
                collides_two_pole.plug_on_neutral,
                20,
                true,
                &existing,
                None,
            ),
            Err(BreakerValidationError::SlotOverlap {
                slot: 3,
                sub_slot: SubSlot::Full
            })
        );

        // Tandem B at slot 5 pairs cleanly with existing Tandem A at slot 5.
        let mut tandem_b = valid_standard_breaker();
        tandem_b.slot_start = 5.try_into().expect("slot position should be valid");
        tandem_b.sub_slot = SubSlot::B;
        assert_eq!(
            validate_panel_placement(
                &tandem_b,
                tandem_b.sub_slot,
                tandem_b.plug_on_neutral,
                20,
                true,
                &existing,
                None,
            ),
            Ok(())
        );

        // Full breaker at slot 5 collides with existing Tandem A.
        let mut full_at_5 = valid_standard_breaker();
        full_at_5.slot_start = 5.try_into().expect("slot position should be valid");
        assert_eq!(
            validate_panel_placement(
                &full_at_5,
                full_at_5.sub_slot,
                full_at_5.plug_on_neutral,
                20,
                true,
                &existing,
                None,
            ),
            Err(BreakerValidationError::SlotOverlap {
                slot: 5,
                sub_slot: SubSlot::Full
            })
        );

        // 2-pole at slot 19 in a 20-slot panel would occupy [19, 21] -> out of bounds.
        let mut oob = valid_standard_breaker();
        oob.slot_start = 19.try_into().expect("slot position should be valid");
        oob.pole_count = PoleCount::Two;
        assert_eq!(
            validate_panel_placement(
                &oob,
                oob.sub_slot,
                oob.plug_on_neutral,
                20,
                true,
                &existing,
                None
            ),
            Err(BreakerValidationError::SlotOutOfBounds {
                slot: 21,
                panel_slots: 20
            })
        );

        // PoN breaker in a non-PoN panel is rejected.
        let mut pon = valid_standard_breaker();
        pon.slot_start = 2.try_into().expect("slot position should be valid");
        pon.plug_on_neutral = true;
        assert_eq!(
            validate_panel_placement(
                &pon,
                pon.sub_slot,
                pon.plug_on_neutral,
                20,
                false,
                &existing,
                None
            ),
            Err(BreakerValidationError::PlugOnNeutralNotSupported)
        );
    }
}
