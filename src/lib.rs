//! # spreadsheet-plr-bridge
//!
//! A small spreadsheet of triads. Cells hold chords, formulas apply the PLR
//! operations to them, and a budget limits the total voice-leading distance.
//!
//! ## How It Works
//!
//! 1. A spreadsheet cell holds a chord (pitch classes as `Vec<u8>`)
//! 2. Cell formulas use PLR operations: `P(A1)`, `L(A1)`, `R(A1)` and chains such as `PL(A1)`,
//!    applied left to right
//! 3. The formula evaluator applies PLR group algebra (D₁₂) to transform chords
//! 4. Each evaluation spends the distance from source to result out of a budget
//!
//! ## Example
//!
//! ```rust
//! use spreadsheet_plr_bridge::*;
//!
//! // Define a C major chord
//! let c_major = ChordCell::major(0, 4, 7);
//!
//! // Apply P (parallel) transformation: C major → C minor
//! let c_minor = c_major.apply(Operation::P);
//! assert_eq!(c_minor.pitch_classes(), &[0, 3, 7]);
//!
//! // Apply L (leading-tone) transformation: C minor → A♭ major
//! let ab_major = c_minor.apply(Operation::L);
//! assert_eq!(ab_major.pitch_classes(), &[0, 3, 8]);
//!
//! // Compose, left to right: P, then L, then R
//! let progression = c_major.compose(&[Operation::P, Operation::L, Operation::R]);
//! // C major → C minor → A♭ major → F minor
//! assert_eq!(progression.root(), 5);
//! ```

mod bridge;
mod chord_cell;
mod conservation;
mod error;
mod formula;
mod operation;

pub use bridge::{CellRef, SpreadsheetBridge};
pub use chord_cell::{ChordCell, ChordQuality};
pub use conservation::{ConservationStatus, VoiceLeadingBudget};
pub use error::BridgeError;
pub use formula::{Formula, FormulaResult, FormulaToken};
pub use operation::{compose_operations, Operation};
