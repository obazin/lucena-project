//! The rule checks: what the rules of `.claude/rules/` state that a search of the files can verify.
//!
//! The source checks read every crate but the tooling, `xtask`, whose own checks name what they search for; the checks of the public API read the crates `.claude/rules/api.md` covers; the Markdown check reads every Markdown file but the generated audit reports; the index check compares `CLAUDE.md` with the rule files; the README check looks for one in each library crate, and the licence check for a copy of the root's `LICENSE`.

use std::collections::BTreeMap;
use std::fmt;

use crate::workspace::{self, has_extension};

/// The only member allowed to depend on the GPL-licensed crates, for differential tests (`.claude/rules/clean-room.md`).
const CONFORMANCE_CRATE: &str = "lucena-conformance/";
/// The GPL-licensed crates lucena replaces, as manifests and sources name them.
const GPL_CRATES: [&str; 3] = ["shakmaty", "pgn-reader", "pgn_reader"];
/// The sources `.claude/rules/api.md` covers.
const API_SOURCES: [&str; 3] = ["crates/lucena/src/", "crates/edwards/src/", "crates/luigi/src/"];
/// The library crates, each presented by a `README.md` (`.claude/rules/documentation.md`) and holding the workspace's `LICENSE` (`.claude/rules/clean-room.md`).
const LIBRARY_CRATES: [&str; 3] = ["lucena", "edwards", "luigi"];

/// A rule broken at a place in a file.
pub(crate) struct Violation {
    pub(crate) rule: &'static str,
    pub(crate) path: String,
    pub(crate) line: usize,
    pub(crate) message: String,
}

impl fmt::Display for Violation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}:{}: [{}] {}",
            self.path, self.line, self.rule, self.message
        )
    }
}

fn violation(rule: &'static str, path: &str, line: usize, message: String) -> Violation {
    Violation {
        rule,
        path: path.to_owned(),
        line,
        message,
    }
}

/// Runs every rule check on `files`, or on those of them in `only` when given. The index check runs when `only` is absent or names `CLAUDE.md` or a rule file.
pub(crate) fn check(files: &[String], only: Option<&[String]>) -> Result<Vec<Violation>, String> {
    let selected = files.iter().filter(|path| only.is_none_or(|only| only.contains(*path)));
    let mut violations = Vec::new();
    for path in selected {
        let text = workspace::read(path)?;
        if path.ends_with("Cargo.toml") {
            violations.extend(clean_room_manifest(path, &text));
        }
        if has_extension(path, "rs") && !path.starts_with("xtask/") {
            violations.extend(source_rules(path, &text));
        }
        if has_extension(path, "rs") && API_SOURCES.iter().any(|root| path.starts_with(root)) {
            violations.extend(api_rules(path, &text));
        }
        if has_extension(path, "md") && !path.starts_with("audit/") {
            violations.extend(hard_wrap(path, &text));
        }
    }
    if only.is_none() {
        violations.extend(missing_readmes(files));
        let copies: Vec<(String, Option<String>)> = LIBRARY_CRATES
            .iter()
            .map(|name| {
                let path = format!("crates/{name}/LICENSE");
                let copy = files.contains(&path).then(|| workspace::read(&path)).transpose()?;
                Ok(((*name).to_owned(), copy))
            })
            .collect::<Result<_, String>>()?;
        violations.extend(licences(&workspace::read("LICENSE")?, &copies));
    }
    let index_touched = |path: &String| path == "CLAUDE.md" || path.starts_with(".claude/rules/");
    if only.is_none_or(|only| only.iter().any(index_touched)) {
        let rule_files = files
            .iter()
            .filter(|path| path.starts_with(".claude/rules/") && has_extension(path, "md"));
        let rules: Vec<(String, String)> = rule_files
            .map(|path| {
                Ok((
                    path.trim_start_matches(".claude/rules/").to_owned(),
                    workspace::read(path)?,
                ))
            })
            .collect::<Result<_, String>>()?;
        violations.extend(rule_index(&workspace::read("CLAUDE.md")?, &rules));
    }
    Ok(violations)
}

