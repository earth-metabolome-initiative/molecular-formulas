//! Typed Diesel functions for formula validation and search on SQLite and
//! PostgreSQL.

#[cfg(feature = "diesel-postgres")]
use diesel::sql_types::{Array, Integer};
use diesel::sql_types::{Bool, Nullable, Text};

#[diesel::declare_sql_function]
extern "SQL" {
    /// Returns true for valid formula text and SQL `NULL` for missing input.
    /// Malformed text raises a database error.
    fn must_be_molecular_formula(formula: Nullable<Text>) -> Nullable<Bool>;
}

#[cfg(feature = "diesel-postgres")]
#[diesel::declare_sql_function]
extern "SQL" {
    /// Returns the [search keys](crate::formula_index::presence_keys) of a
    /// formula on PostgreSQL and SQL `NULL` for missing input. Malformed text
    /// raises a database error.
    fn mf_presence(formula: Nullable<Text>) -> Nullable<Array<Integer>>;
}
