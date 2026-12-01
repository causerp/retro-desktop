//! Core option parsing from libretro C structs. Three formats: V2
//! (SET_CORE_OPTIONS_V2/_INTL), V1 (SET_CORE_OPTIONS/_INTL), Legacy
//! (SET_VARIABLES). V2 adds categories; V1/V2 use an inline
//! `values[128]` terminated by `{ NULL, NULL }`; Legacy is
//! `"Desc; V1|V2|..."`. A `NULL` or empty `label` collapses to
//! `label = value` at parse time so every consumer inherits the
//! fallback.

#[cfg(test)]
mod tests;

use crate::bindings::*;
use std::ffi::CStr;

#[derive(Debug, Clone)]
pub struct CoreOptionValue {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct CoreOption {
    pub key: String,
    pub desc: String,
    pub info: String,
    pub default_value: String,
    pub values: Vec<CoreOptionValue>,
    pub category: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CoreCategory {
    pub key: String,
    pub desc: String,
}

#[derive(Debug, Clone, Default)]
pub struct CoreOptions {
    pub categories: Vec<CoreCategory>,
    pub options: Vec<CoreOption>,
}

/// # Safety
/// `ptr` must be null or point to a NUL-terminated C string.
unsafe fn c_str_to_string(ptr: *const std::ffi::c_char) -> String {
    if ptr.is_null() {
        String::new()
    } else {
        // SAFETY: `ptr` is non-null and NUL-terminated per contract.
        unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned()
    }
}

/// Read one option value pair, applying "empty label = value".
///
/// # Safety
/// `val.value` and `val.label` must be valid for this call (true
/// during `env_callback`).
unsafe fn read_option_value(val: &retro_core_option_value) -> CoreOptionValue {
    // SAFETY: Both pointers were handed to us by the core in an
    // options array; null is fine (`c_str_to_string` handles it) and
    // non-null is NUL-terminated per the ABI. Both stay valid for the
    // duration of `env_callback`, which is where this helper is only
    // ever called from.
    let (value_str, label_str) =
        unsafe { (c_str_to_string(val.value), c_str_to_string(val.label)) };
    let label = if label_str.is_empty() {
        value_str.clone()
    } else {
        label_str
    };
    CoreOptionValue {
        value: value_str,
        label,
    }
}

impl CoreOptions {
    /// # Safety
    /// `ptr` must be a valid `retro_core_options_v2` with
    /// NUL-terminated `categories` / `definitions`.
    pub unsafe fn parse_v2(ptr: *const retro_core_options_v2) -> Self {
        if ptr.is_null() {
            return Self::default();
        }

        let mut result = Self::default();
        // SAFETY: `ptr` is non-null and valid per contract.
        let v2 = unsafe { &*ptr };

        if !v2.categories.is_null() {
            let mut i = 0;
            loop {
                // SAFETY: Null-terminated array.
                let cat = unsafe { &*v2.categories.add(i) };
                if cat.key.is_null() {
                    break;
                }
                result.categories.push(CoreCategory {
                    // SAFETY: libretro guarantees a NUL-terminated C string when key is non-null.
                    key: unsafe { c_str_to_string(cat.key) },
                    // SAFETY: libretro guarantees a NUL-terminated C string when key is non-null.
                    desc: unsafe { c_str_to_string(cat.desc) },
                });
                i += 1;
            }
        }

        if !v2.definitions.is_null() {
            let mut i = 0;
            loop {
                // SAFETY: Null-terminated array.
                let def = unsafe { &*v2.definitions.add(i) };
                if def.key.is_null() {
                    break;
                }

                let desc = if !def.desc_categorized.is_null() {
                    // SAFETY: Non-null, NUL-terminated per libretro ABI.
                    unsafe { c_str_to_string(def.desc_categorized) }
                } else {
                    // SAFETY: Null-tolerant helper; non-null is NUL-terminated per ABI.
                    unsafe { c_str_to_string(def.desc) }
                };

                let info = if !def.info_categorized.is_null() {
                    // SAFETY: Non-null, NUL-terminated per libretro ABI.
                    unsafe { c_str_to_string(def.info_categorized) }
                } else {
                    // SAFETY: Null-tolerant helper; non-null is NUL-terminated per ABI.
                    unsafe { c_str_to_string(def.info) }
                };

                let category = if def.category_key.is_null() {
                    None
                } else {
                    // SAFETY: Null-tolerant; non-null is NUL-terminated per ABI.
                    Some(unsafe { c_str_to_string(def.category_key) })
                };

                let mut values = Vec::new();
                for val in def.values.iter().take(RETRO_NUM_CORE_OPTION_VALUES_MAX) {
                    if val.value.is_null() {
                        break;
                    }
                    // SAFETY: `val` belongs to the core's options array,
                    // which is valid for this call.
                    values.push(unsafe { read_option_value(val) });
                }

                result.options.push(CoreOption {
                    // SAFETY: Non-null, NUL-terminated per libretro ABI.
                    key: unsafe { c_str_to_string(def.key) },
                    desc,
                    info,
                    // SAFETY: Null-tolerant; non-null is NUL-terminated per ABI.
                    default_value: unsafe { c_str_to_string(def.default_value) },
                    values,
                    category,
                });
                i += 1;
            }
        }

        result
    }

