use super::cache::{atomic_write_json, checkpoint_cache, CachedEntry, ConsoleCache};
use super::*;
use std::io::Write;

#[allow(clippy::cast_possible_wrap)]
fn build_rdb(entries: &[(u32, &str)]) -> Vec<u8> {
    let mut buf = Vec::new();
    buf.extend_from_slice(b"RARCHDB\0");
    buf.extend_from_slice(&[0u8; 8]);

    for (crc, name) in entries {
        let record = rmpv::Value::Map(vec![
            (
                rmpv::Value::from("crc"),
                rmpv::Value::Binary(crc.to_be_bytes().to_vec()),
            ),
            (rmpv::Value::from("name"), rmpv::Value::from(*name)),
        ]);
        rmpv::encode::write_value(&mut buf, &record).unwrap();
    }

    buf.push(0xc0);

    let metadata_offset = buf.len() as u64;
    let metadata = rmpv::Value::Map(vec![(
        rmpv::Value::from("count"),
        rmpv::Value::from(entries.len() as i64),
    )]);
    rmpv::encode::write_value(&mut buf, &metadata).unwrap();

    buf[8..16].copy_from_slice(&metadata_offset.to_be_bytes());
    buf
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("retro-scan-test-{}-{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn genesis() -> &'static Console {
    crate::ConsoleDb::lookup("genesis").expect("genesis console present")
}

fn psx() -> &'static Console {
    crate::ConsoleDb::lookup("psx").expect("psx console present")
}

