//! Search keys for the elements and explicit isotopes of a formula.
//!
//! A database indexes these keys to find the formulas containing an element or
//! an isotope without parsing every stored formula.

use alloc::vec::Vec;

use elements_rs::{AtomicNumber, Element, ElementVariant, Isotope, MassNumber};

use crate::{
    ChargeLike, ChemicalFormula, ChemicalTree, CountLike, MolecularFormula, errors::ParserError,
};

/// Returns the key carried by every formula that contains `element`, with or
/// without an isotope label.
///
/// The key is the atomic number multiplied by 100,000.
///
/// # Example
///
/// ```rust
/// use molecular_formulas::{formula_index::element_key, prelude::Element};
///
/// assert_eq!(element_key(Element::C), 600_000);
/// ```
#[must_use]
pub fn element_key(element: Element) -> i32 {
    i32::from(element.atomic_number()) * 100_000
}

/// Returns the key carried by every formula that contains an atom explicitly
/// labelled as `isotope`.
///
/// The key is the [`element_key`] of the isotope's element plus its mass
/// number.
///
/// # Example
///
/// ```rust
/// use molecular_formulas::{
///     formula_index::isotope_key,
///     prelude::{Element, Isotope},
/// };
///
/// let carbon_13 = Isotope::try_from((Element::C, 13_u16)).unwrap();
/// assert_eq!(isotope_key(carbon_13), 600_013);
/// ```
#[must_use]
pub fn isotope_key(isotope: Isotope) -> i32 {
    element_key(isotope.element()) + i32::from(isotope.mass_number())
}

/// Keeps `keys` sorted and distinct.
fn insert(keys: &mut Vec<i32>, key: i32) {
    if let Err(position) = keys.binary_search(&key) {
        keys.insert(position, key);
    }
}

/// Adds the keys of every atom in `tree`, whatever its count.
fn collect<Count: CountLike, Charge: ChargeLike, Extension>(
    tree: &ChemicalTree<Count, Charge, Extension>,
    keys: &mut Vec<i32>,
) {
    match tree {
        ChemicalTree::Element(element) => insert(keys, element_key(*element)),
        ChemicalTree::Isotope(isotope) => {
            insert(keys, element_key(isotope.element()));
            insert(keys, isotope_key(*isotope));
        }
        ChemicalTree::Radical(radical) => collect(radical.as_ref(), keys),
        ChemicalTree::Charge(charge) => collect(charge.as_ref(), keys),
        ChemicalTree::Repeat(repeat) => collect(repeat.as_ref(), keys),
        ChemicalTree::Unit(unit) => collect(unit.as_ref(), keys),
        ChemicalTree::Sequence(sequence) => {
            for child in sequence.iter() {
                collect(child, keys);
            }
        }
        ChemicalTree::Extension(_) => {}
    }
}

/// Returns the sorted, distinct search keys of `formula`.
///
/// The formula carries the [`element_key`] of each element it contains and the
/// [`isotope_key`] of each isotope it labels explicitly. A key is present
/// exactly when [`MolecularFormula::contains_element`] or
/// [`MolecularFormula::contains_isotope`] holds for the parsed formula.
///
/// # Errors
///
/// Returns the default [`ChemicalFormula`] parser's error on malformed text.
///
/// # Example
///
/// ```rust
/// use molecular_formulas::formula_index::presence_keys;
///
/// // Hydrogen and carbon. Unlabelled methane does not match a carbon-13 search.
/// assert_eq!(presence_keys("CH4")?, [100_000, 600_000]);
/// assert_eq!(presence_keys("[13C]H4")?, [100_000, 600_000, 600_013]);
/// # Ok::<(), molecular_formulas::errors::ParserError>(())
/// ```
pub fn presence_keys(formula: &str) -> Result<Vec<i32>, ParserError> {
    let formula: ChemicalFormula = formula.parse()?;
    let mut keys = Vec::new();
    for (_, tree) in formula.counted_mixtures() {
        collect(tree, &mut keys);
    }
    Ok(keys)
}
