//! Shared-memory video transport. Seqlock: odd `seq` while writing,
//! even when stable. Reader copies the frame between the two `seq`
//! reads, so a torn write is detected and the frame is skipped
//! (§11.58).

use std::io;
use std::path::Path;
use std::sync::atomic::{compiler_fence, AtomicU32, Ordering};

#[repr(C)]
pub struct VideoHeader {
    pub seq: AtomicU32,
    pub width: u32,
    pub height: u32,
    pub format: u32,
}

pub const HEADER_SIZE: usize = std::mem::size_of::<VideoHeader>();
pub const MAX_PIXELS: usize = 8 * 1024 * 1024;
pub const SHM_SIZE: usize = HEADER_SIZE + MAX_PIXELS * 4;

pub struct FrameWriter {
    shm: memmap2::MmapMut,
    oversized_warned: bool,
}

impl FrameWriter {
    pub fn create(path: &Path) -> io::Result<Self> {
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(path)?;
        file.set_len(SHM_SIZE as u64)?;

        // SAFETY: File is just created with length SHM_SIZE. We are the
        // exclusive writer.
        let shm = unsafe { memmap2::MmapMut::map_mut(&file)? };
        Ok(Self {
            shm,
            oversized_warned: false,
        })
    }

    pub fn write(&mut self, w: usize, h: usize, rgba: &[u8]) {
        if w == 0 || h == 0 {
            return;
        }
        let Some(pixel_count) = w.checked_mul(h) else {
            return;
        };
        if pixel_count > MAX_PIXELS {
            if !self.oversized_warned {
                eprintln!(
                    "[retro-ipc] frame {}x{} ({} pixels) exceeds shared-memory limit ({} pixels); frame dropped",
                    w, h, pixel_count, MAX_PIXELS
                );
                self.oversized_warned = true;
            }
            return;
        }
        let byte_count = pixel_count * 4;
        if byte_count != rgba.len() {
            return;
        }

        // SAFETY: Bounds verified above. We are the only writer.
        // Seqlock: odd seq -> fence -> data -> fence -> even seq.
        unsafe {
            let header = &mut *(self.shm.as_mut_ptr() as *mut VideoHeader);
            let cur = header.seq.load(Ordering::Relaxed);
            header.seq.store(cur.wrapping_add(1), Ordering::Release);
            compiler_fence(Ordering::SeqCst);
            header.width = w as u32;
            header.height = h as u32;
            header.format = 0;
            std::ptr::copy_nonoverlapping(
                rgba.as_ptr(),
                self.shm.as_mut_ptr().add(HEADER_SIZE),
                rgba.len(),
            );
            compiler_fence(Ordering::SeqCst);
            header.seq.store(cur.wrapping_add(2), Ordering::Release);
        }
    }
}

pub struct FrameReader {
    shm: memmap2::Mmap,
    last_seq: AtomicU32,
}

impl FrameReader {
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = std::fs::OpenOptions::new().read(true).open(path)?;

        // SAFETY: Read-only mapping; concurrent writes coordinated via
        // the seqlock.
        let shm = unsafe { memmap2::Mmap::map(&file)? };
        Ok(Self {
            shm,
            last_seq: AtomicU32::new(0),
        })
    }

    pub fn read_into(&self, buf: &mut Vec<u8>) -> Option<(usize, usize)> {
        // SAFETY: Bounds checked; Acquire pairs with writer Release.
        unsafe {
            let header = &*(self.shm.as_ptr() as *const VideoHeader);
            let seq1 = header.seq.load(Ordering::Acquire);
            if seq1 == 0 || seq1 & 1 == 1 {
                return None;
            }
            if seq1 == self.last_seq.load(Ordering::Relaxed) {
                return None;
            }
            compiler_fence(Ordering::SeqCst);
            let w = header.width as usize;
            let h = header.height as usize;
            if w == 0 || h == 0 {
                return None;
            }
            let pixel_count = w.checked_mul(h)?;
            if pixel_count > MAX_PIXELS {
                return None;
            }
            let byte_count = pixel_count * 4;
            buf.clear();
            let src = std::slice::from_raw_parts(self.shm.as_ptr().add(HEADER_SIZE), byte_count);
            buf.extend_from_slice(src);
            compiler_fence(Ordering::SeqCst);
            let seq2 = header.seq.load(Ordering::Acquire);
            if seq1 != seq2 {
                return None;
            }
            self.last_seq.store(seq1, Ordering::Relaxed);
            Some((w, h))
        }
    }
}
