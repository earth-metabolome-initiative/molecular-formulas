//! Element and isotope search through a GIN expression index on an
//! application-owned PostgreSQL table.

use diesel::{
    connection::SimpleConnection,
    pg::Pg,
    prelude::*,
    query_builder::{AstPass, Query, QueryFragment, QueryId},
    query_dsl::RunQueryDslSupport,
    sql_types::{BigInt, Text, Untyped},
};
use molecular_formulas::{formula_index::element_key, prelude::Element, sql::mf_presence};

mod presence;

diesel::table! {
    /// Compounds with an indexed formula column.
    compounds (id) {
        /// Compound identifier.
        id -> BigInt,
        /// Formula text.
        formula -> Text,
    }
}

fn search(key: i32) -> compounds::BoxedQuery<'static, Pg, BigInt> {
    compounds::table
        .filter(mf_presence(compounds::formula.nullable()).contains(vec![key]))
        .select(compounds::id)
        .order(compounds::id)
        .into_boxed()
}

/// Asks the planner how it would run the wrapped statement.
struct Explain<Statement>(Statement);

impl<Statement> QueryId for Explain<Statement> {
    type QueryId = ();

    const HAS_STATIC_QUERY_ID: bool = false;
}

impl<Statement> Query for Explain<Statement> {
    type SqlType = Untyped;
}

impl<Statement> RunQueryDslSupport for Explain<Statement> {}

impl<Statement: QueryFragment<Pg>> QueryFragment<Pg> for Explain<Statement> {
    fn walk_ast<'query>(&'query self, mut pass: AstPass<'_, 'query, Pg>) -> QueryResult<()> {
        pass.push_sql("EXPLAIN ");
        self.0.walk_ast(pass.reborrow())
    }
}

#[derive(Debug, QueryableByName)]
struct PlanLine {
    #[diesel(sql_type = Text, column_name = "QUERY PLAN")]
    detail: String,
}

#[test]
#[ignore = "requires DATABASE_URL and the molecular_formulas PostgreSQL extension"]
fn searches_a_gin_expression_index() {
    let database_url = std::env::var("DATABASE_URL").expect("set DATABASE_URL for PostgreSQL");
    let connection = &mut PgConnection::establish(&database_url).unwrap();
    connection
        .batch_execute(
            "CREATE EXTENSION IF NOT EXISTS molecular_formulas;
             CREATE TEMP TABLE compounds (id BIGINT PRIMARY KEY, formula TEXT NOT NULL);
             CREATE INDEX compounds_presence ON compounds USING gin (mf_presence(formula));
             SET enable_seqscan = off",
        )
        .unwrap();
    presence::check_searches(connection, |connection, key| search(key).load(connection).unwrap());

    let plan = Explain(search(element_key(Element::C))).load::<PlanLine>(connection).unwrap();
    assert!(plan.iter().any(|line| line.detail.contains("compounds_presence")), "{plan:?}");
}
