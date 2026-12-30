//! The report and the snapshot: `audit/<date>-audit.md` for a reader, `audit/<date>-audit.json` for the next run's comparison.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde_json::json;

use crate::audit::{COMPLEX_FUNCTION_CYCLOMATIC, LONG_FUNCTION_LINES, Measurements};
use crate::score::{self, DIMENSIONS, METRICS};
use crate::workspace::{self, Revision};

/// How many functions and files the report lists, largest first.
const LISTED: usize = 10;

/// The figures of an earlier run, read from its snapshot.
pub(crate) struct Snapshot {
    pub(crate) date: String,
    pub(crate) total: f64,
    pub(crate) values: BTreeMap<String, f64>,
}

/// The newest snapshot of `audit/` dated before `date`.
pub(crate) fn previous_snapshot(date: &str) -> Result<Option<Snapshot>, String> {
    let Ok(entries) = std::fs::read_dir("audit") else {
        return Ok(None);
    };
    let current = format!("{date}-audit.json");
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.ends_with("-audit.json") && *name < current)
        .collect();
    names.sort();
    let Some(name) = names.pop() else { return Ok(None) };
    let text = workspace::read(&format!("audit/{name}"))?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| format!("cannot parse audit/{name}: {error}"))?;
    let values = value["metrics"].as_object().map_or_default(|metrics| {
        metrics
            .iter()
            .filter_map(|(key, metric)| Some((key.clone(), metric["value"].as_f64()?)))
            .collect()
    });
    Ok(Some(Snapshot {
        date: value["date"].as_str().unwrap_or(&name).to_owned(),
        total: value["total"].as_f64().unwrap_or(0.0),
        values,
    }))
}

/// The score of each dimension in the newest snapshot of `audit/`, by its key.
pub(crate) fn newest_dimensions() -> Result<Option<BTreeMap<String, f64>>, String> {
    let newest = workspace::files()?
        .into_iter()
        .filter(|path| path.starts_with("audit/") && path.ends_with("-audit.json"))
        .max();
    let Some(path) = newest else { return Ok(None) };
    let value: serde_json::Value =
        serde_json::from_str(&workspace::read(&path)?).map_err(|error| format!("cannot parse {path}: {error}"))?;
    Ok(value["dimensions"].as_object().map(|dimensions| {
        dimensions
            .iter()
            .filter_map(|(key, dimension)| Some((key.clone(), dimension.as_f64()?)))
            .collect()
    }))
}

/// Writes the report and the snapshot, and returns the line to print: the report's path and the score.
pub(crate) fn write(
    date: &str,
    revision: &Revision,
    measurements: &Measurements,
    previous: Option<&Snapshot>,
) -> Result<String, String> {
    std::fs::create_dir_all("audit").map_err(|error| format!("cannot create audit/: {error}"))?;
    let total = score::total(&measurements.values);
    let report_path = format!("audit/{date}-audit.md");
    let snapshot_path = format!("audit/{date}-audit.json");
    let report = markdown(date, revision, measurements, previous, total);
    std::fs::write(&report_path, report).map_err(|error| format!("cannot write {report_path}: {error}"))?;
    let snapshot = snapshot(date, revision, measurements, total);
    std::fs::write(&snapshot_path, snapshot).map_err(|error| format!("cannot write {snapshot_path}: {error}"))?;
    Ok(format!("{report_path} · score {total:.1} / 100"))
}

fn snapshot(date: &str, revision: &Revision, measurements: &Measurements, total: f64) -> String {
    let metrics: serde_json::Map<String, serde_json::Value> = METRICS
        .iter()
        .map(|metric| {
            let value = measurements.value(metric.key);
            (
                metric.key.to_owned(),
                json!({ "value": value, "score": score::metric_score(metric, value) }),
            )
        })
        .collect();
    let dimensions: serde_json::Map<String, serde_json::Value> = DIMENSIONS
        .iter()
        .map(|dimension| {
            (
                dimension.key.to_owned(),
                json!(score::dimension_score(dimension, &measurements.values)),
            )
        })
        .collect();
    let document = json!({
        "date": date,
        "commit": revision.commit,
        "clean": revision.clean,
        "total": total,
        "dimensions": dimensions,
        "metrics": metrics,
    });
    serde_json::to_string_pretty(&document).unwrap_or_default() + "\n"
}

/// A value as the report shows it: whole numbers without decimals.
fn number(value: f64) -> String {
    if value.fract().abs() < f64::EPSILON {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    }
}

fn change(current: f64, earlier: Option<f64>) -> String {
    earlier.map_or_else(|| "new".to_owned(), |earlier| format!("{:+.1}", current - earlier))
}

fn markdown(
    date: &str,
    revision: &Revision,
    measurements: &Measurements,
    previous: Option<&Snapshot>,
    total: f64,
) -> String {
    let tree = if revision.clean {
        "clean"
    } else {
        "not clean: the figures describe uncommitted changes"
    };
    let compared = previous.map_or_else(
        || "No earlier audit to compare with.".to_owned(),
        |snapshot| {
            format!(
                "Previous audit: {} ({:.1}, {}).",
                snapshot.date,
                snapshot.total,
                change(total, Some(snapshot.total))
            )
        },
    );
    let mut text = format!(
        "# Audit of {date}\n\nCommit `{}`, working tree {tree}. Every figure below was produced by `just audit` (`docs/audit.md`) and is never edited by hand.\n\n**Score: {total:.1} / 100.** {compared}\n\n",
        revision.commit
    );
    text.push_str(&dimensions_section(measurements));
    text.push_str(&metrics_section(measurements, previous));
    text.push_str(&ledger_section(measurements));
    text.push_str(&findings_section(measurements));
    text.push_str(&largest_section(measurements));
    text.push_str(&unchecked_section(measurements));
    text
}

