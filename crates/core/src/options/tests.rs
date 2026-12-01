use super::*;
use std::array;
use std::ffi::CString;

// `retro_core_option_value` and friends do not derive `Default` (they
// are `#[repr(C)]` with raw pointers), so we construct them via
// `array::from_fn`. Every value/label pointer is null, which matches
// the libretro ABI's terminator sentinel.

fn empty_value() -> retro_core_option_value {
    retro_core_option_value {
        value: std::ptr::null(),
        label: std::ptr::null(),
    }
}

fn empty_definition() -> retro_core_option_v2_definition {
    retro_core_option_v2_definition {
        key: std::ptr::null(),
        desc: std::ptr::null(),
        desc_categorized: std::ptr::null(),
        info: std::ptr::null(),
        info_categorized: std::ptr::null(),
        category_key: std::ptr::null(),
        values: array::from_fn(|_| empty_value()),
        default_value: std::ptr::null(),
    }
}

fn empty_v1_definition() -> retro_core_option_definition {
    retro_core_option_definition {
        key: std::ptr::null(),
        desc: std::ptr::null(),
        info: std::ptr::null(),
        values: array::from_fn(|_| empty_value()),
        default_value: std::ptr::null(),
    }
}

fn empty_category() -> retro_core_option_v2_category {
    retro_core_option_v2_category {
        key: std::ptr::null(),
        desc: std::ptr::null(),
        info: std::ptr::null(),
    }
}

#[test]
fn parse_v2_null_returns_default() {
    // SAFETY: null is explicitly handled by parse_v2's early return.
    let opts = unsafe { CoreOptions::parse_v2(std::ptr::null()) };
    assert!(opts.categories.is_empty());
    assert!(opts.options.is_empty());
}

#[test]
fn parse_v2_null_arrays_returns_empty() {
    let v2 = retro_core_options_v2 {
        categories: std::ptr::null(),
        definitions: std::ptr::null(),
    };
    // SAFETY: both arrays null; parse_v2 skips them.
    let opts = unsafe { CoreOptions::parse_v2(&v2) };
    assert!(opts.categories.is_empty());
    assert!(opts.options.is_empty());
}

#[test]
fn parse_v2_single_option_two_values() {
    let key = CString::new("scale").unwrap();
    let desc = CString::new("Scale").unwrap();
    let info = CString::new("Upscale factor").unwrap();
    let default = CString::new("2x").unwrap();
    let v1 = CString::new("1x").unwrap();
    let v2 = CString::new("2x").unwrap();

    let mut values: [retro_core_option_value; RETRO_NUM_CORE_OPTION_VALUES_MAX] =
        array::from_fn(|_| empty_value());
    values[0] = retro_core_option_value {
        value: v1.as_ptr(),
        label: v1.as_ptr(),
    };
    values[1] = retro_core_option_value {
        value: v2.as_ptr(),
        label: v2.as_ptr(),
    };

    let definitions = [
        retro_core_option_v2_definition {
            key: key.as_ptr(),
            desc: desc.as_ptr(),
            desc_categorized: std::ptr::null(),
            info: info.as_ptr(),
            info_categorized: std::ptr::null(),
            category_key: std::ptr::null(),
            values,
            default_value: default.as_ptr(),
        },
        empty_definition(),
    ];

    let v2_opts = retro_core_options_v2 {
        categories: std::ptr::null(),
        definitions: definitions.as_ptr(),
    };

    // SAFETY: v2_opts is well-formed; every CString outlives the
    // call; the definitions array is null-terminated at index 1.
    let opts = unsafe { CoreOptions::parse_v2(&v2_opts) };

    assert_eq!(opts.categories.len(), 0);
    assert_eq!(opts.options.len(), 1);
    let o = &opts.options[0];
    assert_eq!(o.key, "scale");
    assert_eq!(o.desc, "Scale");
    assert_eq!(o.info, "Upscale factor");
    assert_eq!(o.default_value, "2x");
    assert_eq!(o.values.len(), 2);
    assert_eq!(o.values[0].value, "1x");
    assert_eq!(o.values[1].value, "2x");
    assert!(o.category.is_none());
}

