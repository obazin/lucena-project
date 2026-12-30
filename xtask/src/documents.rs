//! Paths named in the docs that do not exist.
//!
//! A path is a code span of a Markdown file (outside code blocks) that contains a `/` or ends with a known extension, holds a letter, and holds no space or shell or Rust punctuation: `1/2-1/2` is a result, not a path. It exists when it resolves from the repository root or from the document's directory. The generated audit reports are not read.

use std::path::Path;

use crate::workspace::{self, has_extension};

const EXTENSIONS: [&str; 9] = ["rs", "md", "toml", "json", "sh", "nix", "yml", "lock", "pgn"];
const NOT_IN_A_PATH: &str = "<>*$:{}#()[]=,;\"'|&?!@~`%^+";

/// A path a document names that does not exist.
pub(crate) struct BrokenReference {
    pub(crate) path: String,
    pub(crate) line: usize,
    pub(crate) reference: String,
}

/// Every broken reference of the Markdown files among `files`.
pub(crate) fn broken_references(files: &[String]) -> Result<Vec<BrokenReference>, String> {
    let mut broken = Vec::new();
    for path in files
        .iter()
        .filter(|path| has_extension(path, "md") && !path.starts_with("audit/"))
    {
        let text = workspace::read(path)?;
        let directory = Path::new(path).parent().unwrap_or(Path::new(""));
        for (line, reference) in references(&text) {
            if !resolves(directory, reference) {
                broken.push(BrokenReference {
                    path: path.clone(),
                    line,
                    reference: reference.to_owned(),
                });
            }
        }
    }
    Ok(broken)
}

/// The path-like code spans of a Markdown text, with their line numbers. A span starting with `/` names a command (`/audit`), not a path.
fn references(text: &str) -> Vec<(usize, &str)> {
    let mut found = Vec::new();
    let mut in_fence = false;
    for (line_index, line) in text.lines().enumerate() {
        let line_number = line_index + 1;
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let segments: Vec<&str> = line.split('`').collect();
        for (index, span) in segments.iter().enumerate().skip(1).step_by(2) {
            // The text of a link, `[`name`](target)`, is a label, not a path.
            let labels_a_link = segments.get(index + 1).is_some_and(|next| next.starts_with("]("));
            if is_path_like(span) && !labels_a_link {
                found.push((line_number, *span));
            }
        }
    }
    found
}

fn is_path_like(span: &str) -> bool {
    let forbidden = |character: char| character.is_whitespace() || NOT_IN_A_PATH.contains(character);
    let shaped = span.contains('/') || EXTENSIONS.iter().any(|extension| has_extension(span, extension));
    span.contains(char::is_alphabetic)
        && shaped
        && !span.contains(forbidden)
        && !span.starts_with(['-', '/'])
        && !span.contains("//")
}

fn resolves(directory: &Path, reference: &str) -> bool {
    let reference = reference.trim_end_matches('/');
    Path::new(reference).exists() || directory.join(reference).exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_like_spans_are_kept_and_code_is_not() {
        let text = "See `docs/audit.md`, `Cargo.toml` and `lucena/docs/`.\nNot `cargo test`, `serde_json::Value`, `lucena/*/tests`, `<date>.md`, `--files`, `/audit`, `1/2-1/2` or [`label.md`](label.md).\n```\n`inside/a/block.rs`\n```\n";
        let spans: Vec<&str> = references(text).into_iter().map(|(_, span)| span).collect();
        assert_eq!(spans, vec!["docs/audit.md", "Cargo.toml", "lucena/docs/"]);
    }
}
