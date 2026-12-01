//! In-memory rewind buffer. Stores zstd-compressed `retro_serialize`
//! snapshots. Pacing is set by `set_granularity`; eviction fires when
//! either `limit_bytes` or `limit_entries` is exceeded.

use std::collections::VecDeque;

pub struct CompressedState {
    pub data: Vec<u8>,
    pub size: usize,
}

pub struct RewindBuffer {
    entries: VecDeque<CompressedState>,
    total_bytes: usize,
    limit_bytes: usize,
    limit_entries: usize,
    granularity: u32,
    capture_counter: u32,
}

impl RewindBuffer {
    pub fn new(limit_bytes: usize, limit_entries: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            total_bytes: 0,
            limit_bytes,
            limit_entries,
            granularity: 1,
            capture_counter: 0,
        }
    }

    pub fn set_granularity(&mut self, g: u32) {
        self.granularity = g.max(1);
        self.capture_counter = 0;
    }

    pub fn granularity(&self) -> u32 {
        self.granularity
    }

    pub fn max_entries(&self) -> usize {
        self.limit_entries
    }

    pub fn set_max_entries(&mut self, n: usize) {
        self.limit_entries = n;
        while self.entries.len() > self.limit_entries {
            if let Some(old) = self.entries.pop_front() {
                self.total_bytes -= old.data.len();
            } else {
                break;
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn due(&mut self) -> bool {
        self.capture_counter = self.capture_counter.wrapping_add(1);
        if self.capture_counter >= self.granularity {
            self.capture_counter = 0;
            true
        } else {
            false
        }
    }

    pub fn push_compressed(&mut self, compressed: Vec<u8>, size: usize) {
        let bytes = compressed.len();
        self.entries.push_back(CompressedState {
            data: compressed,
            size,
        });
        self.total_bytes += bytes;
        while self.total_bytes > self.limit_bytes || self.entries.len() > self.limit_entries {
            if let Some(old) = self.entries.pop_front() {
                self.total_bytes -= old.data.len();
            } else {
                break;
            }
        }
    }

    pub fn pop_decompressed(&mut self) -> Option<Vec<u8>> {
        let entry = self.entries.pop_back()?;
        self.total_bytes -= entry.data.len();
        decompress_state(&entry.data, entry.size)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.total_bytes = 0;
        self.capture_counter = 0;
    }
}

pub fn compress_state(bytes: &[u8]) -> Option<Vec<u8>> {
    zstd::bulk::compress(bytes, 1).ok()
}

pub fn decompress_state(data: &[u8], size: usize) -> Option<Vec<u8>> {
    zstd::bulk::decompress(data, size).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_compress() {
        let data = vec![42u8; 1000];
        let c = compress_state(&data).expect("compress");
        let d = decompress_state(&c, data.len()).expect("decompress");
        assert_eq!(d, data);
    }

    #[test]
    fn eviction_caps_entries() {
        let mut buf = RewindBuffer::new(usize::MAX, 5);
        for i in 0..20u8 {
            let data = vec![i; 10];
            let c = compress_state(&data).unwrap();
            buf.push_compressed(c, data.len());
        }
        assert_eq!(buf.len(), 5);
    }

    #[test]
    fn eviction_caps_bytes() {
        let mut buf = RewindBuffer::new(50, usize::MAX);
        for i in 0..100u8 {
            let data = vec![i; 10];
            let c = compress_state(&data).unwrap();
            buf.push_compressed(c, data.len());
        }
        assert!(buf.total_bytes <= 50);
        assert!(buf.len() < 100);
    }

    #[test]
    fn due_pacing() {
        let mut buf = RewindBuffer::new(1000, 1000);
        buf.set_granularity(3);
        assert!(!buf.due());
        assert!(!buf.due());
        assert!(buf.due());
        assert!(!buf.due());
        assert!(!buf.due());
        assert!(buf.due());
    }

    #[test]
    fn pop_lifo_order() {
        let mut buf = RewindBuffer::new(10_000, 10_000);
        let a = vec![1u8; 100];
        let b = vec![2u8; 100];
        buf.push_compressed(compress_state(&a).unwrap(), a.len());
        buf.push_compressed(compress_state(&b).unwrap(), b.len());
        assert_eq!(buf.pop_decompressed().unwrap(), b);
        assert_eq!(buf.pop_decompressed().unwrap(), a);
        assert!(buf.pop_decompressed().is_none());
    }

    #[test]
    fn empty_pop_returns_none() {
        let mut buf = RewindBuffer::new(1000, 100);
        assert!(buf.pop_decompressed().is_none());
    }

    #[test]
    fn clear_empties() {
        let mut buf = RewindBuffer::new(1000, 100);
        let data = vec![0u8; 100];
        buf.push_compressed(compress_state(&data).unwrap(), data.len());
        assert!(!buf.is_empty());
        buf.clear();
        assert!(buf.is_empty());
        assert_eq!(buf.total_bytes, 0);
    }

    #[test]
    fn set_max_entries_evicts_immediately() {
        let mut buf = RewindBuffer::new(usize::MAX, 10);
        for i in 0..8u8 {
            let data = vec![i; 10];
            buf.push_compressed(compress_state(&data).unwrap(), data.len());
        }
        assert_eq!(buf.len(), 8);
        buf.set_max_entries(3);
        assert_eq!(buf.len(), 3);
        assert_eq!(buf.max_entries(), 3);
    }
}
