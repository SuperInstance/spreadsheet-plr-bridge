//! Formula language for spreadsheet cells — PLR operations on chord references.

use crate::bridge::CellRef;
use crate::chord_cell::{ChordCell, ChordQuality};
use crate::operation::Operation;

/// A token in the formula language.
#[derive(Debug, Clone, PartialEq)]
pub enum FormulaToken {
    /// A PLR operation (P, L, R)
    Op(Operation),
    /// A cell reference (e.g., "A1")
    CellRef(String),
    /// An opening parenthesis
    LParen,
    /// A closing parenthesis
    RParen,
    /// The composition operator (∘ or ".")
    Compose,
    /// A chord literal: "C", "Dm", "F#dim"
    ChordLiteral(String, ChordCell),
}

/// A parsed formula — a composition of operations applied to a source.
#[derive(Debug, Clone, PartialEq)]
pub struct Formula {
    /// The source: either a cell reference or a chord literal
    pub source: FormulaSource,
    /// Operations to apply left-to-right
    pub operations: Vec<Operation>,
}

/// Where a formula gets its initial chord.
#[derive(Debug, Clone, PartialEq)]
pub enum FormulaSource {
    /// Reference to another cell
    Cell(String),
    /// A chord literal parsed from name
    Literal(ChordCell),
}

/// The result of evaluating a formula.
#[derive(Debug, Clone, PartialEq)]
pub struct FormulaResult {
    /// The resulting chord
    pub chord: ChordCell,
    /// Total voice-leading distance from source to result
    pub total_distance: u32,
    /// Operations applied (for audit trail)
    pub operations_applied: Vec<Operation>,
}

impl Formula {
    /// Parse a simple formula: operations followed by a source.
    /// Supports: "P(C)", "L(A1)", "R∘L∘P(C)"
    pub fn parse(input: &str) -> Result<Self, String> {
        let tokens = tokenize(input)?;
        parse_tokens(&tokens)
    }

    /// Evaluate the formula against a cell resolver.
    pub fn evaluate<F>(&self, resolver: F) -> Result<FormulaResult, String>
    where
        F: Fn(&str) -> Option<ChordCell>,
    {
        let source_chord = match &self.source {
            FormulaSource::Cell(ref_str) => {
                resolver(ref_str).ok_or_else(|| format!("Cell '{}' not found", ref_str))?
            }
            FormulaSource::Literal(chord) => chord.clone(),
        };

        let plr = matches!(
            source_chord.quality(),
            ChordQuality::Major | ChordQuality::Minor
        );
        if !plr && !self.operations.is_empty() {
            return Err(format!(
                "P, L and R apply to major and minor chords, not {source_chord}"
            ));
        }
        let mut current = source_chord.clone();
        let mut total_distance = 0u32;
        let mut applied = Vec::new();

        for &op in &self.operations {
            let prev = current.clone();
            current = prev.apply(op);
            total_distance =
                total_distance.saturating_add(prev.voice_leading_distance(&current).into());
            applied.push(op);
        }

        Ok(FormulaResult {
            chord: current,
            total_distance,
            operations_applied: applied,
        })
    }
}

/// Try to parse a chord literal like "C", "Dm", "F#dim", "Bbm".
fn parse_chord_literal(s: &str) -> Option<ChordCell> {
    use crate::chord_cell::ChordQuality;

    let note_map: &[(&str, u8)] = &[
        ("C#", 1),
        ("Db", 1),
        ("D#", 3),
        ("Eb", 3),
        ("F#", 6),
        ("Gb", 6),
        ("G#", 8),
        ("Ab", 8),
        ("A#", 10),
        ("Bb", 10),
        ("C", 0),
        ("D", 2),
        ("E", 4),
        ("F", 5),
        ("G", 7),
        ("A", 9),
        ("B", 11),
    ];

    // Find longest matching note name
    let mut best_root: Option<u8> = None;
    let mut best_len = 0;

    for &(name, pc) in note_map {
        if s.starts_with(name) && name.len() > best_len {
            best_root = Some(pc);
            best_len = name.len();
        }
    }

    let root = best_root?;
    let suffix = &s[best_len..];

    match suffix {
        "" | "maj" | "M" => Some(ChordCell::from_root_quality(root, ChordQuality::Major)),
        "m" | "min" => Some(ChordCell::from_root_quality(root, ChordQuality::Minor)),
        "dim" => Some(ChordCell::from_root_quality(root, ChordQuality::Diminished)),
        "aug" => Some(ChordCell::from_root_quality(root, ChordQuality::Augmented)),
        _ => None,
    }
}

/// The longest formula, in bytes.
const MAX_LEN: usize = 10_000;

fn op(c: char) -> Option<Operation> {
    match c {
        'P' => Some(Operation::P),
        'L' => Some(Operation::L),
        'R' => Some(Operation::R),
        _ => None,
    }
}

/// A word is a chord (`Ebm`), operations (`PLR`), operations written against
/// a chord (`PCm`), or a cell (`R1`).
fn word(w: &str, tokens: &mut Vec<FormulaToken>) -> Result<(), String> {
    if let Some(cell) = CellRef::parse(w) {
        tokens.push(FormulaToken::CellRef(cell.to_string()));
        return Ok(());
    }
    let ops = w.chars().take_while(|&c| op(c).is_some()).count();
    let (head, rest) = w.split_at(ops);
    tokens.extend(head.chars().filter_map(op).map(FormulaToken::Op));
    if rest.is_empty() {
        return Ok(());
    }
    match parse_chord_literal(rest) {
        Some(chord) => {
            tokens.push(FormulaToken::ChordLiteral(rest.to_string(), chord));
            Ok(())
        }
        None => Err(format!("Not a chord, cell or operation: '{w}'")),
    }
}

