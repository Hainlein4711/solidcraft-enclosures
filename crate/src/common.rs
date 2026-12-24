use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    Field {
        field: &'static str,
        reason: String,
    },
}

pub fn field(field: &'static str, reason: impl Into<String>) -> PlanError {
    PlanError::Field {
        field,
        reason: reason.into(),
    }
}

pub fn round(v: f64) -> f64 {
    let r = (v * 1e9).round() / 1e9;
    if r == 0.0 { 0.0 } else { r }
}

pub fn number(
    params: &Value,
    key: &'static str,
    default: f64,
    range: (f64, f64),
) -> Result<f64, PlanError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => {
            let n = v.as_f64().ok_or_else(|| field(key, "must be a number"))?;
            if n.is_finite() && n >= range.0 && n <= range.1 {
                Ok(n)
            } else {
                Err(field(
                    key,
                    format!("must be between {} and {}", range.0, range.1),
                ))
            }
        }
    }
}

pub fn boolean(params: &Value, key: &'static str, default: bool) -> Result<bool, PlanError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .as_bool()
            .ok_or_else(|| field(key, "must be true or false")),
    }
}

pub fn choice(
    params: &Value,
    key: &'static str,
    default: &str,
    allowed: &[&str],
) -> Result<String, PlanError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(default.to_string()),
        Some(v) => {
            let s = v.as_str().ok_or_else(|| field(key, "must be a string"))?;
            if allowed.contains(&s) {
                Ok(s.to_string())
            } else {
                Err(field(
                    key,
                    format!("must be one of: {}", allowed.join(", ")),
                ))
            }
        }
    }
}

pub fn origin_x(measure: &Value) -> f64 {
    let max_x = measure
        .get("bodies")
        .and_then(Value::as_array)
        .and_then(|arr| {
            arr.iter()
                .filter_map(|b| b.get("bbox")?.get("max")?.get(0)?.as_f64())
                .reduce(f64::max)
        });
    round(max_x.map(|x| x + 10.0).unwrap_or(0.0))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub command: &'static str,
    pub params: Value,
    pub part: usize,
    pub creates: bool,
}

pub fn box_step(
    part: usize,
    creates: bool,
    body_name: Option<&str>,
    corner: [f64; 3],
    size: [f64; 3],
    op: Option<&str>,
) -> Step {
    let mut params = json!({
        "length": round(size[0]),
        "width": round(size[1]),
        "height": round(size[2]),
        "corner": corner.map(round),
    });
    if let Some(name) = body_name.filter(|_| creates) {
        params["body_name"] = json!(name);
    }
    if let Some(op) = op {
        params["operation"] = json!(op);
    }
    Step {
        command: "solid.box",
        params,
        part,
        creates,
    }
}

pub fn cylinder_step(
    part: usize,
    base: [f64; 3],
    diameter: f64,
    height: f64,
    op: &str,
) -> Step {
    cylinder_axis_step(part, base, diameter, height, None, op)
}

pub fn cylinder_axis_step(
    part: usize,
    base: [f64; 3],
    diameter: f64,
    height: f64,
    axis: Option<[f64; 3]>,
    op: &str,
) -> Step {
    let mut params = json!({
        "base": base.map(round),
        "diameter": round(diameter),
        "height": round(height),
        "operation": op,
    });
    if let Some(ax) = axis {
        params["axis"] = json!(ax.map(round));
    }
    Step {
        command: "solid.cylinder",
        params,
        part,
        creates: false,
    }
}

/// Width of the EN 60715 TH35 top-hat rail the clip takes.
pub const DIN_RAIL_WIDTH: f64 = 35.0;

/// Where the front of the rail sits, measured from the wall. The latch arm bends behind it.
const RAIL_FRONT: f64 = 6.5;
/// Room for the rail flange, 1.0 mm (TH35-7.5) or 1.5 mm (TH35-15) thick, without the fit clearance.
const FLANGE_SLOT: f64 = 1.3;
const HOOK_POST: f64 = 4.0;
const LATCH_JAW: f64 = 3.0;

/// Length along X to keep for `din_clip_steps`, centred on the clip: the rail pocket plus the post
/// of the fixed hook on both sides (the jaw of the spring latch is 1 mm narrower).
pub fn din_clip_span(clearance: f64) -> f64 {
    round(DIN_RAIL_WIDTH + 2.0 * (clearance + HOOK_POST))
}

/// A TH35 rail clip on the outside of a -Y wall whose outer face is at Y = 0, printed flat from
/// Z = 0 to `height`, centred on `center_x`, with the rail running along Z. The -X side has a pad
/// for the rail and a fixed hook; on the +X side a finger carries on the pad, and behind it a thin
/// arm runs along the wall to the latch jaw. Pushing the clip on turns the jaw outwards. Every
/// step joins the body of `part`.
pub fn din_clip_steps(part: usize, center_x: f64, clearance: f64, height: f64) -> Vec<Step> {
    let half = DIN_RAIL_WIDTH / 2.0 + clearance;
    // u runs along +X from the middle of the rail, v out of the wall.
    let block = |u0: f64, u1: f64, v0: f64, v1: f64| {
        box_step(
            part,
            false,
            None,
            [round(center_x + u0), round(-v1), 0.0],
            [round(u1 - u0), round(v1 - v0), height],
            Some("join"),
        )
    };
    let slot = RAIL_FRONT + FLANGE_SLOT + clearance;
    let root = 8.0;
    let nib_end = DIN_RAIL_WIDTH / 2.0 - 1.05;
    vec![
        // Fixed hook: the post and its lip behind the rail flange.
        block(-half - HOOK_POST, -half, 0.0, slot + 3.0),
        block(-half - 0.5, -half + 3.2, slot, slot + 3.0),
        // Pad the rail rests on, and the finger under its other flange.
        block(-half - 0.5, root, 0.0, RAIL_FRONT),
        block(root - 0.5, half - 0.6, 3.9, RAIL_FRONT),
        // Spring latch: arm, jaw and nib. The nib is round outside, so the rail pushes it aside.
        block(root - 0.5, half + 0.5, 1.2, 2.6),
        block(half, half + LATCH_JAW, 1.2, slot + 2.5),
        block(nib_end, half + 0.5, slot, slot + 1.25),
        cylinder_step(
            part,
            [round(center_x + nib_end + 1.25), round(-slot - 1.25), 0.0],
            2.5,
            height,
            "join",
        ),
    ]
}

/// Order-sensitive FNV-1a fingerprint of a step list, so tests can pin a known output exactly.
#[cfg(test)]
pub fn fingerprint(steps: &[Step]) -> u64 {
    let text: String = steps
        .iter()
        .map(|s| format!("{}|{}|{}|{};", s.command, s.params, s.part, s.creates))
        .collect();
    text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Callers centre the span on the clip, to keep cutouts and short boxes away from it.
    #[test]
    fn din_clip_span_covers_every_clip_box() {
        for c in [0.05, 0.25, 0.8] {
            let mut reach: f64 = 0.0;
            for s in din_clip_steps(0, 100.0, c, 18.0).iter().filter(|s| s.command == "solid.box") {
                let x = s.params["corner"][0].as_f64().unwrap();
                reach = reach.max(100.0 - x).max(x + s.params["length"].as_f64().unwrap() - 100.0);
            }
            assert!((reach - din_clip_span(c) / 2.0).abs() < 1e-3, "clearance {c}: reaches {reach}");
        }
    }
}
