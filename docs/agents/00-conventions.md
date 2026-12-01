# 0. Conventions for this doc

`AGENTS.md` at the workspace root is the entry point: §0 chat conventions,
§1 TOC. Rules live under `docs/agents/`.

## Style

Terse. Land the rule in one line; the "why" lives in §11 or in code.

- Bullets / tables over prose. A colon introducing a list = a bulleted list.
- Imperative: "DO X". "DON'T Y". "`foo()` must Z".
- One rule per line. No chained "X because Y, and also Z".
- Cross-ref §N instead of restating. One rule, one home.
- Cut hedges: "note that", "it is important", "very", "quite".
- Prose only for: numbered procedures, multi-line invariants, section openings.
- Delete a line when deleting it costs a reader nothing.

### Numbers

Do not repeat constants that live in code.

- Rule in docs, value in code. "10% steps, clamped" yes; `ZOOM_MIN=0.8` no.
- "Contrast-checked" / "WCAG AA" yes; "≥4.5:1" no.
- Keep numbers only when part of a user-facing promise ("presets stop at 300%").
- If a reader needs the exact value they read the code.

## Editing rules

- **Preserve section numbers.** Code comments cite `AGENTS.md §5.4`.
  Renumbering breaks every reference. Split a section -> keep the `§N`
  heading, add sub-numbers (`§5.4.1`).
- **One topic per file.** Split past ~200 lines. Do not split one coherent
  topic just to hit a count.
- **No duplication.** One home per rule; others cross-ref.
- **Root stays thin.** `AGENTS.md` is a TOC. Rules belong in a section file.
- **Update the TOC** when adding or renaming a section file.
- **New sections get new numbers.** `§14`, `§15`, ... Never reuse.