fn tokenize(input: &str) -> Result<Vec<FormulaToken>, String> {
    if input.len() > MAX_LEN {
        return Err("Formula too long".into());
    }
    let mut tokens = Vec::new();
    let mut pending = String::new();
    for c in input.chars() {
        if c.is_ascii_alphanumeric() || c == '#' {
            pending.push(c);
            continue;
        }
        if !pending.is_empty() {
            word(&std::mem::take(&mut pending), &mut tokens)?;
        }
        match c {
            ' ' | '\t' => {}
            '(' => tokens.push(FormulaToken::LParen),
            ')' => tokens.push(FormulaToken::RParen),
            '∘' | '.' => tokens.push(FormulaToken::Compose),
            _ => return Err(format!("Unexpected character: '{c}'")),
        }
    }
    if !pending.is_empty() {
        word(&pending, &mut tokens)?;
    }
    Ok(tokens)
}

/// `ops [ "(" ] source [ ")" ] ops`: one source, at most one pair of brackets.
fn parse_tokens(tokens: &[FormulaToken]) -> Result<Formula, String> {
    let mut operations = Vec::new();
    let mut source = None;
    let (mut opened, mut closed) = (false, false);
    for token in tokens {
        match token {
            FormulaToken::Op(op) => operations.push(*op),
            FormulaToken::Compose => {}
            FormulaToken::LParen if !opened && source.is_none() => opened = true,
            FormulaToken::RParen if opened && !closed && source.is_some() => closed = true,
            FormulaToken::CellRef(name) if source.is_none() => {
                source = Some(FormulaSource::Cell(name.clone()));
            }
            FormulaToken::ChordLiteral(_, chord) if source.is_none() => {
                source = Some(FormulaSource::Literal(chord.clone()));
            }
            other => return Err(format!("Unexpected {}", token_debug(other))),
        }
    }
    if opened != closed {
        return Err("Unbalanced brackets".into());
    }
    match source {
        Some(source) => Ok(Formula { source, operations }),
        None => Err("Expected a chord or cell".into()),
    }
}

fn token_debug(t: &FormulaToken) -> &'static str {
    match t {
        FormulaToken::Op(_) => "operation",
        FormulaToken::CellRef(_) => "cell",
        FormulaToken::LParen => "'('",
        FormulaToken::RParen => "')'",
        FormulaToken::Compose => "'∘'",
        FormulaToken::ChordLiteral(_, _) => "chord",
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::chord_cell::ChordQuality;

    #[test]
    fn parse_p_on_c() {
        let formula = Formula::parse("P(C)").unwrap();
        assert!(matches!(formula.source, FormulaSource::Literal(_)));
        assert_eq!(formula.operations, vec![Operation::P]);
    }

    #[test]
    fn parse_cell_ref() {
        let formula = Formula::parse("A1").unwrap();
        assert!(matches!(formula.source, FormulaSource::Cell(ref s) if s == "A1"));
        assert!(formula.operations.is_empty());
    }

    #[test]
    fn parse_rlp_on_chord() {
        let formula = Formula::parse("R∘L∘P(C)").unwrap();
        assert_eq!(
            formula.operations,
            vec![Operation::R, Operation::L, Operation::P]
        );
    }

    #[test]
    fn evaluate_p_on_c_major() {
        let formula = Formula {
            source: FormulaSource::Literal(ChordCell::major(0, 4, 7)),
            operations: vec![Operation::P],
        };
        let result = formula.evaluate(|_| None).unwrap();
        assert_eq!(result.chord.quality(), ChordQuality::Minor);
        assert_eq!(result.chord.root(), 0);
        assert_eq!(result.total_distance, 1);
    }

    #[test]
    fn evaluate_l_on_c_major() {
        let formula = Formula {
            source: FormulaSource::Literal(ChordCell::major(0, 4, 7)),
            operations: vec![Operation::L],
        };
        let result = formula.evaluate(|_| None).unwrap();
        // L(C+) = e- (E minor)
        assert_eq!(result.chord.quality(), ChordQuality::Minor);
        assert_eq!(result.chord.root(), 4);
    }

    #[test]
    fn evaluate_with_cell_ref() {
        let formula = Formula {
            source: FormulaSource::Cell("A1".into()),
            operations: vec![Operation::L],
        };
        let result = formula
            .evaluate(|ref_str| {
                if ref_str == "A1" {
                    Some(ChordCell::major(0, 4, 7))
                } else {
                    None
                }
            })
            .unwrap();
        // L(C+) = e-
        assert_eq!(result.chord.quality(), ChordQuality::Minor);
        assert_eq!(result.chord.root(), 4);
    }

    #[test]
    fn evaluate_cell_not_found() {
        let formula = Formula {
            source: FormulaSource::Cell("Z99".into()),
            operations: vec![],
        };
        assert!(formula.evaluate(|_| None).is_err());
    }

    #[test]
    fn parse_chord_c_major() {
        let chord = parse_chord_literal("C").unwrap();
        assert_eq!(chord.pitch_classes(), &[0, 4, 7]);
        assert_eq!(chord.quality(), ChordQuality::Major);
    }

    #[test]
    fn parse_chord_d_minor() {
        let chord = parse_chord_literal("Dm").unwrap();
        assert_eq!(chord.pitch_classes(), &[2, 5, 9]);
        assert_eq!(chord.quality(), ChordQuality::Minor);
    }

    #[test]
    fn parse_chord_f_sharp_major() {
        let chord = parse_chord_literal("F#").unwrap();
        // F# = 6, major = [6, 10, 1] sorted = [1, 6, 10]
        assert_eq!(chord.pitch_classes(), &[1, 6, 10]);
        assert_eq!(chord.quality(), ChordQuality::Major);
        assert_eq!(chord.root(), 6);
    }
}
