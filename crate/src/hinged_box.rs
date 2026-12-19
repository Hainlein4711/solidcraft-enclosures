use serde_json::{Value, json};

use crate::common::{
    PlanError, Step, boolean, box_step, cylinder_axis_step, field, number, round,
};

const OVERRUN: f64 = 1.0;
const LID_GAP: f64 = 14.0;

pub const BASE: &str = "Hinged box base";
pub const LID: &str = "Hinged box lid";

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub inner_length: f64,
    pub inner_width: f64,
    pub inner_height: f64,
    pub wall: f64,
    pub lid_height: f64,
    pub pin_diameter: f64,
    pub knuckles: usize,
    pub clearance: f64,
    pub latch: bool,
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    let inner_length = number(params, "inner_length", 80.0, (30.0, 260.0))?;
    let inner_width = number(params, "inner_width", 55.0, (25.0, 220.0))?;
    let inner_height = number(params, "inner_height", 24.0, (10.0, 120.0))?;
    let wall = number(params, "wall", 2.4, (1.6, 8.0))?;
    let lid_height = number(params, "lid_height", 10.0, (6.0, 60.0))?;
    let pin_diameter = number(params, "pin_diameter", 2.0, (1.5, 5.0))?;
    let knuckles_raw = match params.get("knuckles") {
        None | Some(Value::Null) => 5,
        Some(v) => v
            .as_i64()
            .ok_or_else(|| field("knuckles", "must be a whole number"))?,
    };
    if !(3..=9).contains(&knuckles_raw) || knuckles_raw % 2 == 0 {
        return Err(field("knuckles", "must be an odd number between 3 and 9 (3, 5, 7, or 9)"));
    }
    let knuckles = knuckles_raw as usize;
    let clearance = number(params, "clearance", 0.3, (0.1, 0.8))?;
    let latch = boolean(params, "latch", true)?;

    let min_knuckle_len = knuckles as f64 * 6.0 + (knuckles - 1) as f64 * clearance;
    if inner_length < min_knuckle_len {
        return Err(field(
            "inner_length",
            format!("must be at least {min_knuckle_len:.1} mm for {knuckles} knuckles"),
        ));
    }

    Ok(Request {
        inner_length,
        inner_width,
        inner_height,
        wall,
        lid_height,
        pin_diameter,
        knuckles,
        clearance,
        latch,
    })
}

