//! The scoring tables: the five dimensions, their weights, and each metric's good and bad values.
//!
//! Changing a threshold or a weight changes what every later score means: the first report it applies to says so (`docs/audit.md`).

use std::collections::BTreeMap;

/// A group of metrics, weighted in the total.
pub(crate) struct Dimension {
    pub(crate) key: &'static str,
    pub(crate) title: &'static str,
    pub(crate) weight: f64,
}

/// A measured number and the values that score it 10 (`good`) and 0 (`bad`), linearly in between.
pub(crate) struct Metric {
    pub(crate) key: &'static str,
    pub(crate) dimension: &'static str,
    pub(crate) title: &'static str,
    pub(crate) good: f64,
    pub(crate) bad: f64,
}

/// The dimensions, in the priority order the project fixed. The weights sum to 1.
pub(crate) const DIMENSIONS: [Dimension; 5] = [
    Dimension {
        key: "correctness",
        title: "Correctness",
        weight: 0.3,
    },
    Dimension {
        key: "robustness",
        title: "Robustness",
        weight: 0.25,
    },
    Dimension {
        key: "isolation",
        title: "Isolation",
        weight: 0.2,
    },
    Dimension {
        key: "simplicity",
        title: "Simplicity",
        weight: 0.15,
    },
    Dimension {
        key: "readability",
        title: "Readability",
        weight: 0.1,
    },
];

const fn metric(key: &'static str, dimension: &'static str, title: &'static str, good: f64, bad: f64) -> Metric {
    Metric {
        key,
        dimension,
        title,
        good,
        bad,
    }
}

/// Every metric, with its thresholds.
pub(crate) const METRICS: [Metric; 13] = [
    metric("failing_suites", "correctness", "Test suites failing", 0.0, 1.0),
    metric("clippy_warnings", "correctness", "Clippy warnings", 0.0, 20.0),
    metric(
        "panics_per_10k",
        "correctness",
        "`unwrap`/`expect` per 10,000 code lines of production Rust",
        0.0,
        10.0,
    ),
    metric(
        "rule_violations",
        "robustness",
        "Mechanically checked rule violations",
        0.0,
        10.0,
    ),
    metric(
        "rust_line_coverage",
        "robustness",
        "Line coverage of production Rust, %",
        90.0,
        60.0,
    ),
    metric(
        "consistency_gates_failing",
        "robustness",
        "Consistency gates failing",
        0.0,
        2.0,
    ),
    metric(
        "large_files_percent",
        "isolation",
        "Production files over 400 code lines, % of files",
        0.0,
        10.0,
    ),
    metric(
        "long_functions_percent",
        "isolation",
        "Functions over 60 code lines, % of functions",
        0.0,
        5.0,
    ),
    metric(
        "duplicated_lines_percent",
        "simplicity",
        "Duplicated code lines, %",
        3.0,
        10.0,
    ),
    metric(
        "complex_functions_percent",
        "simplicity",
        "Functions of cyclomatic complexity over 15, % of functions",
        0.0,
        5.0,
    ),
    metric(
        "unformatted_files",
        "readability",
        "Files rustfmt would change",
        0.0,
        10.0,
    ),
    metric("rustdoc_warnings", "readability", "rustdoc warnings", 0.0, 5.0),
    metric(
        "broken_doc_references",
        "readability",
        "Paths named in the docs that do not exist",
        0.0,
        10.0,
    ),
];

/// A count as a float, for ratios and scores.
#[expect(clippy::cast_precision_loss, reason = "the counts measured stay far below 2^52")]
pub(crate) fn as_float(count: usize) -> f64 {
    count as f64
}

/// The score of one metric, from 0 to 10.
pub(crate) fn metric_score(metric: &Metric, value: f64) -> f64 {
    let fraction = (value - metric.bad) / (metric.good - metric.bad);
    fraction.clamp(0.0, 1.0) * 10.0
}

/// The mean score of a dimension's metrics, from 0 to 10; a metric not measured scores 0.
pub(crate) fn dimension_score(dimension: &Dimension, values: &BTreeMap<&'static str, f64>) -> f64 {
    let scores: Vec<f64> = METRICS
        .iter()
        .filter(|metric| metric.dimension == dimension.key)
        .map(|metric| values.get(metric.key).map_or(0.0, |value| metric_score(metric, *value)))
        .collect();
    if scores.is_empty() {
        0.0
    } else {
        scores.iter().sum::<f64>() / as_float(scores.len())
    }
}

/// The dimensions that score below `committed`, by more than the tenth the report shows, one line each.
pub(crate) fn lowered(committed: &BTreeMap<String, f64>, values: &BTreeMap<&'static str, f64>) -> Vec<String> {
    DIMENSIONS
        .iter()
        .filter_map(|dimension| {
            let before = committed.get(dimension.key)?;
            let now = dimension_score(dimension, values);
            (now < before - 0.1).then(|| format!("{} went from {before:.1} to {now:.1}", dimension.title))
        })
        .collect()
}

/// The weighted total, from 0 to 100.
pub(crate) fn total(values: &BTreeMap<&'static str, f64>) -> f64 {
    DIMENSIONS
        .iter()
        .map(|dimension| dimension.weight * dimension_score(dimension, values) * 10.0)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(first: f64, second: f64) -> bool {
        (first - second).abs() < 1e-9
    }

    #[test]
    fn a_metric_scores_linearly_between_its_bad_and_good_values() {
        let warnings = metric("w", "correctness", "w", 0.0, 20.0);
        assert!(close(metric_score(&warnings, 0.0), 10.0));
        assert!(close(metric_score(&warnings, 10.0), 5.0));
        assert!(close(metric_score(&warnings, 40.0), 0.0));
        let coverage = metric("c", "robustness", "c", 90.0, 60.0);
        assert!(close(metric_score(&coverage, 75.0), 5.0));
        assert!(close(metric_score(&coverage, 99.0), 10.0));
    }

    #[test]
    fn a_dimension_below_the_committed_one_is_named() {
        let mut values: BTreeMap<&'static str, f64> = METRICS.iter().map(|metric| (metric.key, metric.good)).collect();
        let committed = BTreeMap::from([("correctness".to_owned(), 10.0), ("isolation".to_owned(), 9.8)]);
        assert_eq!(lowered(&committed, &values).len(), 0);
        values.insert("failing_suites", 1.0);
        assert_eq!(lowered(&committed, &values), ["Correctness went from 10.0 to 6.7"]);
    }

    #[test]
    fn the_weights_sum_to_one_and_every_metric_has_a_dimension() {
        assert!(close(DIMENSIONS.iter().map(|dimension| dimension.weight).sum(), 1.0));
        for metric in &METRICS {
            assert!(
                DIMENSIONS.iter().any(|dimension| dimension.key == metric.dimension),
                "{}",
                metric.key
            );
        }
    }

    #[test]
    fn every_metric_at_its_good_value_totals_one_hundred() {
        let values = METRICS.iter().map(|metric| (metric.key, metric.good)).collect();
        assert!(close(total(&values), 100.0));
    }
}
