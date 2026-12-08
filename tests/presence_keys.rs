//! Search keys projected from formula text.

use molecular_formulas::{
    formula_index::{element_key, isotope_key, presence_keys},
    prelude::*,
};
use strum::IntoEnumIterator;

#[test]
fn stored_keys_keep_their_encoding() {
    assert_eq!(presence_keys("[13C]H4").unwrap(), [100_000, 600_000, 600_013]);
    assert_eq!(element_key(Element::Og), 11_800_000);
}

#[test]
fn keys_agree_with_formula_queries() {
    for text in [
        "C6H12O6",
        "[13C]H4",
        "C([13C]H2)2.C",
        "CuSO4.5H2O",
        "[Co(NH3)5Cl]Cl2",
        "SO₄²⁻",
        "[18O][16O]",
        "D2O",
        "[235U]O2.[238U]O2",
        "Cl·",
    ] {
        let formula: ChemicalFormula = text.parse().unwrap();
        let mut expected = Vec::new();
        for element in Element::iter() {
            if formula.contains_element(element) {
                expected.push(element_key(element));
            }
            for mass_number in 1..=300_u16 {
                if let Ok(isotope) = Isotope::try_from((element, mass_number))
                    && formula.contains_isotope(isotope)
                {
                    expected.push(isotope_key(isotope));
                }
            }
        }
        assert_eq!(presence_keys(text).unwrap(), expected, "{text}");
    }
}

#[test]
fn nested_counts_are_not_expanded() {
    assert_eq!(presence_keys("(((H65535)65535)65535)65535").unwrap(), [element_key(Element::H)]);
}

#[test]
fn malformed_text_keeps_the_parser_error() {
    assert_eq!(presence_keys("(OH").unwrap_err(), "(OH".parse::<ChemicalFormula>().unwrap_err());
}
