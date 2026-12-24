use serde_json::{Value, json};

use crate::common::{PlanError, Step, boolean, box_step, cylinder_step, field, number, round};

const OVERRUN: f64 = 1.0;
const LID_GAP: f64 = 12.0;
/// How far a mounting ear reaches beyond its end wall.
const EAR_REACH: f64 = 11.0;

pub const BASE: &str = "Snap box base";
pub const LID: &str = "Snap box lid";

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub inner_length: f64,
    pub inner_width: f64,
    pub inner_height: f64,
    pub wall: f64,
    pub clearance: f64,
    pub lid_lip: f64,
    pub vents: bool,
    pub mount_ears: bool,
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    let inner_length = number(params, "inner_length", 70.0, (25.0, 250.0))?;
    let inner_width = number(params, "inner_width", 45.0, (25.0, 200.0))?;
    let inner_height = number(params, "inner_height", 25.0, (12.0, 120.0))?;
    let wall = number(params, "wall", 2.2, (1.4, 6.0))?;
    let clearance = number(params, "clearance", 0.25, (0.05, 0.8))?;
    let lid_lip = number(params, "lid_lip", 3.5, (2.0, 10.0))?;
    let vents = boolean(params, "vents", false)?;
    let mount_ears = boolean(params, "mount_ears", false)?;

    Ok(Request {
        inner_length,
        inner_width,
        inner_height,
        wall,
        clearance,
        lid_lip,
        vents,
        mount_ears,
    })
}

#[cfg(test)]
pub fn steps(r: &Request, origin_x: f64) -> Vec<Step> {
    steps_with_preview(r, origin_x, false)
}

pub fn steps_with_preview(r: &Request, origin_x: f64, preview: bool) -> Vec<Step> {
    let ol = round(r.inner_length + 2.0 * r.wall);
    let ow = round(r.inner_width + 2.0 * r.wall);
    let bh = round(r.wall + r.inner_height);
    // The ears reach beyond the end walls: keep the usual gaps to earlier bodies and the lid.
    let reach = if r.mount_ears { EAR_REACH } else { 0.0 };
    let origin_x = round(origin_x + reach);
    let mut out = Vec::new();

    // Base
    out.push(box_step(0, true, Some(BASE), [origin_x, 0.0, 0.0], [ol, ow, bh], None));
    out.push(box_step(
        0,
        false,
        None,
        [round(origin_x + r.wall), r.wall, r.wall],
        [r.inner_length, r.inner_width, round(r.inner_height + OVERRUN)],
        Some("cut"),
    ));

    // Snap catch windows on long walls (Y = 0 and Y = ow - wall)
    let tab_w = 14.0_f64.min(r.inner_length * 0.35);
    let win_w = round(tab_w + 2.0 * r.clearance);
    let win_h = 3.0;
    let win_z = round(bh - 5.0);
    let wx = round(origin_x + (ol - win_w) / 2.0);
    out.push(box_step(0, false, None, [wx, -OVERRUN, win_z], [win_w, ow + 2.0 * OVERRUN, win_h], Some("cut")));

    if r.mount_ears {
        let ear_w = EAR_REACH;
        let ear_d = ow.min(24.0);
        let ear_y = round((ow - ear_d) / 2.0);
        for ex in [round(origin_x - ear_w), round(origin_x + ol)] {
            out.push(box_step(0, false, None, [ex, ear_y, 0.0], [ear_w, ear_d, r.wall], Some("join")));
            out.push(cylinder_step(0, [round(ex + ear_w / 2.0), round(ow / 2.0), -OVERRUN], 4.2, r.wall + 2.0 * OVERRUN, "cut"));
        }
    }

    if r.vents && r.inner_height >= 16.0 {
        let slots = if preview { 2_usize } else { 4_usize };
        let slot_w = 2.8;
        let pitch = 8.0;
        let span = (slots - 1) as f64 * pitch + slot_w;
        let sy0 = (ow - span) / 2.0;
        for i in 0..slots {
            let sy = round(sy0 + i as f64 * pitch);
            out.push(box_step(0, false, None, [round(origin_x - OVERRUN), sy, round(r.wall + 4.0)], [ol + 2.0 * OVERRUN, slot_w, round(r.inner_height - 9.0)], Some("cut")));
        }
    }

    // Lid laid flat beside base
    let lx0 = round(origin_x + ol + LID_GAP + reach);
    out.push(box_step(1, true, Some(LID), [lx0, 0.0, 0.0], [ol, ow, r.wall], None));
    let rim_l = round(r.inner_length - 2.0 * r.clearance);
    let rim_w = round(r.inner_width - 2.0 * r.clearance);
    let rim_t = 1.8_f64.min(r.wall);
    let rim_x = round(lx0 + r.wall + r.clearance);
    let rim_y = round(r.wall + r.clearance);
    out.push(box_step(1, false, None, [rim_x, rim_y, r.wall], [rim_l, rim_w, r.lid_lip], Some("join")));
    out.push(box_step(
        1,
        false,
        None,
        [round(rim_x + rim_t), round(rim_y + rim_t), r.wall],
        [round(rim_l - 2.0 * rim_t), round(rim_w - 2.0 * rim_t), round(r.lid_lip + OVERRUN)],
        Some("cut"),
    ));

    // 2 Cantilever snap tabs with outward catch nubs
    let tx = round(lx0 + (ol - tab_w) / 2.0);
    let tab_h = 6.2;
    for ty in [rim_y, round(rim_y + rim_w - rim_t)] {
        out.push(box_step(1, false, None, [tx, ty, r.wall], [tab_w, rim_t, tab_h], Some("join")));
    }
    // Outward catch nubs
    out.push(box_step(1, false, None, [tx, round(rim_y - 1.0), round(r.wall + tab_h - 2.2)], [tab_w, 1.0, 2.2], Some("join")));
    out.push(box_step(1, false, None, [tx, round(rim_y + rim_w), round(r.wall + tab_h - 2.2)], [tab_w, 1.0, 2.2], Some("join")));

    out
}

pub fn reply(r: &Request, base: &str, lid: &str) -> Value {
    json!({
        "base": base,
        "lid": lid,
        "outer_mm": [round(r.inner_length + 2.0 * r.wall), round(r.inner_width + 2.0 * r.wall), round(2.0 * r.wall + r.inner_height)],
        "notes": [
            "Screwless snap-fit enclosure; base and lid print flat on Z = 0 without supports.",
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_snap_box() {
        let r = request(&json!({"vents": true})).unwrap();
        assert_eq!(steps(&r, 0.0).iter().filter(|x| x.creates).count(), 2);
    }

    #[test]
    fn mounting_ears_keep_the_gaps_to_earlier_bodies_and_the_lid() {
        let r = request(&json!({"mount_ears": true})).unwrap();
        let ol = round(r.inner_length + 2.0 * r.wall);
        let s = steps(&r, 100.0);
        let corner = |x: &Step| x.params["corner"][0].as_f64().unwrap();
        let made: Vec<f64> = s.iter().filter(|x| x.creates).map(corner).collect();
        assert_eq!(made[0] - EAR_REACH, 100.0);
        assert_eq!(round(made[1] - (made[0] + ol + EAR_REACH)), LID_GAP);
    }
}