#[test]
fn parse_v2_with_categories() {
    let cat_key = CString::new("video").unwrap();
    let cat_desc = CString::new("Video Settings").unwrap();
    let categories = [
        retro_core_option_v2_category {
            key: cat_key.as_ptr(),
            desc: cat_desc.as_ptr(),
            info: std::ptr::null(),
        },
        empty_category(),
    ];

    let key = CString::new("scale").unwrap();
    let desc = CString::new("Scale").unwrap();
    let default = CString::new("1x").unwrap();
    let v1x = CString::new("1x").unwrap();
    let v2x = CString::new("2x").unwrap();

    let mut values: [retro_core_option_value; RETRO_NUM_CORE_OPTION_VALUES_MAX] =
        array::from_fn(|_| empty_value());
    values[0] = retro_core_option_value {
        value: v1x.as_ptr(),
        label: v1x.as_ptr(),
    };
    values[1] = retro_core_option_value {
        value: v2x.as_ptr(),
        label: v2x.as_ptr(),
    };

    let definitions = [
        retro_core_option_v2_definition {
            key: key.as_ptr(),
            desc: desc.as_ptr(),
            desc_categorized: std::ptr::null(),
            info: std::ptr::null(),
            info_categorized: std::ptr::null(),
            category_key: cat_key.as_ptr(),
            values,
            default_value: default.as_ptr(),
        },
        empty_definition(),
    ];

    let v2 = retro_core_options_v2 {
        categories: categories.as_ptr(),
        definitions: definitions.as_ptr(),
    };

    // SAFETY: both arrays are null-terminated; CStrings outlive
    // the call.
    let opts = unsafe { CoreOptions::parse_v2(&v2) };

    assert_eq!(opts.categories.len(), 1);
    assert_eq!(opts.categories[0].key, "video");
    assert_eq!(opts.categories[0].desc, "Video Settings");
    assert_eq!(opts.options.len(), 1);
    assert_eq!(opts.options[0].category.as_deref(), Some("video"));
}

#[test]
fn parse_v2_uses_categorized_fields_when_present() {
    let key = CString::new("k").unwrap();
    let plain_desc = CString::new("Plain Desc").unwrap();
    let cat_desc = CString::new("Categorized Desc").unwrap();
    let plain_info = CString::new("plain info").unwrap();
    let cat_info = CString::new("categorized info").unwrap();
    let default = CString::new("a").unwrap();
    let va = CString::new("a").unwrap();

    let mut values: [retro_core_option_value; RETRO_NUM_CORE_OPTION_VALUES_MAX] =
        array::from_fn(|_| empty_value());
    values[0] = retro_core_option_value {
        value: va.as_ptr(),
        label: va.as_ptr(),
    };

    let definitions = [
        retro_core_option_v2_definition {
            key: key.as_ptr(),
            desc: plain_desc.as_ptr(),
            desc_categorized: cat_desc.as_ptr(),
            info: plain_info.as_ptr(),
            info_categorized: cat_info.as_ptr(),
            category_key: std::ptr::null(),
            values,
            default_value: default.as_ptr(),
        },
        empty_definition(),
    ];

    let v2 = retro_core_options_v2 {
        categories: std::ptr::null(),
        definitions: definitions.as_ptr(),
    };

    // SAFETY: definitions null-terminated; CStrings outlive the call.
    let opts = unsafe { CoreOptions::parse_v2(&v2) };
    assert_eq!(opts.options[0].desc, "Categorized Desc");
    assert_eq!(opts.options[0].info, "categorized info");
}

