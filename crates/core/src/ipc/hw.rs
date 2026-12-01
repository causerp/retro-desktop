//! Hardware-render IPC handle. Wire format only — not the
//! import/export primitive. The worker produces a texture and sends
//! `(worker_pid, fd)` over a pipe; the parent re-opens via
//! `/proc/<pid>/fd/<n>` (pipes carry bytes, not fds; the worker must
//! keep its own fd open until the parent imports). No `wgpu`
//! dependency here — the actual import/export lives in
//! `crates/core/src/hw`. Wire format is `bincode-next`;
//! workers/parents run the same binary, so do not cross-version it.

use bincode_next::{Decode, Encode};

/// Opaque OS-level handle to a shareable texture. Variants match the
/// OS primitive, not the graphics API. Wire format is `bincode-next`;
/// workers/parents run the same binary — do not cross-version.
///
/// `generation` identifies the allocation, not just the fd: the
/// kernel reuses fd numbers after close, so a parent-side dedup that
/// compares only `fd` would treat a re-export after a resize as
/// "unchanged" and sample stale memory. Every fresh export gets a
/// strictly larger `generation`, so the parent re-imports whenever
/// the underlying buffer changes.
#[derive(Debug, Clone, Encode, Decode, PartialEq, Eq)]
pub enum HwHandle {
    /// Linux DMA-BUF. Parent re-opens via `/proc/<worker_pid>/fd/<fd>`
    /// (pipes do not carry fds). `drm_modifier`/`stride`/`offset` come
    /// from the same export call that produced the fd.
    DmaBuf {
        worker_pid: u32,
        fd: i32,
        drm_modifier: u64,
        stride: u64,
        offset: u64,
        /// Monotonically increasing per worker; bumps on every fresh
        /// export (initial + after each resize). The parent compares
        /// this, not `fd`, to decide whether to re-import.
        generation: u64,
    },
    /// Windows NT shared handle (from `CreateSharedHandle`).
    NtHandle(u64),
    /// macOS `IOSurface` id (from `IOSurfaceGetID`).
    IoSurface(u32),
    /// No handle; parent skips import.
    None,
}

impl HwHandle {
    /// True if this handle carries no OS primitive. Callers use this
    /// to skip import. Kept as a method rather than a `match` at
    /// every call site so a future variant that also means "empty"
    /// can be added in one place.
    pub fn is_empty(&self) -> bool {
        matches!(self, HwHandle::None)
    }
}
