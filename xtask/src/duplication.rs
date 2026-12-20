//! Duplicated code lines: the lines of a run of `WINDOW` significant lines that occurs twice or more in the production code.
//!
//! Lines are compared trimmed; a line shorter than `SIGNIFICANT_LENGTH` (a closing brace, `});`) neither starts nor breaks a run.

use std::collections::BTreeMap;

use crate::source::FileMeasure;

const WINDOW: usize = 6;
const SIGNIFICANT_LENGTH: usize = 4;

/// The number of production code lines that belong to a duplicated run.
pub(crate) fn duplicated_lines(files: &[FileMeasure]) -> usize {
    let sequences: Vec<Vec<&str>> = files.iter().map(|file| significant_lines(&file.lines)).collect();
    let mut occurrences: BTreeMap<&[&str], usize> = BTreeMap::new();
    for sequence in &sequences {
        for window in sequence.windows(WINDOW) {
            *occurrences.entry(window).or_default() += 1;
        }
    }
    sequences
        .iter()
        .map(|sequence| {
            let mut duplicated = vec![false; sequence.len()];
            for (start, window) in sequence.windows(WINDOW).enumerate() {
                if occurrences.get(window).copied().unwrap_or(0) > 1 {
                    duplicated[start..start + WINDOW].fill(true);
                }
            }
            duplicated.into_iter().filter(|line| *line).count()
        })
        .sum()
}

fn significant_lines(lines: &[String]) -> Vec<&str> {
    lines
        .iter()
        .map(String::as_str)
        .filter(|line| line.len() >= SIGNIFICANT_LENGTH)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(lines: &[&str]) -> FileMeasure {
        FileMeasure {
            path: String::new(),
            code_lines: lines.len(),
            functions: Vec::new(),
            panic_lines: Vec::new(),
            lines: lines.iter().map(|line| (*line).to_owned()).collect(),
        }
    }

    #[test]
    fn a_run_found_in_two_files_counts_in_both() {
        let run = [
            "let one = 1;",
            "let two = 2;",
            "let three = 3;",
            "let four = 4;",
            "let five = 5;",
            "let six = 6;",
        ];
        let mut other = run.to_vec();
        other.push("let seven = 7;");
        assert_eq!(duplicated_lines(&[file(&run), file(&other)]), 12);
    }

    #[test]
    fn short_lines_do_not_make_a_run() {
        let braces = ["}", "})", "};", "}", "})", "};"];
        assert_eq!(duplicated_lines(&[file(&braces), file(&braces)]), 0);
    }
}
