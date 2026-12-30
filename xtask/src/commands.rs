//! The cargo tools the audit runs, and what it reads from their output.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

/// Files left out of the coverage measure: the tooling and the conformance crate are not production code.
const COVERAGE_IGNORED: &str = "(xtask|lucena-conformance)/";

/// The feature of lucena no other member turns on, so that its code is linted, tested and covered.
const STRATEGY: &str = "lucena/strategy";

/// One command of the ledger: what ran, whether it passed, what it found.
pub(crate) struct LedgerEntry {
    pub(crate) title: &'static str,
    pub(crate) command: String,
    pub(crate) passed: bool,
    pub(crate) summary: String,
}

/// What the tests found: failing suites (a build failure counts as one) and the line coverage of production code.
pub(crate) struct TestResults {
    pub(crate) failing_suites: usize,
    pub(crate) line_coverage: f64,
}

struct Run {
    success: bool,
    stdout: String,
    stderr: String,
}

impl Run {
    fn lines(&self) -> impl Iterator<Item = &str> {
        self.stdout.lines().chain(self.stderr.lines())
    }
}

fn run(arguments: &[&str]) -> Result<Run, String> {
    let (program, rest) = arguments.split_first().ok_or("an empty command")?;
    eprintln!("audit: {}", arguments.join(" "));
    let output = Command::new(program)
        .args(rest)
        .output()
        .map_err(|error| format!("cannot run {program}: {error}"))?;
    Ok(Run {
        success: output.status.success(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

fn record(ledger: &mut Vec<LedgerEntry>, title: &'static str, command: &[&str], passed: bool, summary: String) {
    ledger.push(LedgerEntry {
        title,
        command: command.join(" "),
        passed,
        summary,
    });
}

/// Runs the whole suite under `cargo llvm-cov`, then the doc tests, which coverage does not run.
pub(crate) fn tests(ledger: &mut Vec<LedgerEntry>, scratch: &Path) -> Result<TestResults, String> {
    let report = scratch.join("coverage.json");
    let report_argument = report.to_string_lossy().into_owned();
    let mut coverage_command = vec!["cargo", "llvm-cov", "--workspace", "--all-targets", "--no-fail-fast"];
    coverage_command.extend(["--features", STRATEGY]);
    coverage_command.extend(["--ignore-filename-regex", COVERAGE_IGNORED, "--json", "--summary-only"]);
    coverage_command.extend(["--output-path", &report_argument]);
    let coverage_run = run(&coverage_command)?;
    let coverage_failures = failed_suites(&coverage_run);
    let line_coverage = if report.exists() {
        read_line_coverage(&report)?
    } else {
        0.0
    };
    coverage_command.truncate(coverage_command.len() - 2);
    coverage_command.extend(["--output-path", "<scratch>/coverage.json"]);
    let summary = format!("{coverage_failures} failing suites, line coverage {line_coverage:.1} %");
    record(
        ledger,
        "Tests and coverage",
        &coverage_command,
        coverage_failures == 0,
        summary,
    );

    let doc_command = ["cargo", "test", "--workspace", "--doc", "--features", STRATEGY];
    let doc_failures = failed_suites(&run(&doc_command)?);
    record(
        ledger,
        "Doc tests",
        &doc_command,
        doc_failures == 0,
        format!("{doc_failures} failing suites"),
    );
    Ok(TestResults {
        failing_suites: coverage_failures + doc_failures,
        line_coverage,
    })
}

/// The suites reported failed; a command that failed without reporting one (a build error) counts as one.
fn failed_suites(run: &Run) -> usize {
    let failed = run
        .lines()
        .filter(|line| line.starts_with("test result: FAILED"))
        .count();
    if failed == 0 && !run.success { 1 } else { failed }
}

/// The line coverage of the `cargo llvm-cov` JSON summary, 100 % when there is no line to cover.
fn read_line_coverage(report: &Path) -> Result<f64, String> {
    let text = std::fs::read_to_string(report).map_err(|error| format!("cannot read the coverage report: {error}"))?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| format!("cannot parse the coverage report: {error}"))?;
    let lines = &value["data"][0]["totals"]["lines"];
    let count = lines["count"].as_f64().unwrap_or(0.0);
    let covered = lines["covered"].as_f64().unwrap_or(0.0);
    Ok(if count <= 0.0 { 100.0 } else { covered / count * 100.0 })
}

/// Distinct warnings and errors with a source location in cargo's JSON messages.
fn compiler_messages(stdout: &str) -> usize {
    let mut seen = BTreeSet::new();
    for line in stdout.lines() {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if value["reason"] != "compiler-message" {
            continue;
        }
        let message = &value["message"];
        let level = message["level"].as_str().unwrap_or_default();
        let located = message["spans"].as_array().is_some_and(|spans| !spans.is_empty());
        if located && (level == "warning" || level == "error") {
            seen.insert(message["rendered"].as_str().unwrap_or_default().to_owned());
        }
    }
    seen.len()
}

/// The warnings and errors of a compiler run. One that failed without any with a source location, on a manifest or a crash, counts as one: it checked nothing.
fn compiler_warnings(run: &Run) -> usize {
    let warnings = compiler_messages(&run.stdout);
    if warnings == 0 && !run.success { 1 } else { warnings }
}

/// What the ledger says of a compiler run: its warnings, or why it failed when it gave none.
fn compiler_summary(run: &Run) -> String {
    match compiler_messages(&run.stdout) {
        0 if !run.success => format!("did not run to its end: {}", last_error(run)),
        warnings => format!("{warnings} warnings"),
    }
}

/// Clippy warnings over every target of the workspace.
pub(crate) fn clippy(ledger: &mut Vec<LedgerEntry>) -> Result<usize, String> {
    let command = [
        "cargo",
        "clippy",
        "--workspace",
        "--all-targets",
        "--features",
        STRATEGY,
        "--message-format=json",
    ];
    let result = run(&command)?;
    let warnings = compiler_warnings(&result);
    record(ledger, "Clippy", &command, warnings == 0, compiler_summary(&result));
    Ok(warnings)
}

/// rustdoc warnings over the workspace's documentation, lucena and edwards with their features, which no other member turns on in a documentation build.
pub(crate) fn rustdoc(ledger: &mut Vec<LedgerEntry>) -> Result<usize, String> {
    let command = [
        "cargo",
        "doc",
        "--workspace",
        "--no-deps",
        "--features",
        "lucena/strategy,lucena-edwards/line-hash",
        "--message-format=json",
    ];
    let result = run(&command)?;
    let warnings = compiler_warnings(&result);
    record(ledger, "rustdoc", &command, warnings == 0, compiler_summary(&result));
    Ok(warnings)
}

/// Files `rustfmt` would change.
pub(crate) fn unformatted(ledger: &mut Vec<LedgerEntry>) -> Result<usize, String> {
    let command = ["cargo", "fmt", "--all", "--", "--check", "--files-with-diff"];
    let result = run(&command)?;
    let listed = result
        .stdout
        .lines()
        .filter(|line| crate::workspace::has_extension(line.trim_end(), "rs"))
        .count();
    let files = if listed == 0 && !result.success { 1 } else { listed };
    record(
        ledger,
        "rustfmt",
        &command,
        files == 0,
        format!("{files} files to format"),
    );
    Ok(files)
}

/// The consistency gates: the licence, ban and source policy of `deny.toml`, for the workspace and for the fuzz targets, `Cargo.lock` matching the manifests, and lucena and edwards each building alone, without the features the other commands turn on.
pub(crate) fn consistency(ledger: &mut Vec<LedgerEntry>) -> Result<usize, String> {
    let gates: [(&'static str, &[&str]); 5] = [
        (
            "Dependency policy",
            &["cargo", "deny", "check", "licenses", "bans", "sources"],
        ),
        (
            "Dependency policy of the fuzz targets",
            &[
                "cargo",
                "deny",
                "--manifest-path",
                "fuzz/Cargo.toml",
                "check",
                "licenses",
                "bans",
                "sources",
            ],
        ),
        (
            "Lock file current",
            &["cargo", "metadata", "--locked", "--format-version", "1", "--no-deps"],
        ),
        (
            "lucena without its feature",
            &["cargo", "check", "--package", "lucena", "--all-targets", "--quiet"],
        ),
        (
            "edwards without its feature",
            &[
                "cargo",
                "check",
                "--package",
                "lucena-edwards",
                "--all-targets",
                "--quiet",
            ],
        ),
    ];
    let mut failing = 0;
    for (title, command) in gates {
        let result = run(command)?;
        if !result.success {
            failing += 1;
        }
        let summary = if result.success {
            "passed".to_owned()
        } else {
            last_error(&result)
        };
        record(ledger, title, command, result.success, summary);
    }
    Ok(failing)
}

/// RUSTSEC advisories against `Cargo.lock`: listed in the report, never scored, since they depend on the day's database.
pub(crate) fn advisories(ledger: &mut Vec<LedgerEntry>) -> Result<String, String> {
    let command = ["cargo", "audit", "--json"];
    let (passed, summary) = advisory_summary(&run(&command)?);
    record(ledger, "Advisories (not scored)", &command, passed, summary.clone());
    Ok(summary)
}

/// Whether a run of `cargo audit --json` found nothing, and what it found. It succeeds on warnings, crates unmaintained, unsound or yanked, so the report decides and not the exit code; a run without a report checked nothing.
fn advisory_summary(run: &Run) -> (bool, String) {
    let Some(found) = read_advisories(&run.stdout) else {
        return (false, format!("not checked: {}", last_error(run)));
    };
    match found.len() {
        0 => (true, "no advisory".to_owned()),
        1 => (false, format!("1 advisory: {}", found.join("; "))),
        count => (false, format!("{count} advisories: {}", found.join("; "))),
    }
}

/// The advisories of `cargo audit`'s JSON report, vulnerabilities first, each as its crate, its kind and its number; `None` when it is no such report.
fn read_advisories(report: &str) -> Option<Vec<String>> {
    let report: serde_json::Value = serde_json::from_str(report).ok()?;
    let vulnerabilities = report["vulnerabilities"]["list"].as_array()?;
    let warnings = report["warnings"].as_object()?;
    let mut advisories: Vec<String> = vulnerabilities
        .iter()
        .map(|entry| describe_advisory("vulnerability", entry))
        .collect();
    for (kind, entries) in warnings {
        let entries = entries.as_array()?;
        advisories.extend(entries.iter().map(|entry| describe_advisory(kind, entry)));
    }
    Some(advisories)
}

fn describe_advisory(kind: &str, entry: &serde_json::Value) -> String {
    let package = &entry["package"];
    let name = package["name"].as_str().unwrap_or("unknown crate");
    let version = package["version"].as_str().unwrap_or("unknown version");
    match entry["advisory"]["id"].as_str() {
        Some(number) => format!("`{name}` {version}, {kind} ({number})"),
        // A yanked crate has no advisory.
        None => format!("`{name}` {version}, {kind}"),
    }
}

fn last_error(run: &Run) -> String {
    run.lines()
        .filter(|line| line.starts_with("error"))
        .last()
        .unwrap_or("failed")
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finished(success: bool, stdout: &str) -> Run {
        Run {
            success,
            stdout: stdout.to_owned(),
            stderr: String::new(),
        }
    }

    #[test]
    fn a_build_failure_counts_as_one_failing_suite() {
        assert_eq!(failed_suites(&finished(false, "error[E0425]: cannot find value")), 1);
        assert_eq!(failed_suites(&finished(true, "test result: ok. 3 passed")), 0);
        let two_failures = "test result: FAILED. 1 passed\ntest result: FAILED. 0 passed";
        assert_eq!(failed_suites(&finished(false, two_failures)), 2);
    }

    #[test]
    fn compiler_messages_count_located_warnings_once() {
        let warning = r#"{"reason":"compiler-message","message":{"level":"warning","rendered":"w","spans":[{}]}}"#;
        let summary =
            r#"{"reason":"compiler-message","message":{"level":"warning","rendered":"2 warnings","spans":[]}}"#;
        let artifact = r#"{"reason":"compiler-artifact"}"#;
        let stdout = [warning, warning, summary, artifact].join("\n");
        assert_eq!(compiler_messages(&stdout), 1);
    }

    /// A manifest cargo refuses or a compiler that crashes gives no warning with a place in the code: the run found something all the same.
    #[test]
    fn a_run_that_fails_without_a_message_counts_as_one_warning() {
        let unlocated = r#"{"reason":"compiler-message","message":{"level":"error","rendered":"aborting","spans":[]}}"#;
        assert_eq!(compiler_warnings(&finished(false, unlocated)), 1);
        assert_eq!(compiler_warnings(&finished(false, "")), 1);
        assert_eq!(compiler_warnings(&finished(true, unlocated)), 0);
        let located = r#"{"reason":"compiler-message","message":{"level":"error","rendered":"e","spans":[{}]}}"#;
        assert_eq!(compiler_warnings(&finished(false, located)), 1);
    }

    /// `cargo audit` succeeds when all it finds is warnings: a crate unmaintained, unsound or yanked.
    #[test]
    fn advisories_are_listed_whatever_their_kind() {
        let report = r#"{
            "vulnerabilities": {"found": true, "count": 1, "list": [
                {"advisory": {"id": "RUSTSEC-2026-0001"}, "package": {"name": "first", "version": "1.0.0"}}
            ]},
            "warnings": {
                "unsound": [{"kind": "unsound", "advisory": {"id": "RUSTSEC-2019-0036"}, "package": {"name": "second", "version": "0.1.8"}}],
                "yanked": [{"kind": "yanked", "advisory": null, "package": {"name": "third", "version": "0.2.0"}}]
            }
        }"#;
        assert_eq!(
            advisory_summary(&finished(true, report)),
            (
                false,
                "3 advisories: `first` 1.0.0, vulnerability (RUSTSEC-2026-0001); `second` 0.1.8, unsound (RUSTSEC-2019-0036); `third` 0.2.0, yanked".to_owned()
            )
        );
        let nothing = r#"{"vulnerabilities": {"found": false, "count": 0, "list": []}, "warnings": {}}"#;
        assert_eq!(
            advisory_summary(&finished(true, nothing)),
            (true, "no advisory".to_owned())
        );
    }

    /// Without its database, `cargo audit` gives no report: that is no absence of advisories.
    #[test]
    fn an_advisory_check_that_did_not_run_is_no_absence_of_advisories() {
        for stdout in ["", "{}", "error: couldn't fetch advisory database"] {
            let (passed, summary) = advisory_summary(&finished(false, stdout));
            assert!(!passed && summary != "no advisory", "{stdout}: {summary}");
            assert!(!advisory_summary(&finished(true, stdout)).0, "{stdout}");
        }
    }
}
