use std::path::Path;
use std::process::{Command, Output};

fn stockctl(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_stockctl"))
        .args(args)
        .env("STOCKCTL_FILE", dir.join("stock.json"))
        .output()
        .expect("failed to run stockctl")
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn add_adjust_and_list() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let added = stockctl(p, &["add", "MUG-1", "--name", "Mug", "--qty", "10"]);
    assert!(added.status.success());
    assert!(stockctl(p, &["adjust", "MUG-1", "-3"]).status.success());

    let out = stockctl(p, &["list", "--json"]);
    assert!(out.status.success());
    let json: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(json["MUG-1"]["qty"], 7);
}

#[test]
fn stock_cannot_go_negative() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    stockctl(p, &["add", "PEN-9", "--name", "Pen", "--qty", "2"]);
    let out = stockctl(p, &["adjust", "PEN-9", "-5"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("cannot apply -5"));
}

#[test]
fn check_exits_3_when_stock_is_low() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    stockctl(p, &["add", "LMP-001", "--name", "Lamp", "--qty", "1"]);
    stockctl(p, &["add", "MUG-1", "--name", "Mug", "--qty", "50"]);
    let out = stockctl(p, &["check"]);
    assert_eq!(out.status.code(), Some(3));
    assert_eq!(stdout(&out), "LMP-001\n");
}

#[test]
fn invalid_sku_is_a_usage_error() {
    let dir = tempfile::tempdir().unwrap();
    let out = stockctl(dir.path(), &["add", "mug1", "--name", "x"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("expected a SKU"));
}

#[test]
fn corrupt_files_are_reported_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("stock.json");
    std::fs::write(&file, "{ not json").unwrap();
    let out = stockctl(dir.path(), &["add", "MUG-1", "--name", "Mug"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("is not a valid inventory"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ not json");
}
