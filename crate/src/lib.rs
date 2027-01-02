#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

mod battery;
mod common;
mod cutouts;
mod defaults;
#[cfg(test)]
mod probe;
mod din_enclosure;
mod hinged_box;
mod host;
mod sliding_box;
mod snap_box;
mod split_box;

#[cfg(target_arch = "wasm32")]
mod component {
    wit_bindgen::generate!({ path: "wit", world: "command-dialog-plugin" });

    use craft::plugin::{forms, storage, user_storage};
    use craft::plugin::types::{FieldFailure, PluginError};
    use exports::craft::plugin::dialog_provider;
    use exports::craft::plugin::entry::Guest;
    use serde_json::{Value, json};

    use crate::common::{self, PlanError, Step};
    use crate::defaults;
    use crate::din_enclosure;
    use crate::hinged_box;
    use crate::host;
    use crate::sliding_box;
    use crate::snap_box;
    use crate::split_box;

    /// The host's commands, with a free name for every new named body.
    mod commands {
        use std::cell::RefCell;

        use super::craft::plugin::commands;
        use super::{PluginError, Value, json};
        use crate::host;

        thread_local! {
            /// This run's last `inspect.measure` reply: the names the design has.
            static MEASURED: RefCell<Option<String>> = const { RefCell::new(None) };
        }

        /// Forgets the last run's design.
        pub fn start() {
            MEASURED.set(None);
        }

        pub fn run(command: &str, args: &str) -> Result<String, PluginError> {
            if command == "inspect.measure" {
                let reply = commands::run(command, args)?;
                MEASURED.set(Some(reply.clone()));
                return Ok(reply);
            }
            if !args.contains("\"body_name\"") {
                return commands::run(command, args);
            }
            let mut call: Value = super::parse(args)?;
            if MEASURED.with_borrow(Option::is_none) {
                run("inspect.measure", "{}")?;
            }
            if let Some(wanted) = call["body_name"].as_str() {
                let name = MEASURED.with_borrow(|reply| {
                    host::free_name(wanted, reply.as_deref().unwrap_or_default())
                });
                call["body_name"] = json!(name);
            }
            commands::run(command, &call.to_string())
        }
    }

    struct Plugin;