    /// # Safety
    /// `ptr` must be null or point to a null-terminated array of
    /// `retro_core_option_definition`.
    pub unsafe fn parse_v1(ptr: *const retro_core_option_definition) -> Self {
        if ptr.is_null() {
            return Self::default();
        }
        let mut result = Self::default();
        let mut i = 0;
        loop {
            // SAFETY: Null-terminated array per libretro ABI.
            let def = unsafe { &*ptr.add(i) };
            if def.key.is_null() {
                break;
            }

            // SAFETY: Null-tolerant helper; non-null is NUL-terminated per ABI.
            let desc = unsafe { c_str_to_string(def.desc) };
            // SAFETY: Null-tolerant helper; non-null is NUL-terminated per ABI.
            let info = unsafe { c_str_to_string(def.info) };

            let mut values = Vec::new();
            for val in def.values.iter().take(RETRO_NUM_CORE_OPTION_VALUES_MAX) {
                if val.value.is_null() {
                    break;
                }
                // SAFETY: `val` belongs to the core's options array,
                // which is valid for this call.
                values.push(unsafe { read_option_value(val) });
            }

            result.options.push(CoreOption {
                // SAFETY: Non-null, NUL-terminated per ABI.
                key: unsafe { c_str_to_string(def.key) },
                desc,
                info,
                // SAFETY: Null-tolerant; non-null is NUL-terminated.
                default_value: unsafe { c_str_to_string(def.default_value) },
                values,
                category: None,
            });
            i += 1;
        }
        result
    }

    /// # Safety
    /// `ptr` must be null or point to a null-terminated array of
    /// `retro_variable` structs.
    pub unsafe fn parse_legacy(ptr: *const retro_variable) -> Self {
        if ptr.is_null() {
            return Self::default();
        }
        let mut result = Self::default();
        let mut i = 0;
        loop {
            // SAFETY: Null-terminated array of `retro_variable`.
            let var = unsafe { &*ptr.add(i) };
            if var.key.is_null() {
                break;
            }
            // SAFETY: Null-tolerant; non-null is NUL-terminated.
            let key = unsafe { c_str_to_string(var.key) };

            if var.value.is_null() {
                i += 1;
                continue;
            }
            // SAFETY: Null-tolerant; non-null is NUL-terminated.
            let value_str = unsafe { c_str_to_string(var.value) };

            let Some((desc, values_str)) = value_str.split_once(';') else {
                i += 1;
                continue;
            };
            let desc = desc.trim().to_string();
            let value_parts: Vec<&str> = values_str
                .split('|')
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .collect();
            if value_parts.is_empty() {
                i += 1;
                continue;
            }

            let default_value = value_parts[0].to_string();
            let values: Vec<CoreOptionValue> = value_parts
                .iter()
                .map(|s| CoreOptionValue {
                    value: s.to_string(),
                    label: s.to_string(),
                })
                .collect();

            result.options.push(CoreOption {
                key,
                desc,
                info: String::new(),
                default_value,
                values,
                category: None,
            });
            i += 1;
        }
        result
    }
}