/// A manifest outside the conformance crate names a GPL-licensed crate.
fn clean_room_manifest(path: &str, text: &str) -> Vec<Violation> {
    if path.starts_with(CONFORMANCE_CRATE) {
        return Vec::new();
    }
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let code = line.split('#').next().unwrap_or_default();
        if let Some(name) = GPL_CRATES.iter().find(|name| code.contains(*name)) {
            let message = format!("`{name}` is GPL-licensed: only {CONFORMANCE_CRATE} may depend on it");
            found.push(violation("clean-room", path, index + 1, message));
        }
    }
    found
}

/// The source rules: no GPL-licensed crate outside the conformance crate, every `unsafe` under a `SAFETY:` comment, no skipped test, no lint silenced with `allow`.
fn source_rules(path: &str, text: &str) -> Vec<Violation> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let code = line.find("//").map_or(*line, |start| &line[..start]);
        let number = index + 1;
        if !path.starts_with(CONFORMANCE_CRATE) && GPL_CRATES.iter().any(|name| code.contains(name)) {
            let message = "a GPL-licensed crate is used outside the conformance crate".to_owned();
            found.push(violation("clean-room", path, number, message));
        }
        let justified = lines[index.saturating_sub(3)..index]
            .iter()
            .any(|previous| previous.contains("SAFETY:"));
        if contains_word(code, "unsafe") && !justified {
            let message = "`unsafe` without a `// SAFETY:` comment on the three lines before it".to_owned();
            found.push(violation("performance", path, number, message));
        }
        if code.contains("#[allow(") || code.contains("#![allow(") {
            let message = "a lint is silenced with `allow`: use `#[expect(lint, reason = \"…\")]`".to_owned();
            found.push(violation("quality-gates", path, number, message));
        }
        if code.contains("#[ignore") {
            found.push(violation(
                "testing",
                path,
                number,
                "a test is skipped with `#[ignore]`".to_owned(),
            ));
        }
    }
    found
}

/// The rules of the public API a search can verify: no public field, and every public error enum `#[non_exhaustive]`.
fn api_rules(path: &str, text: &str) -> Vec<Violation> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let code = line.find("//").map_or(*line, |start| &line[..start]);
        if is_public_field(code) {
            let message = "a public field: invariants hold from construction, give a method instead".to_owned();
            found.push(violation("api", path, index + 1, message));
        }
        if let Some(name) = public_error_enum(code) {
            let attributes = lines[..index]
                .iter()
                .rev()
                .take_while(|previous| previous.trim_start().starts_with(['#', '/']));
            if !attributes
                .into_iter()
                .any(|previous| previous.contains("#[non_exhaustive]"))
            {
                let message = format!("the error enum `{name}` is not `#[non_exhaustive]`");
                found.push(violation("api", path, index + 1, message));
            }
        }
    }
    found
}

/// A line declaring a field every crate can read: `pub name: Type`, indented inside its struct.
fn is_public_field(code: &str) -> bool {
    let Some(rest) = code.trim_start().strip_prefix("pub ") else {
        return false;
    };
    let name: String = rest
        .chars()
        .take_while(|character| character.is_alphanumeric() || *character == '_')
        .collect();
    code.starts_with(char::is_whitespace) && !name.is_empty() && rest[name.len()..].starts_with(": ")
}

/// The name of the public enum a line declares, when it ends with `Error`.
fn public_error_enum(code: &str) -> Option<&str> {
    let rest = code.strip_prefix("pub enum ")?;
    let end = rest
        .find(|character: char| !(character.is_alphanumeric() || character == '_'))
        .unwrap_or(rest.len());
    Some(&rest[..end]).filter(|name| name.ends_with("Error"))
}

