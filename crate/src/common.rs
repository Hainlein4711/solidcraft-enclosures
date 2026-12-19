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

/// Length along X that `din_clip_steps` occupies: the rail pocket plus the fixed hook (4 mm)
/// on one side and the spring latch (1.5 mm gap + 2.2 mm) on the other.
pub fn din_clip_span(clearance: f64) -> f64 {
    round(DIN_RAIL_WIDTH + 2.0 * clearance + 4.0 + 1.5 + 2.2)
}

/// A TH35 rail clip on the outside of a -Y wall whose outer face is at Y = 0, printed flat from
/// Z = 0 to `height`: a fixed hook on the -X side and a spring latch on the +X side, centred on
/// `center_x`, with the rail running along Z. Every box joins the body of `part`.
pub fn din_clip_steps(part: usize, center_x: f64, clearance: f64, height: f64) -> Vec<Step> {
    let pocket = round(DIN_RAIL_WIDTH + 2.0 * clearance);
    let x_left = round(center_x - pocket / 2.0);
    let x_right = round(center_x + pocket / 2.0);
    vec![
        // Fixed hook: a post standing out of the wall and its lip reaching over the rail edge.
        box_step(part, false, None, [round(x_left - 4.0), -8.5, 0.0], [4.0, 8.5, height], Some("join")),
        box_step(part, false, None, [x_left, -8.5, 0.0], [3.0, 3.0, height], Some("join")),
        // Spring latch: a thinner post that flexes, and its lip.
        box_step(part, false, None, [round(x_right + 1.5), -8.0, 0.0], [2.2, 8.0, height], Some("join")),
        box_step(part, false, None, [round(x_right - 1.0), -8.0, 0.0], [2.5, 2.5, height], Some("join")),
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

    #[test]
    fn din_clip_matches_the_v0_2_din_enclosure_clip() {
        // The four boxes din-enclosure 0.2.0 built for its defaults (outer length 74.8 mm, clearance 0.25).
        let expected = vec![
            box_step(0, false, None, [15.65, -8.5, 0.0], [4.0, 8.5, 18.0], Some("join")),
            box_step(0, false, None, [19.65, -8.5, 0.0], [3.0, 3.0, 18.0], Some("join")),
            box_step(0, false, None, [56.65, -8.0, 0.0], [2.2, 8.0, 18.0], Some("join")),
            box_step(0, false, None, [54.15, -8.0, 0.0], [2.5, 2.5, 18.0], Some("join")),
        ];
        assert_eq!(din_clip_steps(0, 37.4, 0.25, 18.0), expected);
    }

    #[test]
    fn din_clip_span_covers_every_clip_box() {
        for c in [0.05, 0.25, 0.8] {
            let steps = din_clip_steps(0, 0.0, c, 10.0);
            let min = steps.iter().filter_map(|s| s.params["corner"][0].as_f64()).fold(f64::MAX, f64::min);
            let max = steps
                .iter()
                .filter_map(|s| Some(s.params["corner"][0].as_f64()? + s.params["length"].as_f64()?))
                .fold(f64::MIN, f64::max);
            assert!((max - min - din_clip_span(c)).abs() < 1e-9, "clearance {c}");
        }
    }
}
