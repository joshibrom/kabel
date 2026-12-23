use std::str::FromStr;

use rusqlite::Row;

use crate::db::DatabaseError;

pub mod panel;

type ActionResult<T> = Result<T, DatabaseError>;

/// Parses a required `TEXT` column at `idx` into `T` via [`FromStr`].
#[allow(dead_code)] // Used by upcoming breaker and circuit repositories.
pub(super) fn get_enum<T>(row: &Row<'_>, idx: usize) -> rusqlite::Result<T>
where
    T: FromStr,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    let raw: String = row.get(idx)?;
    raw.parse::<T>().map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(idx, rusqlite::types::Type::Text, Box::new(err))
    })
}

/// Parses an optional `TEXT` column at `idx` into `Option<T>` via [`FromStr`].
pub(super) fn get_opt_enum<T>(row: &Row<'_>, idx: usize) -> rusqlite::Result<Option<T>>
where
    T: FromStr,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    row.get::<_, Option<String>>(idx)?
        .map(|raw| {
            raw.parse::<T>().map_err(|err| {
                rusqlite::Error::FromSqlConversionFailure(
                    idx,
                    rusqlite::types::Type::Text,
                    Box::new(err),
                )
            })
        })
        .transpose()
}
