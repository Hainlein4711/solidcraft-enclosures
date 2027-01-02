//! The user's saved defaults: what `save-defaults` stores and which dialog fields start with it.

use serde_json::{Map, Value, json};

use crate::common::{PlanError, field};

include!(concat!(env!("OUT_DIR"), "/fields.rs"));

/// The entry that saves the defaults.
pub const ENTRY: &str = "save-defaults";
/// Where they are stored.
pub const KEY: &str = "box-defaults";
/// The choice that leaves a box its own default, as 0 does for a number.
const OWN: &str = "own";

/// A saved default, and the entry and field that start with it.
const USES: &[(&str, &str, &str)] = &[
    ("wall", "split-box", "wall"),
    ("wall", "snap-box", "wall"),
    ("wall", "sliding-lid-box", "wall"),
    ("wall", "hinged-box", "wall"),
    ("wall", "din-enclosure", "wall"),
    ("fit_clearance", "split-box", "clearance"),
    ("fit_clearance", "snap-box", "clearance"),
    ("fit_clearance", "sliding-lid-box", "clearance"),
    ("fit_clearance", "din-enclosure", "clearance"),
    ("hinge_clearance", "hinged-box", "clearance"),
    ("screw_style", "split-box", "screw_style"),
];

/// The smallest value other than 0 that at least one box takes.
const SMALLEST: &[(&str, f64)] = &[("wall", 1.4), ("fit_clearance", 0.05), ("hinge_clearance", 0.1)];

fn range(entry: &str, key: &str) -> Option<(f64, f64)> {
    RANGES
        .iter()
        .find(|(e, k, ..)| *e == entry && *k == key)
        .map(|(_, _, min, max)| (*min, *max))
}

/// Whether the dialog of `entry` takes `value` in its field `key`.
fn accepts(entry: &str, key: &str, value: &Value) -> bool {
    match value {
        Value::Number(n) => range(entry, key)
            .zip(n.as_f64())
            .is_some_and(|((min, max), n)| n >= min && n <= max),
        Value::String(s) => CHOICES
            .iter()
            .any(|(e, k, choice)| *e == entry && *k == key && choice == s),
        _ => false,
    }
}

fn keeps_own(value: &Value) -> bool {
    value.as_f64() == Some(0.0) || value.as_str() == Some(OWN)
}

/// The settings to store.
pub fn to_store(params: &Value) -> Result<Value, PlanError> {
    let params = params
        .as_object()
        .ok_or_else(|| field("params", "must be an object"))?;
    let mut out = Map::new();
    for (entry, key, _) in TITLES.iter().filter(|(entry, ..)| *entry == ENTRY) {
        let Some(value) = params.get(*key).filter(|v| !v.is_null()) else {
            continue;
        };
        if !accepts(entry, key, value) {
            return Err(field(key, "is outside the range of this setting"));
        }
        if let Some((_, min)) = SMALLEST.iter().find(|(k, _)| k == key)
            && value.as_f64().is_some_and(|n| n != 0.0 && n < *min)
        {
            return Err(field(key, format!("must be 0 or at least {min} mm")));
        }
        out.insert((*key).to_string(), value.clone());
    }
    Ok(Value::Object(out))
}

/// Names the saved default. The field may hold another value, as after Edit Last Part, so the text
/// has to be right either way.
fn hint(value: &Value) -> String {
    match value.as_f64() {
        Some(n) => format!("Your saved default: {n} mm."),
        None => "New boxes start with your saved default.".to_string(),
    }
}

