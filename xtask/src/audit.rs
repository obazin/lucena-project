//! `xtask audit`: measures the workspace, scores it and writes `audit/<date>-audit.md` and `audit/<date>-audit.json` (`docs/audit.md`).

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use crate::commands::{self, LedgerEntry};
use crate::documents::{self, BrokenReference};
use crate::rules::{self, Violation};
use crate::score::{self, as_float};
use crate::source::{self, FileMeasure};
use crate::{duplication, report, workspace};

/// A production file over this many code lines counts as large.
pub(crate) const LARGE_FILE_LINES: usize = 400;
/// A function over this many code lines counts as long.
pub(crate) const LONG_FUNCTION_LINES: usize = 60;
/// A function over this cyclomatic complexity counts as complex.
pub(crate) const COMPLEX_FUNCTION_CYCLOMATIC: usize = 15;

/// What the command line asked for.
struct Options {
    date: Option<String>,
    skip_advisories: bool,
    rules_only: bool,
    no_regression: bool,
    files: Option<Vec<String>>,
}

impl Options {
    fn parse(arguments: &[String]) -> Result<Self, String> {
        let mut options = Self {
            date: None,
            skip_advisories: false,
            rules_only: false,
            no_regression: false,
            files: None,
        };
        let mut remaining = arguments.iter();
        while let Some(argument) = remaining.next() {
            match argument.as_str() {
                "--date" => options.date = Some(remaining.next().ok_or("--date needs a value")?.clone()),
                "--skip-advisories" => options.skip_advisories = true,
                "--rules-only" => options.rules_only = true,
                "--no-regression" => options.no_regression = true,
                "--files" => options.files = Some(remaining.by_ref().cloned().collect()),
                other => return Err(format!("unknown option {other}")),
            }
        }
        Ok(options)
    }
}

/// Everything one run measured: the metric values and the details the report lists.
pub(crate) struct Measurements {
    pub(crate) values: BTreeMap<&'static str, f64>,
    pub(crate) ledger: Vec<LedgerEntry>,
    pub(crate) violations: Vec<Violation>,
    pub(crate) broken_references: Vec<BrokenReference>,
    pub(crate) files: Vec<FileMeasure>,
    pub(crate) advisories: Option<String>,
}

impl Measurements {
    /// The value measured for `key`, 0 when it was not measured.
    pub(crate) fn value(&self, key: &str) -> f64 {
        self.values.get(key).copied().unwrap_or(0.0)
    }
}

/// Runs the audit with the given arguments.
pub(crate) fn run(arguments: &[String]) -> Result<ExitCode, String> {
    let options = Options::parse(arguments)?;
    std::env::set_current_dir(workspace::root())
        .map_err(|error| format!("cannot enter the workspace root: {error}"))?;
    let files = workspace::files()?;
    if options.rules_only {
        return rules_only(&files, options.files.as_deref());
    }
    let date = match options.date {
        Some(date) => date,
        None => workspace::today()?,
    };
    let committed = if options.no_regression {
        Some(report::newest_dimensions()?.ok_or("--no-regression needs a report in audit/ to compare with")?)
    } else {
        None
    };
    let scratch = std::env::temp_dir().join(format!("lucena-audit-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).map_err(|error| format!("cannot create {}: {error}", scratch.display()))?;
    let measured = measure(&files, &scratch, options.skip_advisories);
    // The scratch directory only holds the coverage report: losing it changes nothing.
    let _ = std::fs::remove_dir_all(&scratch);
    let measurements = measured?;
    let previous = report::previous_snapshot(&date)?;
    let summary = report::write(&date, &workspace::revision(), &measurements, previous.as_ref())?;
    println!("{summary}");
    let lowered = committed.map_or_else(Vec::new, |committed| score::lowered(&committed, &measurements.values));
    for line in &lowered {
        eprintln!("{line}");
    }
    Ok(if lowered.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn rules_only(files: &[String], only: Option<&[String]>) -> Result<ExitCode, String> {
    let violations = rules::check(files, only)?;
    for violation in &violations {
        eprintln!("{violation}");
    }
    Ok(if violations.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn measure(files: &[String], scratch: &Path, skip_advisories: bool) -> Result<Measurements, String> {
    let mut ledger = Vec::new();
    let tests = commands::tests(&mut ledger, scratch)?;
    let clippy_warnings = commands::clippy(&mut ledger)?;
    let rustdoc_warnings = commands::rustdoc(&mut ledger)?;
    let unformatted_files = commands::unformatted(&mut ledger)?;
    let consistency_gates_failing = commands::consistency(&mut ledger)?;
    let advisories = if skip_advisories {
        None
    } else {
        Some(commands::advisories(&mut ledger)?)
    };
    let violations = rules::check(files, None)?;
    let broken_references = documents::broken_references(files)?;
    let measured = source::measure(files)?;

    let code_lines: usize = measured.iter().map(|file| file.code_lines).sum();
    let functions: Vec<_> = measured.iter().flat_map(|file| &file.functions).collect();
    let panics: usize = measured.iter().map(|file| file.panic_lines.len()).sum();
    let large_files = measured
        .iter()
        .filter(|file| file.code_lines > LARGE_FILE_LINES)
        .count();
    let long_functions = functions
        .iter()
        .filter(|function| function.code_lines > LONG_FUNCTION_LINES)
        .count();
    let complex_functions = functions
        .iter()
        .filter(|function| function.complexity > COMPLEX_FUNCTION_CYCLOMATIC)
        .count();

    let values = BTreeMap::from([
        ("failing_suites", as_float(tests.failing_suites)),
        ("clippy_warnings", as_float(clippy_warnings)),
        ("panics_per_10k", ratio(panics, code_lines, 10_000.0)),
        ("rule_violations", as_float(violations.len())),
        ("rust_line_coverage", tests.line_coverage),
        ("consistency_gates_failing", as_float(consistency_gates_failing)),
        ("large_files_percent", ratio(large_files, measured.len(), 100.0)),
        ("long_functions_percent", ratio(long_functions, functions.len(), 100.0)),
        (
            "duplicated_lines_percent",
            ratio(duplication::duplicated_lines(&measured), code_lines, 100.0),
        ),
        (
            "complex_functions_percent",
            ratio(complex_functions, functions.len(), 100.0),
        ),
        ("unformatted_files", as_float(unformatted_files)),
        ("rustdoc_warnings", as_float(rustdoc_warnings)),
        ("broken_doc_references", as_float(broken_references.len())),
    ]);
    Ok(Measurements {
        values,
        ledger,
        violations,
        broken_references,
        files: measured,
        advisories,
    })
}

/// `part` per `scale` of `whole`; 0 when `whole` is 0, since nothing measured is nothing wrong.
fn ratio(part: usize, whole: usize, scale: f64) -> f64 {
    if whole == 0 {
        0.0
    } else {
        as_float(part) / as_float(whole) * scale
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn files_take_every_argument_after_them() {
        let options = Options::parse(&arguments(&["--rules-only", "--files", "a.rs", "b.md"])).unwrap();
        assert!(options.rules_only);
        assert_eq!(options.files, Some(arguments(&["a.rs", "b.md"])));
    }

    #[test]
    fn an_unknown_option_is_refused() {
        assert!(Options::parse(&arguments(&["--fast"])).is_err());
    }

    #[test]
    fn a_ratio_over_nothing_is_zero() {
        assert!(ratio(3, 0, 100.0).abs() < f64::EPSILON);
        assert!((ratio(1, 4, 100.0) - 25.0).abs() < f64::EPSILON);
    }
}
