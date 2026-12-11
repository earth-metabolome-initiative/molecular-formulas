# Molecular formulas

[![CI](https://github.com/earth-metabolome-initiative/molecular-formulas/actions/workflows/rust.yml/badge.svg)](https://github.com/earth-metabolome-initiative/molecular-formulas/actions/workflows/rust.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![Codecov](https://codecov.io/gh/earth-metabolome-initiative/molecular-formulas/branch/main/graph/badge.svg)](https://codecov.io/gh/earth-metabolome-initiative/molecular-formulas)
[![Crates.io](https://img.shields.io/crates/v/molecular-formulas.svg)](https://crates.io/crates/molecular-formulas)
[![Docs.rs](https://docs.rs/molecular-formulas/badge.svg)](https://docs.rs/molecular-formulas)

A Rust crate for parsing, manipulating, and analyzing molecular formulas.

It validates correctly against 120M compounds from [PubChem](https://pubchem.ncbi.nlm.nih.gov/) (99.46% mass accuracy) and is fuzzed for over 10 billion iterations (see the [`fuzz`](https://github.com/earth-metabolome-initiative/molecular-formulas/tree/main/fuzz) crate) to ensure we handle all sorts of textual input.

## Features

`molecular-formulas` supports nested groups, hydrates, salts, isotope notation, flexible charge notation, and strict InChI-style formula validation. It provides typed formula variants for general chemical formulas, Hill-sorted InChI formula layers, residual groups, and mineral polymorph prefixes. The crate can inspect elements, isotopes, mixtures, Hill ordering, charge, isotopologue mass, molar mass, and m/z values. Element and isotope data come from [`elements-rs`](https://github.com/earth-metabolome-initiative/elements-rs). Optional features include `serde`, `arbitrary`/`fuzzing`, `mem_size`, and `mem_dbg`.

| Diesel feature | Formula storage |
| --- | --- |
| `diesel-sqlite` | SQLite `TEXT` with `no_std` and `alloc` |
| `diesel-postgres`, `diesel-mariadb`, `diesel-mysql` | PostgreSQL, MariaDB or MySQL `TEXT` with `std`, without a native client dependency |

All four formula types write their `Display` text and parse it on read. For example, `CuSO4.5H2O` is stored as `CuSO₄.5H₂O`. Applications opening a server connection also enable the corresponding Diesel feature (`postgres`, `mariadb` or `mysql`).

### Database validation

PostgreSQL and SQLite can enforce formula syntax on writes with the same constraint. Install the PostgreSQL extension or register the SQLite function before creating the table.

```sql
CREATE TABLE samples (
    formula TEXT NOT NULL CHECK (must_be_molecular_formula(formula))
);
INSERT INTO samples VALUES ('CuSO4.5H2O');
```

The validator parses the default `ChemicalFormula` and preserves the submitted text. Malformed text answers `false`, so the database refuses the row by the name of its constraint, and `validate_molecular_formula` on the same text gives the parser error. The function returns `NULL` for missing input, so omit `NOT NULL` on a column that permits missing formulas.

For PostgreSQL 15–19, install Rust 1.99.1 or later, Clang, and the server headers for the target major. Use that server's `pg_config` and run `CREATE EXTENSION` in each database. Add `--sudo` to the install command if the server's extension directories require administrator access.

```sh
cargo install --locked cargo-pgrx --version 0.20.1
cd extensions/postgres
cargo pgrx install --release --pg-config "$(command -v pg_config)"
psql -d my_database -c 'CREATE EXTENSION molecular_formulas'
```

Enable `diesel-sqlite` and call `molecular_formulas::sqlite::register(&mut connection)?` on each Diesel 2.4 `SqliteConnection` before creating a constrained table or writing to it. For a pool, register the function when each connection is created. A standalone SQLite shell cannot write these rows without providing the function itself.

With `diesel-postgres` or `diesel-sqlite`, import `molecular_formulas::sql::must_be_molecular_formula` for typed queries. For a nullable text column, `samples::table.select(must_be_molecular_formula(samples::formula))` loads `Option<bool>` per row. For a non-nullable column, pass `samples::formula.nullable()`.

### Find compounds by element or isotope

`mf_presence(formula)` turns a formula into search keys for an index of your own. A formula carries `formula_index::element_key(element)` for each element it contains and `formula_index::isotope_key(isotope)` for each isotope it labels explicitly. A carbon search matches `CH4` and `[13C]H4`, a carbon-13 search matches only the second.

On PostgreSQL the function returns `integer[]`, which a GIN expression index covers on any text column.

```sql
CREATE INDEX compounds_presence ON compounds USING gin (mf_presence(formula));
SELECT id FROM compounds WHERE mf_presence(formula) @> ARRAY[600013];
```

With `diesel-postgres`, the same search is `compounds::table.filter(sql::mf_presence(compounds::formula.nullable()).contains(vec![isotope_key(carbon_13)]))`. On SQLite, `sqlite::register` adds the function and it returns the keys as a JSON array. Fill a lookup table of your own from `json_each(mf_presence(formula))`, for example in a trigger, and search it by key. [The benchmarks](https://github.com/earth-metabolome-initiative/molecular-formulas/blob/main/BENCHMARKS.md) compare both indexes with a full scan.

## Installation

Add this to your `Cargo.toml`:

```toml
[dependencies]
molecular-formulas = "0.2.0"
```

## Usage

Here are some examples of how to use the library:

### Basic Parsing and Properties

```rust
use std::str::FromStr;
use molecular_formulas::prelude::*;

// efficient u16 counters and i16 charge
// Note: You can use u32 or u64 for larger molecules.
let formula: ChemicalFormula = ChemicalFormula::from_str("C6H12O6").unwrap();

println!("Formula: {}", formula);
println!("Monoisotopic Mass: {} Da", formula.isotopologue_mass());
println!("Average Mass: {} Da", formula.molar_mass());
println!("Charge: {}", formula.charge());
```

### Complex Formulas, Hydrates and Ions

The parser handles parentheses, brackets, hydrates (dots), and charges with ease.

```rust
use std::str::FromStr;
use molecular_formulas::prelude::*;

// Copper(II) sulfate pentahydrate
let hydrate: ChemicalFormula = ChemicalFormula::from_str("CuSO4.5H2O").unwrap();
assert_eq!(hydrate.to_string(), "CuSO₄.5H₂O");

// An ion with unicode charge notation
let ion: ChemicalFormula = ChemicalFormula::from_str("SO₄²⁻").unwrap();
assert_eq!(ion.charge(), -2.0);

// Recursively nested groups
let complex: ChemicalFormula = ChemicalFormula::from_str("[Co(NH3)5Cl]Cl2").unwrap();
```

### Isotopes

You can specify isotopes using standard notation (superscripts or square brackets).

```rust
use std::str::FromStr;
use molecular_formulas::prelude::*;

// Carbon-13 labeled methane
let labeled: ChemicalFormula = ChemicalFormula::from_str("[13C]H4").unwrap();
// or
let labeled_unicode: ChemicalFormula = ChemicalFormula::from_str("¹³CH₄").unwrap();

assert_eq!(labeled, labeled_unicode);

// Check if it contains specific isotopes
let c13 = Isotope::try_from((Element::C, 13_u16)).unwrap();
assert!(labeled.contains_isotope(c13));
```

### OCR-Resistant Parsing

The parser is designed to be robust against common OCR errors and unicode variations, handling multiple types of hyphens, dashes, and dots seamlessly.

```rust
use std::str::FromStr;
use molecular_formulas::prelude::*;

// Standard notation
let f1: ChemicalFormula = ChemicalFormula::from_str("CuSO4.5H2O").unwrap();
// OCR error: '｡' (Halfwidth Ideographic Full Stop) instead of '.'
let f2: ChemicalFormula = ChemicalFormula::from_str("CuSO4｡5H2O").unwrap();
assert_eq!(f1, f2);

// Standard charge
let c1: ChemicalFormula = ChemicalFormula::from_str("SO4-2").unwrap();
// OCR error: Using En Dash '–' instead of Minus '-'
let c2: ChemicalFormula = ChemicalFormula::from_str("SO4–2").unwrap();
assert_eq!(c1, c2);
```

### InChI Formula Validation

The library supports strictly validated InChI-style formulas, which enforce Hill notation sorting (C first, H second, then alphabetical).

```rust
use std::str::FromStr;
use molecular_formulas::errors::ParserError;
use molecular_formulas::prelude::*;

// Valid Hill-sorted formula
let valid: InChIFormula = InChIFormula::from_str("C2H5O").unwrap();

// Invalid: Not Hill-sorted (O comes before H)
let invalid: Result<InChIFormula, _> = InChIFormula::from_str("C2OH5");
assert_eq!(invalid.unwrap_err(), ParserError::NotHillOrdered);
```

## Validation against PubChem

This library is tested against the [PubChem](https://pubchem.ncbi.nlm.nih.gov/) database, which contains over 123 million compounds. This ensures correctness when parsing real-world chemical data.

We validate both `ChemicalFormula` (mass analysis) and `InChIFormula` (the formula layer of InChI).

Specifically, we download the `CID-Mass.gz` and `CID-InChI-Key.gz` documents, which can be found [in the `Extras` FTP directory of PubChem](https://ftp.ncbi.nlm.nih.gov/pubchem/Compound/Extras/).

You can run the validation suites yourself:

```bash
# Validate Mass Calculation (ChemicalFormula), takes about 55 seconds,
# most of which is just I/O time
cargo test --release --test test_pubchem_validation -- --ignored --nocapture

# Validate InChI Parsing (InChIFormula), takes about 45 seconds,
# most of which is just I/O time
cargo test --release --test test_pubchem_inchi_validation -- --ignored --nocapture
```

### Validation Results (January 2026)

| Metric                       | Value            |
|------------------------------|------------------|
| Total processed              | 123,455,852      |
| Total time required          | 58.68 s          |
| Processing speed             | 2,103,788 cmp/s  |
| Exact matches                | 66,465           |
| Within tolerance             | 122,720,777      |
| Mismatches                   | 668,610          |
|   - Ion mismatches           | 106,525          |
|   - Neutral mismatches       | 562,085          |
| Mass accuracy (within 0.001) | 99.46%           |

*Note: The remaining ~0.5% mismatches are largely attributed to inconsistencies or errors in the source PubChem records rather than parsing errors.*

You can find a report of the worst mismatches in [worst_mismatches.md](https://github.com/earth-metabolome-initiative/molecular-formulas/blob/main/worst_mismatches.md).

## Benchmarks

This crate includes benchmarks to measure parsing performance for both `InChIFormula` and `ChemicalFormula`.

To run the benchmarks:

```bash
cargo bench
```

`cargo bench --bench composition_benchmark` measures extraction of all 118 element counts from already-parsed chemical formulas. It compares a single traversal with querying each element separately.

Current benchmarks cover:

- **InChIFormula**: Parsing a large mixture string with 76 components (**~3.75 µs**).
- **ChemicalFormula**: Parsing a complex formula with unicode subscripts, charges, and multiple elements (`C₃₉₀H₄₀₄B₂Br₂ClCs₂F₁₁K₂MnN₂₆Na₂O₁₀₀OsPdS₃W₂³⁻`) (**~801 ns**).

## Current Limitations

At this time, the parser does not support and might support in the future:

- Fractional counts (e.g., `C1.5H3`).

## License

This project is licensed under the MIT License. See the [LICENSE](https://github.com/earth-metabolome-initiative/molecular-formulas/blob/main/LICENSE) file for details.
