//! Spreadsheet bridge — maps cell references to chord cells and evaluates formulas.

use crate::chord_cell::ChordCell;
use crate::conservation::{ConservationStatus, VoiceLeadingBudget};
use crate::error::BridgeError;
use crate::formula::{Formula, FormulaResult, FormulaSource};
use std::collections::HashMap;

/// A cell reference in spreadsheet notation (e.g., "A1", "B3").
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CellRef {
    pub column: String,
    pub row: usize,
}

impl CellRef {
    pub fn new(column: &str, row: usize) -> Self {
        CellRef {
            column: column.to_uppercase(),
            row,
        }
    }

    /// Parse from string like "A1", "B12", "AA3".
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        let mut col = String::new();
        let mut row_str = String::new();

        for c in s.chars() {
            if c.is_ascii_alphabetic() {
                if !row_str.is_empty() {
                    return None;
                } // letters after digits
                col.push(c.to_ascii_uppercase());
            } else if c.is_ascii_digit() {
                row_str.push(c);
            } else {
                return None;
            }
        }

        if col.is_empty() || row_str.is_empty() {
            return None;
        }
        let row: usize = row_str.parse().ok()?;
        if row == 0 {
            return None;
        }

        Some(CellRef { column: col, row })
    }
}

impl std::fmt::Display for CellRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}", self.column, self.row)
    }
}

/// Names the cells of a cycle, at most the first 32 of them: every member of a
/// long cycle gets its own error.
fn cycle_error(cells: &[String]) -> BridgeError {
    BridgeError::CycleDetected(cells.iter().take(32).cloned().collect())
}

/// The spreadsheet bridge connecting cells to the PLR group engine.
///
/// This is the central integration point: cells contain chords,
/// formulas apply PLR operations, and conservation laws track voice-leading budget.
pub struct SpreadsheetBridge {
    /// Current chord values at each cell
    cells: HashMap<String, ChordCell>,
    /// Formulas for each cell (if any)
    formulas: HashMap<String, Formula>,
    /// Voice-leading budget tracker
    budget: VoiceLeadingBudget,
}

impl SpreadsheetBridge {
    /// Create a new empty bridge with the given voice-leading budget.
    pub fn new(budget: VoiceLeadingBudget) -> Self {
        SpreadsheetBridge {
            cells: HashMap::new(),
            formulas: HashMap::new(),
            budget,
        }
    }

    /// Cell names are letters then a row from 1, in either case.
    fn key(ref_str: &str) -> Result<String, BridgeError> {
        CellRef::parse(ref_str)
            .map(|c| c.to_string())
            .ok_or_else(|| BridgeError::InvalidCellRef(ref_str.to_string()))
    }

    pub fn set_cell(&mut self, ref_str: &str, chord: ChordCell) -> Result<(), BridgeError> {
        self.cells.insert(Self::key(ref_str)?, chord);
        Ok(())
    }

    pub fn set_formula(&mut self, ref_str: &str, formula: Formula) -> Result<(), BridgeError> {
        self.formulas.insert(Self::key(ref_str)?, formula);
        Ok(())
    }

    pub fn get_cell(&self, ref_str: &str) -> Option<&ChordCell> {
        self.cells.get(&Self::key(ref_str).ok()?)
    }

    /// The formula cell that `name` reads, if it reads one.
    fn source_formula(&self, name: &str) -> Option<&String> {
        match &self.formulas.get(name)?.source {
            FormulaSource::Cell(r) => self.formulas.get_key_value(r).map(|(k, _)| k),
            FormulaSource::Literal(_) => None,
        }
    }

    /// The formula cells from `name` back through its sources, and where that
    /// chain closes on itself, if it does.
    fn chain(&self, name: &str, stop: impl Fn(&str) -> bool) -> (Vec<String>, Option<usize>) {
        let mut chain = vec![name.to_string()];
        let mut at = HashMap::from([(name.to_string(), 0)]);
        while let Some(next) = chain.last().and_then(|n| self.source_formula(n)) {
            if stop(next) {
                break;
            }
            if let Some(&i) = at.get(next) {
                return (chain, Some(i));
            }
            at.insert(next.clone(), chain.len());
            chain.push(next.clone());
        }
        (chain, None)
    }

    /// Evaluates one formula from the values its source holds now, spending
    /// the voice-leading distance from the source to the result.
    pub fn evaluate_cell(&mut self, ref_str: &str) -> Result<EvalResult, BridgeError> {
        let name = Self::key(ref_str)?;
        if !self.formulas.contains_key(&name) {
            return Err(BridgeError::NoFormula(name));
        }
        if let (chain, Some(0)) = self.chain(&name, |_| false) {
            return Err(cycle_error(&chain));
        }
        self.run(&name)
    }

