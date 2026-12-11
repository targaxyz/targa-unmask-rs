//! Replays the two corpora: ordinary lines that must raise no alarm, and
//! disguised lines that must be caught. Both are plain JSON, written by
//! scripts/make_corpora.py, so the Python and JavaScript packages can replay
//! them too.

use std::collections::BTreeMap;

use serde_json::Value;
use targa_unmask::{findings, unmask, Confidence, Finding, Kind, Options};

fn corpus(json: &str, key: &str) -> Vec<Value> {
    let data: Value = serde_json::from_str(json).expect("valid JSON");
    data[key].as_array().expect("array").clone()
}

fn describe(found: &[Finding]) -> String {
    found
        .iter()
        .map(|f| format!("{} {:?} {}", f.label, f.value, f.confidence))
        .collect::<Vec<_>>()
        .join("; ")
}

/// What every finding promises, whatever the text.
fn check_shape(text: &str, found: &[Finding]) {
    let plain = unmask(text, &Options::thorough());
    for f in found {
        assert_eq!(f.kind, Kind::Disguise);
        let span = f.span.expect("a span");
        assert!(span.slice(text).is_some(), "span of {f:?} in {text:?}");
        assert!(plain.contains(&f.value), "{:?} not in {plain:?}", f.value);
        assert!(!f.reasons.is_empty());
        for reason in &f.reasons {
            let code = reason.code.as_bytes();
            assert!(code.iter().all(|b| b.is_ascii_lowercase() || *b == b'_'));
            assert!(!reason.detail.is_empty() && !reason.detail.contains('\n'));
        }
    }
    assert!(found.windows(2).all(|w| w[0].span <= w[1].span));
}

#[test]
fn ordinary_lines_raise_no_alarm() {
    let lines = corpus(include_str!("innocent.json"), "lines");
    assert!(lines.len() >= 300, "only {} lines", lines.len());
    let mut alarms = Vec::new();
    let mut low = 0usize;
    for line in &lines {
        let line = line.as_str().expect("string");
        let found = findings(line);
        check_shape(line, &found);
        if found.iter().any(|f| f.confidence >= Confidence::Medium) {
            alarms.push(format!("{line:?}: {}", describe(&found)));
        } else if !found.is_empty() {
            low += 1;
        }
    }
    println!(
        "innocent: {} lines, {} with a medium or high finding, {} with low findings only",
        lines.len(),
        alarms.len(),
        low
    );
    assert!(alarms.is_empty(), "false alarms:\n{}", alarms.join("\n"));
}

#[test]
fn disguised_lines_are_caught() {
    let rows = corpus(include_str!("disguised.json"), "rows");
    assert!(rows.len() >= 300, "only {} rows", rows.len());
    let (mut caught, mut sure) = (0usize, 0usize);
    // For each label: rows, caught, caught at medium or high.
    let mut by_label: BTreeMap<String, [usize; 3]> = BTreeMap::new();
    let mut missed = Vec::new();
    for row in &rows {
        let line = row["s"].as_str().expect("s");
        let value = row["value"].as_str().expect("value");
        let mut labels = vec![row["label"].as_str().expect("label")];
        if let Some(also) = row["also"].as_array() {
            labels.extend(also.iter().map(|l| l.as_str().expect("label")));
        }
        let found = findings(line);
        check_shape(line, &found);
        let hit = found
            .iter()
            .filter(|f| f.value == value && labels.contains(&f.label.as_str()))
            .map(|f| f.confidence)
            .max();
        let counts = by_label.entry(labels[0].to_string()).or_default();
        counts[0] += 1;
        match hit {
            Some(confidence) => {
                caught += 1;
                counts[1] += 1;
                if confidence >= Confidence::Medium {
                    sure += 1;
                    counts[2] += 1;
                }
            }
            None => missed.push(format!(
                "{line:?} ({} {value:?}): {}",
                labels[0],
                describe(&found)
            )),
        }
    }
    let rate = |n: usize| 100.0 * n as f64 / rows.len() as f64;
    println!(
        "disguised: {} rows, {caught} caught ({:.1}%), {sure} at medium or high ({:.1}%)",
        rows.len(),
        rate(caught),
        rate(sure)
    );
    for (label, [rows, caught, sure]) in &by_label {
        println!("  {label}: {rows} rows, {caught} caught, {sure} at medium or high");
    }
    println!("missed:\n{}", missed.join("\n"));
    // Measured when the corpus was written: 93% caught, 76% at medium or
    // high. The corpus keeps forms the tool is known to miss, so the floor
    // is a guard against getting worse, not a target.
    assert!(rate(caught) >= 92.0, "caught only {:.1}%", rate(caught));
    assert!(rate(sure) >= 75.0, "sure of only {:.1}%", rate(sure));
}
