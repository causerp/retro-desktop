# 3. The one architectural invariant

**One worker process per tab.**

Worker owns:
- One libretro core in its address space.
- cpal audio device + stream.
- mmap'd video SHM.
- `retro_run` thread.
- `ParentMsg` (stdin), `WorkerMsg` (stdout). Worker host lives in
  `crates/core/src/worker/`.

Parent:
- Runs the eframe loop. Never loads a core.
- Owns `SessionRegistry` (`HashMap<u64, Arc<SessionHandle>>`).
- Never touches `std::process::Child` from UI code. Commands go through
  `SessionApi` -> `SessionCmd` -> dispatcher.
- Reads worker stderr / stdout / SHM from four per-session threads
  (stderr reader, monitor, forwarder, video poller).

**Consequence:** a crashing / hanging core takes down one tab. Monitor
sees `try_wait() -> Some(status)`, sets `SharedState.crashed`. UI
raises the crash modal. This is what makes browser-like tabs safe.
**Never move core execution into the parent.**

**Consequence:** one `SHARED_STATE: OnceLock<Arc<SharedState>>` per
process, set once in `LibretroCore::init_callbacks`. **Never load a
second core in the same process.** If you need to, you want a new
worker.
