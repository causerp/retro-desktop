//! Parser and code generator for `cores.dev.json / cores.release.json` -> `$OUT_DIR/cores_gen.rs`.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Component, Path, PathBuf};

#[derive(Deserialize)]
struct RawRecommended {
    audio_latency: Option<String>,
    video_filter: Option<String>,
    rewind_enabled: Option<bool>,
    estimated_state_kb: Option<u32>,
}

#[derive(Deserialize)]
struct RawBios {
    path: String,
    #[serde(default)]
    description: String,
    size: u64,
    md5: Vec<String>,
    #[serde(default = "default_true")]
    required: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
struct RawCoreInfo {
    display_name: String,
    systems: Vec<String>,
    compatibility: String,
    needs_mouse: bool,
    #[serde(default)]
    keyboard_passthrough: bool,
    #[serde(default)]
    default: bool,
    #[serde(default)]
    core_compresses_saves: bool,
    #[serde(default)]
    standalone: bool,
    /// True if this core should be enabled out of the box. Cores with
    /// `enabled_by_default: false` (the default) are still listed in
    /// Core Management but start unchecked.
    #[serde(default)]
    enabled_by_default: bool,
    /// Archive extensions this core parses itself (Flycast, DOSBox Pure).
    /// When empty the frontend introspects the archive and passes a
    /// single matching file.
    #[serde(default)]
    forwards_archives: Vec<String>,
    #[serde(default)]
    recommended: Option<RawRecommended>,
    #[serde(default)]
    known_issues: Vec<String>,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    bios: Vec<RawBios>,
}

pub(super) fn parse_cores() {
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let variant = match env::var("PROFILE").as_deref() {
        Ok("release") => "release",
        _ => "dev",
    };
    println!("cargo:rerun-if-env-changed=PROFILE");
    println!(
        "cargo:rerun-if-changed={}",
        PathBuf::from(&manifest_dir)
            .join("cores.dev.json")
            .display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        PathBuf::from(&manifest_dir)
            .join("cores.release.json")
            .display()
    );
    let json_name = format!("cores.{variant}.json");
    let json_path = PathBuf::from(&manifest_dir).join(&json_name);
    println!("cargo:rerun-if-changed={}", json_path.display());

    let content = fs::read_to_string(&json_path).unwrap_or_else(|e| {
        panic!(
            "{json_name} not found at {} ({}); a build-time DB is required",
            json_path.display(),
            e
        )
    });

    let db: BTreeMap<String, RawCoreInfo> =
        serde_json::from_str(&content).unwrap_or_else(|e| panic!("parse {json_name}: {e}"));

    let mut default_stem: Option<String> = None;
    for (key, info) in &db {
        if info.default {
            if let Some(prev) = &default_stem {
                panic!(
                    "{json_name}: both {:?} and {:?} have \"default\": true; \
                     exactly zero or one entry may be marked as the default core",
                    prev, key
                );
            }
            default_stem = Some(key.clone());
        }
    }

    for (key, info) in &db {
        let mut bios_paths = std::collections::HashSet::new();
        for bios in &info.bios {
            let path = Path::new(&bios.path);
            let valid_path = !bios.path.is_empty()
                && !path.is_absolute()
                && path.components().all(|c| matches!(c, Component::Normal(_)));
            if !valid_path {
                panic!(
                    "cores JSON: {:?} bios path {:?} must be relative without . or .. components",
                    key, bios.path
                );
            }
            if !bios_paths.insert(bios.path.clone()) {
                panic!(
                    "cores JSON: {:?} declares duplicate bios path {:?}",
                    key, bios.path
                );
            }
            if bios.size == 0 {
                panic!(
                    "cores JSON: {:?} bios {:?} must declare a non-zero size",
                    key, bios.path
                );
            }
            if bios.md5.is_empty() {
                panic!(
                    "cores JSON: {:?} bios {:?} must declare at least one md5",
                    key, bios.path
                );
            }
            for hash in &bios.md5 {
                if hash.len() != 32 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
                    panic!(
                        "cores JSON: {:?} bios {:?} has invalid md5 {:?}",
                        key, bios.path, hash
                    );
                }
            }
        }
        if info.keyboard_passthrough && !info.needs_mouse {
            println!(
                "cargo:warning={json_name}: {:?} has keyboard_passthrough=true but needs_mouse=false; runtime will still grab both",
                key
            );
        }
    }

    let out_dir = env::var("OUT_DIR").expect("OUT_DIR");
    let out_path = PathBuf::from(&out_dir).join("cores_gen.rs");

    let mut code = String::new();
    code.push_str(&format!(
        "// @generated by build.rs from {json_name}. Do not edit.\n\n"
    ));
    code.push_str("pub(crate) const CORE_DB: &[(&str, CoreInfo)] = &[\n");