/// A library crate without a `README.md` in its folder.
fn missing_readmes(files: &[String]) -> Vec<Violation> {
    let mut found = Vec::new();
    for name in LIBRARY_CRATES {
        if !files.contains(&format!("crates/{name}/README.md")) {
            let message = format!("the crate `{name}` has no `{name}/README.md`");
            found.push(violation(
                "documentation",
                &format!("crates/{name}/Cargo.toml"),
                1,
                message,
            ));
        }
    }
    found
}

/// A library crate without the workspace's licence in its folder: each of `copies` is a crate and the text of its `LICENSE`, when it has one.
fn licences(licence: &str, copies: &[(String, Option<String>)]) -> Vec<Violation> {
    let mut found = Vec::new();
    for (name, copy) in copies {
        match copy {
            None => {
                let message = format!("the crate `{name}` has no `{name}/LICENSE`");
                found.push(violation(
                    "clean-room",
                    &format!("crates/{name}/Cargo.toml"),
                    1,
                    message,
                ));
            }
            Some(copy) if copy != licence => {
                let message = "it is not the `LICENSE` of the workspace's root".to_owned();
                found.push(violation("clean-room", &format!("crates/{name}/LICENSE"), 1, message));
            }
            Some(_) => {}
        }
    }
    found
}

fn contains_word(code: &str, word: &str) -> bool {
    let is_identifier = |character: char| character.is_alphanumeric() || character == '_';
    code.match_indices(word).any(|(start, _)| {
        let before = code[..start].chars().next_back();
        let after = code[start + word.len()..].chars().next();
        !before.is_some_and(is_identifier) && !after.is_some_and(is_identifier)
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LineKind {
    Blank,
    Prose,
    ListItem,
    Other,
}

fn line_kind(line: &str) -> LineKind {
    let ordered_item = || {
        let digits = line.chars().take_while(char::is_ascii_digit).count();
        digits > 0 && line[digits..].starts_with(". ")
    };
    if line.trim().is_empty() {
        LineKind::Blank
    } else if line.starts_with(char::is_whitespace) || line.starts_with("---") || line.starts_with("===") {
        LineKind::Other
    } else if line.starts_with("- ") || line.starts_with("* ") || line.starts_with("+ ") || ordered_item() {
        LineKind::ListItem
    } else if line.starts_with(['#', '|', '>', '<', '!', '@']) {
        LineKind::Other
    } else {
        LineKind::Prose
    }
}

/// A paragraph or list item continued on the next line: Markdown is never hard-wrapped (`.claude/rules/documentation.md`).
fn hard_wrap(path: &str, text: &str) -> Vec<Violation> {
    let mut found = Vec::new();
    let mut in_fence = false;
    let mut in_frontmatter = false;
    let mut previous_carries_text = false;
    for (index, line) in text.lines().enumerate() {
        if index == 0 && line == "---" {
            in_frontmatter = true;
            continue;
        }
        if in_frontmatter {
            in_frontmatter = line != "---";
            continue;
        }
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            previous_carries_text = false;
            continue;
        }
        if in_fence {
            continue;
        }
        let kind = line_kind(line);
        if kind == LineKind::Prose && previous_carries_text {
            let message = "a paragraph is hard-wrapped: join this line to the one before".to_owned();
            found.push(violation("documentation", path, index + 1, message));
        }
        previous_carries_text = matches!(kind, LineKind::Prose | LineKind::ListItem);
    }
    found
}

/// The rule index of `CLAUDE.md` lists every rule file once, with the scope its frontmatter gives.
fn rule_index(index: &str, rules: &[(String, String)]) -> Vec<Violation> {
    let mut listed: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for (number, line) in index.lines().enumerate() {
        if let Some((name, scope)) = index_row(line) {
            listed.insert(name, (number + 1, scope));
        }
    }
    let mut found = Vec::new();
    for (name, text) in rules {
        let expected = scope(text);
        match listed.remove(name) {
            None => found.push(violation(
                "index",
                "CLAUDE.md",
                1,
                format!("`{name}` is missing from the rule index"),
            )),
            Some((line, actual)) if actual != expected => {
                let message = format!("the index scopes `{name}` to \"{actual}\", its frontmatter to \"{expected}\"");
                found.push(violation("index", "CLAUDE.md", line, message));
            }
            Some(_) => {}
        }
    }
    for (name, (line, _)) in listed {
        found.push(violation(
            "index",
            "CLAUDE.md",
            line,
            format!("the index lists `{name}`, absent from .claude/rules/"),
        ));
    }
    found
}

/// A row of the rule index, linking into `.claude/rules/`: the rule file's name and its last cell, the scope.
fn index_row(line: &str) -> Option<(String, String)> {
    let rest = line.strip_prefix("| [`")?;
    let (name, after) = rest.split_once('`')?;
    if !after.starts_with("](.claude/rules/") {
        return None;
    }
    let name = name.to_owned();
    let cells: Vec<&str> = line.split('|').map(str::trim).filter(|cell| !cell.is_empty()).collect();
    Some((name, (*cells.last()?).to_owned()))
}

/// A rule's scope as the index writes it: `everywhere`, or its frontmatter's `paths` in backticks.
fn scope(rule: &str) -> String {
    let mut lines = rule.lines();
    if lines.next() != Some("---") {
        return "everywhere".to_owned();
    }
    let mut paths = Vec::new();
    let mut in_paths = false;
    for line in lines.take_while(|line| *line != "---") {
        if line.trim_end() == "paths:" {
            in_paths = true;
        } else if let Some(item) = line.trim().strip_prefix("- ").filter(|_| in_paths) {
            paths.push(format!("`{}`", item.trim_matches(['\'', '"'])));
        } else {
            in_paths = false;
        }
    }
    if paths.is_empty() {
        "everywhere".to_owned()
    } else {
        paths.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gpl_crate_is_refused_outside_the_conformance_crate() {
        let manifest = "[dependencies]\nshakmaty = \"0.30\"\n";
        assert_eq!(clean_room_manifest("crates/lucena/Cargo.toml", manifest).len(), 1);
        assert!(clean_room_manifest("lucena-conformance/Cargo.toml", manifest).is_empty());
        assert_eq!(
            source_rules("crates/lucena/src/lib.rs", "use shakmaty::Chess;\n").len(),
            1
        );
    }

    #[test]
    fn unsafe_needs_a_safety_comment() {
        assert_eq!(
            source_rules("crates/lucena/src/lib.rs", "let x = unsafe { f() };\n").len(),
            1
        );
        assert!(
            source_rules(
                "crates/lucena/src/lib.rs",
                "// SAFETY: f has no precondition.\nlet x = unsafe { f() };\n"
            )
            .is_empty()
        );
        assert!(source_rules("crates/lucena/src/lib.rs", "#![deny(unsafe_code)]\n").is_empty());
    }

    #[test]
    fn a_lint_is_silenced_with_expect_only() {
        let rules: Vec<&str> = source_rules("crates/lucena/src/lib.rs", "#[allow(dead_code)]\nfn unused() {}\n")
            .iter()
            .map(|found| found.rule)
            .collect();
        assert_eq!(rules, vec!["quality-gates"]);
        let expected = "#[expect(dead_code, reason = \"kept for the next step\")]\nfn unused() {}\n";
        assert_eq!(source_rules("crates/lucena/src/lib.rs", expected).len(), 0);
    }

    #[test]
    fn a_public_field_is_refused() {
        let text = "pub struct Square {\n    pub index: u8,\n    pub(crate) mask: u64,\n    file: u8,\n}\npub fn index(square: Square) -> u8 {\n    square.index\n}\n";
        let lines: Vec<usize> = api_rules("crates/lucena/src/square.rs", text)
            .iter()
            .map(|found| found.line)
            .collect();
        assert_eq!(lines, vec![2]);
    }

    #[test]
    fn a_public_error_enum_is_non_exhaustive() {
        let open = "/// Why a square is refused.\n#[derive(Debug)]\n#[non_exhaustive]\npub enum SquareSyntaxError {\n    Length,\n}\n";
        assert_eq!(api_rules("crates/lucena/src/square.rs", open).len(), 0);
        let closed = "/// Why a square is refused.\n#[derive(Debug)]\npub enum SquareSyntaxError {\n    Length,\n}\n\n#[non_exhaustive]\npub enum Color {\n    White,\n}\npub enum Role {\n    Pawn,\n}\n";
        let messages: Vec<String> = api_rules("crates/lucena/src/square.rs", closed)
            .into_iter()
            .map(|found| found.message)
            .collect();
        assert_eq!(
            messages,
            vec!["the error enum `SquareSyntaxError` is not `#[non_exhaustive]`"]
        );
    }

    #[test]
    fn every_library_crate_has_a_readme() {
        let files: Vec<String> = [
            "crates/lucena/README.md",
            "crates/edwards/README.md",
            "crates/luigi/src/lib.rs",
        ]
        .map(String::from)
        .to_vec();
        let paths: Vec<String> = missing_readmes(&files).into_iter().map(|found| found.path).collect();
        assert_eq!(paths, vec!["crates/luigi/Cargo.toml"]);
    }

    /// A published crate holds its own licence, which `cargo package` takes from its folder alone, and the same one.
    #[test]
    fn every_library_crate_has_the_licence_of_the_workspace() {
        let copy = |name: &str, text: Option<&str>| (name.to_owned(), text.map(str::to_owned));
        let copies = [
            copy("lucena", Some("MIT\n")),
            copy("edwards", Some("MIT, changed\n")),
            copy("luigi", None),
        ];
        let paths: Vec<String> = licences("MIT\n", &copies).into_iter().map(|found| found.path).collect();
        assert_eq!(paths, vec!["crates/edwards/LICENSE", "crates/luigi/Cargo.toml"]);
    }

    #[test]
    fn a_skipped_test_is_refused() {
        assert_eq!(
            source_rules("crates/lucena/tests/perft.rs", "#[ignore]\n#[test]\nfn slow() {}\n").len(),
            1
        );
    }

    #[test]
    fn hard_wrapped_paragraphs_and_list_items_are_found() {
        let text = "---\nname: x\ndescription: y\n---\n\n# Title\nOne line.\n\n- An item\ncontinued.\n- Another item\n  indented.\n\nA paragraph\nwrapped.\n\n```\ncode\nlines\n```\n| a | b |\n";
        let lines: Vec<usize> = hard_wrap("docs/x.md", text).iter().map(|found| found.line).collect();
        assert_eq!(lines, vec![10, 15]);
    }

    #[test]
    fn the_rule_index_matches_the_rule_files() {
        let index = "| [`git.md`](.claude/rules/git.md) | Branches | everywhere |\n| [`testing.md`](.claude/rules/testing.md) | Tests | `crates/lucena/**` |\n| [`gone.md`](.claude/rules/gone.md) | x | everywhere |\n| [`docs/scope.md`](docs/scope.md) | What lucena provides |\n";
        let rules = vec![
            ("git.md".to_owned(), "# Git\n".to_owned()),
            (
                "testing.md".to_owned(),
                "---\npaths:\n    - 'crates/lucena/**'\n    - 'xtask/**'\n---\n".to_owned(),
            ),
            ("new.md".to_owned(), "# New\n".to_owned()),
        ];
        let messages: Vec<String> = rule_index(index, &rules)
            .into_iter()
            .map(|found| found.message)
            .collect();
        assert_eq!(messages.len(), 3);
        assert!(messages[0].contains("`testing.md`"));
        assert!(messages[1].contains("`new.md` is missing"));
        assert!(messages[2].contains("`gone.md`"));
    }
}