#[test]
fn parse_v2_null_label_falls_back_to_value() {
    let key = CString::new("k").unwrap();
    let desc = CString::new("K").unwrap();
    let default = CString::new("a").unwrap();
    let va = CString::new("a").unwrap();
    let vb = CString::new("b").unwrap();

    let mut values: [retro_core_option_value; RETRO_NUM_CORE_OPTION_VALUES_MAX] =
        array::from_fn(|_| empty_value());
    // First value: null label -> fall back to value.
    values[0] = retro_core_option_value {
        value: va.as_ptr(),
        label: std::ptr::null(),
    };
    // Second value: explicit label equal to value.
    values[1] = retro_core_option_value {
        value: vb.as_ptr(),
        label: vb.as_ptr(),
    };

    let definitions = [
        retro_core_option_v2_definition {
            key: key.as_ptr(),
            desc: desc.as_ptr(),
            desc_categorized: std::ptr::null(),
            info: std::ptr::null(),
            info_categorized: std::ptr::null(),
            category_key: std::ptr::null(),
            values,
            default_value: default.as_ptr(),
        },
        empty_definition(),
    ];

    let v2 = retro_core_options_v2 {
        categories: std::ptr::null(),
        definitions: definitions.as_ptr(),
    };

    // SAFETY: well-formed definitions array; CStrings outlive the
    // call.
    let opts = unsafe { CoreOptions::parse_v2(&v2) };
    assert_eq!(opts.options[0].values[0].label, "a");
    assert_eq!(opts.options[0].values[1].label, "b");
}

#[test]
fn parse_v2_stops_at_first_null_in_inline_array() {
    // Place a value at index 0 and index 2, leave index 1 null.
    // The parser must stop at index 1 and ignore index 2 - the
    // ABI says the inline array is terminated by the first null
    // entry, not by the array bounds.
    let key = CString::new("k").unwrap();
    let desc = CString::new("K").unwrap();
    let default = CString::new("a").unwrap();
    let va = CString::new("a").unwrap();
    let vc = CString::new("c").unwrap();

    let mut values: [retro_core_option_value; RETRO_NUM_CORE_OPTION_VALUES_MAX] =
        array::from_fn(|_| empty_value());
    values[0] = retro_core_option_value {
        value: va.as_ptr(),
        label: va.as_ptr(),
    };
    // values[1] stays null (terminator).
    values[2] = retro_core_option_value {
        value: vc.as_ptr(),
        label: vc.as_ptr(),
    };

    let definitions = [
        retro_core_option_v2_definition {
            key: key.as_ptr(),
            desc: desc.as_ptr(),
            desc_categorized: std::ptr::null(),
            info: std::ptr::null(),
            info_categorized: std::ptr::null(),
            category_key: std::ptr::null(),
            values,
            default_value: default.as_ptr(),
        },
        empty_definition(),
    ];

    let v2 = retro_core_options_v2 {
        categories: std::ptr::null(),
        definitions: definitions.as_ptr(),
    };

    // SAFETY: definitions null-terminated; CStrings outlive the
    // call.
    let opts = unsafe { CoreOptions::parse_v2(&v2) };
    assert_eq!(
        opts.options[0].values.len(),
        1,
        "parser must stop at the first null entry, not continue past it"
    );
    assert_eq!(opts.options[0].values[0].value, "a");
}

#[test]
fn parse_v2_multiple_definitions_preserve_order() {
    let k1 = CString::new("a").unwrap();
    let k2 = CString::new("b").unwrap();
    let d1 = CString::new("A").unwrap();
    let d2 = CString::new("B").unwrap();
    let def = CString::new("").unwrap();

    let mk_def = |key: &CString, desc: &CString| retro_core_option_v2_definition {
        key: key.as_ptr(),
        desc: desc.as_ptr(),
        desc_categorized: std::ptr::null(),
        info: std::ptr::null(),
        info_categorized: std::ptr::null(),
        category_key: std::ptr::null(),
        values: array::from_fn(|_| empty_value()),
        default_value: def.as_ptr(),
    };

    let definitions = [mk_def(&k1, &d1), mk_def(&k2, &d2), empty_definition()];

    let v2 = retro_core_options_v2 {
        categories: std::ptr::null(),
        definitions: definitions.as_ptr(),
    };

    // SAFETY: definitions null-terminated; CStrings outlive the
    // call.
    let opts = unsafe { CoreOptions::parse_v2(&v2) };
    assert_eq!(opts.options.len(), 2);
    assert_eq!(opts.options[0].key, "a");
    assert_eq!(opts.options[1].key, "b");
}

