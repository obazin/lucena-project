//! `xtask performance REVISION`: the instructions each hot path runs, against those of an earlier revision built and counted on the same machine (`docs/performance.md`).
//!
//! Instructions and not time: on a machine shared with others, as a CI runner is, the time of one build moves by more than the slowdown looked for, and its instructions by far less. They come from valgrind on Linux, and from the processor's counter through `/usr/bin/time -l` on macOS.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use crate::score::as_float;
use crate::workspace;

/// The growth of a workload, in percent, past which the check fails (`.claude/rules/performance.md`).
const MOST_GROWTH: u64 = 5;

/// The line of a commit message that says a slowdown was agreed to, and why.
const AGREEMENT: &str = "Slowdown-agreed: ";

/// The program that runs the workloads, from the workspace's root.
const WORKLOADS: &str = "lucena-conformance/examples/workloads.rs";

/// The instructions of one workload, before when the earlier revision has it.
struct Comparison {
    name: String,
    before: Option<u64>,
    after: u64,
}

impl Comparison {
    /// How much more the workload runs than before, in percent.
    fn growth(&self) -> Option<f64> {
        let before = self.before.filter(|before| *before > 0)?;
        Some((count(self.after) / count(before) - 1.0) * 100.0)
    }

    fn is_too_slow(&self) -> bool {
        self.before
            .is_some_and(|before| self.after.saturating_mul(100) > before.saturating_mul(100 + MOST_GROWTH))
    }
}

/// Compares the working tree with the revision given.
pub(crate) fn run(arguments: &[String]) -> Result<ExitCode, String> {
    let [revision] = arguments else {
        return Err("performance needs one revision to compare with".to_owned());
    };
    std::env::set_current_dir(workspace::root())
        .map_err(|error| format!("cannot enter the workspace root: {error}"))?;
    let commit = output(
        Command::new("git")
            .args(["rev-parse", "--verify", "--end-of-options"])
            .arg(format!("{revision}^{{commit}}")),
    )?;
    let commit = commit.trim();
    let directory = Path::new("target/performance");
    std::fs::create_dir_all(directory).map_err(|error| format!("cannot create {}: {error}", directory.display()))?;
    let tree = directory.join("before");
    remove_tree(&tree);
    output(
        Command::new("git")
            .args(["worktree", "add", "--force", "--detach"])
            .arg(&tree)
            .arg(commit),
    )?;
    let compared = compare(&tree);
    remove_tree(&tree);
    let comparisons = compared?;
    if comparisons.is_empty() {
        println!("{revision} has no {WORKLOADS}: nothing to compare with");
        return Ok(ExitCode::SUCCESS);
    }
    println!("{}", table(revision, &comparisons));
    if comparisons.iter().any(Comparison::is_too_slow) {
        eprintln!(
            "a workload runs over {MOST_GROWTH} % more instructions than at {revision}: see .claude/rules/performance.md"
        );
        let messages = output(
            Command::new("git")
                .args(["log", "--format=%B"])
                .arg(format!("{commit}..HEAD")),
        )?;
        let Some(agreement) = messages.lines().find(|line| line.starts_with(AGREEMENT)) else {
            return Ok(ExitCode::FAILURE);
        };
        eprintln!("{agreement}");
    }
    Ok(ExitCode::SUCCESS)
}

/// Takes away the checkout of an earlier run, or of this one; there may be none.
fn remove_tree(tree: &Path) {
    let _ = Command::new("git")
        .args(["worktree", "remove", "--force"])
        .arg(tree)
        .output();
}

/// The workloads of the working tree, against those of the checkout `tree`; none when it has no such program.
fn compare(tree: &Path) -> Result<Vec<Comparison>, String> {
    if !tree.join(WORKLOADS).exists() {
        return Ok(Vec::new());
    }
    let before = build(tree, "build-before")?;
    let after = build(Path::new("."), "build-after")?;
    let known = names(&before)?;
    names(&after)?
        .into_iter()
        .map(|name| {
            Ok(Comparison {
                before: known
                    .contains(&name)
                    .then(|| instructions(&before, &name))
                    .transpose()?,
                after: instructions(&after, &name)?,
                name,
            })
        })
        .collect()
}

/// Builds the workloads of the workspace at `tree` in release mode, and gives the program.
fn build(tree: &Path, target: &str) -> Result<PathBuf, String> {
    let target = workspace::root().join("target/performance").join(target);
    eprintln!("performance: building the workloads of {}", tree.display());
    output(
        Command::new("cargo")
            .args([
                "build",
                "--quiet",
                "--release",
                "--locked",
                "--package",
                "lucena-conformance",
            ])
            .args(["--example", "workloads"])
            .current_dir(tree)
            .env("CARGO_TARGET_DIR", &target),
    )?;
    Ok(target.join("release/examples/workloads"))
}