    for (key, info) in &db {
        code.push_str(&format!("    ({:?}, CoreInfo {{\n", key));
        code.push_str(&format!("        display_name: {:?},\n", info.display_name));

        code.push_str("        systems: &[");
        for (i, s) in info.systems.iter().enumerate() {
            if i > 0 {
                code.push_str(", ");
            }
            code.push_str(&format!("{:?}", s));
        }
        code.push_str("],\n");

        let compat_variant = match info.compatibility.as_str() {
            "stable" => "Stable",
            "experimental" => "Experimental",
            "broken" => "Broken",
            other => {
                println!("cargo:warning={json_name}: unknown compatibility {:?} for {:?}, using Experimental", other, key);
                "Experimental"
            }
        };
        code.push_str(&format!(
            "        compatibility: Compatibility::{},\n",
            compat_variant
        ));
        code.push_str(&format!("        needs_mouse: {},\n", info.needs_mouse));
        code.push_str(&format!(
            "        keyboard_passthrough: {},\n",
            info.keyboard_passthrough
        ));
        code.push_str(&format!(
            "        core_compresses_saves: {},\n",
            info.core_compresses_saves
        ));
        code.push_str(&format!("        standalone: {},\n", info.standalone));
        code.push_str(&format!(
            "        enabled_by_default: {},\n",
            info.enabled_by_default
        ));

        code.push_str("        forwards_archives: &[");
        for (i, s) in info.forwards_archives.iter().enumerate() {
            if i > 0 {
                code.push_str(", ");
            }
            code.push_str(&format!("{:?}", s));
        }
        code.push_str("],\n");

        code.push_str("        bios: &[");
        for (i, bios) in info.bios.iter().enumerate() {
            if i > 0 {
                code.push_str(", ");
            }
            code.push_str("BiosInfo { path: ");
            code.push_str(&format!("{:?}", bios.path));
            code.push_str(", description: ");
            code.push_str(&format!("{:?}", bios.description));
            code.push_str(&format!(", size: {}, md5: &[", bios.size));
            for (j, hash) in bios.md5.iter().enumerate() {
                if j > 0 {
                    code.push_str(", ");
                }
                code.push_str(&format!("{:?}", hash.to_ascii_lowercase()));
            }
            code.push_str(&format!("], required: {} }}", bios.required));
        }
        code.push_str("],\n");

        code.push_str("        recommended: RecommendedSettings {\n");
        let rec = info.recommended.as_ref();
        let latency_expr = match rec.and_then(|r| r.audio_latency.as_deref()) {
            Some("low") => "Some(AudioLatency::Low)",
            Some("medium") => "Some(AudioLatency::Medium)",
            Some("high") => "Some(AudioLatency::High)",
            None => "None",
            other => {
                println!(
                    "cargo:warning={json_name}: unknown audio_latency {:?} for {:?}",
                    other, key
                );
                "None"
            }
        };
        let filter_expr = match rec.and_then(|r| r.video_filter.as_deref()) {
            Some("nearest") => "Some(VideoFilter::Nearest)",
            Some("bilinear") => "Some(VideoFilter::Bilinear)",
            None => "None",
            other => {
                println!(
                    "cargo:warning={json_name}: unknown video_filter {:?} for {:?}",
                    other, key
                );
                "None"
            }
        };
        let rewind_enabled = rec.and_then(|r| r.rewind_enabled).unwrap_or(true);
        let estimated_state_kb = rec.and_then(|r| r.estimated_state_kb).unwrap_or(0);
        code.push_str(&format!("            audio_latency: {},\n", latency_expr));
        code.push_str(&format!("            video_filter: {},\n", filter_expr));
        code.push_str(&format!(
            "            rewind_enabled: {},\n",
            rewind_enabled
        ));
        code.push_str(&format!(
            "            estimated_state_kb: {},\n",
            estimated_state_kb
        ));
        code.push_str("        },\n");

        code.push_str("        known_issues: &[");
        for (i, s) in info.known_issues.iter().enumerate() {
            if i > 0 {
                code.push_str(", ");
            }
            code.push_str(&format!("{:?}", s));
        }
        code.push_str("],\n");

        code.push_str(&format!("        notes: {:?},\n", info.notes));
        code.push_str("    }),\n");
    }

    code.push_str("];\n\n");

    let default_expr = match &default_stem {
        Some(s) => format!("Some({:?})", s),
        None => "None".to_string(),
    };
    code.push_str(&format!(
        "pub(crate) const DEFAULT_CORE_STEM: Option<&'static str> = {};\n",
        default_expr
    ));

    fs::write(&out_path, code).expect("write cores_gen.rs");
}
