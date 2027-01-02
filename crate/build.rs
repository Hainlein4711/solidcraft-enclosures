//! Writes the titles, ranges and choices of every entry's fields from plugin.json into `titles.rs`
//! and `fields.rs`, so an error message names a field the way the dialog does and saved defaults
//! stay in range.

use std::{env, fs, path::Path};

use serde_json::Value;

const MANIFEST: &str = "../enclosures/plugin.json";

fn main() {
    println!("cargo:rerun-if-changed={MANIFEST}");
    println!("cargo:rerun-if-changed=build.rs");
    let text = fs::read_to_string(MANIFEST).expect("read plugin.json");
    let manifest: Value = serde_json::from_str(&text).expect("parse plugin.json");
    let entries = manifest.pointer("/runtime/entries").and_then(Value::as_array);
    let mut rows = String::new();
    let mut ranges = String::new();
    let mut choices = String::new();
    for entry in entries.into_iter().flatten() {
        let name = entry["name"].as_str().expect("entry name");
        let fields = entry.pointer("/input_schema/properties").and_then(Value::as_object);
        for (key, schema) in fields.into_iter().flatten() {
            let shared = schema["$ref"]
                .as_str()
                .and_then(|path| manifest.pointer(path.trim_start_matches('#')));
            let title = schema["title"].as_str().or_else(|| shared?["title"].as_str());
            if let Some(title) = title {
                rows.push_str(&format!("    ({name:?}, {key:?}, {title:?}),\n"));
            }
            if let (Some(min), Some(max)) = (schema["minimum"].as_f64(), schema["maximum"].as_f64()) {
                ranges.push_str(&format!("    ({name:?}, {key:?}, {min:?}, {max:?}),\n"));
            }
            for choice in schema["oneOf"].as_array().into_iter().flatten() {
                if let Some(value) = choice["const"].as_str() {
                    choices.push_str(&format!("    ({name:?}, {key:?}, {value:?}),\n"));
                }
            }
        }
    }
    let titles = format!("pub const TITLES: &[(&str, &str, &str)] = &[\n{rows}];\n");
    let limits = format!(
        "use crate::host::TITLES;\n\n\
         const RANGES: &[(&str, &str, f64, f64)] = &[\n{ranges}];\n\n\
         const CHOICES: &[(&str, &str, &str)] = &[\n{choices}];\n"
    );
    let out = env::var("OUT_DIR").expect("OUT_DIR");
    fs::write(Path::new(&out).join("titles.rs"), titles).expect("write titles.rs");
    fs::write(Path::new(&out).join("fields.rs"), limits).expect("write fields.rs");
}
