use rusqlite::{Rows, fallible_iterator::FallibleIterator};

use crate::db::DatabaseError;

pub mod panel;

type ActionResult<T> = Result<T, DatabaseError>;

fn collect_rows<'rs, T>(rows: Rows<'rs>) -> ActionResult<Vec<T>>
where
    T: for<'r> TryFrom<&'r rusqlite::Row<'r>, Error = rusqlite::Error>,
{
    Ok(rows.map(|row| row.try_into()).collect::<Vec<T>>()?)
}
