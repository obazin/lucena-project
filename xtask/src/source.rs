//! Measures of the production Rust code, all outside `#[cfg(test)]` and `#[test]` items: code lines per file, the length and cyclomatic complexity of each function, and the `unwrap`/`expect` calls.
//!
//! A code line is a line that holds something other than blanks and comments, so doc comments cost nothing.

use std::collections::BTreeSet;
use std::path::Path;

use syn::spanned::Spanned;
use syn::visit::{self, Visit};

/// The directories whose Rust files are production code; the conformance crate and the tooling are not.
const PRODUCTION_ROOTS: [&str; 3] = ["crates/lucena/src/", "crates/edwards/src/", "crates/luigi/src/"];

/// One function, method or trait method with a body.
pub(crate) struct FunctionMeasure {
    pub(crate) path: String,
    pub(crate) name: String,
    pub(crate) line: usize,
    pub(crate) code_lines: usize,
    pub(crate) complexity: usize,
}

/// One production file: its code lines, its functions, the lines of its `unwrap`/`expect` calls, and its code lines' trimmed text.
pub(crate) struct FileMeasure {
    pub(crate) path: String,
    pub(crate) code_lines: usize,
    pub(crate) functions: Vec<FunctionMeasure>,
    pub(crate) panic_lines: Vec<usize>,
    pub(crate) lines: Vec<String>,
}

/// Whether `path` is a production Rust file.
pub(crate) fn is_production(path: &str) -> bool {
    crate::workspace::has_extension(path, "rs") && PRODUCTION_ROOTS.iter().any(|root| path.starts_with(root))
}

/// Measures every production file among `files`, leaving out the files of out-of-line `#[cfg(test)] mod name;` modules.
pub(crate) fn measure(files: &[String]) -> Result<Vec<FileMeasure>, String> {
    let mut measured = Vec::new();
    let mut test_files = BTreeSet::new();
    for path in files.iter().filter(|path| is_production(path)) {
        let source = std::fs::read_to_string(path).map_err(|error| format!("cannot read {path}: {error}"))?;
        let syntax = syn::parse_file(&source).map_err(|error| format!("cannot parse {path}: {error}"))?;
        let flags = code_line_flags(&source);
        let mut collector = Collector::new(path, &flags);
        collector.visit_file(&syntax);
        for module in &collector.test_modules {
            test_files.extend(module_files(path, module));
        }
        measured.push(collector.finish(&source));
    }
    Ok(measured
        .into_iter()
        .filter(|file| !test_files.contains(&file.path))
        .collect())
}

/// For each line, numbered from 1 (index 0 is unused), whether it holds code.
pub(crate) fn code_line_flags(source: &str) -> Vec<bool> {
    let mut flags = vec![false];
    let mut in_block_comment = false;
    for line in source.lines() {
        let mut rest = line.trim();
        let mut has_code = false;
        loop {
            if in_block_comment {
                let Some(end) = rest.find("*/") else { break };
                rest = rest[end + 2..].trim_start();
                in_block_comment = false;
            } else if rest.is_empty() || rest.starts_with("//") {
                break;
            } else if let Some(after) = rest.strip_prefix("/*") {
                in_block_comment = true;
                rest = after;
            } else {
                has_code = true;
                break;
            }
        }
        flags.push(has_code);
    }
    flags
}

struct Collector<'source> {
    path: &'source str,
    flags: &'source [bool],
    test_ranges: Vec<(usize, usize)>,
    functions: Vec<FunctionMeasure>,
    panic_lines: Vec<usize>,
    test_modules: Vec<String>,
}

impl<'source> Collector<'source> {
    fn new(path: &'source str, flags: &'source [bool]) -> Self {
        Self {
            path,
            flags,
            test_ranges: Vec::new(),
            functions: Vec::new(),
            panic_lines: Vec::new(),
            test_modules: Vec::new(),
        }
    }

    fn in_test(&self, line: usize) -> bool {
        self.test_ranges
            .iter()
            .any(|&(start, end)| (start..=end).contains(&line))
    }

    fn is_code(&self, line: usize) -> bool {
        self.flags.get(line).copied().unwrap_or(false)
    }

