# 7. Comment & doc-comment conventions

| Sigil | Where | Purpose |
|-------|-------|---------|
| `//!` | top of `lib.rs` / `main.rs` / `mod.rs` | What this module is, what it is not, one invariant |
| `///` | public items | Contract a caller can rely on. One-sentence summary first. |
| `//` | inline | **Why**, not what. Workarounds, non-obvious constraints, coupling. |
| `// SAFETY:` | above every `unsafe` block | The invariant that makes it sound. Mandatory. |

## Forbidden

Delete on sight. Each costs a future reader time to skip.

- **Restating the code.** `// increment counter` above `counter += 1`.
- **Narrating the change.** `// changed X to fix Y`. Commit-message material.
- **Duplicating the doc-comment.** A `//` line that repeats what `///` above the item says.
- **Repeating a rule defined elsewhere.** If `foo()`'s doc explains a parameter, do not justify the argument at every call site. One home; §-reference the rest.
- **TODOs without a condition or owner.** Specify what unblocks it or do not leave it.
- **Speculative "maybe" comments.** Either the concern is real (state it as a constraint) or it is not (delete it).
- **Diff narration.** `// Only change: ...` belongs in a PR description, not the file.

If removing a comment costs a future reader nothing, delete it. If the code already says *what*, the comment must say *why* or be gone.

## Style

- Summary in third person singular ("Returns ...").
- Headings: `# Safety`, `# Panics`, `# Errors`, `# Examples`.
- `# Safety` mandatory on every `pub unsafe fn`.
- Doctests where they buy something.
- `missing_docs` off at workspace.

Chat-side file-printing rules are in `AGENTS.md` §0.
