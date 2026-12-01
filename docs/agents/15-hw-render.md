# 15. Hardware rendering: design note

Tier 4. Read §3 first: two-process model is not negotiable.

## 15.0 Status

- Phase 0: **done**. Cross-process DMA-BUF (`RETRO_HW_TEST_PATTERN=1`).
- Phase 2a: **done**. Vulkan negotiation + `create_device`.
- Phase 2b: **done**. CPU readback (`HwDevice::readback_hw_image`).
- Backends live: Vulkan (Linux / Windows / macOS), OpenGL Core (all
  three), D3D11 (Windows).
- Phase 2c (zero-copy): impossible without core cooperation. §11.66.
- Phase 5 (writable core options): frontend side shipped (§9 Done).
  Backend verification pending.
- Phase 6 (shader scalers): parent-side, not started.

## 15.1 What exists / what does not

Exists:
- `bindings_hw.rs`, `callbacks_hw.rs`.
- `hw/renderer.rs` (`Renderer` enum, `finish_setup`).
- `hw/vulkan/`, `hw/opengl/`, `hw/d3d11/`.
- `hw/device/` (`HwDevice`, `create_hw_device`, readback).
- `hw/export.rs`, `hw/import.rs` (DMA-BUF).
- `WorkerMsg::{HwReady, HwFrame, HwClosed}`.
- `FrameTex::Hw` in `gpu_texture.rs`.

Does not exist:
- Zero-copy texture import/export across the process boundary.
- Negotiation-interface ownership of the core's swapchain.
- Shader scalers.
- D3D12 backend.
- macOS HW via MoltenVK.

## 15.2 Constraint

§3 forbids loading a core in the parent. Parent owns the eframe/wgpu
`RenderState`. Question: how does a worker texture reach the parent's
`wgpu::Device`?

## 15.3 Candidates

**A. Worker owns GPU, exports, parent imports.** Preserves §3. Export
/ import primitive per backend/OS. **Chosen.**

**B. Worker owns a separate OS window.** Breaks `last_central_rect`,
`last_game_rect`, mouse warp, OSD geometry. Rejected.

**C. Parent owns GPU, exports to worker.** Couples worker startup to
parent GPU; core backend must match. Rejected.

## 15.4 Per-backend mapping

Parent's eframe device is fixed per platform by wgpu defaults.

| Platform | eframe backend | Accepted core backends | OS primitive |
|---|---|---|---|
| Linux | Vulkan | Vulkan, OpenGL Core | DMA-BUF fd |
| Windows | D3D12 | Vulkan, OpenGL Core, D3D11 | NT shared handle |
| macOS | Metal | Vulkan (MoltenVK), OpenGL Core (CGL ≤4.1) | IOSurface |

**OS primitive column is the future zero-copy primitive.** Today:
- DMA-BUF (Linux) exists for Phase 0 test pattern only; real HW
  cores go through CPU readback (§11.66).
- OpenGL Core everywhere: `glReadPixels` readback, same SHM path.
- D3D11: staging texture readback, same SHM path.
- Windows / macOS zero-copy: not started.

Deferred:
- D3D12 backend (Phase 3).
- MoltenVK HW (after Phase 3).

Refusal path is per-backend: `set_hw_render` returns `false`, core
falls back to software. Logs context type + version.

## 15.5 Module split

Workspace sets `unsafe_code = "deny"`; `crates/core` overrides it to
`allow`. Unsafe import/export lives in `crates/core`. `crates/ui-egui`
calls the safe re-export `retro_frontend::import_dmabuf_texture`.

Churn:

| Path | Churn |
|---|---|
| `bindings.rs` (core ABI) | **frozen** |
| `bindings_hw.rs` | stable |
| `callbacks/` (non-HW) | **frozen** |
| `callbacks_hw.rs` | stable |
| `hw/renderer.rs` | **churns** (one variant per backend) |
| `hw/device/` | churns |
| `hw/{export,import}.rs` | **churns** |
| `hw/{vulkan,opengl,d3d11}/` | churn until done, then stable |
| `hw/sw.rs` | frozen |
| `hw/mod.rs` | stable (one re-export per backend) |
| `worker/mod.rs` | stable |
| `ipc/src/hw.rs` | stable |
| `crates/ui-egui/src/gameplay/gpu_texture.rs` | stable |

Adding a backend: one new `hw/<backend>/` directory, one `Renderer`
variant, one `cb.context_type` arm in `callbacks_hw::set_hw_render`,
one `hw/mod.rs` line. Do not touch `bindings.rs`, `callbacks/`,
`worker/core_loop.rs`, `video_callback`.

### Renderer enum

```rust
pub(crate) enum Renderer {
    Sw(SwRenderer),
    #[cfg(any(target_os = "linux", windows, target_os = "macos"))]
    Vulkan(Box<VulkanRenderer>),
    #[cfg(any(target_os = "linux", windows, target_os = "macos"))]
    Opengl(Box<GlRenderer>),
    #[cfg(windows)]
    D3d11(Box<D3d11Renderer>),
}
```

