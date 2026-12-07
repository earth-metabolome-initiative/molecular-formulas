//! Element and isotope search through an application-owned SQLite lookup
//! table.

use diesel::{
    connection::SimpleConnection,
    dsl::sql,
    prelude::*,
    sql_types::{Nullable, Text},
};
use molecular_formulas::sqlite::{mf_presence, register};

mod presence;

diesel::table! {
    /// Search keys of each compound.
    compound_keys (key, compound_id) {
        /// Element or isotope search key.
        key -> Integer,
        /// Compound carrying the key.
        compound_id -> BigInt,
    }
}

fn connection() -> SqliteConnection {
    let mut connection = SqliteConnection::establish(":memory:").unwrap();
    register(&mut connection).unwrap();
    connection.set_trusted_schema(false).unwrap();
    connection
}

#[test]
fn searches_a_lookup_table_filled_by_triggers() {
    let connection = &mut connection();
    connection
        .batch_execute(
            "CREATE TABLE compounds (id INTEGER PRIMARY KEY, formula TEXT NOT NULL);
             CREATE TABLE compound_keys (
                 key INTEGER NOT NULL, compound_id INTEGER NOT NULL, PRIMARY KEY (key, compound_id)
             ) WITHOUT ROWID;
             CREATE INDEX compound_keys_by_compound ON compound_keys (compound_id);
             CREATE TRIGGER compounds_insert AFTER INSERT ON compounds BEGIN
                 INSERT INTO compound_keys
                 SELECT value, NEW.id FROM json_each(mf_presence(NEW.formula));
             END;
             CREATE TRIGGER compounds_update AFTER UPDATE OF formula ON compounds BEGIN
                 DELETE FROM compound_keys WHERE compound_id = NEW.id;
                 INSERT INTO compound_keys
                 SELECT value, NEW.id FROM json_each(mf_presence(NEW.formula));
             END;
             CREATE TRIGGER compounds_delete AFTER DELETE ON compounds BEGIN
                 DELETE FROM compound_keys WHERE compound_id = OLD.id;
             END;",
        )
        .unwrap();
    presence::check_searches(connection, |connection, key| {
        compound_keys::table
            .filter(compound_keys::key.eq(key))
            .select(compound_keys::compound_id)
            .order(compound_keys::compound_id)
            .load(connection)
            .unwrap()
    });
}

#[test]
fn returns_a_json_array_and_null_for_missing_text() {
    let connection = &mut connection();
    let mut keys = |formula: Option<&str>| {
        diesel::select(mf_presence(formula)).get_result::<Option<String>>(connection)
    };
    assert_eq!(keys(Some("[13C]H4")).unwrap().as_deref(), Some("[100000,600000,600013]"));
    assert_eq!(keys(None).unwrap(), None);
    assert_eq!(keys(Some("·")).unwrap_err().to_string(), "The molecular tree is empty.");
    let blob = diesel::select(mf_presence(sql::<Nullable<Text>>("x'48324f'")))
        .get_result::<Option<String>>(connection);
    assert!(blob.is_err(), "{blob:?}");
}

#[test]
fn reports_a_formula_that_cannot_be_bound() {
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

    let error = diesel::select(mf_presence(Some(FormulaBytes(b"H\xffO"))))
        .get_result::<Option<String>>(&mut connection())
        .unwrap_err();
    assert!(
        matches!(error, diesel::result::Error::SerializationError(source) if source.is::<std::str::Utf8Error>())
    );
}