#[test]
fn parse_v1_null_returns_default() {
    // SAFETY: null explicitly handled by parse_v1.
    let opts = unsafe { CoreOptions::parse_v1(std::ptr::null()) };
    assert!(opts.categories.is_empty());
    assert!(opts.options.is_empty());
}

#[test]
fn parse_v1_single_option() {
    let key = CString::new("k").unwrap();
    let desc = CString::new("K").unwrap();
    let info = CString::new("info").unwrap();
    let default = CString::new("x").unwrap();
    let vx = CString::new("x").unwrap();
    let vy = CString::new("y").unwrap();

    let mut values: [retro_core_option_value; RETRO_NUM_CORE_OPTION_VALUES_MAX] =
        array::from_fn(|_| empty_value());
    values[0] = retro_core_option_value {
        value: vx.as_ptr(),
        label: vx.as_ptr(),
    };
    values[1] = retro_core_option_value {
        value: vy.as_ptr(),
        label: vy.as_ptr(),
    };

    let definitions = [
        retro_core_option_definition {
            key: key.as_ptr(),
            desc: desc.as_ptr(),
            info: info.as_ptr(),
            values,
            default_value: default.as_ptr(),
        },
        empty_v1_definition(),
    ];

    // SAFETY: definitions null-terminated; CStrings outlive the
    // call.
    let opts = unsafe { CoreOptions::parse_v1(definitions.as_ptr()) };
    assert_eq!(opts.options.len(), 1);
    let o = &opts.options[0];
    assert_eq!(o.key, "k");
    assert_eq!(o.desc, "K");
    assert_eq!(o.info, "info");
    assert_eq!(o.default_value, "x");
    assert_eq!(o.values.len(), 2);
    assert_eq!(o.values[0].value, "x");
    assert_eq!(o.values[1].value, "y");
    assert!(o.category.is_none(), "V1 definitions have no categories");
}

#[test]
fn parse_v1_null_label_falls_back_to_value() {
    let key = CString::new("k").unwrap();
    let desc = CString::new("K").unwrap();
    let default = CString::new("a").unwrap();
    let va = CString::new("a").unwrap();

    let mut values: [retro_core_option_value; RETRO_NUM_CORE_OPTION_VALUES_MAX] =
        array::from_fn(|_| empty_value());
    values[0] = retro_core_option_value {
        value: va.as_ptr(),
        label: std::ptr::null(),
    };

    let definitions = [
        retro_core_option_definition {
            key: key.as_ptr(),
            desc: desc.as_ptr(),
            info: std::ptr::null(),
            values,
            default_value: default.as_ptr(),
        },
        empty_v1_definition(),
    ];

    // SAFETY: definitions null-terminated; CStrings outlive the
    // call.
    let opts = unsafe { CoreOptions::parse_v1(definitions.as_ptr()) };
    assert_eq!(opts.options[0].values[0].label, "a");
}

#[test]
fn parse_legacy_null_returns_default() {
    // SAFETY: null explicitly handled by parse_legacy.
    let opts = unsafe { CoreOptions::parse_legacy(std::ptr::null()) };
    assert!(opts.options.is_empty());
}

