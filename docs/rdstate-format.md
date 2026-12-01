# RDST v1 save-state format

Status: version 1. Extension: `.rdstate`. Magic: `RDST`.

This document is standalone: an emulator, frontend, or tool can implement
it without reading this project's source.

RDST is a container around one libretro save-state blob plus the core
identity and an optional screenshot. It is not a compression format.

There is no legacy reader. A tool MUST NOT accept an older zstd-only
save blob as an RDST file.

## 1. Files

A save is two files in the per-game state directory:

- State file: `<stem>.<timestamp>.rdstate`
- Index file: `<stem>.rdindex.json`

`<stem>` is a filesystem-safe game name (for example `Sonic & Knuckles
(World)`). `<timestamp>` is 15 ASCII digits, UTC:

```
YYMMDDhhmmssmmm
```

The index is optional for a reader that only opens a known state file,
but it is the list source for the UI. A writer SHOULD keep it.

## 2. Byte order and limits

All integers are little-endian.

| Limit | Value |
|---|---|
| Core name, UTF-8 bytes | 255 |
| Core version, UTF-8 bytes | 255 |
| Screenshot PNG bytes | 8388608 (8 MiB) |
| State payload bytes in the container | 134217728 (128 MiB) |
| Decompressed state bytes accepted by a reader | 67108864 (64 MiB) |
| Saves per index | 1000 |
| Groups per index | 100 |
| File field length | 260 |
| Name / id length | 100 |

The 64 MiB decompressed cap is the reference frontend's defensive cap on
`retro_serialize_size()`.

## 3. State file header

The header is exactly 20 bytes.

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | Magic, ASCII `RDST` |
| 4 | 2 | Format version, `1` |
| 6 | 1 | Flags |
| 7 | 1 | Reserved, `0` |
| 8 | 2 | Core name length `N` |
| 10 | 2 | Core version length `V` |
| 12 | 4 | Screenshot length `S` |
| 16 | 4 | State payload length `P` |
| 20 | `N` | Core name, UTF-8, no NUL |
| `20+N` | `V` | Core version, UTF-8, no NUL |
| `20+N+V` | `S` | Screenshot PNG, optional |
| `20+N+V+S` | `P` | State payload |

Total file size MUST be exactly `20 + N + V + S + P`. Readers MUST reject
trailing bytes, truncation, and size mismatches.

### 3.1 Flags

| Bit | Name | Meaning |
|---|---|---|
| 0 | COMPRESSED | State payload is a zstd frame |
| 1 | SCREENSHOT | Screenshot is present |
| 2-7 | Reserved | Writers set 0; readers ignore |

`SCREENSHOT` set and `S == 0` is invalid. `SCREENSHOT` clear and `S > 0`
is invalid.

### 3.2 Reserved byte

Writers set byte 7 to 0. Readers ignore it.

### 3.3 Strings

Core name and version are UTF-8. They come from libretro
`retro_get_system_info`:

- `library_name`
- `library_version`

A writer truncates at 255 bytes only on a UTF-8 character boundary.
Readers MUST treat invalid UTF-8 as a format error.

## 4. Screenshot

The screenshot is one complete PNG file. It is optional.

Writer rules:

- Capture from the rendered frame that produced the save.
- If the frame height is greater than 480, resize to height 480,
  preserving aspect ratio.
- Do not upscale.
- Encode as PNG. RGBA8 is the reference encoder's format.
- Absent screenshot: `S = 0`, `SCREENSHOT` clear.

The reader MUST verify the PNG signature before handing the bytes to an
image decoder. Decoders SHOULD enforce their own pixel/memory limits; a
PNG with a huge declared size is hostile input.

## 5. State payload and compression

`P` bytes follow the screenshot.

- `COMPRESSED` set: the payload is a standard zstd frame. Decompress it.
- `COMPRESSED` clear: the payload is the exact bytes passed to
  `retro_unserialize`.

The reference writer uses zstd when the core does not already compress
its own save-state output. When the core does compress its own output,
the writer stores it raw and clears `COMPRESSED`. This flag describes the
container payload, not the core's internal choice.

Readers SHOULD cap the decompressed size at 64 MiB (the reference limit)
before passing the result to a core.

