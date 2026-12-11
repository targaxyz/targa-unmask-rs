//! Replays answers recorded from the Python package (tests/vectors.json is a
//! copy of test/vectors.json in targa-unmask-js, written by its
//! scripts/make-vectors.py), so the ports stay in step.

use serde_json::Value;
use targa_unmask::{contains, tricks, unmask, Options, Trick, UNICODE_VERSION};

fn vectors() -> Value {
    serde_json::from_str(include_str!("vectors.json")).expect("vectors.json is valid JSON")
}

fn rows(v: &Value) -> impl Iterator<Item = (&str, &Value)> {
    let rows = v["rows"].as_array().expect("rows");
    assert!(rows.len() >= 150, "only {} rows", rows.len());
    rows.iter().map(|row| (row["s"].as_str().expect("s"), row))
}

fn strings(v: &Value) -> Vec<&str> {
    v.as_array()
        .expect("array")
        .iter()
        .map(|s| s.as_str().expect("string"))
        .collect()
}

#[test]
fn same_data_as_the_python_package() {
    let v = vectors();
    assert_eq!(UNICODE_VERSION, v["unicode"].as_str().unwrap());
    // The answers were recorded from this version of the Python package.
    assert_eq!(v["python_package"].as_str().unwrap(), "0.1.1");
    let mut names: Vec<&str> = Trick::ALL.iter().map(|t| t.as_str()).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        ["invisible", "leet", "mixed_script", "spaced", "styled"]
    );
}

fn check_unmask(field: &str, options: Options) {
    let v = vectors();
    for (s, row) in rows(&v) {
        assert_eq!(
            unmask(s, &options),
            row[field].as_str().unwrap(),
            "{field} of {s:?}"
        );
    }
}

#[test]
fn plain_matches_python() {
    check_unmask("plain", Options::default());
}

#[test]
fn leet_matches_python() {
    check_unmask("leet", Options::new().leet(true));
}

#[test]
fn accents_matches_python() {
    check_unmask("accents", Options::new().accents(false));
}

#[test]
fn case_matches_python() {
    check_unmask("case", Options::new().lower(false));
}

#[test]
fn tricks_matches_python() {
    let v = vectors();
    for (s, row) in rows(&v) {
        let mut found: Vec<&str> = tricks(s).into_iter().map(Trick::as_str).collect();
        found.sort_unstable();
        assert_eq!(found, strings(&row["tricks"]), "tricks of {s:?}");
    }
}

#[test]
fn contains_matches_python() {
    let v = vectors();
    let word_sets: Vec<Vec<&str>> = v["word_sets"]
        .as_array()
        .unwrap()
        .iter()
        .map(strings)
        .collect();
    for (s, row) in rows(&v) {
        for (i, words) in word_sets.iter().enumerate() {
            let found = contains(s, words.iter().copied());
            assert_eq!(
                found,
                strings(&row["contains"][i]),
                "contains of {s:?}, set {i}"
            );
        }
    }
}
