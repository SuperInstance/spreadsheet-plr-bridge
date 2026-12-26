use spreadsheet_plr_bridge::*;

fn run(formula: &str) -> ChordCell {
    Formula::parse(formula)
        .unwrap()
        .evaluate(|_| None)
        .unwrap()
        .chord
}

#[test]
fn l_and_r_are_their_own_inverses() {
    // Neo-Riemannian values: L(Cm) is A flat major, R(Cm) is E flat major.
    assert_eq!((run("L(Cm)").root(), run("R(Cm)").root()), (8, 3));
    for root in 0..12 {
        for chord in [
            ChordCell::from_root_quality(root, ChordQuality::Major),
            ChordCell::from_root_quality(root, ChordQuality::Minor),
        ] {
            for op in [Operation::P, Operation::L, Operation::R] {
                let once = chord.apply(op);
                assert_eq!(once.apply(op), chord);
                let shared = chord
                    .pitch_classes()
                    .iter()
                    .filter(|n| once.pitch_classes().contains(n))
                    .count();
                assert_eq!(shared, 2, "{chord} {op} {once}");
            }
        }
    }
}

#[test]
fn cells_in_columns_p_l_and_r_can_be_referenced() {
    for cell in ["P1", "L2", "R1", "PLR3"] {
        let formula = Formula::parse(&format!("P({cell})")).unwrap();
        let chord = formula.evaluate(|c| (c == cell).then(|| ChordCell::minor(0)));
        assert_eq!(chord.unwrap().chord, ChordCell::major(0, 4, 7));
    }
}

#[test]
fn dependent_cells_are_evaluated_after_their_sources() {
    for _ in 0..50 {
        let mut b = SpreadsheetBridge::new(VoiceLeadingBudget::new(200));
        b.set_cell("A1", ChordCell::major(0, 4, 7)).unwrap();
        let mut previous = "A1".to_string();
        for i in 2..12 {
            let name = format!("A{i}");
            b.set_formula(&name, Formula::parse(&format!("R({previous})")).unwrap())
                .unwrap();
            previous = name;
        }
        assert!(b.evaluate_all().iter().all(Result::is_ok));
    }
}

#[test]
fn a_cycle_is_reported() {
    let mut b = SpreadsheetBridge::new(VoiceLeadingBudget::new(200));
    b.set_cell("A1", ChordCell::minor(0)).unwrap();
    b.set_cell("B1", ChordCell::minor(2)).unwrap();
    b.set_formula("A1", Formula::parse("P(B1)").unwrap())
        .unwrap();
    b.set_formula("B1", Formula::parse("P(A1)").unwrap())
        .unwrap();
    let results = b.evaluate_all();
    assert_eq!(results.len(), 2);
    assert!(results
        .iter()
        .all(|r| matches!(r, Err(BridgeError::CycleDetected(_)))));
}

#[test]
fn text_that_does_not_fit_is_an_error() {
    for bad in ["P(A1 B1)", "P(A1", "A1)", "P(((C)))) ", "P(C) %"] {
        assert!(Formula::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_chord_without_plr_is_an_error_not_unchanged() {
    assert!(Formula::parse("P(Cdim)")
        .unwrap()
        .evaluate(|_| None)
        .is_err());
}

/// Random sheets against the plainest method: walk each cell's sources, and
/// call it failed if the walk does not reach a literal or a plain cell.
#[test]
fn random_sheets_match_a_plain_walk() {
    let mut seed = 0x5eed_u64;
    let mut rand = move |n: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) % n
    };
    let ops = [Operation::P, Operation::L, Operation::R];
    for _ in 0..3000 {
        let size = 1 + rand(9) as usize;
        let mut sheet = SpreadsheetBridge::new(VoiceLeadingBudget::new(255));
        sheet.set_cell("A100", ChordCell::major(0, 4, 7)).unwrap();
        let mut plan = Vec::new();
        for i in 0..size {
            let source = rand(size as u64 + 2) as usize;
            let picked: Vec<usize> = (0..rand(3)).map(|_| rand(3) as usize).collect();
            let word: String = picked.iter().map(|&o| ["P", "L", "R"][o]).collect();
            let name = if source >= size {
                "A100".to_string()
            } else {
                format!("A{}", source + 1)
            };
            sheet
                .set_formula(
                    &format!("A{}", i + 1),
                    Formula::parse(&format!("{word}({name})")).unwrap(),
                )
                .unwrap();
            plan.push((source, picked));
        }
        let results = sheet.evaluate_all();
        assert_eq!(results.len(), size);
        for i in 0..size {
            let (mut at, mut chain, mut steps) = (i, Vec::new(), 0);
            while at < size && steps <= size {
                chain.extend(plan[at].1.iter().rev().map(|&o| ops[o]));
                at = plan[at].0;
                steps += 1;
            }
            let expected = (at >= size).then(|| {
                chain
                    .iter()
                    .rev()
                    .fold(ChordCell::major(0, 4, 7), |c, &o| c.apply(o))
            });
            assert_eq!(sheet.get_cell(&format!("A{}", i + 1)), expected.as_ref());
        }
    }
}

/// Text made of formula pieces is either parsed or rejected.
#[test]
fn random_formula_text_does_not_panic() {
    let pieces = [
        "P", "L", "R", "(", ")", "∘", ".", " ", "A", "1", "b", "#", "m", "C", "é", "_", "0",
    ];
    let mut seed = 0xfeed_u64;
    for _ in 0..50_000 {
        let mut text = String::new();
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        for _ in 0..(seed >> 40) % 8 {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            text.push_str(pieces[(seed >> 33) as usize % pieces.len()]);
        }
        if let Ok(formula) = Formula::parse(&text) {
            let _ = formula.evaluate(|_| Some(ChordCell::major(0, 4, 7)));
        }
    }
}