    fn record(&mut self, name: String, span: proc_macro2::Span, block: &syn::Block) {
        let (start, end) = line_range(span);
        let mut complexity = Complexity { value: 1 };
        complexity.visit_block(block);
        let code_lines = (start..=end).filter(|line| self.is_code(*line)).count();
        self.functions.push(FunctionMeasure {
            path: self.path.to_owned(),
            name,
            line: start,
            code_lines,
            complexity: complexity.value,
        });
    }

    fn finish(self, source: &str) -> FileMeasure {
        let lines: Vec<String> = source
            .lines()
            .enumerate()
            .map(|(index, text)| (index + 1, text))
            .filter(|(line, _)| self.is_code(*line) && !self.in_test(*line))
            .map(|(_, text)| text.trim().to_owned())
            .collect();
        FileMeasure {
            path: self.path.to_owned(),
            code_lines: lines.len(),
            functions: self.functions,
            panic_lines: self.panic_lines,
            lines,
        }
    }
}

impl<'ast> Visit<'ast> for Collector<'_> {
    fn visit_item(&mut self, item: &'ast syn::Item) {
        if item_attributes(item).is_some_and(is_test_only) {
            if let syn::Item::Mod(module) = item
                && module.content.is_none()
            {
                self.test_modules.push(module.ident.to_string());
            }
            self.test_ranges.push(line_range(item.span()));
            return;
        }
        visit::visit_item(self, item);
    }

    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        self.record(item.sig.ident.to_string(), item.span(), &item.block);
        visit::visit_item_fn(self, item);
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        if is_test_only(&item.attrs) {
            self.test_ranges.push(line_range(item.span()));
            return;
        }
        self.record(item.sig.ident.to_string(), item.span(), &item.block);
        visit::visit_impl_item_fn(self, item);
    }

    fn visit_trait_item_fn(&mut self, item: &'ast syn::TraitItemFn) {
        if let Some(block) = &item.default {
            self.record(item.sig.ident.to_string(), item.span(), block);
        }
        visit::visit_trait_item_fn(self, item);
    }

    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        if call.method == "unwrap" || call.method == "expect" {
            self.panic_lines.push(call.method.span().start().line);
        }
        visit::visit_expr_method_call(self, call);
    }
}

/// Cyclomatic complexity: 1, plus each branch, loop, extra match arm, match guard, `let … else` and short-circuit operator. Nested items are measured on their own.
struct Complexity {
    value: usize,
}

impl<'ast> Visit<'ast> for Complexity {
    fn visit_expr_if(&mut self, expression: &'ast syn::ExprIf) {
        self.value += 1;
        visit::visit_expr_if(self, expression);
    }

    fn visit_expr_while(&mut self, expression: &'ast syn::ExprWhile) {
        self.value += 1;
        visit::visit_expr_while(self, expression);
    }

    fn visit_expr_for_loop(&mut self, expression: &'ast syn::ExprForLoop) {
        self.value += 1;
        visit::visit_expr_for_loop(self, expression);
    }

    fn visit_expr_loop(&mut self, expression: &'ast syn::ExprLoop) {
        self.value += 1;
        visit::visit_expr_loop(self, expression);
    }

    fn visit_expr_match(&mut self, expression: &'ast syn::ExprMatch) {
        let guards = expression.arms.iter().filter(|arm| arm.guard.is_some()).count();
        self.value += expression.arms.len().saturating_sub(1) + guards;
        visit::visit_expr_match(self, expression);
    }

    fn visit_expr_binary(&mut self, expression: &'ast syn::ExprBinary) {
        if matches!(expression.op, syn::BinOp::And(_) | syn::BinOp::Or(_)) {
            self.value += 1;
        }
        visit::visit_expr_binary(self, expression);
    }

    fn visit_local(&mut self, local: &'ast syn::Local) {
        if local.init.as_ref().is_some_and(|init| init.diverge.is_some()) {
            self.value += 1;
        }
        visit::visit_local(self, local);
    }