fn names(program: &Path) -> Result<Vec<String>, String> {
    Ok(output(Command::new(program).arg("--list"))?
        .lines()
        .map(str::to_owned)
        .collect())
}

/// The instructions `program` runs for the workload `name`.
fn instructions(program: &Path, name: &str) -> Result<u64, String> {
    eprintln!("performance: counting {name}");
    let mut command = if cfg!(target_os = "macos") {
        let mut command = Command::new("/usr/bin/time");
        command.arg("-l");
        command
    } else {
        let mut command = Command::new("valgrind");
        command.args(["--tool=cachegrind", "--cache-sim=no", "--cachegrind-out-file=/dev/null"]);
        command
    };
    let run = command
        .arg(program)
        .arg(name)
        .output()
        .map_err(|error| format!("cannot count instructions: {error}"))?;
    let report = String::from_utf8_lossy(&run.stderr);
    if !run.status.success() {
        return Err(format!("the workload {name} failed: {report}"));
    }
    read_instructions(&report).ok_or_else(|| format!("no count of instructions in: {report}"))
}

/// The count in the report of valgrind (`I refs: 1,234`) or of macOS's `time -l` (`1234  instructions retired`).
fn read_instructions(report: &str) -> Option<u64> {
    report.lines().find_map(|line| {
        let figure = line
            .split_once("refs:")
            .map(|(_, figure)| figure)
            .or_else(|| line.strip_suffix("instructions retired"))?;
        figure.trim().replace(',', "").parse().ok()
    })
}

/// The standard output of `command`, or its error.
fn output(command: &mut Command) -> Result<String, String> {
    let finished = command
        .output()
        .map_err(|error| format!("cannot run {}: {error}", command.get_program().display()))?;
    if finished.status.success() {
        Ok(String::from_utf8_lossy(&finished.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&finished.stderr).into_owned())
    }
}

/// A count as a number to divide: exact below 2^53, which no workload nears.
fn count(instructions: u64) -> f64 {
    as_float(usize::try_from(instructions).unwrap_or(usize::MAX))
}

/// The comparisons as a Markdown table, in millions of instructions.
fn table(revision: &str, comparisons: &[Comparison]) -> String {
    let millions = |instructions| format!("{:.1}", count(instructions) / 1e6);
    let mut table = format!("| Workload | {revision}, million instructions | now | change |\n|---|---|---|---|\n");
    for comparison in comparisons {
        let before = comparison.before.map_or_else(|| "new".to_owned(), millions);
        let change = comparison
            .growth()
            .map_or_else(String::new, |growth| format!("{growth:+.1} %"));
        let mark = if comparison.is_too_slow() { " **too slow**" } else { "" };
        // Writing to a String never fails.
        let _ = writeln!(
            table,
            "| {} | {before} | {} | {change}{mark} |",
            comparison.name,
            millions(comparison.after)
        );
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;

    fn comparison(before: Option<u64>, after: u64) -> Comparison {
        Comparison {
            name: "perft".to_owned(),
            before,
            after,
        }
    }

    #[test]
    fn the_counts_of_valgrind_and_of_macos_are_read() {
        assert_eq!(
            read_instructions("==12== \n==12== I refs:        1,234,567\n"),
            Some(1_234_567)
        );
        assert_eq!(
            read_instructions(
                "        0.01 real\n             7654321  instructions retired\n      99  cycles elapsed\n"
            ),
            Some(7_654_321)
        );
        assert_eq!(read_instructions("valgrind: no such file"), None);
    }

    #[test]
    fn a_workload_is_too_slow_past_five_percent_only() {
        assert!(!comparison(Some(1000), 1050).is_too_slow());
        assert!(comparison(Some(1000), 1051).is_too_slow());
        assert!(!comparison(Some(1000), 500).is_too_slow());
    }

    #[test]
    fn a_new_workload_is_compared_with_nothing() {
        assert!(!comparison(None, 1000).is_too_slow());
        assert!(table("main", &[comparison(None, 2_000_000)]).contains("| perft | new | 2.0 |  |"));
    }

    #[test]
    fn a_slowdown_is_marked_in_the_table() {
        let table = table("main", &[comparison(Some(1_000_000), 1_100_000)]);
        assert!(
            table.contains("| perft | 1.0 | 1.1 | +10.0 % **too slow** |"),
            "{table}"
        );
    }
}
