//! SQLite registration of the formula validation and search key functions.

#![forbid(unsafe_code)]

use alloc::string::String;
use core::fmt::Write;

use diesel::{
    deserialize::{self, FromSql},
    result::QueryResult,
    serialize::{self, Output, ToSql},
    sql_types::{Bool, Nullable, Text},
    sqlite::{Sqlite, SqliteConnection, SqliteFunctionBehavior, SqliteType, SqliteValue},
};

use crate::{
    errors::ParserError, formula_index::presence_keys, sql::must_be_molecular_formula_utils,
    validate_molecular_formula,
};

#[diesel::declare_sql_function]
extern "SQL" {
    /// Returns the [search keys](crate::formula_index::presence_keys) of a
    /// formula on SQLite, as a JSON array, and SQL `NULL` for missing input.
    /// Malformed text raises a database error.
    fn mf_presence(formula: Nullable<Text>) -> Nullable<Text>;
}

/// Reads a `TEXT` argument and refuses every other storage class.
fn read_text<'value>(
    value: &'value mut SqliteValue<'_, '_, '_>,
) -> deserialize::Result<&'value str> {
    if !matches!(value.value_type(), Some(SqliteType::Text)) {
        return Err("expected TEXT".into());
    }
    Ok(value.read_text())
}

/// Reports parser errors when Diesel writes the SQL result so callers see the
/// cause.
#[derive(Debug, diesel::deserialize::FromSqlRow)]
struct FormulaValidation(Result<(), ParserError>);

impl FromSql<Text, Sqlite> for FormulaValidation {
    fn from_sql(mut value: SqliteValue<'_, '_, '_>) -> deserialize::Result<Self> {
        Ok(Self(validate_molecular_formula(read_text(&mut value)?)))
    }
}

impl ToSql<Bool, Sqlite> for FormulaValidation {
    fn to_sql<'borrow>(
        &'borrow self,
        output: &mut Output<'borrow, '_, Sqlite>,
    ) -> serialize::Result {
        self.0?;
        <bool as ToSql<Bool, Sqlite>>::to_sql(&true, output)
    }
}

/// Holds the search keys as a JSON array, which `json_each` expands into rows.
/// Parser errors are reported when Diesel writes the SQL result.
#[derive(Debug, diesel::deserialize::FromSqlRow)]
struct PresenceKeys(Result<String, ParserError>);

impl FromSql<Text, Sqlite> for PresenceKeys {
    fn from_sql(mut value: SqliteValue<'_, '_, '_>) -> deserialize::Result<Self> {
        Ok(Self(presence_keys(read_text(&mut value)?).map(|keys| {
            let mut json = String::with_capacity(2 + keys.len() * 9);
            json.push('[');
            for (position, key) in keys.into_iter().enumerate() {
                if position != 0 {
                    json.push(',');
                }
                write!(json, "{key}").expect("writing to a String cannot fail");
            }
            json.push(']');
            json
        })))
    }
}

impl ToSql<Text, Sqlite> for PresenceKeys {
    fn to_sql<'borrow>(
        &'borrow self,
        output: &mut Output<'borrow, '_, Sqlite>,
    ) -> serialize::Result {
        <str as ToSql<Text, Sqlite>>::to_sql(self.0.as_ref().map_err(|error| *error)?, output)
    }
}

/// Registers `must_be_molecular_formula` and `mf_presence` on this connection.
///
/// # Errors
///
/// Returns the database error if SQLite refuses registration.
pub fn register(connection: &mut SqliteConnection) -> QueryResult<()> {
    let behavior = SqliteFunctionBehavior::DETERMINISTIC.union(SqliteFunctionBehavior::INNOCUOUS);
    must_be_molecular_formula_utils::register_impl_with_behavior(
        connection,
        behavior,
        core::convert::identity::<Option<FormulaValidation>>,
    )?;
    mf_presence_utils::register_impl_with_behavior(
        connection,
        behavior,
        core::convert::identity::<Option<PresenceKeys>>,
    )
}