`video_callback` dispatches `FrameSource` -> `Renderer::present` with
no `#[cfg]`. Adding a backend does not touch it.

### Why enum, not trait

Closed set (SW, Vulkan, OpenGL, D3D11, D3D12). Backends are
`#[cfg]`-gated per platform; `unsafe` concentrates per backend file.
An enum lets the type shape vary per platform with no `#[cfg]` at the
call site.

### Locking

- `set_hw_render` - release renderer lock before `create_hw_device`.
- `finish_setup` - release before `create_device` and before
  `context_reset` (both re-enter via shims).
- `video_callback` - hold renderer lock across `present` only.
- Never hold renderer lock across a call into the core.

## 15.6 Phases

| Phase | Status | Notes |
|---|---|---|
| 0 | **done** | Cross-process DMA-BUF, test pattern |
| 1 | done | `GET_PREFERRED_HW_RENDER` per platform |
| 2 | **done** | Vulkan accept, worker-owned, readback |
| 2c | partial | Poll fix done. Async readback reverted (§11.67). Zero-copy pending negotiation-interface ownership. |
| 3 | pending | D3D12 backend on Windows. D3D11 already shipped. |
| 4 | pending | Broader `SET_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE` (Vulkan `create_device` already shipped) |
| 5 | frontend **done**, backend verification pending | Writable core options (§9 Done) |
| 6 | pending | Parent-side shader scalers |

### Phase 2c - split result

Two concerns bundled:

**Poll fix - shipped.** Worker sends `WorkerMsg::FrameReady` after
`FrameWriter::write`. Parent wakes on it with 50 ms fallback. Pickup
latency from ~2 ms to ~50 µs. Worker's SHM writer waits on
`video_frame_cv` (no CPU burn when idle).

**Async readback - reverted.** Readback thread submitted to core's
`VkQueue`, violating Vulkan external synchronization. Symptom:
`mmap failed: VK_ERROR_MAP_FAILED` from ANV, then hang. §11.67.

**What ships:** synchronous readback on the core thread. Parent
pickup ~50 µs. Net: PSX at native resolution playable everywhere.
4x internal on integrated GPUs may drop frames (readback cost
scales with output). This is the "slow path" §11.66 warns about.

**Replacement path (not started):** negotiation-interface ownership.
Frontend creates swapchain images (external-memory export), core
renders into them, frontend exports zero-copy. 2-3 weeks.

### Phase 6 - shader scalers

Parent-side. Lives in `crates/ui-egui/src/gameplay/shader/`. Takes the
`wgpu::Texture` from `FrameTex::Wgpu` (SW) or `FrameTex::Hw` (HW).
Both are `wgpu::Texture` by that point; shader does not know which.

Structure: `wgpu::RenderPipeline`, N passes, output registered via
`register_native_texture`. `ui.image(TextureId)`. No `CallbackFn`
needed for post-process scalers (§5.9).

## 15.7 IPC

```rust
pub enum WorkerMsg {
    // ...
    HwReady  { handle: HwHandle, size: [u32; 2], format: u32 },
    HwFrame  { handle: HwHandle, size: [u32; 2] },
    HwClosed,
}
```

`HwHandle` is `Encode + Decode`. No `ParentMsg` additions. No
acknowledgement round trip. `HwFrame` carries a fresh `HwHandle` per
frame (§11.71).

## 15.8 Config

Two fields on `VideoSettings`:
- `hw_render`: `"auto" | "disabled" | "vulkan" | "d3d12" | "d3d11"`.
  `"auto"` = platform default. `"disabled"` = SW path only (§11.73).
- `hw_fallback_to_software`: bool. `true` = SW fallback on
  unavailable backend. `false` = fail to load.

No per-core overrides. A broken HW path on a platform is a
compatibility entry, not a `hw_render` override.

## 15.9 Landmines

§11.62 through §11.74.

## 15.10 Verification

| Phase | Unit | Integration | Smoke (§10.2) |
|---|---|---|---|
| 0 | IPC round-trip | worker -> parent handle | `RETRO_HW_TEST_PATTERN=1` fills viewport |
| 2 | Vulkan round-trip | `mednafen_psx_hw` on Linux renders HW | pacing matches SW, `"disabled"` reverts |
| 3 | D3D12 round-trip | `swanstation` on Windows renders HW | same as Phase 2 on Windows |
| 4 | negotiation round-trip | one core that requires it | same as Phase 2, different core |
| 5 | `SetCoreOptions` reaches core | `resolution` change visible | PSX at 4x renders at 4x |
| 6 | shader pipeline | none | xBR visibly smooths |

## 15.11 What this does not do

- N64 / PS2 / GC/Wii / PSP cores whose backends we do not support.
- SW cores: SHM path unchanged.
- Internal resolution upscaling: Phase 5 exposes the option; the core
  implements it.
- Shader scalers: Phase 6.
- macOS HW: MoltenVK after Phase 3.
- Audio: `WorkerAudio` unchanged.