pub fn steps(r: &Request, origin_x: f64) -> Vec<Step> {
    let ol = round(r.inner_length + 2.0 * r.wall);
    let ow = round(r.inner_width + 2.0 * r.wall);
    let bh = round(r.wall + r.inner_height);
    let lh = round(r.wall + r.lid_height);
    let knuckle_od = round((r.pin_diameter + 3.6).max(6.0));
    let knuckle_r = round(knuckle_od / 2.0);
    let pin_bore = round(r.pin_diameter + 2.0 * r.clearance);

    let span = round(ol - 4.0);
    let total_gaps = (r.knuckles - 1) as f64 * r.clearance;
    let seg_w = round((span - total_gaps) / r.knuckles as f64);
    let x_start = round(origin_x + 2.0);

    let mut out = Vec::new();

    // 1. Base (Part 0)
    out.push(box_step(0, true, Some(BASE), [origin_x, 0.0, 0.0], [ol, ow, bh], None));
    out.push(box_step(
        0,
        false,
        None,
        [round(origin_x + r.wall), r.wall, r.wall],
        [r.inner_length, r.inner_width, round(r.inner_height + OVERRUN)],
        Some("cut"),
    ));

    // Base knuckles on +Y rear wall (even indices: 0, 2, 4, ...)
    for i in (0..r.knuckles).step_by(2) {
        let kx = round(x_start + i as f64 * (seg_w + r.clearance));
        // Support column from Z = 0 up to hinge center so it prints support-free
        out.push(box_step(
            0,
            false,
            None,
            [kx, round(ow - 0.5), 0.0],
            [seg_w, round(knuckle_r + 0.5), bh],
            Some("join"),
        ));
        out.push(cylinder_axis_step(
            0,
            [kx, round(ow + knuckle_r), bh],
            knuckle_od,
            seg_w,
            Some([1.0, 0.0, 0.0]),
            "join",
        ));
        out.push(cylinder_axis_step(
            0,
            [round(kx - OVERRUN), round(ow + knuckle_r), bh],
            pin_bore,
            round(seg_w + 2.0 * OVERRUN),
            Some([1.0, 0.0, 0.0]),
            "cut",
        ));
    }

    // Optional front latch catch ledge on base (-Y wall)
    if r.latch {
        let latch_w = (ol * 0.28).clamp(12.0, 26.0);
        let lx = round(origin_x + (ol - latch_w) / 2.0);
        out.push(box_step(
            0,
            false,
            None,
            [lx, -2.0, round(bh - 5.0)],
            [latch_w, 2.5, 3.0],
            Some("join"),
        ));
    }

    // 2. Lid (Part 1) flat on Z = 0 next to base
    let lx0 = round(origin_x + ol + LID_GAP);
    let lid_x_start = round(lx0 + 2.0);
    out.push(box_step(1, true, Some(LID), [lx0, 0.0, 0.0], [ol, ow, lh], None));
    out.push(box_step(
        1,
        false,
        None,
        [round(lx0 + r.wall), r.wall, r.wall],
        [r.inner_length, r.inner_width, round(r.lid_height + OVERRUN)],
        Some("cut"),
    ));

    // Lid knuckles on +Y rear wall (odd indices: 1, 3, ...)
    for i in (1..r.knuckles).step_by(2) {
        let kx = round(lid_x_start + i as f64 * (seg_w + r.clearance));
        out.push(box_step(
            1,
            false,
            None,
            [kx, round(ow - 0.5), 0.0],
            [seg_w, round(knuckle_r + 0.5), lh],
            Some("join"),
        ));
        out.push(cylinder_axis_step(
            1,
            [kx, round(ow + knuckle_r), lh],
            knuckle_od,
            seg_w,
            Some([1.0, 0.0, 0.0]),
            "join",
        ));
        out.push(cylinder_axis_step(
            1,
            [round(kx - OVERRUN), round(ow + knuckle_r), lh],
            pin_bore,
            round(seg_w + 2.0 * OVERRUN),
            Some([1.0, 0.0, 0.0]),
            "cut",
        ));
    }

    // Optional front latch tab on lid (-Y wall)
    if r.latch {
        let latch_w = (ol * 0.28).clamp(12.0, 26.0);
        let lx = round(lx0 + (ol - latch_w) / 2.0);
        let tab_h = 6.5;
        out.push(box_step(
            1,
            false,
            None,
            [lx, -3.8, round(lh - 2.0)],
            [latch_w, 4.3, 2.0],
            Some("join"),
        ));
        out.push(box_step(
            1,
            false,
            None,
            [lx, -3.8, lh],
            [latch_w, 1.8, tab_h],
            Some("join"),
        ));
    }

    out
}

pub fn reply(r: &Request, base: &str, lid: &str) -> Value {
    json!({
        "base": base,
        "lid": lid,
        "outer_mm": [
            round(r.inner_length + 2.0 * r.wall),
            round(r.inner_width + 2.0 * r.wall),
            round(2.0 * r.wall + r.inner_height + r.lid_height)
        ],
        "pin_diameter": r.pin_diameter,
        "knuckles": r.knuckles,
        "notes": [
            "Base and lid are placed side-by-side on Z = 0; print without supports.",
            "Align the rear knuckles and push a piece of 1.75 mm filament or an M2/M3 pin through the hinge bore.",
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_hinged_box() {
        let r = request(&json!({"knuckles": 5, "latch": true})).unwrap();
        let s = steps(&r, 0.0);
        assert_eq!(s.iter().filter(|x| x.creates).count(), 2);
        assert!(request(&json!({"knuckles": 4})).is_err());
    }
}
