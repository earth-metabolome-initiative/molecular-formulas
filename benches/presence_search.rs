//! Times complete element and isotope searches over 6,000 compounds, either
//! read and parsed by the client or answered from an index.
//!
//! PostgreSQL needs the `molecular_formulas` extension installed.
//!
//! ```sh
//! DATABASE_URL=dbname=postgres cargo bench --bench presence_search \
//!     --features diesel-sqlite,diesel-postgres,diesel/postgres
//! ```

use criterion::{Criterion, criterion_group, criterion_main};
use diesel::{connection::SimpleConnection, prelude::*};
use molecular_formulas::{
    formula_index::{element_key, isotope_key},
    prelude::{ChemicalFormula, Element, Isotope, MolecularFormula},
    sql::mf_presence,
    sqlite::register,
};

diesel::table! {
    /// Compounds searched by the benchmark.
    compounds (id) {
        /// Compound identifier.
        id -> BigInt,
        /// Formula text.
        formula -> Text,
    }
}

diesel::table! {
    /// SQLite lookup table of the search keys of each compound.
    compound_keys (key, compound_id) {
        /// Element or isotope search key.
        key -> Integer,
        /// Compound carrying the key.
        compound_id -> BigInt,
    }
}

const FORMULAS: [&str; 12] = [
    "C6H12O6",
    "CH4",
    "Fe2O3",
    "CaF2",
    "[13C]H4",
    "[13C]C2H6",
    "H2O",
    "CuSO4.5H2O",
    "C2H5F",
    "FeF3",
    "(CH2)6",
    "NaCl",
];

/// Assigns the formulas to 6,000 identifiers in a fixed pseudo-random order.
fn fixture() -> impl Iterator<Item = (i64, &'static str)> {
    let mut state = 0x4d46_5052_u32;
    (1..=6_000).map(move |identifier| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (identifier, FORMULAS[usize::try_from(state >> 16).unwrap() % FORMULAS.len()])
    })
}

#[derive(Clone, Copy)]
enum Needle {
    Element(Element),
    Isotope(Isotope),
}

impl Needle {
    fn key(self) -> i32 {
        match self {
            Self::Element(element) => element_key(element),
            Self::Isotope(isotope) => isotope_key(isotope),
        }
    }

    fn matches(self, formula: &ChemicalFormula) -> bool {
        match self {
            Self::Element(element) => formula.contains_element(element),
            Self::Isotope(isotope) => formula.contains_isotope(isotope),
        }
    }
}

/// Reads every compound in identifier order and keeps those matching `needle`.
macro_rules! scan {
    ($connection:ty) => {
        |connection: &mut $connection, needle: Needle| {
            compounds::table
                .select((compounds::id, compounds::formula))
                .order(compounds::id)
                .load_iter::<(i64, ChemicalFormula), diesel::connection::DefaultLoadingMode>(
                    connection,
                )
                .unwrap()
                .filter_map(|row| {
                    let (identifier, formula) = row.unwrap();
                    needle.matches(&formula).then_some(identifier)
                })
                .collect()
        }
    };
}

macro_rules! fill {
    ($connection:expr) => {
        diesel::insert_into(compounds::table)
            .values(
                fixture()
                    .map(|(identifier, formula)| {
                        (compounds::id.eq(identifier), compounds::formula.eq(formula))
                    })
                    .collect::<Vec<_>>(),
            )
            .execute($connection)
            .unwrap()
    };
}

type Search<Connection> = fn(&mut Connection, Needle) -> Vec<i64>;

fn bench_engine<Connection>(
    criterion: &mut Criterion,
    engine: &str,
    connection: &mut Connection,
    methods: [(&str, Search<Connection>); 2],
) {
    let needles = [
        ("C", Needle::Element(Element::C)),
        ("F", Needle::Element(Element::F)),
        ("13C", Needle::Isotope(Isotope::try_from((Element::C, 13_u16)).unwrap())),
        ("Au", Needle::Element(Element::Au)),
    ];
    let mut group = criterion.benchmark_group(engine);
    for (label, needle) in needles {
        let expected: Vec<i64> = fixture()
            .filter_map(|(identifier, formula)| {
                needle.matches(&formula.parse().unwrap()).then_some(identifier)
            })
            .collect();
        for (method, search) in methods {
            assert_eq!(search(connection, needle), expected, "{engine} {method} {label}");
            group.bench_function(format!("{method}/{label}"), |bencher| {
                bencher.iter(|| search(connection, needle));
            });
        }
    }
    group.finish();
}

fn sqlite(criterion: &mut Criterion) {
    let connection = &mut SqliteConnection::establish(":memory:").unwrap();
    register(connection).unwrap();
    connection
        .batch_execute(
            "CREATE TABLE compounds (id INTEGER PRIMARY KEY, formula TEXT NOT NULL);
             CREATE TABLE compound_keys (
                 key INTEGER NOT NULL, compound_id INTEGER NOT NULL, PRIMARY KEY (key, compound_id)
             ) WITHOUT ROWID;
             CREATE TRIGGER compounds_insert AFTER INSERT ON compounds BEGIN
                 INSERT INTO compound_keys
                 SELECT value, NEW.id FROM json_each(mf_presence(NEW.formula));
             END",
        )
        .unwrap();
    fill!(connection);
    connection.batch_execute("ANALYZE").unwrap();
    bench_engine(
        criterion,
        "sqlite",
        connection,
        [
            ("scan", scan!(SqliteConnection)),
            ("lookup_table", |connection, needle| {
                compound_keys::table
                    .filter(compound_keys::key.eq(needle.key()))
                    .select(compound_keys::compound_id)
                    .order(compound_keys::compound_id)
                    .load(connection)
                    .unwrap()
            }),
        ],
    );
}

fn postgres(criterion: &mut Criterion) {
    let database_url = std::env::var("DATABASE_URL").expect("set DATABASE_URL for PostgreSQL");
    let connection = &mut PgConnection::establish(&database_url).unwrap();
    connection
        .batch_execute(
            "CREATE EXTENSION IF NOT EXISTS molecular_formulas;
             CREATE TEMP TABLE compounds (id BIGINT PRIMARY KEY, formula TEXT NOT NULL)",
        )
        .unwrap();
    fill!(connection);
    // Built after the load, so no entry waits in the GIN pending list, which
    // autovacuum never flushes on a temporary table.
    connection
        .batch_execute(
            "CREATE INDEX compounds_presence ON compounds USING gin (mf_presence(formula));
             ANALYZE compounds",
        )
        .unwrap();
    bench_engine(
        criterion,
        "postgres",
        connection,
        [
            ("scan", scan!(PgConnection)),
            ("gin_index", |connection, needle| {
                compounds::table
                    .filter(mf_presence(compounds::formula.nullable()).contains(vec![needle.key()]))
                    .select(compounds::id)
                    .order(compounds::id)
                    .load(connection)
                    .unwrap()
            }),
        ],
    );
}

criterion_group!(benches, sqlite, postgres);
criterion_main!(benches);