#[test]
fn parse_legacy_single_variable() {
    let key = CString::new("scale").unwrap();
    let value = CString::new("Scale Factor; 1x|2x|4x").unwrap();
    let vars = [
        retro_variable {
            key: key.as_ptr(),
            value: value.as_ptr(),
        },
        retro_variable {
            key: std::ptr::null(),
            value: std::ptr::null(),
        },
    ];

    // SAFETY: vars null-terminated; CStrings outlive the call.
    let opts = unsafe { CoreOptions::parse_legacy(vars.as_ptr()) };
    assert_eq!(opts.options.len(), 1);
    let o = &opts.options[0];
    assert_eq!(o.key, "scale");
    assert_eq!(o.desc, "Scale Factor");
    assert_eq!(o.info, "");
    assert_eq!(o.default_value, "1x");
    assert_eq!(o.values.len(), 3);
    assert_eq!(o.values[0].value, "1x");
    assert_eq!(o.values[1].value, "2x");
    assert_eq!(o.values[2].value, "4x");
    assert!(o.category.is_none());
}

#[test]
fn parse_legacy_trims_description_and_values() {
    let key = CString::new("k").unwrap();
    let value = CString::new("  Spaced Desc  ;  a | b | c  ").unwrap();
    let vars = [
        retro_variable {
            key: key.as_ptr(),
            value: value.as_ptr(),
        },
        retro_variable {
            key: std::ptr::null(),
            value: std::ptr::null(),
        },
    ];

    // SAFETY: vars null-terminated; CStrings outlive the call.
    let opts = unsafe { CoreOptions::parse_legacy(vars.as_ptr()) };
    assert_eq!(opts.options[0].desc, "Spaced Desc");
    assert_eq!(opts.options[0].default_value, "a");
    assert_eq!(opts.options[0].values[0].value, "a");
    assert_eq!(opts.options[0].values[1].value, "b");
    assert_eq!(opts.options[0].values[2].value, "c");
}

#[test]
fn parse_legacy_skips_malformed_entries() {
    // Entry 1: no ';' - should be skipped.
    // Entry 2: ';' followed by empty values - should be skipped.
    // Entry 3: valid - should be kept.
    let k1 = CString::new("bad1").unwrap();
    let v1 = CString::new("no semicolon here").unwrap();
    let k2 = CString::new("bad2").unwrap();
    let v2 = CString::new("Desc; ").unwrap();
    let k3 = CString::new("good").unwrap();
    let v3 = CString::new("Good Desc; x|y").unwrap();

    let vars = [
        retro_variable {
            key: k1.as_ptr(),
            value: v1.as_ptr(),
        },
        retro_variable {
            key: k2.as_ptr(),
            value: v2.as_ptr(),
        },
        retro_variable {
            key: k3.as_ptr(),
            value: v3.as_ptr(),
        },
        retro_variable {
            key: std::ptr::null(),
            value: std::ptr::null(),
        },
    ];

    // SAFETY: vars null-terminated; CStrings outlive the call.
    let opts = unsafe { CoreOptions::parse_legacy(vars.as_ptr()) };
    assert_eq!(opts.options.len(), 1);
    assert_eq!(opts.options[0].key, "good");
}

#[test]
fn parse_legacy_null_value_skipped() {
    let k1 = CString::new("skip").unwrap();
    let k2 = CString::new("keep").unwrap();
    let v2 = CString::new("Keep; a").unwrap();

    let vars = [
        retro_variable {
            key: k1.as_ptr(),
            value: std::ptr::null(),
        },
        retro_variable {
            key: k2.as_ptr(),
            value: v2.as_ptr(),
        },
        retro_variable {
            key: std::ptr::null(),
            value: std::ptr::null(),
        },
    ];

    // SAFETY: vars null-terminated; CStrings outlive the call.
    let opts = unsafe { CoreOptions::parse_legacy(vars.as_ptr()) };
    assert_eq!(opts.options.len(), 1);
    assert_eq!(opts.options[0].key, "keep");
}