## 6. Core identity and compatibility

The header stores the core library name and version. They are
informational. They MUST NOT gate loading.

| Situation | Required behavior |
|---|---|
| Same name, same version | Load. |
| Same name, different version | Load. Log a warning at most. |
| Different name | Load. Show a visible warning / confirmation. |

The reference OSD shows a banner and asks for confirmation when the name
differs, but still allows the load. No emulator-version check is
performed.

## 7. Index JSON

Path: `<stem>.rdindex.json`. UTF-8 JSON.

```json
{
  "version": 1,
  "groups": [
    {
      "id": "general",
      "name": "General",
      "saves": [
        {
          "file": "Sonic & Knuckles (World).261126143212682.rdstate",
          "timestamp": "2026-11-26T14:32:12.682Z",
          "name": "before boss",
          "pinned": false
        }
      ]
    }
  ]
}
```

Rules:

- `version` is `1`.
- `groups[].id`, `groups[].name`, `saves[].file`, `saves[].timestamp`
  are required.
- `saves[].name`, `saves[].pinned` are optional; defaults are `""`,
  `false`.
- `saves[].file` is a basename ending in `.rdstate`. It MUST NOT contain
  `/`, `\`, `.` or `..`.
- The `general` group is the default rotation group.
- New saves are inserted at the front of `general`.
- Group order in the JSON array is meaningful. UIs SHOULD render groups
  in that order and use each group's `name` verbatim.
- A pinned save is never removed by rotation.
- Writers SHOULD write the index atomically (temp file + rename).

The index is not embedded in the state file. Tools that only inspect a
state file do not need the index.

## 8. Writing a save

1. Capture the current frame. Downscale it to at most 480p height and
   encode PNG if a screenshot is wanted.
2. Read the core library name and version from `retro_get_system_info`.
3. Call `retro_serialize_size`. Retry if it returns 0; fail after a
   bounded number of attempts.
4. Call `retro_serialize` into a buffer of that size.
5. Compress with zstd unless the core already compresses its own output.
6. Encode the header, strings, optional PNG, and payload.
7. Write the state file atomically.
8. Insert the entry at the front of `general` in the index, apply
   rotation, and write the index atomically.

The reference writer names the file
`<stem>.<YYMMDDhhmmssmmm>.rdstate`.

## 9. Reading a save

1. Read and validate the 20-byte header.
2. Validate magic, version, flags, lengths, and exact file size.
3. Read core name/version and optional PNG.
4. Compare core identity as described in section 6.
5. Read the payload; decompress if `COMPRESSED` is set; enforce the
   64 MiB cap.
6. Pass the state bytes to `retro_unserialize`.

Never reject a save only because the core version changed.

## 10. Security

- Treat state files, index files, PNGs, and zstd frames as untrusted.
- Reject path separators and `..` in `saves[].file`.
- Enforce the size limits before allocating.
- Cap decompressed state and decoded image sizes.
- Do not follow symlinks when writing.
- Do not execute anything from the metadata.

## 11. Versioning

- `FORMAT_VERSION` is 1 in the header and `version` is 1 in the index.
- A layout change that old readers cannot parse MUST bump the header
  version and be documented here.
- Readers MUST reject unknown header versions with a clear error.
- Readers MUST NOT fall back to older save formats.

## 12. Reference implementation

- Format: `crates/core/src/worker/save_format.rs`
- Index: `crates/core/src/worker/save_index.rs`
- Save/load/list orchestration: `crates/core/src/worker/save_state.rs`
- Screenshot capture: `crates/core/src/video.rs`,
  `crates/core/src/callbacks/mod.rs`

## Appendix: example header

A state with core name `FakeCore` (8 bytes), version `1.0` (3 bytes), no
screenshot, and a 32-byte compressed payload:

```
00  52 44 53 54   RDST
04  01 00         version 1
06  01            COMPRESSED
07  00            reserved
08  08 00         core name length 8
10  03 00         core version length 3
12  00 00 00 00   screenshot length 0
16  20 00 00 00   state length 32
20  FakeCore
28  1.0
2B  <32-byte zstd frame>
```