fn dimensions_section(measurements: &Measurements) -> String {
    let mut text = "## Dimensions\n\n| Dimension | Weight | Score / 10 |\n|---|---|---|\n".to_owned();
    for dimension in &DIMENSIONS {
        let value = score::dimension_score(dimension, &measurements.values);
        let _ = writeln!(
            text,
            "| {} | {:.0} % | {value:.1} |",
            dimension.title,
            dimension.weight * 100.0
        );
    }
    text + "\n"
}

fn metrics_section(measurements: &Measurements, previous: Option<&Snapshot>) -> String {
    let mut text =
        "## Metrics\n\n| Metric | Value | Good | Bad | Score / 10 | Change |\n|---|---|---|---|---|---|\n".to_owned();
    for metric in &METRICS {
        let value = measurements.value(metric.key);
        let earlier = previous.and_then(|snapshot| snapshot.values.get(metric.key).copied());
        let _ = writeln!(
            text,
            "| {} | {} | {} | {} | {:.1} | {} |",
            metric.title,
            number(value),
            number(metric.good),
            number(metric.bad),
            score::metric_score(metric, value),
            change(value, earlier),
        );
    }
    text + "\n"
}

fn ledger_section(measurements: &Measurements) -> String {
    let mut text = "## Ledger\n\n| Check | Command | Passed | Result |\n|---|---|---|---|\n".to_owned();
    for entry in &measurements.ledger {
        let passed = if entry.passed { "yes" } else { "no" };
        let _ = writeln!(
            text,
            "| {} | `{}` | {passed} | {} |",
            entry.title,
            entry.command.replace('|', "\\|"),
            entry.summary
        );
    }
    text + "\n"
}

fn findings_section(measurements: &Measurements) -> String {
    let mut text = "## Rule violations\n\n".to_owned();
    if measurements.violations.is_empty() {
        text.push_str("None.\n");
    }
    for violation in &measurements.violations {
        let _ = writeln!(
            text,
            "- `{}:{}` [{}] {}",
            violation.path, violation.line, violation.rule, violation.message
        );
    }
    text.push_str("\n## Paths named in the docs that do not exist\n\n");
    if measurements.broken_references.is_empty() {
        text.push_str("None.\n");
    }
    for broken in &measurements.broken_references {
        let _ = writeln!(text, "- `{}:{}` names {}", broken.path, broken.line, broken.reference);
    }
    text + "\n"
}

fn largest_section(measurements: &Measurements) -> String {
    let mut functions: Vec<_> = measurements.files.iter().flat_map(|file| &file.functions).collect();
    functions.sort_by(|first, second| {
        second
            .code_lines
            .cmp(&first.code_lines)
            .then(second.complexity.cmp(&first.complexity))
    });
    let mut text = format!(
        "## Longest functions\n\nLong over {LONG_FUNCTION_LINES} code lines, complex over a cyclomatic complexity of {COMPLEX_FUNCTION_CYCLOMATIC}.\n\n| Function | Code lines | Complexity |\n|---|---|---|\n"
    );
    for function in functions.iter().take(LISTED) {
        let _ = writeln!(
            text,
            "| `{}` (`{}:{}`) | {} | {} |",
            function.name, function.path, function.line, function.code_lines, function.complexity
        );
    }
    let mut files: Vec<_> = measurements.files.iter().collect();
    files.sort_by_key(|file| std::cmp::Reverse(file.code_lines));
    text.push_str("\n## Largest files\n\n| File | Code lines |\n|---|---|\n");
    for file in files.iter().take(LISTED) {
        let _ = writeln!(text, "| `{}` | {} |", file.path, file.code_lines);
    }
    text + "\n"
}

fn unchecked_section(measurements: &Measurements) -> String {
    let advisories = measurements
        .advisories
        .as_deref()
        .unwrap_or("not checked (`--skip-advisories`)");
    format!(
        "## Advisories (not scored)\n\n{advisories}.\n\n## Not checked mechanically\n\n/audit reviews these and appends its findings below, without changing the score:\n\n- The chess rules, adversarially: the `chess-rules-reviewer` agent.\n- Input nobody controls, adversarially: the `input-reviewer` agent on the PGN reader and the file tools.\n- GPL-licensed sources: nothing copied from them (`.claude/rules/clean-room.md`).\n- The public API: names, errors, panics and invariants (`.claude/rules/api.md`).\n- Frozen values: hashes, writers' output and the main line of a game (`.claude/rules/frozen-values.md`).\n- Independence: nothing names a user of lucena (`.claude/rules/independence.md`).\n- Naming and followability: abbreviated identifiers, code a reader cannot follow unaided.\n- The docs against the code (`.claude/rules/documentation.md`).\n"
    )
}
