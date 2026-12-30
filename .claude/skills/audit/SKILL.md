---
name: audit
description: Run the deterministic audit (just audit), then append an unscored review of what no command can check. The scope is the whole repository.
disable-model-invocation: true
allowed-tools: Bash, Read, Write, Edit, Grep, Glob, Agent, TaskCreate, TaskUpdate, TaskList
---

# /audit — the deterministic audit, plus an unscored review

The score comes from `just audit` (`xtask/src/audit.rs`, described in `docs/audit.md`) and from nothing else. This command runs it, then reads the code for what no command can check and appends those findings to the report. **The findings never change the score**: they are listed so the user can file them as issues.

## 1. Run the audit

Inside the dev shell, from the repository root:

```bash
just audit
```

It writes `audit/<date>-audit.md` and `audit/<date>-audit.json`. Do not edit the score, the metrics, the ledger or any figure the tool wrote. If it fails, report its error and stop: an audit without its measured part is not an audit.

## 2. Review what the tool cannot check

The report's "Not checked mechanically" section lists these; read for them:

1. **The chess rules, adversarially: dispatch the `chess-rules-reviewer` agent (mandatory)** on the move generation, `play`, legality, the FEN, SAN and UCI code and the hashing. An inline read does not replace it.
2. **Input nobody controls, adversarially: dispatch the `input-reviewer` agent (mandatory)** on `crates/edwards/src/` and `crates/luigi/src/`: the tokenizer and the reader, the loose readings of moves and `FEN` tags, the main line and its hash, encodings, memory maps, slicing and threads. Run it beside the first, in the same message.
3. **GPL-licensed sources** (`.claude/rules/clean-room.md`): code, tests or comments copied from a GPL-licensed library, as they are or with only the names or the wording changed; projects used without an entry in `crates/lucena/NOTICE.md`.
4. **The public API** (`.claude/rules/api.md`): items outside `docs/scope.md`, panics reachable from input, public fields, missing `#[must_use]` or `# Preconditions`.
5. **Frozen values** (`.claude/rules/frozen-values.md`): a hash or a writer's output changed without a pinned test or a changelog entry.
6. **Independence** (`.claude/rules/independence.md`): anything that names a user of lucena.
7. **Naming and followability**: identifiers that abbreviate (the naming rule), and code a reader cannot follow unaided. Start from the report's longest and most complex functions.
8. **The docs against the code** (`.claude/rules/documentation.md`): pick statements of `docs/design.md` and `docs/scope.md` and check the code still does them; each crate's `README.md` against what the crate provides.

Rate each finding with the grid below, and give it `file:line` references.

**Impact:** **I3**, a wrong result a user stores or acts on (an illegal move accepted, a legal one refused, a wrong hash), a panic on input, or a licence breach. **I2**, a wrong result in a rare case, a severe slowdown, or a broken invariant behind the API. **I1**, cosmetic, or a maintenance burden.

**Reachability:** **R3**, ordinary use. **R2**, unusual but valid input, or hostile input. **R1**, needs a misuse of the API its documentation forbids.

| | R3 | R2 | R1 |
|---|---|---|---|
| **I3** | 🔴 Critical | 🟠 High | 🟠 High |
| **I2** | 🟠 High | 🟡 Medium | 🟡 Medium |
| **I1** | ⚪ Low | ⚪ Low | ⚪ Low |

A finding the tool already measured (a long function, a rule check, a missing path) is not repeated: the report has it.

## 3. Append the review

Append one section to `audit/<date>-audit.md`, after everything the tool wrote:

```markdown
## Review (not scored)

Read by the agent and the `chess-rules-reviewer` and `input-reviewer` agents on <date>. These findings do not change the score above.

### 🟠 <title> `[I2×R3 → High]`

`file:line` — what is wrong, what a user would see, a one-line fix.
```

Order the findings by severity. If the review finds nothing, write "No findings." under the heading.

## Output

- Print one line: the report's path, the score the tool printed, and the review's counts by severity.
- Do not commit, and do not modify any file other than the report: the audit is read-only on the codebase.
