use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};
use strum::{Display as StrDisplay, EnumString};

#[derive(EnumString, StrDisplay, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leg {
    A,
    B,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot(pub NonZeroU32);

impl Slot {
    pub fn raw_value(&self) -> u32 {
        self.0.get()
    }
}

impl TryFrom<u32> for Slot {
    type Error = SlotValidationError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        Ok(Self(
            NonZeroU32::new(value).ok_or(SlotValidationError::ZeroSlotStart)?,
        ))
    }
}

impl rusqlite::ToSql for Slot {
    fn to_sql(&self, a: rusqlite::types::Assign) -> rusqlite::Result<()> {
        a.assign_int(self.raw_value().into())
    }
}

impl rusqlite::types::FromSql for Slot {
    fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
        let nz = NonZeroU32::new(value.as_i64()? as u32)
            .ok_or(rusqlite::types::FromSqlError::InvalidType)?;
        Ok(Self(nz))
    }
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

/// Errors produced when validating a [`Slot`] or its placement in a panel.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum SlotValidationError {
    #[error("starting slot cannot be zero")]
    ZeroSlotStart,
}
