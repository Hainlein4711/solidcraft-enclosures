#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

mod common;
mod cutouts;
#[cfg(test)]
mod probe;
mod din_enclosure;
mod hinged_box;
mod sliding_box;
mod snap_box;
mod split_box;

#[cfg(target_arch = "wasm32")]
mod component {
    wit_bindgen::generate!({ path: "wit", world: "command-plugin" });

    use craft::plugin::commands;
    use craft::plugin::types::{FieldFailure, PluginError};
    use exports::craft::plugin::entry::Guest;
    use serde_json::{Value, json};

    use crate::common::{self, PlanError, Step};
    use crate::din_enclosure;
    use crate::hinged_box;
    use crate::sliding_box;
    use crate::snap_box;
    use crate::split_box;

    struct Plugin;

    impl Guest for Plugin {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            let params: Value =
                serde_json::from_str(&params).map_err(|e| invalid("params", e.to_string()))?;
            let result = match entry.as_str() {
                "split-box" => run_split(&params),
                "snap-box" => run_snap(&params),
                "din-enclosure" => run_din(&params),
                "sliding-lid-box" => run_sliding(&params),
                "hinged-box" => run_hinged(&params),
                other => Err(invalid("entry", format!("unknown entry: {other}"))),
            };
            if result.is_ok() {
                let _ = commands::run("view.fit", "{}");
            }
            result
        }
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

    fn invalid(field: &str, reason: impl Into<String>) -> PluginError {
        PluginError::InvalidInput(FieldFailure {
            field: field.into(),
            reason: reason.into(),
        })
    }

    export!(Plugin);
}