/// What the dialog of `entry` starts with instead of its own defaults.
pub fn patches(entry: &str, saved: &Value) -> Value {
    let mut out = Map::new();
    if entry == ENTRY {
        for (key, value) in saved.as_object().into_iter().flatten() {
            if accepts(entry, key, value) {
                out.insert(key.clone(), json!({ "default": value }));
            }
        }
        return Value::Object(out);
    }
    for (key, _, target) in USES.iter().filter(|(_, e, _)| *e == entry) {
        let Some(value) = saved.get(*key).filter(|v| !keeps_own(v)) else {
            continue;
        };
        let patch = if accepts(entry, target, value) {
            json!({ "default": value, "hint": hint(value) })
        } else {
            json!({ "hint": "Your saved default is outside this box's range." })
        };
        out.insert((*target).to_string(), patch);
    }
    Value::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choices(entry: &str, key: &str) -> Vec<&'static str> {
        CHOICES.iter().filter(|c| c.0 == entry && c.1 == key && c.2 != OWN).map(|c| c.2).collect()
    }

    #[test]
    fn every_use_names_a_saved_setting_and_a_field_of_the_same_kind() {
        for (key, entry, target) in USES {
            let numbers = range(ENTRY, key).is_some() && range(entry, target).is_some();
            let same_choices =
                !choices(ENTRY, key).is_empty() && choices(ENTRY, key) == choices(entry, target);
            assert!(numbers || same_choices, "{key} -> {entry}.{target}");
        }
    }

    #[test]
    fn every_saved_setting_is_used() {
        for (_, key, _) in TITLES.iter().filter(|(entry, ..)| *entry == ENTRY) {
            assert!(USES.iter().any(|(k, ..)| k == key), "{key}");
        }
    }

    #[test]
    fn the_smallest_values_fit_at_least_one_box() {
        for (key, min) in SMALLEST {
            let lowest = USES
                .iter()
                .filter(|(k, ..)| k == key)
                .filter_map(|(_, entry, target)| range(entry, target))
                .map(|(low, _)| low)
                .fold(f64::INFINITY, f64::min);
            assert_eq!(lowest, *min, "{key}");
        }
    }

    #[test]
    fn nothing_saved_changes_nothing() {
        for (_, entry, _) in USES {
            assert_eq!(patches(entry, &Value::Null), json!({}));
        }
    }

    #[test]
    fn saved_values_reach_the_boxes() {
        let saved = to_store(&json!({
            "wall": 3.0, "fit_clearance": 0.35, "hinge_clearance": 0.45, "screw_style": "self-tap-m3"
        }))
        .unwrap();
        for entry in ["split-box", "snap-box", "sliding-lid-box", "din-enclosure"] {
            let patch = patches(entry, &saved);
            assert_eq!(patch["wall"]["default"], 3.0, "{entry}");
            assert_eq!(patch["clearance"]["default"], 0.35, "{entry}");
        }
        let hinged = patches("hinged-box", &saved);
        assert_eq!(hinged["wall"]["default"], 3.0);
        assert_eq!(hinged["clearance"]["default"], 0.45);
        assert_eq!(patches("split-box", &saved)["screw_style"]["default"], "self-tap-m3");
        assert!(patches("snap-box", &saved).get("screw_style").is_none());
        assert_eq!(patches(ENTRY, &saved)["fit_clearance"]["default"], 0.35);
        // The hint stays true when the field holds another value.
        assert_eq!(patches("snap-box", &saved)["wall"]["hint"], "Your saved default: 3 mm.");
        assert_eq!(hinged["clearance"]["hint"], "Your saved default: 0.45 mm.");
    }

    #[test]
    fn a_value_outside_a_box_s_range_only_gives_a_hint() {
        let saved = to_store(&json!({"wall": 1.4})).unwrap();
        assert_eq!(patches("split-box", &saved)["wall"]["default"], 1.4);
        // The sliding lid's grooves need 1.7 mm.
        let sliding = patches("sliding-lid-box", &saved);
        assert!(sliding["wall"].get("default").is_none() && sliding["wall"].get("hint").is_some());
    }

    #[test]
    fn zero_and_own_keep_the_box_s_own_default() {
        let saved = to_store(&json!({
            "wall": 0, "fit_clearance": 0.0, "hinge_clearance": 0, "screw_style": "own"
        }))
        .unwrap();
        for (_, entry, _) in USES {
            assert_eq!(patches(entry, &saved), json!({}), "{entry}");
        }
    }

    #[test]
    fn bad_settings_are_refused() {
        for bad in [
            json!({"wall": 0.8}),
            json!({"wall": 9}),
            json!({"wall": "2"}),
            json!({"fit_clearance": 0.01}),
            json!({"hinge_clearance": 0.05}),
            json!({"screw_style": "m5"}),
            json!([]),
        ] {
            assert!(to_store(&bad).is_err(), "{bad}");
        }
    }
}
