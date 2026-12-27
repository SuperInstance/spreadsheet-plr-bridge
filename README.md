# spreadsheet-plr-bridge

[![crates.io](https://img.shields.io/crates/v/spreadsheet-plr-bridge.svg)](https://crates.io/crates/spreadsheet-plr-bridge)
[![docs.rs](https://docs.rs/spreadsheet-plr-bridge/badge.svg)](https://docs.rs/spreadsheet-plr-bridge)
[![license: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

## The Spreadsheet Moment for AI Music

A small spreadsheet for triads. Cells hold chords, formulas apply the PLR operations (P, L, R) to them, and a voice-leading budget limits how far the voices may move across the sheet.

The crate has no dependencies: the cells, formulas and PLR operations are all here.

**Every P, L or R keeps two notes and moves the third by one or two semitones.**

## The Problem

In a traditional music spreadsheet, a cell formula `A1 + 2` would transpose a chord by 2 semitones — but the result might be a chord that doesn't exist in any sensible harmonic context. There's no constraint that the output is musically meaningful.

In a traditional PLR system, you have mathematically guaranteed voice leading — but it's abstract. You're working with group operations on set classes, not with something as intuitive as a spreadsheet.

## The Insight

The PLR group (isomorphic to D₁₂, the dihedral group of order 24) acts transitively on the 24 major and minor triads. P and L move one voice by 1 semitone; R moves one voice by 2. If you use PLR operations as spreadsheet formulas:

- Every formula produces a valid triad (major or minor)
- Every single operation keeps two common tones
- A conservation budget limits total voice-leading distance across the sheet

This is the "spreadsheet moment" — a familiar interface (cells, formulas, references) backed by the PLR group.

## How It Works

### Cells hold chords

```rust
use spreadsheet_plr_bridge::*;

// C major in cell A1
let c_major = ChordCell::major(0, 4, 7);

// C minor in cell A2
let c_minor = ChordCell::minor(0);
```

### Formulas use PLR operations

```rust
// P(C) = Cm (parallel: flips third)
let result = c_major.apply(Operation::P);
assert_eq!(result.quality(), ChordQuality::Minor);
assert_eq!(result.root(), 0); // same root

// L(C) = Em (leading-tone: shifts root)
let e_minor = c_major.apply(Operation::L);
assert_eq!(e_minor.root(), 4);

// R(C) = Am (relative: shifts root)
let a_minor = c_major.apply(Operation::R);
assert_eq!(a_minor.root(), 9);
```

### Compose operations for progressions

```rust
// Operations are applied left to right: P, then L, then P
let progression = c_major.compose(&[Operation::P, Operation::L, Operation::P]);

// Or from a formula string, also left to right: R, then L, then P
let formula = Formula::parse("R∘L∘P(C)").unwrap();
let result = formula.evaluate(|_| None).unwrap();
```

### The voice-leading budget

```rust
use spreadsheet_plr_bridge::{SpreadsheetBridge, VoiceLeadingBudget};

// Budget: max 20 semitones of voice-leading across all evaluations
let mut bridge = SpreadsheetBridge::new(VoiceLeadingBudget::new(20));

bridge.set_cell("A1", ChordCell::major(0, 4, 7)).unwrap();  // C major
bridge.set_formula("B1", Formula::parse("P(A1)").unwrap()).unwrap();  // P(C) = Cm
bridge.set_formula("C1", Formula::parse("L(B1)").unwrap()).unwrap();  // L(Cm) = A♭
bridge.set_formula("D1", Formula::parse("R(C1)").unwrap()).unwrap();  // R(A♭) = Fm

let results = bridge.evaluate_all();
// Each formula is evaluated after the one it reads, and costs the distance
// from its source to its result: 1 + 1 + 2 = 4 semitones
assert!(results.iter().all(Result::is_ok));
assert_eq!(bridge.remaining_budget(), 16);
```

A formula is one chord or cell with any number of operations, such as `PL(A1)`,
`PCm` or `R(Bb)`. A word made only of `P`, `L` and `R` is read as operations, so
`R1` and `PLR3` are cells. Cycles are reported as errors. `evaluate_cell`
evaluates one formula from the values its source holds at that moment;
`evaluate_all` handles the whole sheet in dependency order.

## The PLR Group

| Operation | Major → | Minor → | Voice leading |
|---|---|---|---|
| **P** (Parallel) | Minor, same root | Major, same root | 1 semitone (third flips) |
| **L** (Leading-tone) | Minor, root+4 | Major, root+8 | 1 semitone |
| **R** (Relative) | Minor, root+9 | Major, root+3 | 2 semitones |

The group is isomorphic to D₁₂: P, L, R are reflections, and compositions generate all 24 transformations between major and minor triads. P, L and R are each their own inverse (P∘P = L∘L = R∘R = id). Two of them in a row, such as L then R, make a transposition. They apply to major and minor triads only.

## Module Map

| Module | What it does |
|---|---|
| `chord_cell` | `ChordCell` — triad stored as (root, quality), derives pitch classes |
| `operation` | `Operation` — P, L, R group elements |
| `formula` | `Formula` — parse and evaluate PLR formulas on cell references |
| `bridge` | `SpreadsheetBridge` — cells, formulas, evaluation engine |
| `conservation` | `VoiceLeadingBudget` — track and enforce total voice-leading distance |
| `error` | `BridgeError` — budget exceeded, missing cells, parse failures |

## Links

- [Documentation](https://docs.rs/spreadsheet-plr-bridge)
- [Repository](https://github.com/SuperInstance/spreadsheet-plr-bridge)
- [crates.io](https://crates.io/crates/spreadsheet-plr-bridge)

## Install

```bash
cargo add spreadsheet-plr-bridge
```

## Version history

See [CHANGELOG.md](CHANGELOG.md); for published versions see crates.io.

## Installation

```toml
[dependencies]
spreadsheet-plr-bridge = "0.2"
```

## Example

See [`examples/basic.rs`](examples/basic.rs) for the smallest working use:

```sh
cargo run --example basic
```

## License

MIT