fn read_cache(path: &Path) -> ConsoleCache {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn crc32_known_value() {
    let dir = temp_dir("crc");
    let f = dir.join("x.bin");
    std::fs::write(&f, b"hello").unwrap();
    assert_eq!(compute_crc32(&f).unwrap(), 0x3610A686);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn walk_skips_hidden_and_wrong_ext() {
    let dir = temp_dir("walk");
    std::fs::write(dir.join("game.md"), b"a").unwrap();
    std::fs::write(dir.join("notes.txt"), b"b").unwrap();
    std::fs::write(dir.join(".hidden.md"), b"c").unwrap();
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    std::fs::write(dir.join(".git").join("x.md"), b"d").unwrap();
    std::fs::write(dir.join("UPPER.MD"), b"e").unwrap();

    let mut files = Vec::new();
    walk_files(&dir, genesis().rom_extensions, &[], &mut files).unwrap();
    let names: Vec<String> = files
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert!(names.contains(&"game.md".to_string()));
    assert!(names.contains(&"UPPER.MD".to_string()));
    assert!(!names.contains(&"notes.txt".to_string()));
    assert!(!names.contains(&".hidden.md".to_string()));
    assert!(!names.contains(&"x.md".to_string()));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn scan_matches_known_crc() {
    let roms = temp_dir("match-roms");
    let rom = roms.join("Sonic.md");
    std::fs::write(&rom, b"test data").unwrap();
    let crc = compute_crc32(&rom).unwrap();

    let db_dir = temp_dir("match-db");
    std::fs::write(
        db_dir.join("Sega - Mega Drive - Genesis.rdb"),
        build_rdb(&[(crc, "Sonic the Hedgehog")]),
    )
    .unwrap();
    let db = LibraryDb::load_from_dirs(std::slice::from_ref(&db_dir));

    let cache_dir = temp_dir("match-cache");
    let cache_path = cache_dir.join("genesis.json");
    let (entries, warnings) =
        scan_console(genesis(), std::slice::from_ref(&roms), &db, &cache_path);

    assert!(warnings.is_empty(), "warnings: {:?}", warnings);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "Sonic the Hedgehog");
    assert!(entries[0].matched());
    assert_eq!(entries[0].crc32, crc);

    let _ = std::fs::remove_dir_all(&roms);
    let _ = std::fs::remove_dir_all(&db_dir);
    let _ = std::fs::remove_dir_all(&cache_dir);
}

#[test]
fn scan_unmatched_uses_stem() {
    let roms = temp_dir("unmatched");
    std::fs::write(roms.join("Homebrew.md"), b"unknown content").unwrap();
    let db_dir = temp_dir("unmatched-db");
    std::fs::write(
        db_dir.join("Sega - Mega Drive - Genesis.rdb"),
        build_rdb(&[(0xDEADBEEF, "Different Game")]),
    )
    .unwrap();
    let db = LibraryDb::load_from_dirs(std::slice::from_ref(&db_dir));

    let cache_dir = temp_dir("unmatched-cache");
    let cache_path = cache_dir.join("genesis.json");
    let (entries, warnings) =
        scan_console(genesis(), std::slice::from_ref(&roms), &db, &cache_path);

    assert!(warnings.is_empty(), "warnings: {:?}", warnings);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "Homebrew");
    assert!(!entries[0].matched());

    let _ = std::fs::remove_dir_all(&roms);
    let _ = std::fs::remove_dir_all(&db_dir);
    let _ = std::fs::remove_dir_all(&cache_dir);
}

#[test]
fn cache_reused_when_unchanged() {
    let roms = temp_dir("reuse-roms");
    let rom = roms.join("Game.md");
    std::fs::write(&rom, b"original").unwrap();

    let db = LibraryDb::default();
    let cache_dir = temp_dir("reuse-cache");
    let cache_path = cache_dir.join("genesis.json");

    let (entries1, _) = scan_console(genesis(), std::slice::from_ref(&roms), &db, &cache_path);
    let crc1 = entries1[0].crc32;

    let mut cache = read_cache(&cache_path);
    let key = rom.to_string_lossy().into_owned();
    let sentinel = 0xAAAAAAAAu32;
    cache.entries.get_mut(&key).unwrap().crc32 = Some(sentinel);
    std::fs::write(&cache_path, serde_json::to_vec_pretty(&cache).unwrap()).unwrap();

    let (entries2, _) = scan_console(genesis(), std::slice::from_ref(&roms), &db, &cache_path);
    assert_eq!(entries2[0].crc32, sentinel, "cache not reused");
    assert_ne!(entries2[0].crc32, crc1);

    let _ = std::fs::remove_dir_all(&roms);
    let _ = std::fs::remove_dir_all(&cache_dir);
}

#[test]
fn cache_invalidated_when_size_changes() {
    let roms = temp_dir("inval-roms");
    let rom = roms.join("Game.md");
    std::fs::write(&rom, b"orig").unwrap();

    let db = LibraryDb::default();
    let cache_dir = temp_dir("inval-cache");
    let cache_path = cache_dir.join("genesis.json");

    let (entries1, _) = scan_console(genesis(), std::slice::from_ref(&roms), &db, &cache_path);
    let crc1 = entries1[0].crc32;

    std::fs::write(&rom, b"different content, longer").unwrap();
    let (entries2, _) = scan_console(genesis(), std::slice::from_ref(&roms), &db, &cache_path);
    assert_ne!(entries2[0].crc32, crc1);

    let _ = std::fs::remove_dir_all(&roms);
    let _ = std::fs::remove_dir_all(&cache_dir);
}

#[test]
fn spawn_scan_emits_all_finished() {
    let roms = temp_dir("spawn-roms");
    std::fs::write(roms.join("A.md"), b"a").unwrap();
    let cache_dir = temp_dir("spawn-cache");
    let db = Arc::new(LibraryDb::default());
    let consoles = vec![("genesis".to_string(), vec![roms.clone()])];

    let rx = spawn_scan(consoles, db, cache_dir.clone(), temp_dir("bios-system"));
    let mut saw_started = false;
    let mut saw_finished = false;
    let mut saw_all = false;
    for msg in rx.iter() {
        match msg {
            ScanProgress::ConsoleStarted { console } => {
                assert_eq!(console, "genesis");
                saw_started = true;
            }
            ScanProgress::ConsoleFinished {
                console, entries, ..
            } => {
                assert_eq!(console, "genesis");
                assert_eq!(entries.len(), 1);
                saw_finished = true;
            }
            ScanProgress::SourceFinished { .. } => {}
            ScanProgress::AllFinished => {
                saw_all = true;
                break;
            }
        }
    }
    assert!(saw_started && saw_finished && saw_all);

    let _ = std::fs::remove_dir_all(&roms);
    let _ = std::fs::remove_dir_all(&cache_dir);
}

#[test]
fn spawn_scan_skips_empty_folders() {
    let cache_dir = temp_dir("spawn-empty-cache");
    let db = Arc::new(LibraryDb::default());
    let consoles = vec![("genesis".to_string(), vec![])];

    let rx = spawn_scan(consoles, db, cache_dir.clone(), temp_dir("bios-system"));
    let mut saw_started = false;
    let mut saw_finished = false;
    let mut saw_all = false;
    for msg in rx.iter() {
        match msg {
            ScanProgress::ConsoleStarted { console } => {
                assert_eq!(console, "genesis");
                saw_started = true;
            }
            ScanProgress::ConsoleFinished {
                console,
                entries,
                warnings,
            } => {
                assert_eq!(console, "genesis");
                assert!(entries.is_empty());
                assert!(warnings.is_empty());
                saw_finished = true;
            }
            ScanProgress::SourceFinished { .. } => {}
            ScanProgress::AllFinished => {
                saw_all = true;
                break;
            }
        }
    }
    assert!(saw_started && saw_finished && saw_all);

    let _ = std::fs::remove_dir_all(&cache_dir);
}

#[test]
fn scan_introspects_zip_entries() {
    let roms = temp_dir("zip-roms");
    let zip_path = roms.join("collection.zip");
    {
        let file = std::fs::File::create(&zip_path).unwrap();
        let mut zw = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        zw.start_file("SONIC.MD", opts).unwrap();
        zw.write_all(b"sonic rom data").unwrap();
        zw.start_file("README.txt", opts).unwrap();
        zw.write_all(b"not a rom").unwrap();
        zw.finish().unwrap();
    }

    let db = LibraryDb::default();
    let cache_dir = temp_dir("zip-cache");
    let cache_path = cache_dir.join("genesis.json");
    let (entries, warnings) =
        scan_console(genesis(), std::slice::from_ref(&roms), &db, &cache_path);

    assert!(warnings.is_empty(), "warnings: {:?}", warnings);
    assert_eq!(entries.len(), 1, "only SONIC.MD matches genesis");
    let path_str = entries[0].path.to_string_lossy();
    assert!(path_str.contains('|'), "path: {}", path_str);
    assert!(path_str.ends_with("|SONIC.MD"));
    assert_eq!(entries[0].name, "SONIC");

    let _ = std::fs::remove_dir_all(&roms);
    let _ = std::fs::remove_dir_all(&cache_dir);
}

#[test]
fn single_file_archive_caches_entry_name() {
    let roms = temp_dir("single-cache-roms");
    let zip_path = roms.join("sonic.zip");
    {
        let file = std::fs::File::create(&zip_path).unwrap();
        let mut zw = zip::ZipWriter::new(file);
        zw.start_file("SONIC.MD", zip::write::SimpleFileOptions::default())
            .unwrap();
        zw.write_all(b"sonic rom data").unwrap();
        zw.finish().unwrap();
    }

    let db = LibraryDb::default();
    let cache_dir = temp_dir("single-cache-cache");
    let cache_path = cache_dir.join("genesis.json");
    let (entries, warnings) =
        scan_console(genesis(), std::slice::from_ref(&roms), &db, &cache_path);
    assert!(warnings.is_empty(), "warnings: {:?}", warnings);
    assert_eq!(entries.len(), 1);

    let cache = read_cache(&cache_path);
    assert_eq!(cache.entries.len(), 1);
    let (key, ce) = cache.entries.iter().next().unwrap();
    assert!(
        !key.contains('|'),
        "cache key must not contain '|': {}",
        key
    );
    assert!(key.ends_with("sonic.zip"));
    assert_eq!(ce.entry.as_deref(), Some("SONIC.MD"));
    assert!(ce.crc32.is_some());
    assert!(ce.files.is_none());

    let _ = std::fs::remove_dir_all(&roms);
    let _ = std::fs::remove_dir_all(&cache_dir);
}

#[test]
fn multi_file_archive_caches_files_map() {
    let roms = temp_dir("multi-cache-roms");
    let zip_path = roms.join("collection.zip");
    {
        let file = std::fs::File::create(&zip_path).unwrap();
        let mut zw = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        zw.start_file("SONIC.MD", opts).unwrap();
        zw.write_all(b"sonic rom data").unwrap();
        zw.start_file("SONIC2.MD", opts).unwrap();
        zw.write_all(b"sonic 2 rom data").unwrap();
        zw.finish().unwrap();
    }

    let db = LibraryDb::default();
    let cache_dir = temp_dir("multi-cache-cache");
    let cache_path = cache_dir.join("genesis.json");
    let (entries, warnings) =
        scan_console(genesis(), std::slice::from_ref(&roms), &db, &cache_path);
    assert!(warnings.is_empty(), "warnings: {:?}", warnings);
    assert_eq!(entries.len(), 2);

    let cache = read_cache(&cache_path);
    assert_eq!(cache.entries.len(), 1);
    let (key, ce) = cache.entries.iter().next().unwrap();
    assert!(
        !key.contains('|'),
        "cache key must not contain '|': {}",
        key
    );
    assert!(key.ends_with("collection.zip"));
    assert!(ce.entry.is_none());
    assert!(ce.crc32.is_none());
    let files = ce.files.as_ref().expect("multi cache has files map");
    assert_eq!(files.len(), 2);
    assert!(files.contains_key("SONIC.MD"));
    assert!(files.contains_key("SONIC2.MD"));

    let _ = std::fs::remove_dir_all(&roms);
    let _ = std::fs::remove_dir_all(&cache_dir);
}

#[test]
fn cache_hit_rebuilds_pseudo_path() {
    let roms = temp_dir("hit-roms");
    let zip_path = roms.join("sonic.zip");
    {
        let file = std::fs::File::create(&zip_path).unwrap();
        let mut zw = zip::ZipWriter::new(file);
        zw.start_file("SONIC.MD", zip::write::SimpleFileOptions::default())
            .unwrap();
        zw.write_all(b"sonic rom data").unwrap();
        zw.finish().unwrap();
    }

    let db = LibraryDb::default();
    let cache_dir = temp_dir("hit-cache");
    let cache_path = cache_dir.join("genesis.json");

    let (entries1, _) = scan_console(genesis(), std::slice::from_ref(&roms), &db, &cache_path);
    assert_eq!(entries1.len(), 1);
    let path1 = entries1[0].path.to_string_lossy().into_owned();

    let (entries2, warnings) =
        scan_console(genesis(), std::slice::from_ref(&roms), &db, &cache_path);
    assert!(warnings.is_empty(), "warnings: {:?}", warnings);
    assert_eq!(entries2.len(), 1);
    let path2 = entries2[0].path.to_string_lossy().into_owned();
    assert_eq!(path1, path2);
    assert!(path2.ends_with("|SONIC.MD"));

    let _ = std::fs::remove_dir_all(&roms);
    let _ = std::fs::remove_dir_all(&cache_dir);
}

#[test]
fn scan_does_not_introspect_dos_zip() {
    let roms = temp_dir("dos-roms");
    let zip_path = roms.join("game.zip");
    std::fs::write(&zip_path, b"fake zip contents").unwrap();

    let dos = crate::ConsoleDb::lookup("dos").expect("dos console present");
    let db = LibraryDb::default();
    let cache_dir = temp_dir("dos-cache");
    let cache_path = cache_dir.join("dos.json");
    let (entries, warnings) = scan_console(dos, std::slice::from_ref(&roms), &db, &cache_path);

    assert!(warnings.is_empty(), "warnings: {:?}", warnings);
    assert_eq!(entries.len(), 1);
    let path_str = entries[0].path.to_string_lossy();
    assert!(!path_str.contains('|'), "path: {}", path_str);
    assert!(path_str.ends_with("game.zip"));

    let _ = std::fs::remove_dir_all(&roms);
    let _ = std::fs::remove_dir_all(&cache_dir);
}

#[test]
fn scan_direct_without_crc_skips_hashing() {
    let roms = temp_dir("psx-direct-roms");
    let chd = roms.join("Tekken 3.chd");
    std::fs::write(&chd, b"pretend this is a multi-GB chd").unwrap();

    let db_dir = temp_dir("psx-direct-db");
    std::fs::write(
        db_dir.join("Sony - PlayStation.rdb"),
        build_rdb(&[(0xDEADBEEF, "Tekken 3")]),
    )
    .unwrap();
    let db = LibraryDb::load_from_dirs(std::slice::from_ref(&db_dir));

    let cache_dir = temp_dir("psx-direct-cache");
    let cache_path = cache_dir.join("psx.json");
    let (entries, warnings) = scan_console(psx(), std::slice::from_ref(&roms), &db, &cache_path);

    assert!(warnings.is_empty(), "warnings: {:?}", warnings);
    assert_eq!(entries.len(), 1);
    let e = &entries[0];
    assert_eq!(e.name, "Tekken 3");
    assert_eq!(e.crc32, 0, "no hash computed");
    assert!(!e.matched(), "no metadata looked up");
    assert_eq!(e.console, "psx");
    assert!(!e.standalone);

    if cache_path.exists() {
        let cache = read_cache(&cache_path);
        assert!(
            cache.entries.is_empty(),
            "cache should not contain entries for crc_scan: false console: {:?}",
            cache.entries
        );
    }

    let _ = std::fs::remove_dir_all(&roms);
    let _ = std::fs::remove_dir_all(&db_dir);
    let _ = std::fs::remove_dir_all(&cache_dir);
}

#[test]
fn scan_archive_without_crc_skips_introspection() {
    let roms = temp_dir("psx-archive-roms");
    let zip_path = roms.join("Zipped PSX Game.zip");
    {
        let file = std::fs::File::create(&zip_path).unwrap();
        let mut zw = zip::ZipWriter::new(file);
        zw.start_file("GAME.CHD", zip::write::SimpleFileOptions::default())
            .unwrap();
        zw.write_all(b"pretend this is a chd").unwrap();
        zw.finish().unwrap();
    }

    let db = LibraryDb::default();
    let cache_dir = temp_dir("psx-archive-cache");
    let cache_path = cache_dir.join("psx.json");
    let (entries, warnings) = scan_console(psx(), std::slice::from_ref(&roms), &db, &cache_path);

    assert!(warnings.is_empty(), "warnings: {:?}", warnings);
    assert!(
        entries.is_empty(),
        "archives produce no entries for crc_scan: false consoles; got {:?}",
        entries.iter().map(|e| &e.path).collect::<Vec<_>>()
    );

    if cache_path.exists() {
        let cache = read_cache(&cache_path);
        assert!(cache.entries.is_empty());
    }

    let _ = std::fs::remove_dir_all(&roms);
    let _ = std::fs::remove_dir_all(&cache_dir);
}

#[test]
fn scan_mixed_crc_scan_false_and_true_consoles() {
    let roms = temp_dir("mixed-roms");
    std::fs::write(roms.join("Sonic.md"), b"sonic data").unwrap();
    std::fs::write(roms.join("Tekken.chd"), b"chd data").unwrap();

    let db = LibraryDb::default();
    let cache_dir = temp_dir("mixed-cache");

    let (genesis_entries, warnings) = scan_console(
        genesis(),
        std::slice::from_ref(&roms),
        &db,
        &cache_dir.join("genesis.json"),
    );
    assert!(warnings.is_empty());
    assert_eq!(genesis_entries.len(), 1);
    assert!(
        genesis_entries[0].crc32 != 0,
        "genesis should have hashed Sonic.md"
    );

    let (psx_entries, warnings) = scan_console(
        psx(),
        std::slice::from_ref(&roms),
        &db,
        &cache_dir.join("psx.json"),
    );
    assert!(warnings.is_empty());
    assert_eq!(psx_entries.len(), 1);
    assert_eq!(
        psx_entries[0].crc32, 0,
        "psx should not have hashed Tekken.chd"
    );

    let _ = std::fs::remove_dir_all(&roms);
    let _ = std::fs::remove_dir_all(&cache_dir);
}

#[test]
fn atomic_write_replaces_atomically() {
    let dir = temp_dir("atomic-write");
    let path = dir.join("cache.json");
    atomic_write_json(&path, &"first").unwrap();
    atomic_write_json(&path, &"second").unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "\"second\"");

    let mut tmp_os = path.as_os_str().to_owned();
    tmp_os.push(".tmp");
    assert!(
        !PathBuf::from(tmp_os).exists(),
        "temp file should be renamed away"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn checkpoint_merges_old_and_new() {
    let dir = temp_dir("checkpoint-merge");
    let cache_path = dir.join("genesis.json");

    let mut old = ConsoleCache::default();
    old.entries
        .insert("a".to_string(), CachedEntry::direct(10, 100, 0xAA));
    old.entries
        .insert("b".to_string(), CachedEntry::direct(20, 200, 0xBB));

    let mut new = ConsoleCache::default();
    new.entries
        .insert("a".to_string(), CachedEntry::direct(10, 100, 0xCC));
    new.entries
        .insert("c".to_string(), CachedEntry::direct(30, 300, 0xDD));

    let mut warnings = Vec::new();
    checkpoint_cache(&old, &new, &cache_path, &mut warnings);
    assert!(warnings.is_empty());

    let on_disk = read_cache(&cache_path);
    assert_eq!(on_disk.entries.len(), 3);
    assert_eq!(on_disk.entries["a"].crc32, Some(0xCC), "new wins");
    assert_eq!(on_disk.entries["b"].crc32, Some(0xBB), "old preserved");
    assert_eq!(on_disk.entries["c"].crc32, Some(0xDD), "new added");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn scan_checkpoints_when_interval_elapses() {
    let roms = temp_dir("ckpt-roms");
    std::fs::write(roms.join("A.md"), b"aaa").unwrap();
    std::fs::write(roms.join("B.md"), b"bbb").unwrap();

    let db = LibraryDb::default();
    let cache_dir = temp_dir("ckpt-cache");
    let cache_path = cache_dir.join("genesis.json");

    let (entries, warnings) = scan_console_with_checkpoint(
        genesis(),
        std::slice::from_ref(&roms),
        &db,
        &cache_path,
        Duration::ZERO,
    );
    assert!(warnings.is_empty(), "warnings: {:?}", warnings);
    assert_eq!(entries.len(), 2);

    let cache = read_cache(&cache_path);
    assert_eq!(cache.entries.len(), 2, "final cache has both entries");

    let _ = std::fs::remove_dir_all(&roms);
    let _ = std::fs::remove_dir_all(&cache_dir);
}

#[test]
fn scan_multiple_folders_merges_entries() {
    let folder_a = temp_dir("multi-a");
    let folder_b = temp_dir("multi-b");
    std::fs::write(folder_a.join("A.md"), b"aaa").unwrap();
    std::fs::write(folder_b.join("B.md"), b"bbb").unwrap();

    let db = LibraryDb::default();
    let cache_dir = temp_dir("multi-cache");
    let cache_path = cache_dir.join("genesis.json");
    let (entries, warnings) = scan_console(
        genesis(),
        &[folder_a.clone(), folder_b.clone()],
        &db,
        &cache_path,
    );

    assert!(warnings.is_empty(), "warnings: {:?}", warnings);
    assert_eq!(entries.len(), 2);
    let names: HashSet<String> = entries.iter().map(|e| e.name.clone()).collect();
    assert!(names.contains("A"));
    assert!(names.contains("B"));

    let cache = read_cache(&cache_path);
    assert_eq!(cache.entries.len(), 2);

    let _ = std::fs::remove_dir_all(&folder_a);
    let _ = std::fs::remove_dir_all(&folder_b);
    let _ = std::fs::remove_dir_all(&cache_dir);
}

#[test]
fn scan_overlapping_folders_dedupes() {
    let parent = temp_dir("overlap-parent");
    let child = parent.join("nested");
    std::fs::create_dir_all(&child).unwrap();
    std::fs::write(child.join("Sonic.md"), b"sonic").unwrap();

    let db = LibraryDb::default();
    let cache_dir = temp_dir("overlap-cache");
    let cache_path = cache_dir.join("genesis.json");
    let (entries, warnings) = scan_console(
        genesis(),
        &[parent.clone(), child.clone()],
        &db,
        &cache_path,
    );

    assert!(warnings.is_empty(), "warnings: {:?}", warnings);
    assert_eq!(
        entries.len(),
        1,
        "overlapping folders must dedupe; got {:?}",
        entries.iter().map(|e| &e.path).collect::<Vec<_>>()
    );
    assert_eq!(entries[0].name, "Sonic");

    let _ = std::fs::remove_dir_all(&parent);
    let _ = std::fs::remove_dir_all(&cache_dir);
}

#[test]
fn scan_empty_folders_list_returns_empty() {
    let db = LibraryDb::default();
    let cache_dir = temp_dir("empty-folders-cache");
    let cache_path = cache_dir.join("genesis.json");
    let (entries, warnings) = scan_console(genesis(), &[], &db, &cache_path);
    assert!(entries.is_empty());
    assert!(warnings.is_empty());

    let _ = std::fs::remove_dir_all(&cache_dir);
}

#[test]
fn scan_survives_one_missing_folder() {
    let real = temp_dir("missing-real");
    std::fs::write(real.join("Sonic.md"), b"sonic").unwrap();
    let missing = std::env::temp_dir().join("retro-scan-test-does-not-exist-xyz");

    let db = LibraryDb::default();
    let cache_dir = temp_dir("missing-cache");
    let cache_path = cache_dir.join("genesis.json");
    let (entries, warnings) = scan_console(genesis(), &[real.clone(), missing], &db, &cache_path);

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "Sonic");
    assert_eq!(warnings.len(), 1);
    assert!(
        warnings[0].starts_with("walk"),
        "warning should name the walk failure: {:?}",
        warnings
    );

    let _ = std::fs::remove_dir_all(&real);
    let _ = std::fs::remove_dir_all(&cache_dir);
}

#[test]
fn scan_does_not_introspect_dreamcast_zip() {
    let roms = temp_dir("dreamcast-forward-roms");
    let zip_path = roms.join("game.zip");
    std::fs::write(&zip_path, b"fake dreamcast zip").unwrap();

    let dreamcast = crate::ConsoleDb::lookup("dreamcast").expect("dreamcast present");
    let db = LibraryDb::default();
    let cache_dir = temp_dir("dreamcast-forward-cache");
    let cache_path = cache_dir.join("dreamcast.json");
    let (entries, warnings) =
        scan_console(dreamcast, std::slice::from_ref(&roms), &db, &cache_path);

    assert!(warnings.is_empty(), "warnings: {:?}", warnings);
    assert_eq!(entries.len(), 1);
    let path_str = entries[0].path.to_string_lossy();
    assert!(
        !path_str.contains('|'),
        "dreamcast forwards zip; should not introspect: {}",
        path_str
    );
    assert!(path_str.ends_with("game.zip"));

    let _ = std::fs::remove_dir_all(&roms);
    let _ = std::fs::remove_dir_all(&cache_dir);
}

#[test]
fn scan_introspects_genesis_zip() {
    let roms = temp_dir("genesis-introspect-roms");
    let zip_path = roms.join("sonic.zip");
    {
        let file = std::fs::File::create(&zip_path).unwrap();
        let mut zw = zip::ZipWriter::new(file);
        zw.start_file("SONIC.MD", zip::write::SimpleFileOptions::default())
            .unwrap();
        zw.write_all(b"sonic rom data").unwrap();
        zw.finish().unwrap();
    }

    let db = LibraryDb::default();
    let cache_dir = temp_dir("genesis-introspect-cache");
    let cache_path = cache_dir.join("genesis.json");
    let (entries, warnings) =
        scan_console(genesis(), std::slice::from_ref(&roms), &db, &cache_path);

    assert!(warnings.is_empty(), "warnings: {:?}", warnings);
    assert_eq!(entries.len(), 1);
    let path_str = entries[0].path.to_string_lossy();
    assert!(
        path_str.ends_with("|SONIC.MD"),
        "genesis does not forward; should introspect: {}",
        path_str
    );

    let _ = std::fs::remove_dir_all(&roms);
    let _ = std::fs::remove_dir_all(&cache_dir);
}

#[test]
fn forwards_archives_precedence_over_rom_extensions() {
    // A hypothetical console that lists `zip` in rom_extensions
    // but whose preferred core does NOT forward archives must still
    // be introspected. This guards against reintroducing the old
    // `!console_lists_ext` heuristic.
    let roms = temp_dir("precedence-roms");
    let zip_path = roms.join("collection.zip");
    {
        let file = std::fs::File::create(&zip_path).unwrap();
        let mut zw = zip::ZipWriter::new(file);
        zw.start_file("SONIC.MD", zip::write::SimpleFileOptions::default())
            .unwrap();
        zw.write_all(b"sonic rom data").unwrap();
        zw.finish().unwrap();
    }

    let db = LibraryDb::default();
    let cache_dir = temp_dir("precedence-cache");
    let cache_path = cache_dir.join("genesis.json");
    let (entries, warnings) =
        scan_console(genesis(), std::slice::from_ref(&roms), &db, &cache_path);

    assert!(warnings.is_empty(), "warnings: {:?}", warnings);
    assert_eq!(entries.len(), 1);
    let path_str = entries[0].path.to_string_lossy();
    assert!(
        path_str.contains('|'),
        "non-forwarding core must introspect even if rom_extensions had zip: {}",
        path_str
    );

    let _ = std::fs::remove_dir_all(&roms);
    let _ = std::fs::remove_dir_all(&cache_dir);
}

#[test]
fn walk_includes_bios_sized_files_with_any_extension() {
    let dir = temp_dir("walk-bios-size");
    std::fs::write(dir.join("random-name.xyz"), vec![0u8; 4]).unwrap();
    std::fs::write(dir.join("large.xyz"), vec![0u8; 32]).unwrap();

    let mut files = Vec::new();
    walk_files(&dir, genesis().rom_extensions, &[4], &mut files).unwrap();
    let names: Vec<String> = files
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert!(names.contains(&"random-name.xyz".to_string()));
    assert!(!names.contains(&"large.xyz".to_string()));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bios_install_copies_backs_up_and_keeps_valid_target() {
    let dir = temp_dir("bios-install");
    let system = dir.join("system");
    std::fs::create_dir_all(&system).unwrap();
    let source = dir.join("random-bios.bin");
    std::fs::write(&source, b"abc").unwrap();
    let catalog = BiosCatalog {
        targets: vec![BiosTarget {
            path: "bios_CD_U.bin",
            hashes: vec!["900150983cd24fb0d6963f7d28e17f72"],
        }],
        sizes: vec![3],
    };
    let candidates = vec![BiosCandidate {
        path: "bios_CD_U.bin",
        priority: 0,
        source: source.clone(),
    }];
    install_bios_with_catalog(&candidates, &catalog, &system);
    let target = system.join("bios_CD_U.bin");
    assert_eq!(std::fs::read(&target).unwrap(), b"abc");

    // Correct target: no rewrite.
    let before = std::fs::read(&target).unwrap();
    install_bios_with_catalog(&candidates, &catalog, &system);
    assert_eq!(std::fs::read(&target).unwrap(), before);

    // Wrong target: one .bak, then replacement. Existing .bak is overwritten.
    std::fs::write(&target, b"wrong").unwrap();
    std::fs::write(system.join("bios_CD_U.bin.bak"), b"old-bak").unwrap();
    install_bios_with_catalog(&candidates, &catalog, &system);
    assert_eq!(std::fs::read(&target).unwrap(), b"abc");
    assert_eq!(
        std::fs::read(system.join("bios_CD_U.bin.bak")).unwrap(),
        b"wrong"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bios_prefers_lower_priority_source() {
    let dir = temp_dir("bios-priority");
    let system = dir.join("system");
    std::fs::create_dir_all(&system).unwrap();
    let first = dir.join("a.bin");
    let second = dir.join("b.bin");
    std::fs::write(&first, b"abc").unwrap();
    std::fs::write(&second, b"def").unwrap();
    let catalog = BiosCatalog {
        targets: vec![BiosTarget {
            path: "bios_CD_U.bin",
            hashes: vec![
                "900150983cd24fb0d6963f7d28e17f72",
                "4ed9407630eb1000c0f6b63842defa7d",
            ],
        }],
        sizes: vec![3],
    };
    let candidates = vec![
        BiosCandidate {
            path: "bios_CD_U.bin",
            priority: 1,
            source: second.clone(),
        },
        BiosCandidate {
            path: "bios_CD_U.bin",
            priority: 0,
            source: first.clone(),
        },
    ];
    install_bios_with_catalog(&candidates, &catalog, &system);
    assert_eq!(std::fs::read(system.join("bios_CD_U.bin")).unwrap(), b"abc");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn md5_known_value() {
    let dir = temp_dir("md5");
    let file = dir.join("abc.bin");
    std::fs::write(&file, b"abc").unwrap();
    assert_eq!(
        compute_md5(&file).unwrap(),
        "900150983cd24fb0d6963f7d28e17f72"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(not(debug_assertions))]
#[test]
fn release_bios_catalog_matches_both_core_paths() {
    let catalog = BiosCatalog::from_db();
    assert_eq!(catalog.targets.len(), 4);
    assert!(catalog.is_bios_size(131_072));
    assert!(catalog.is_bios_size(8_192));
    let matches = catalog.matches("2efd74e3232ff260e371b99f84024f7f");
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].0, "bios_CD_U.bin");
    let fds = catalog.matches("ca30b50f880eb660a320674ed365ef7a");
    assert_eq!(fds.len(), 1);
    assert_eq!(fds[0].0, "disksys.rom");
}

#[test]
fn scan_detects_bios_with_random_name_and_excludes_it() {
    let dir = temp_dir("bios-scan");
    let snes = crate::ConsoleDb::lookup("snes").expect("snes");
    let cache_path = dir.join("snes.json");
    let source = dir.join("random-name.dat");
    std::fs::write(&source, b"abc").unwrap();
    let catalog = BiosCatalog {
        targets: vec![BiosTarget {
            path: "bios_CD_U.bin",
            hashes: vec!["900150983cd24fb0d6963f7d28e17f72"],
        }],
        sizes: vec![3],
    };
    let db = LibraryDb::default();
    let (entries, warnings, bios) = scan_console_collect_with_catalog(
        snes,
        std::slice::from_ref(&dir),
        &db,
        &cache_path,
        Duration::from_secs(60),
        &catalog,
    );
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(entries.is_empty());
    assert_eq!(bios.len(), 1);
    assert_eq!(bios[0].path, "bios_CD_U.bin");
    let cache = read_cache(&cache_path);
    assert_eq!(cache.bios.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}
