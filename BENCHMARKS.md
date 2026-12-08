# Benchmarks

## Element and isotope search

Each search returns the identifiers of every compound containing an element or an explicitly labelled isotope, in ascending order. A scan loads all formulas into Rust, parses each one and keeps the matches. An indexed search asks the database for the identifiers carrying the [`mf_presence`](README.md#find-compounds-by-element-or-isotope) key, through a GIN expression index on PostgreSQL and a lookup table on SQLite.

```mermaid
flowchart LR
    query["carbon-13 search"]
    query --> scan["scan reads and parses all 6,000 formulas"]
    query --> index["index reads the key 600013"]
    scan --> result["1,006 identifiers"]
    index --> result
```

A scan pays for every stored formula whatever the question, so its time is the same for all four searches. An indexed search pays only for the identifiers it returns, so the gain grows as the element becomes rarer. Labelled isotopes and uncommon elements gain the most.

The fixture holds 6,000 compounds drawn from 12 formulas, including `CH4`, `[13C]H4`, `CaF2` and `CuSO4.5H2O`. No formula contains gold.

### SQLite

| Search | Matches | Scan | Lookup table | Speed-up |
|---|---|---|---|---|
| carbon | 2,983 | 2.79 ms | 357 µs | 7.8× |
| fluorine | 1,473 | 2.82 ms | 177 µs | 15.9× |
| carbon-13 | 1,006 | 2.82 ms | 122 µs | 23.2× |
| gold | 0 | 2.78 ms | 0.90 µs | 3,100× |

```mermaid
xychart-beta
    title "SQLite search time over 6,000 compounds"
    x-axis ["C scan", "C index", "F scan", "F index", "13C scan", "13C index", "Au scan", "Au index"]
    y-axis "Time (ms)" 0 --> 3
    bar [2.787, 0.357, 2.820, 0.177, 2.820, 0.122, 2.782, 0.001]
```

### PostgreSQL

| Search | Matches | Scan | GIN index | Speed-up |
|---|---|---|---|---|
| carbon | 2,983 | 4.24 ms | 700 µs | 6.1× |
| fluorine | 1,473 | 4.14 ms | 374 µs | 11.1× |
| carbon-13 | 1,006 | 4.41 ms | 277 µs | 15.9× |
| gold | 0 | 4.96 ms | 27.0 µs | 184× |

```mermaid
xychart-beta
    title "PostgreSQL search time over 6,000 compounds"
    x-axis ["C scan", "C index", "F scan", "F index", "13C scan", "13C index", "Au scan", "Au index"]
    y-axis "Time (ms)" 0 --> 5
    bar [4.244, 0.700, 4.143, 0.374, 4.407, 0.277, 4.957, 0.027]
```

Times are Criterion medians, measured on an AMD Ryzen Threadripper 3970X with SQLite 3.37.2 in memory, PostgreSQL 18.7 over a local socket and `rustc 1.100.0-nightly (f7575a9da 2026-09-24)`.

### Reproduce

Install the [PostgreSQL extension](README.md#database-validation) in the target database, then run

```sh
DATABASE_URL=dbname=postgres cargo bench --bench presence_search \
    --features diesel-sqlite,diesel-postgres,diesel/postgres
```
