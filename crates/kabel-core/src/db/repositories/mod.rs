use serde::de::DeserializeOwned;
use serde_rusqlite::from_rows;

use crate::db::DatabaseError;

pub mod panel;

type ActionResult<T> = Result<T, DatabaseError>;

fn rows_as_t<T>(rows: rusqlite::Rows) -> ActionResult<Vec<T>>
where
    T: DeserializeOwned,
{
    Ok(from_rows::<T>(rows).collect::<Result<Vec<T>, _>>()?)
}
