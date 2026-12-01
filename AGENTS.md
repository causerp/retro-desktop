# AGENTS.md

> Entry for AI agents and new contributors. Read this first, then the
> `docs/agents/` section files you need.
>
> If this doc conflicts with the code, the code is right — update the doc
> in the same PR.

---

## 0. Chat conventions

How to talk to the user in chat, not about the codebase.

### 0.1 Wrap file contents in four backticks

Printing file contents -> wrap in **four** backticks, not three.

Reason: markdown files contain triple-backtick fences. A triple-backtick
wrapper closes at the first inner fence. Four keep the outer fence open.

Do not add a language hint after the opening four backticks; some clients
mis-parse ` ```` ` + hint as ` ``` ` + text.

### 0.2 Never paste very large blocks; chunk and checkpoint

- Multiple small files in one message OK. Cumulative past ~500 lines ->
  one file only.
- Single file > ~900 lines -> split across messages at a natural boundary
  (`##` heading, `fn` definition, blank line between top-level items).
- **End every message that is not the final one with a short question**
  (`Continue?`, `Next batch?`) and wait.

### 0.3 ASCII-only output

Plain ASCII in chat and in every file you write.

| Use   | Do not use                              |
|-------|-----------------------------------------|
| `-`   | en dash, em dash, minus-sign glyphs     |
| `"`   | curly double quotes                     |
| `'`   | curly apostrophe                        |
| `...` | horizontal ellipsis                     |
| `x`   | multiplication sign                     |
| `->`  | right arrow                             |

**Exception: UI button glyphs.** A glyph standing in for a picture is UI
iconography, not prose. Exempt. Examples in tree: `\u{2630}`,
`\u{25b6}`, `\u{23f8}`, `\u{1f4c2}`, `\u{25c0}`. Rule applies to prose:
comments, doc-comments, log messages, user-facing strings, markdown.

### 0.4 Label every printed file

Before each four-backtick block, print the full path.

`**New file: `path/to/file.ext`**` or
`**Existing file: `path/to/file.ext` (replaces current content)**`.

Say what changed if replacing.

### 0.5 Doc edits are terse

When editing `docs/agents/*`, follow the Style section of
`docs/agents/00-conventions.md`: bullets and tables over prose, one rule
per line, cross-refs instead of restating, no hedges, no numbers that
live in code. The docs are deliberately short — do not expand them back
into prose.

---

## 1. Where the content lives

`AGENTS.md` is the entry point and TOC. The `§N` numbers used in code
comments and this table refer to the files below.

| Section | File |
|---------|------|
| §1  What this project is                | `docs/agents/01-overview.md` |
| §2  Workspace map                       | `docs/agents/02-workspace.md` |
| §3  The one architectural invariant     | `docs/agents/03-invariant.md` |
| §4  State ownership map                 | `docs/agents/04-state.md` |
| §5  UI look and feel                    | `docs/agents/05-ui.md` |
| §6  Hard do's and don'ts                | `docs/agents/06-dos-donts.md` |
| §7  Comment & doc-comment conventions   | `docs/agents/07-comments.md` |
| §8  Where to add things                 | `docs/agents/08-where-to-add.md` |
| §9  Roadmap                             | `docs/agents/09-roadmap.md` |
| §10 Definition of done                  | `docs/agents/10-done.md` |
| §11 Known landmines                     | `docs/agents/11-landmines.md` |
| §12 Build / verify commands             | `docs/agents/12-build.md` |
| §13 When this file is wrong             | `docs/agents/13-when-wrong.md` |
| §14 Where to edit X (cheat sheet)       | `docs/agents/14-how-to-extend.md` |
| §15 Hardware rendering (design note)    | `docs/agents/15-hw-render.md` |
| §16 Widget wrappers (design note)       | `docs/agents/16-widgets.md` |
| §17 Multi-frontend contract             | `docs/agents/17-multi-frontend.md` |

Doc-editing rules: `docs/agents/00-conventions.md`.

---

## 2. Quick orientation

- **What:** cross-platform libretro frontend. Desktop WIMP app. The
  egui adapter is `retro-ui-egui`; `retro-frontend` holds all logic so a
  second UI is a new crate, not a rewrite. §17. Loads third-party cores;
  does not emulate.
- **Two processes per tab:** parent (UI) + one worker per tab (one core). §3.
- **Never load two cores in one process.** §3.
- **Never block the UI thread.** §6.5.
- **Backend:** `crates/core` owns the libretro ABI, IPC, and worker host. §2.
- **Save-state format:** RDST v1, `.rdstate`; spec in `docs/rdstate-format.md`.
- **BIOS install:** Sega CD and FDS manifests; the normal library scan
  copies matched MD5 files to the system dir and logs. §2.2.1.
- **Console database:** `crates/config/consoles.dev.json` (debug) /
  `consoles.release.json` (release). Adding a console is a JSON edit +
  rebuild. §2.
- **Runtime core dispatch:** ROM whose console has a `preferred_core`
  different from the session's respawns the worker. `SessionView.core_path`
  is source of truth; `core_systems()` / `keyboard_passthrough()` derive
  from it. §8.
- **Keyboard passthrough:** `keyboard_passthrough: true` in the selected
  `cores.dev.json` / `cores.release.json` (DOSBox variants). Ctrl+Alt
  releases; focus loss releases; held keys flushed on release. §5.7.
- **Rebindable shortcuts:** `config.shortcuts.bindings` overrides;
  `shortcuts.rs::SHORTCUTS` holds defaults and gate membership. §5.4.
- **Multi-player:** each console declares `players` (1-4). P2-P4 share
  the base pad with P1, overrides only, ship with no keyboard defaults. §4.
- **Hardware rendering:** in progress. Phases 0, 2a, 2b done; Vulkan /
  OpenGL / D3D11 backends live. §15.
- **Verify before claiming done:** §10.
