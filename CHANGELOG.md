# Changelog
All notable changes will be documented here.
## [0.2.0]

### Fixed
- L and R on a minor chord were swapped with each other's intervals, so neither undid itself.
- `evaluate_all` ran formulas in no particular order; it now follows dependencies and reports cycles.
- Cells in columns P, L and R (such as `R1`) can be referenced.
- Formulas with leftover or unrecognised text are errors instead of being partly ignored.
- Cell names are matched in either case.
- Long formulas no longer overflow the distance total.

### Changed
- `ChordCell::new`, `set_cell` and `set_formula` return `Result`.
- Operations on a diminished or augmented chord in a formula are an error.
- `FormulaResult::total_distance` is `u32`.

## [0.1.0] - 2026-06-08
### Added
- Initial release
