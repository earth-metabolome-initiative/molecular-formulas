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
    ///
    /// A search repeats the indexed expression, `mf_presence(formula)`.
    ///
    /// ```rust
    /// use diesel::{pg::Pg, prelude::*};
    /// use molecular_formulas::{formula_index::element_key, prelude::Element, sql::mf_presence};
    ///
    /// diesel::table! {
    ///     compounds (id) {
    ///         id -> BigInt,
    ///         formula -> Text,
    ///     }
    /// }
    ///
    /// let with_carbon = compounds::table
    ///     .filter(mf_presence(compounds::formula.nullable()).contains(vec![element_key(Element::C)]))
    ///     .select(compounds::id);
    /// let statement = diesel::debug_query::<Pg, _>(&with_carbon).to_string();
    /// assert!(statement.contains(r#"mf_presence("compounds"."formula") @> $1"#), "{statement}");
    /// ```
    fn mf_presence(formula: Nullable<Text>) -> Nullable<Array<Integer>>;
}
