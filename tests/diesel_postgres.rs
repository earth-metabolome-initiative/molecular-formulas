//! Live PostgreSQL formula storage using `DATABASE_URL`.

use diesel::{
    pg::Pg,
    prelude::*,
    result::Error,
    serialize::{self, Output, ToSql},
    sql_types::Text,
};
use molecular_formulas::sql::mf_presence;

mod support;

#[test]
#[ignore = "requires a live PostgreSQL server and DATABASE_URL"]
fn postgres_stores_and_loads_formula_text() {
    let database_url = std::env::var("DATABASE_URL").expect("set DATABASE_URL for PostgreSQL");
    let mut connection = PgConnection::establish(&database_url).unwrap();
    support::check_formula_storage!(&mut connection);
}

#[test]
#[ignore = "requires a live PostgreSQL server and DATABASE_URL"]
fn postgres_reports_a_formula_that_cannot_be_bound() {
    #[derive(Debug, diesel::expression::AsExpression)]
    #[diesel(sql_type = Text)]
    struct FormulaBytes<'input>(&'input [u8]);

    impl ToSql<Text, Pg> for FormulaBytes<'_> {
        fn to_sql<'bind>(&'bind self, output: &mut Output<'bind, '_, Pg>) -> serialize::Result {
            <str as ToSql<Text, Pg>>::to_sql(std::str::from_utf8(self.0)?, &mut output.reborrow())
        }
    }

    let database_url = std::env::var("DATABASE_URL").expect("set DATABASE_URL for PostgreSQL");
    let mut connection = PgConnection::establish(&database_url).unwrap();
    let error = diesel::select(mf_presence(Some(FormulaBytes(b"H\xffO"))))
        .get_result::<Option<Vec<i32>>>(&mut connection)
        .unwrap_err();
    assert!(
        matches!(error, Error::SerializationError(source) if source.is::<std::str::Utf8Error>())
    );
}
