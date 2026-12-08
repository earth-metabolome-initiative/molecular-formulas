//! One write scenario checked on every database engine.

use diesel::connection::SimpleConnection;
use molecular_formulas::{
    formula_index::{element_key, isotope_key},
    prelude::{Element, Isotope},
};

/// Writes to `compounds (id, formula)` and checks each search after every
/// write. `search` returns the matching identifiers in ascending order.
pub fn check_searches<Connection: SimpleConnection>(
    connection: &mut Connection,
    search: impl Fn(&mut Connection, i32) -> Vec<i64>,
) {
    let carbon = element_key(Element::C);
    let fluorine = element_key(Element::F);
    let carbon_12 = isotope_key(Isotope::try_from((Element::C, 12_u16)).unwrap());
    let carbon_13 = isotope_key(Isotope::try_from((Element::C, 13_u16)).unwrap());
    let none: [i64; 0] = [];

    connection
        .batch_execute(
            "INSERT INTO compounds (id, formula)
             VALUES (30, '[13C]C'), (10, '[13C]H4'), (20, 'CH4'), (40, 'Fe2O3')",
        )
        .unwrap();
    assert_eq!(search(connection, carbon), [10, 20, 30]);
    assert_eq!(search(connection, carbon_13), [10, 30]);
    assert_eq!(search(connection, carbon_12), none);
    assert_eq!(search(connection, element_key(Element::Fe)), [40]);
    assert_eq!(search(connection, fluorine), none);

    connection.batch_execute("UPDATE compounds SET formula = '[12C]O2' WHERE id = 10").unwrap();
    assert_eq!(search(connection, carbon_12), [10]);
    assert_eq!(search(connection, carbon_13), [30]);
    assert_eq!(search(connection, element_key(Element::H)), [20]);

    connection.batch_execute("DELETE FROM compounds WHERE id = 30").unwrap();
    assert_eq!(search(connection, carbon_13), none);
    assert_eq!(search(connection, carbon), [10, 20]);

    for statement in [
        "INSERT INTO compounds (id, formula) VALUES (60, 'CaF2'), (70, 'not a formula')",
        "UPDATE compounds SET formula = '(OH' WHERE id = 20",
    ] {
        assert!(connection.batch_execute(statement).is_err(), "{statement}");
        assert_eq!(search(connection, fluorine), none, "{statement}");
        assert_eq!(search(connection, carbon), [10, 20], "{statement}");
    }
}
