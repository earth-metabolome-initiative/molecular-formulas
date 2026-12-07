//! PostgreSQL validation and search keys for molecular formula text.

pub use formula_parser::errors::ParserError as Error;
use pgrx_validation_derive::validation;

pgrx::pg_module_magic!(name, version);

#[validation]
/// Validates the input with the default chemical formula parser.
///
/// # Errors
///
/// Returns the parser error when the input is malformed.
pub fn must_be_molecular_formula(formula: &str) -> Result<(), crate::Error> {
    formula_parser::validate_molecular_formula(formula)
}

/// Returns the search keys of a formula for a GIN expression index.
///
/// The planner cost stands for a parse of about a microsecond, so that a
/// search matching many rows still reads the index.
///
/// # Errors
///
/// Returns the parser error when the input is malformed.
#[pgrx::pg_extern(immutable, strict, parallel_safe, cost = 100)]
fn mf_presence(formula: &str) -> Result<Vec<i32>, Error> {
    formula_parser::formula_index::presence_keys(formula)
}