    fn visit_item(&mut self, _item: &'ast syn::Item) {}
}

fn line_range(span: proc_macro2::Span) -> (usize, usize) {
    (span.start().line, span.end().line)
}

fn item_attributes(item: &syn::Item) -> Option<&[syn::Attribute]> {
    match item {
        syn::Item::Const(item) => Some(item.attrs.as_slice()),
        syn::Item::Enum(item) => Some(item.attrs.as_slice()),
        syn::Item::Fn(item) => Some(item.attrs.as_slice()),
        syn::Item::Impl(item) => Some(item.attrs.as_slice()),
        syn::Item::Mod(item) => Some(item.attrs.as_slice()),
        syn::Item::Static(item) => Some(item.attrs.as_slice()),
        syn::Item::Struct(item) => Some(item.attrs.as_slice()),
        syn::Item::Trait(item) => Some(item.attrs.as_slice()),
        syn::Item::Use(item) => Some(item.attrs.as_slice()),
        _ => None,
    }
}

/// Whether the attributes make an item exist only in tests: `#[test]` or `#[cfg(test)]`.
fn is_test_only(attributes: &[syn::Attribute]) -> bool {
    attributes.iter().any(|attribute| {
        let configured_for_tests =
            matches!(&attribute.meta, syn::Meta::List(list) if list.tokens.to_string() == "test");
        attribute.path().is_ident("test") || (attribute.path().is_ident("cfg") && configured_for_tests)
    })
}

/// The two files an out-of-line `mod name;` declared in `path` can live in.
fn module_files(path: &str, name: &str) -> [String; 2] {
    let file = Path::new(path);
    let parent = file.parent().unwrap_or(Path::new(""));
    let stem = file.file_stem().and_then(|stem| stem.to_str()).unwrap_or_default();
    let directory = if matches!(stem, "lib" | "main" | "mod") {
        parent.to_path_buf()
    } else {
        parent.join(stem)
    };
    [
        directory.join(format!("{name}.rs")),
        directory.join(name).join("mod.rs"),
    ]
    .map(|candidate| candidate.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collect(source: &str) -> FileMeasure {
        let flags = code_line_flags(source);
        let mut collector = Collector::new("crates/lucena/src/lib.rs", &flags);
        collector.visit_file(&syn::parse_file(source).unwrap());
        collector.finish(source)
    }

    #[test]
    fn comments_and_blank_lines_are_not_code() {
        let source = "/// A doc comment.\nfn one() {}\n\n/* a block\n comment */ fn two() {}\n// a comment\n";
        assert_eq!(
            code_line_flags(source),
            vec![false, false, true, false, false, true, false]
        );
    }

    #[test]
    fn test_items_are_left_out() {
        let source = "fn production() -> u8 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    fn helper() { None::<u8>.unwrap(); }\n}\n";
        let measured = collect(source);
        assert_eq!(measured.code_lines, 3);
        assert_eq!(measured.functions.len(), 1);
        assert_eq!(measured.panic_lines, Vec::<usize>::new());
    }

    #[test]
    fn complexity_counts_branches_loops_arms_and_operators() {
        let source = "fn decide(value: u8) -> u8 {\n    if value > 1 && value < 9 { return 1; }\n    for _ in 0..value {}\n    match value { 0 => 0, 1 => 1, _ => 2 }\n}\n";
        let measured = collect(source);
        assert_eq!(measured.functions[0].complexity, 1 + 1 + 1 + 1 + 2);
        assert_eq!(measured.functions[0].code_lines, 5);
    }

    #[test]
    fn unwrap_and_expect_are_counted_in_production_code() {
        let measured = collect("fn read(value: Option<u8>) -> u8 {\n    value.unwrap() + value.expect(\"some\")\n}\n");
        assert_eq!(measured.panic_lines, vec![2, 2]);
    }

    #[test]
    fn an_out_of_line_test_module_lives_beside_its_parent() {
        assert_eq!(
            module_files("crates/lucena/src/lib.rs", "tests")[0],
            "crates/lucena/src/tests.rs"
        );
        assert_eq!(
            module_files("crates/lucena/src/board.rs", "tests")[1],
            "crates/lucena/src/board/tests/mod.rs"
        );
    }
}
