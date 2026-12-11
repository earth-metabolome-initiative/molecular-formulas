//! Exercises the registered function through SQLite's SQL interface.

use diesel::{
    connection::SimpleConnection,
    dsl::sql,
    prelude::*,
    result::{DatabaseErrorKind, Error},
    sql_types::{Integer, Nullable, Text},
};
use molecular_formulas::{sql::must_be_molecular_formula, sqlite::register};

/// Asserts that `result` is refused by the `CHECK` named `constraint`.
fn assert_check_violation(result: QueryResult<usize>, constraint: &str) {
    match result {
        Err(Error::DatabaseError(DatabaseErrorKind::CheckViolation, information)) => {
            assert_eq!(information.message(), format!("CHECK constraint failed: {constraint}"));
        }
        other => panic!("expected a violation of {constraint}, got {other:?}"),
    }
}

diesel::table! {
    /// Samples with a formula constraint.
    samples (identifier) {
        /// Sample identifier.
        identifier -> Integer,
        /// Submitted molecular formula text.
        formula -> Nullable<Text>,
    }
}

#[test]
fn validates_on_an_embedded_connection() {
    let connection = &mut SqliteConnection::establish(":memory:").unwrap();
    let unregistered = &mut SqliteConnection::establish(":memory:").unwrap();
    register(connection).unwrap();
    let error = diesel::select(must_be_molecular_formula(Some("H2O")))
        .get_result::<Option<bool>>(unregistered)
        .unwrap_err();
    assert!(error.to_string().contains("no such function"));
    connection.set_trusted_schema(false).unwrap();
    connection
        .batch_execute(
            "CREATE TABLE samples (
                 identifier INTEGER PRIMARY KEY,
                 formula TEXT CONSTRAINT samples_formula CHECK (must_be_molecular_formula(formula))
             )",
        )
        .unwrap();
    let formulas = [
        Some("CuSO4.5H2O"),
        Some("SO₄²⁻"),
        Some("[13C]H4"),
        Some("[Co(NH3)5Cl]Cl2"),
        Some("C65535"),
        None,
    ];
    for formula in formulas {
        diesel::insert_into(samples::table)
            .values(samples::formula.eq(formula))
            .execute(connection)
            .unwrap();
    }
    let rows = samples::table
        .order(samples::identifier)
        .select((samples::formula, must_be_molecular_formula(samples::formula)))
        .load::<(Option<String>, Option<bool>)>(connection)
        .unwrap();
    assert_eq!(rows, formulas.map(|formula| (formula.map(String::from), formula.map(|_| true))));
    for malformed in ["C65536", "C6H12Ox", "·", "", "(OH"] {
        let answer = diesel::select(must_be_molecular_formula(Some(malformed)))
            .get_result::<Option<bool>>(connection)
            .unwrap();
        assert_eq!(answer, Some(false), "{malformed:?}");
        assert_check_violation(
            diesel::insert_into(samples::table)
                .values(samples::formula.eq(malformed))
                .execute(connection),
            "samples_formula",
        );
    }
    assert_check_violation(
        diesel::update(samples::table).set(samples::formula.eq("C65536")).execute(connection),
        "samples_formula",
    );
    let stored = samples::table
        .order(samples::identifier)
        .select(samples::formula)
        .load::<Option<String>>(connection)
        .unwrap();
    assert_eq!(stored, formulas.map(|formula| formula.map(String::from)));
    connection
        .batch_execute("CREATE TABLE required (formula TEXT NOT NULL CHECK (must_be_molecular_formula(formula)))")
        .unwrap();
    assert!(matches!(
        connection.batch_execute("INSERT INTO required VALUES (NULL)"),
        Err(Error::DatabaseError(DatabaseErrorKind::NotNullViolation, _))
    ));
}

#[test]
fn validates_in_an_untrusted_generated_column() {
    let connection = &mut SqliteConnection::establish(":memory:").unwrap();
    connection.set_trusted_schema(false).unwrap();
    register(connection).unwrap();
    connection
        .batch_execute(
            "CREATE TABLE formulas (
                 formula TEXT, valid INTEGER GENERATED ALWAYS AS (must_be_molecular_formula(formula))
             );
             INSERT INTO formulas (formula) VALUES ('H2O')",
        )
        .unwrap();
    connection.batch_execute("UPDATE formulas SET formula = '·'").unwrap();
    let valid = diesel::select(sql::<Nullable<Integer>>("(SELECT valid FROM formulas)"))
        .get_result::<Option<i32>>(connection)
        .unwrap();
    assert_eq!(valid, Some(0));
}

#[test]
fn preserves_argument_encoding_errors() {
    #[derive(Debug, diesel::expression::AsExpression)]
    #[diesel(sql_type = Text)]
    struct FormulaBytes<'input>(&'input [u8]);

    impl diesel::serialize::ToSql<Text, diesel::sqlite::Sqlite> for FormulaBytes<'_> {
        fn to_sql<'bind>(
            &'bind self,
            output: &mut diesel::serialize::Output<'bind, '_, diesel::sqlite::Sqlite>,
        ) -> diesel::serialize::Result {
            output.set_value(std::str::from_utf8(self.0)?);
            Ok(diesel::serialize::IsNull::No)
        }
    }

    let connection = &mut SqliteConnection::establish(":memory:").unwrap();
    register(connection).unwrap();
    let error = diesel::select(must_be_molecular_formula(Some(FormulaBytes(b"H\xffO"))))
        .get_result::<Option<bool>>(connection)
        .unwrap_err();
    assert!(
        matches!(error, diesel::result::Error::SerializationError(source) if source.is::<std::str::Utf8Error>())
    );
}

#[test]
fn answers_false_for_other_sqlite_values() {
    let connection = &mut SqliteConnection::establish(":memory:").unwrap();
    register(connection).unwrap();
    // SQL literals exercise storage classes that a typed text argument cannot
    // bind. The blob holds the bytes of `H2O`.
    for expression in
        ["x'48324f'", "1", "1.0", "CAST(x'ff' AS TEXT)", "CAST(x'48324f0021' AS TEXT)"]
    {
        let answer = diesel::select(must_be_molecular_formula(sql::<Nullable<Text>>(expression)))
            .get_result::<Option<bool>>(connection)
            .unwrap();
        assert_eq!(answer, Some(false), "{expression}");
    }
}
