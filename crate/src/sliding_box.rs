use serde_json::{Value, json};

use crate::common::{PlanError, Step, boolean, box_step, field, number, round};

const OVERRUN: f64 = 1.0;
const LID_GAP: f64 = 12.0;
const TOP_RAIL_H: f64 = 1.8;

pub const BASE: &str = "Sliding box";
pub const LID: &str = "Sliding lid";

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub inner_length: f64,
    pub inner_width: f64,
    pub inner_height: f64,
    pub wall: f64,
    pub lid_thickness: f64,
    pub clearance: f64,
    pub vents: bool,
    pub thumb_notch: bool,
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    let inner_length = number(params, "inner_length", 80.0, (25.0, 300.0))?;
    let inner_width = number(params, "inner_width", 55.0, (25.0, 250.0))?;
    let inner_height = number(params, "inner_height", 30.0, (10.0, 150.0))?;
    let wall = number(params, "wall", 2.4, (1.7, 8.0))?;
    let lid_thickness = number(params, "lid_thickness", 2.2, (1.4, 6.0))?;
    let clearance = number(params, "clearance", 0.25, (0.05, 0.8))?;
    let vents = boolean(params, "vents", false)?;
    let thumb_notch = boolean(params, "thumb_notch", true)?;

    let slot_depth = (wall * 0.5).max(1.0);
    if wall - slot_depth < 0.7 {
        return Err(field("wall", "must be at least 1.7 mm for side slide grooves"));
    }

    Ok(Request {
        inner_length,
        inner_width,
        inner_height,
        wall,
        lid_thickness,
        clearance,
        vents,
        thumb_notch,
    })
}

#[cfg(test)]
pub fn steps(r: &Request, origin_x: f64) -> Vec<Step> {
    steps_with_preview(r, origin_x, false)
}

pub fn steps_with_preview(r: &Request, origin_x: f64, preview: bool) -> Vec<Step> {
    let ol = round(r.inner_length + 2.0 * r.wall);
    let ow = round(r.inner_width + 2.0 * r.wall);
    let slot_depth = round((r.wall * 0.5).min(r.wall - 0.8));
    let slot_h = round(r.lid_thickness + 2.0 * r.clearance);
    let bh = round(r.wall + r.inner_height + slot_h + TOP_RAIL_H);
    let mut out = Vec::new();

    // 1. Box body (Part 0)
    out.push(box_step(0, true, Some(BASE), [origin_x, 0.0, 0.0], [ol, ow, bh], None));

    // Main interior cavity (up to lid bottom)
    out.push(box_step(
        0,
        false,
        None,
        [round(origin_x + r.wall), r.wall, r.wall],
        [r.inner_length, r.inner_width, round(r.inner_height + OVERRUN)],
        Some("cut"),
    ));

    // Side slide grooves open at -X front wall, stopping at +X rear wall
    let groove_w = round(r.inner_width + 2.0 * slot_depth);
    let groove_y = round(r.wall - slot_depth);
    let groove_z = round(r.wall + r.inner_height);
    let groove_l = round(r.wall + r.inner_length + OVERRUN);
    out.push(box_step(
        0,
        false,
        None,
        [round(origin_x - OVERRUN), groove_y, groove_z],
        [groove_l, groove_w, slot_h],
        Some("cut"),
    ));

    // Top opening between retaining rails
    out.push(box_step(
        0,
        false,
        None,
        [round(origin_x - OVERRUN), r.wall, round(groove_z + slot_h - 0.2)],
        [groove_l, r.inner_width, round(TOP_RAIL_H + 0.2 + OVERRUN)],
        Some("cut"),
    ));

    // Optional side vents
    if r.vents && r.inner_height >= 14.0 {
        let slots = if preview { 3_usize } else { 5_usize };
        let slot_w = 3.0;
        let pitch = ((r.inner_length - 20.0) / slots as f64).min(12.0);
        if pitch >= 5.5 {
            let span = (slots - 1) as f64 * pitch + slot_w;
            let sx0 = origin_x + (ol - span) / 2.0;
            let sz0 = r.wall + 4.0;
            let sh = (r.inner_height - 8.0).min(16.0);
            for i in 0..slots {
                let sx = round(sx0 + i as f64 * pitch);
                out.push(box_step(
                    0,
                    false,
                    None,
                    [sx, -OVERRUN, sz0],
                    [slot_w, ow + 2.0 * OVERRUN, sh],
                    Some("cut"),
                ));
            }
        }
    }

    // 2. Sliding lid (Part 1) flat on Z = 0
    let lx0 = round(origin_x + ol + LID_GAP);
    let lid_l = round(r.inner_length + r.wall - r.clearance);
    let lid_w = round(r.inner_width + 2.0 * (slot_depth - r.clearance));
    out.push(box_step(
        1,
        true,
        Some(LID),
        [lx0, 0.0, 0.0],
        [lid_l, lid_w, r.lid_thickness],
        None,
    ));

    if r.thumb_notch && lid_l >= 24.0 && lid_w >= 20.0 {
        let nw = 8.0_f64.min(lid_l * 0.2);
        let nl = (lid_w * 0.45).min(24.0);
        let nd = (r.lid_thickness * 0.4).clamp(0.6, 1.2);
        out.push(box_step(
            1,
            false,
            None,
            [round(lx0 + 4.0), round((lid_w - nl) / 2.0), round(r.lid_thickness - nd)],
            [nw, nl, round(nd + OVERRUN)],
            Some("cut"),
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
            round(r.wall + r.inner_height + r.lid_thickness + 2.0 * r.clearance + TOP_RAIL_H)
        ],
        "notes": [
            "Box and sliding lid are placed side-by-side on Z = 0; print without supports.",
            "Slide the lid into the front (-X) groove until it meets the rear wall.",
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thinnest_wall_takes_the_slide_grooves() {
        // The grooves are at least 1 mm deep and need 0.7 mm behind them: 1.7 mm is the
        // thinnest wall (also the schema minimum), and the refusal names that number.
        assert!(request(&json!({"wall": 1.7})).is_ok());
        let err = request(&json!({"wall": 1.65})).err().map(|e| format!("{e:?}"));
        assert!(err.as_deref().is_some_and(|e| e.contains("1.7")), "{err:?}");
    }

    #[test]
    fn builds_sliding_box() {
        let r = request(&json!({"vents": true, "thumb_notch": true})).unwrap();
        let s = steps(&r, 0.0);
        assert_eq!(s.iter().filter(|x| x.creates).count(), 2);
        assert!(s.len() >= 6);
    }
}
