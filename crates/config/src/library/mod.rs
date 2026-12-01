//! RDB database loading, folder scanner, and archive handling. RDBs
//! found under `<base>/library/databases/`, `<exe_dir>/databases/`,
//! `<cwd>/assets/databases/` (first-found wins). Archive introspection
//! per §2.4.

pub mod archive;
pub mod db;
pub mod entry;
pub mod mapping;
pub mod rdb;
pub mod scanner;

pub use archive::{
    cleanup_temp_rom, display_name, extract_members_to_temp_dir, read_rom_bytes,
    write_bytes_to_temp, Archive, ArchiveKind,
};
pub use db::{ConsoleDb, LibraryDb};
pub use entry::GameEntry;
pub use mapping::console_for_rdb_filename;
pub use rdb::{parse_rdb, Rdb, RdbEntry, RdbError};
pub use scanner::{scan_console, spawn_scan, spawn_source_scan, ScanEntry, ScanProgress};
