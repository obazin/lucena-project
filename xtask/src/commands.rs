//! The cargo tools the audit runs, and what it reads from their output.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

/// Files left out of the coverage measure: the tooling and the conformance crate are not production code.
const COVERAGE_IGNORED: &str = "(xtask|lucena-conformance)/";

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

    let doc_command = ["cargo", "test", "--workspace", "--doc"];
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

/// Clippy warnings over every target of the workspace.
pub(crate) fn clippy(ledger: &mut Vec<LedgerEntry>) -> Result<usize, String> {
    let command = [
        "cargo",
        "clippy",
        "--workspace",
        "--all-targets",
        "--message-format=json",
    ];
    let result = run(&command)?;
    let warnings = compiler_messages(&result.stdout);
    record(
        ledger,
        "Clippy",
        &command,
        warnings == 0 && result.success,
        format!("{warnings} warnings"),
    );
    Ok(warnings)
}

/// rustdoc warnings over the workspace's documentation, edwards with its feature `line-hash`, which no other member turns on in a documentation build.
pub(crate) fn rustdoc(ledger: &mut Vec<LedgerEntry>) -> Result<usize, String> {
    let command = [
        "cargo",
        "doc",
        "--workspace",
        "--no-deps",
        "--features",
        "edwards/line-hash",
        "--message-format=json",
    ];
    let result = run(&command)?;
    let warnings = compiler_messages(&result.stdout);
    record(
        ledger,
        "rustdoc",
        &command,
        warnings == 0 && result.success,
        format!("{warnings} warnings"),
    );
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

/// The consistency gates: the licence, ban and source policy of `deny.toml`, for the workspace and for the fuzz targets, `Cargo.lock` matching the manifests, and edwards building alone, without the feature `line-hash` that the workspace turns on.
pub(crate) fn consistency(ledger: &mut Vec<LedgerEntry>) -> Result<usize, String> {
    let gates: [(&'static str, &[&str]); 4] = [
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
                "lucena/fuzz/Cargo.toml",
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
            "edwards without its feature",
            &["cargo", "check", "--package", "edwards", "--all-targets", "--quiet"],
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
    let command = ["cargo", "audit"];
    let result = run(&command)?;
    let found = result.lines().filter(|line| line.starts_with("Crate:")).count();
    let summary = if result.success {
        "no advisory".to_owned()
    } else if found > 0 {
        format!("{found} advisories: run `cargo audit` for the list")
    } else {
        last_error(&result)
    };
    record(
        ledger,
        "Advisories (not scored)",
        &command,
        result.success,
        summary.clone(),
    );
    Ok(summary)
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
}
