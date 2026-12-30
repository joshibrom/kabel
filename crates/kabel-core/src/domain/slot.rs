//! 1-indexed panel slot representation, parsing, and SQLite conversions.

use std::{fmt, num::NonZeroU32, str::FromStr};

use serde::{Deserialize, Serialize};

use crate::domain::leg::Leg;

/// 1-indexed physical breaker slot number on a panel (`>= 1`).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Slot(NonZeroU32);

impl Slot {
    /// Creates a [`Slot`] if `n` is non-zero, returning `None` for `0`.
    pub const fn new(n: u32) -> Option<Self> {
        match NonZeroU32::new(n) {
            Some(nz) => Some(Self(nz)),
            None => None,
        }
    }

    /// Returns the underlying 1-indexed slot number as a `u32`.
    pub const fn raw_value(self) -> u32 {
        self.0.get()
    }

    /// Returns the companion slot occupied by the second pole of a 2-pole
    /// US split-phase breaker (`self + 2`).
    pub const fn next_pole(self) -> Self {
        Self(self.0.saturating_add(2))
    }

    /// Returns the split-phase bus [`Leg`] (`A` or `B`) for this slot.
    pub const fn leg(self) -> Leg {
        if ((self.raw_value() - 1) / 2).is_multiple_of(2) {
            Leg::A
        } else {
            Leg::B
        }
    }
}

impl fmt::Display for Slot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::ops::Add<u32> for Slot {
    type Output = Self;

    fn add(self, rhs: u32) -> Self::Output {
        Self(self.0.saturating_add(rhs))
    }
}

impl From<Slot> for u32 {
    fn from(slot: Slot) -> Self {
        slot.raw_value()
    }
}

impl TryFrom<u32> for Slot {
    type Error = SlotValidationError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        Self::new(value).ok_or(SlotValidationError::ZeroSlotStart)
    }
}

impl FromStr for Slot {
    type Err = SlotValidationError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let trimmed = s.trim();
        let parsed = trimmed
            .parse::<u32>()
            .map_err(|_| SlotValidationError::InvalidSlot(s.to_owned()))?;
        Self::try_from(parsed)
    }
}

impl rusqlite::ToSql for Slot {
    fn to_sql(&self, a: rusqlite::types::Assign) -> rusqlite::Result<()> {
        a.assign_int(self.raw_value().into())
    }
}

impl rusqlite::types::FromSql for Slot {
    fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
        let raw = value.as_i64()?;
        let unsigned =
            u32::try_from(raw).map_err(|_| rusqlite::types::FromSqlError::OutOfRange(raw))?;
        Self::new(unsigned).ok_or(rusqlite::types::FromSqlError::OutOfRange(raw))
    }
}

/// Errors produced when constructing or parsing a [`Slot`].
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum SlotValidationError {
    /// Slot numbers are 1-indexed, so `0` is invalid.
    #[error("starting slot cannot be zero")]
    ZeroSlotStart,
    /// Input string could not be parsed as a positive 32-bit slot integer.
    #[error("invalid slot '{0}': expected a positive integer")]
    InvalidSlot(String),
}

#[cfg(test)]
mod tests {
    use rusqlite::types::{FromSql, FromSqlError, ValueRef};

    use super::*;

    #[test]
    fn slot_rejects_zero_and_preserves_order_and_display() {
        assert_eq!(Slot::new(0), None);
        assert_eq!(Slot::try_from(0), Err(SlotValidationError::ZeroSlotStart));

        let s1 = Slot::new(1).unwrap();
        let s3 = s1.next_pole();
        assert_eq!(s1 + 2, s3);
        assert_eq!(s3.raw_value(), 3);
        assert_eq!(s3.to_string(), "3");
        assert_eq!(s1.leg(), Leg::A);
        assert_eq!(s3.leg(), Leg::B);
        assert!(s1 < s3);
    }

    #[test]
    fn from_str_parses_positive_slots_and_rejects_zero_or_non_numeric() {
        assert_eq!(Slot::from_str("1"), Ok(Slot::new(1).unwrap()));
        assert_eq!(Slot::from_str(" 12 "), Ok(Slot::new(12).unwrap()));
        assert_eq!(Slot::from_str("0"), Err(SlotValidationError::ZeroSlotStart));
        assert!(matches!(
            Slot::from_str(""),
            Err(SlotValidationError::InvalidSlot(_))
        ));
        assert!(matches!(
            Slot::from_str("-2"),
            Err(SlotValidationError::InvalidSlot(_))
        ));
        assert!(matches!(
            Slot::from_str("1a"),
            Err(SlotValidationError::InvalidSlot(_))
        ));
    }

    #[test]
    fn from_sql_rejects_zero_negative_and_out_of_range_integers() {
        assert!(matches!(
            Slot::column_result(ValueRef::Integer(0)),
            Err(FromSqlError::OutOfRange(0))
        ));
        assert!(matches!(
            Slot::column_result(ValueRef::Integer(-1)),
            Err(FromSqlError::OutOfRange(-1))
        ));
        let too_big = i64::from(u32::MAX) + 1;
        assert!(matches!(
            Slot::column_result(ValueRef::Integer(too_big)),
            Err(FromSqlError::OutOfRange(v)) if v == too_big
        ));
        assert_eq!(
            Slot::column_result(ValueRef::Integer(5)).unwrap(),
            Slot::new(5).unwrap()
        );
    }
}