    impl Guest for Plugin {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            commands::start();
            let params: Value =
                serde_json::from_str(&params).map_err(|e| invalid("params", e.to_string()))?;
            let result = match entry.as_str() {
                "split-box" => run_split(&params),
                "snap-box" => run_snap(&params),
                "din-enclosure" => run_din(&params),
                "sliding-lid-box" => run_sliding(&params),
                "hinged-box" => run_hinged(&params),
                "edit-last" => run_edit_last(),
                "save-defaults" => run_save_defaults(&params),
                other => Err(invalid("entry", format!("unknown entry: {other}"))),
            };
            if result.is_ok() && !matches!(entry.as_str(), "edit-last" | "save-defaults") {
                let _ = commands::run("view.fit", "{}");
                if !is_preview() {
                    let saved = json!({ "entry": entry, "params": params });
                    let _ = storage::put_blob("last_run.json", saved.to_string().as_bytes(), false, false);
                }
            }
            result.map_err(|e| name_field(&entry, e))
        }
    }

    impl dialog_provider::Guest for Plugin {
        fn update_fields(entry: String, _values: String) -> Result<String, PluginError> {
            let saved = match user_storage::get(defaults::KEY)? {
                Some(text) => parse(&text)?,
                None => Value::Null,
            };
            Ok(defaults::patches(&entry, &saved).to_string())
        }
    }

    fn run_save_defaults(params: &Value) -> Result<String, PluginError> {
        let saved = defaults::to_store(params).map_err(from_plan)?;
        user_storage::set(defaults::KEY, &saved.to_string())?;
        Ok(json!({"saved": true, "defaults": saved}).to_string())
    }

    fn is_preview() -> bool {
        commands::run("plugin.preview", "{}")
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.get("preview")?.as_bool())
            .unwrap_or(false)
    }

    fn run_steps(steps: &[Step], fallbacks: &[&str]) -> Result<Vec<String>, PluginError> {
        let mut names: Vec<String> = fallbacks.iter().map(|s| (*s).to_string()).collect();
        for step in steps {
            let mut call = step.params.clone();
            if !step.creates
                && let Some(target) = names.get(step.part)
            {
                call["targets"] = json!([target]);
            }
            let reply = commands::run(step.command, &call.to_string())?;
            if step.creates
                && let Some(slot) = names.get_mut(step.part)
            {
                *slot = created(&reply, slot);
            }
        }
        Ok(names)
    }

    fn run_split(params: &Value) -> Result<String, PluginError> {
        let r = split_box::request(params).map_err(from_plan)?;
        let origin = common::origin_x(&parse(&commands::run("inspect.measure", "{}")?)?);
        let preview = is_preview();
        let names = run_steps(
            &split_box::steps_with_preview(&r, origin, preview),
            &[
                split_box::BASE,
                split_box::LID,
                split_box::FRONT_PANEL,
                split_box::BACK_PANEL,
            ],
        )?;
        let panel_count = match r.end_panels.as_str() {
            "front" => 1,
            "front-back" => 2,
            _ => 0,
        };
        let panels: Vec<String> = names.iter().skip(2).take(panel_count).cloned().collect();
        let base = names.first().map_or(split_box::BASE, String::as_str);
        let lid = names.get(1).map_or(split_box::LID, String::as_str);
        Ok(split_box::reply(&r, base, lid, &panels).to_string())
    }

    fn run_snap(params: &Value) -> Result<String, PluginError> {
        let r = snap_box::request(params).map_err(from_plan)?;
        let origin = common::origin_x(&parse(&commands::run("inspect.measure", "{}")?)?);
        let preview = is_preview();
        let names = run_steps(&snap_box::steps_with_preview(&r, origin, preview), &[snap_box::BASE, snap_box::LID])?;
        Ok(snap_box::reply(&r, &names[0], &names[1]).to_string())
    }

    fn run_din(params: &Value) -> Result<String, PluginError> {
        let r = din_enclosure::request(params).map_err(from_plan)?;
        let origin = common::origin_x(&parse(&commands::run("inspect.measure", "{}")?)?);
        let preview = is_preview();
        let names = run_steps(
            &din_enclosure::steps_with_preview(&r, origin, preview),
            &[din_enclosure::BASE, din_enclosure::LID],
        )?;
        Ok(din_enclosure::reply(&r, &names[0], &names[1]).to_string())
    }

    fn run_sliding(params: &Value) -> Result<String, PluginError> {
        let r = sliding_box::request(params).map_err(from_plan)?;
        let origin = common::origin_x(&parse(&commands::run("inspect.measure", "{}")?)?);
        let preview = is_preview();
        let names = run_steps(
            &sliding_box::steps_with_preview(&r, origin, preview),
            &[sliding_box::BASE, sliding_box::LID],
        )?;
        Ok(sliding_box::reply(&r, &names[0], &names[1]).to_string())
    }

    fn run_hinged(params: &Value) -> Result<String, PluginError> {
        let r = hinged_box::request(params).map_err(from_plan)?;
        let origin = common::origin_x(&parse(&commands::run("inspect.measure", "{}")?)?);
        let names = run_steps(
            &hinged_box::steps(&r, origin),
            &[hinged_box::BASE, hinged_box::LID],
        )?;
        Ok(hinged_box::reply(&r, &names[0], &names[1]).to_string())
    }

    fn run_edit_last() -> Result<String, PluginError> {
        let Ok(bytes) = storage::get_blob(None, "last_run.json", 0, 1_048_576) else {
            return Err(invalid(
                "edit-last",
                "no previous enclosure found in this design yet: create an enclosure first",
            ));
        };
        if bytes.is_empty() {
            return Err(invalid(
                "edit-last",
                "no previous enclosure found in this design yet: create an enclosure first",
            ));
        }
        let text = String::from_utf8(bytes)
            .map_err(|e| invalid("edit-last", format!("invalid stored UTF-8: {e}")))?;
        let saved: Value = serde_json::from_str(&text)
            .map_err(|e| invalid("edit-last", format!("invalid stored JSON: {e}")))?;
        let entry = saved
            .get("entry")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| invalid("edit-last", "stored run has no entry name"))?;
        let params = saved.get("params").cloned().unwrap_or_else(|| json!({}));
        match forms::open(entry, &params.to_string()) {
            Ok(()) => Ok(json!({"opened": true, "entry": entry, "params": params}).to_string()),
            Err(_) => Ok(json!({
                "opened": false,
                "entry": entry,
                "params": params,
                "note": "Run Edit Last Part interactively in SolidCraft to reopen the pre-filled dialog."
            })
            .to_string()),
        }
    }

    fn created(reply: &str, fallback: &str) -> String {
        serde_json::from_str::<Value>(reply)
            .ok()
            .and_then(|v| {
                v.get("created_bodies")?
                    .get(0)?
                    .as_str()
                    .map(str::to_string)
            })
            .unwrap_or_else(|| fallback.to_string())
    }

    fn parse(text: &str) -> Result<Value, PluginError> {
        serde_json::from_str(text).map_err(|e| invalid("reply", e.to_string()))
    }

    fn from_plan(e: PlanError) -> PluginError {
        match e {
            PlanError::Field { field, reason } => invalid(field, reason),
        }
    }

    /// The error with its field's dialog title in the text.
    fn name_field(entry: &str, error: PluginError) -> PluginError {
        match error {
            PluginError::InvalidInput(FieldFailure { field, reason }) => {
                let reason = host::explain(entry, &field, &reason);
                PluginError::InvalidInput(FieldFailure { field, reason })
            }
            other => other,
        }
    }

    fn invalid(field: &str, reason: impl Into<String>) -> PluginError {
        PluginError::InvalidInput(FieldFailure {
            field: field.into(),
            reason: reason.into(),
        })
    }

    export!(Plugin);
}
