//! The repository as the audit sees it: its root, the files git knows, the date and the commit.

use std::path::Path;
use std::process::Command;

/// The workspace root: the parent of this crate's manifest directory.
pub(crate) fn root() -> &'static Path {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().unwrap_or(manifest)
}

/// Every file git tracks or would track (untracked files that no ignore rule covers), relative to the root, sorted.
pub(crate) fn files() -> Result<Vec<String>, String> {
    let listing = output("git", &["ls-files", "--cached", "--others", "--exclude-standard"])?;
    let mut files: Vec<String> = listing
        .lines()
        .filter(|path| Path::new(path).is_file())
        .map(str::to_owned)
        .collect();
    files.sort();
    files.dedup();
    Ok(files)
}

/// Runs `program` and returns its standard output, or an error naming the command when it fails.
pub(crate) fn output(program: &str, arguments: &[&str]) -> Result<String, String> {
    let result = Command::new(program)
        .args(arguments)
        .output()
        .map_err(|error| format!("cannot run {program}: {error}"))?;
    if !result.status.success() {
        let stderr = String::from_utf8_lossy(&result.stderr);
        return Err(format!("{program} {} failed: {}", arguments.join(" "), stderr.trim()));
    }
    Ok(String::from_utf8_lossy(&result.stdout).into_owned())
}

/// Today's date in UTC, as `YYYY-MM-DD`.
pub(crate) fn today() -> Result<String, String> {
    Ok(output("date", &["-u", "+%Y-%m-%d"])?.trim().to_owned())
}

/// The commit the audit measured, and whether the working tree matched it.
pub(crate) struct Revision {
    pub(crate) commit: String,
    pub(crate) clean: bool,
}

/// The current commit and the state of the working tree.
pub(crate) fn revision() -> Revision {
    let commit = output("git", &["rev-parse", "--short", "HEAD"])
        .map_or_else(|_| "no commit yet".to_owned(), |text| text.trim().to_owned());
    let clean = output("git", &["status", "--porcelain"]).is_ok_and(|text| text.trim().is_empty());
    Revision { commit, clean }
}

/// Reads a file of the repository as text.
pub(crate) fn read(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("cannot read {path}: {error}"))
}

/// Whether `path` ends with the extension `extension` (given without its dot).
pub(crate) fn has_extension(path: &str, extension: &str) -> bool {
    Path::new(path).extension().is_some_and(|found| found == extension)
}