    fn run(&mut self, name: &str) -> Result<EvalResult, BridgeError> {
        let formula = self
            .formulas
            .get(name)
            .ok_or_else(|| BridgeError::NoFormula(name.to_string()))?;
        let result = formula
            .evaluate(|cell| self.cells.get(cell).cloned())
            .map_err(BridgeError::FormulaError)?;
        let source = match &formula.source {
            FormulaSource::Cell(r) => self.cells.get(r),
            FormulaSource::Literal(c) => Some(c),
        };
        let distance = source.map_or(0, |s| s.voice_leading_distance(&result.chord));
        let conservation = self.budget.check_and_spend(distance)?;
        self.cells.insert(name.to_string(), result.chord.clone());
        Ok(EvalResult {
            cell_ref: name.to_string(),
            result,
            conservation,
        })
    }

    /// Evaluates every formula once, each after the formula it reads. There is
    /// one result per formula, in the order they were handled. Cells in a
    /// cycle, and cells that read a failed cell, get an error and keep their
    /// old value.
    pub fn evaluate_all(&mut self) -> Vec<Result<EvalResult, BridgeError>> {
        let mut names: Vec<String> = self.formulas.keys().cloned().collect();
        names.sort_by_key(|n| CellRef::parse(n).map(|c| (c.column.len(), c.column, c.row)));
        // Whether each handled cell succeeded.
        let mut done: HashMap<String, bool> = HashMap::new();
        let mut results = Vec::with_capacity(names.len());
        for name in &names {
            if done.contains_key(name) {
                continue;
            }
            let (chain, cycle) = self.chain(name, |n| done.contains_key(n));
            for (i, cell) in chain.iter().enumerate().rev() {
                let outcome = match cycle {
                    Some(start) if i >= start => Err(cycle_error(&chain[start..])),
                    _ => match self.source_formula(cell) {
                        Some(source) if done.get(source) == Some(&false) => {
                            Err(BridgeError::FormulaError(format!(
                                "{cell} reads {source}, which failed"
                            )))
                        }
                        _ => self.run(cell),
                    },
                };
                done.insert(cell.clone(), outcome.is_ok());
                results.push(outcome);
            }
        }
        results
    }

    /// List all cells and their current values.
    pub fn all_cells(&self) -> &HashMap<String, ChordCell> {
        &self.cells
    }

    /// Get the remaining voice-leading budget.
    pub fn remaining_budget(&self) -> u8 {
        self.budget.remaining()
    }
}

/// Result of evaluating a cell.
#[derive(Debug)]
pub struct EvalResult {
    pub cell_ref: String,
    pub result: FormulaResult,
    pub conservation: ConservationStatus,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::Operation;

    #[test]
    fn cell_ref_parse() {
        let cr = CellRef::parse("A1").unwrap();
        assert_eq!(cr.column, "A");
        assert_eq!(cr.row, 1);
    }

    #[test]
    fn cell_ref_parse_multi_column() {
        let cr = CellRef::parse("AB12").unwrap();
        assert_eq!(cr.column, "AB");
        assert_eq!(cr.row, 12);
    }

    #[test]
    fn cell_ref_display() {
        assert_eq!(CellRef::parse("A1").unwrap().to_string(), "A1");
    }

    #[test]
    fn cell_ref_invalid() {
        assert!(CellRef::parse("").is_none());
        assert!(CellRef::parse("A").is_none());
        assert!(CellRef::parse("1A").is_none());
    }

    #[test]
    fn bridge_set_and_get() {
        let mut bridge = SpreadsheetBridge::new(VoiceLeadingBudget::new(100));
        bridge.set_cell("A1", ChordCell::major(0, 4, 7)).unwrap();
        let cell = bridge.get_cell("A1").unwrap();
        assert_eq!(cell.pitch_classes(), &[0, 4, 7]);
    }

    #[test]
    fn bridge_evaluate_formula() {
        let mut bridge = SpreadsheetBridge::new(VoiceLeadingBudget::new(100));
        bridge.set_cell("A1", ChordCell::major(0, 4, 7)).unwrap();

        let formula = Formula {
            source: crate::formula::FormulaSource::Cell("A1".into()),
            operations: vec![Operation::P],
        };
        bridge.set_formula("B1", formula).unwrap();

        let eval = bridge.evaluate_cell("B1").unwrap();
        assert_eq!(
            eval.result.chord.quality(),
            crate::chord_cell::ChordQuality::Minor
        );
        assert_eq!(eval.result.chord.root(), 0); // P keeps root
    }

    #[test]
    fn bridge_no_formula_error() {
        let mut bridge = SpreadsheetBridge::new(VoiceLeadingBudget::new(100));
        let result = bridge.evaluate_cell("Z1");
        assert!(matches!(result, Err(BridgeError::NoFormula(_))));
    }

    #[test]
    fn budget_tracking() {
        let mut bridge = SpreadsheetBridge::new(VoiceLeadingBudget::new(5));
        bridge.set_cell("A1", ChordCell::major(0, 4, 7)).unwrap();

        let formula = Formula {
            source: crate::formula::FormulaSource::Cell("A1".into()),
            operations: vec![Operation::P],
        };
        bridge.set_formula("B1", formula).unwrap();
        let _result = bridge.evaluate_cell("B1").unwrap();

        // P moves 1 semitone, budget was 5, so 4 remaining
        assert_eq!(bridge.remaining_budget(), 4);
    }
}
