use serde_json::{Value, json};

use crate::common::{
    PlanError, Step, boolean, box_step, choice, cylinder_axis_step, cylinder_step, field, number,
    round,
};

const OVERRUN: f64 = 1.0;
const LID_GAP: f64 = 12.0;

pub const BASE: &str = "Enclosure base";
pub const LID: &str = "Enclosure lid";

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub inner_length: f64,
    pub inner_width: f64,
    pub inner_height: f64,
    pub wall: f64,
    pub base_thickness: f64,
    pub lid_thickness: f64,
    pub lip_height: f64,
    pub clearance: f64,
    pub screw_style: String,
    pub mount_ears: bool,
    pub vents: bool,
    pub pcb_preset: String,
    pub pcb_x_pitch: f64,
    pub pcb_y_pitch: f64,
    pub standoff_height: f64,
    pub cable_hole_diameter: f64,
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    let inner_length = number(params, "inner_length", 90.0, (25.0, 300.0))?;
    let inner_width = number(params, "inner_width", 60.0, (25.0, 250.0))?;
    let inner_height = number(params, "inner_height", 35.0, (12.0, 150.0))?;
    let wall = number(params, "wall", 2.4, (1.4, 8.0))?;
    let base_thickness = number(params, "base_thickness", 2.4, (1.4, 8.0))?;
    let lid_thickness = number(params, "lid_thickness", 2.4, (1.4, 8.0))?;
    let lip_height = number(params, "lip_height", 3.0, (1.5, 10.0))?;
    let clearance = number(params, "clearance", 0.25, (0.05, 0.8))?;
    let screw_style = choice(params, "screw_style", "heat-set-m3", &["heat-set-m3", "self-tap-m3", "none"])?;
    let mount_ears = boolean(params, "mount_ears", false)?;
    let vents = boolean(params, "vents", false)?;
    let pcb_preset = choice(
        params,
        "pcb_preset",
        "none",
        &["none", "rpi", "rpi-zero", "rpi-pico", "esp32-devkit", "arduino-uno", "arduino-nano", "custom"],
    )?;
    let custom_x = number(params, "pcb_x_pitch", 58.0, (10.0, 250.0))?;
    let custom_y = number(params, "pcb_y_pitch", 49.0, (10.0, 200.0))?;
    let standoff_height = number(params, "standoff_height", 5.0, (2.0, 25.0))?;
    let cable_hole_diameter = number(params, "cable_hole_diameter", 0.0, (0.0, 40.0))?;

    let (pcb_x_pitch, pcb_y_pitch) = match pcb_preset.as_str() {
        "rpi" => (58.0, 49.0),
        "rpi-zero" => (58.0, 23.0),
        "rpi-pico" => (47.0, 11.4),
        "esp32-devkit" => (46.0, 23.0),
        "arduino-uno" => (66.0, 53.3),
        "arduino-nano" => (40.6, 15.2),
        "custom" => (custom_x, custom_y),
        _ => (0.0, 0.0),
    };

    if pcb_preset != "none" && (pcb_x_pitch + 10.0 > inner_length || pcb_y_pitch + 10.0 > inner_width) {
        return Err(field("pcb_preset", "PCB mounting pattern does not fit inside inner dimensions"));
    }
    if lip_height >= inner_height - 2.0 {
        return Err(field("lip_height", "must be less than inner height minus 2 mm"));
    }
    if cable_hole_diameter > 0.0 && cable_hole_diameter < 2.0 {
        return Err(field("cable_hole_diameter", "must be 0 (none) or at least 2 mm"));
    }
    if cable_hole_diameter > inner_height - 4.0 || cable_hole_diameter > inner_width - 4.0 {
        return Err(field("cable_hole_diameter", "must leave at least 2 mm clearance around the hole"));
    }

    Ok(Request {
        inner_length,
        inner_width,
        inner_height,
        wall,
        base_thickness,
        lid_thickness,
        lip_height,
        clearance,
        screw_style,
        mount_ears,
        vents,
        pcb_preset,
        pcb_x_pitch,
        pcb_y_pitch,
        standoff_height,
        cable_hole_diameter,
    })
}

pub fn steps(r: &Request, origin_x: f64) -> Vec<Step> {
    let ol = round(r.inner_length + 2.0 * r.wall);
    let ow = round(r.inner_width + 2.0 * r.wall);
    let bh = round(r.base_thickness + r.inner_height);
    let mut out = Vec::new();

    // 1. Base (Part 0)
    out.push(box_step(0, true, Some(BASE), [origin_x, 0.0, 0.0], [ol, ow, bh], None));
    // Hollow interior
    out.push(box_step(
        0,
        false,
        None,
        [round(origin_x + r.wall), r.wall, r.base_thickness],
        [r.inner_length, r.inner_width, round(r.inner_height + OVERRUN)],
        Some("cut"),
    ));

    // Corner screw bosses
    let boss_d = 7.6;
    let boss_off = round(r.wall + boss_d * 0.45);
    let boss_h = round(r.inner_height - r.lip_height - r.clearance);
    let screw_corners = [
        [round(origin_x + boss_off), boss_off],
        [round(origin_x + ol - boss_off), boss_off],
        [round(origin_x + ol - boss_off), round(ow - boss_off)],
        [round(origin_x + boss_off), round(ow - boss_off)],
    ];
    if r.screw_style != "none" && boss_h >= 4.0 {
        let hole_d = if r.screw_style == "heat-set-m3" { 4.0 } else { 2.7 };
        for [bx, by] in screw_corners {
            out.push(cylinder_step(0, [bx, by, r.base_thickness], boss_d, boss_h, "join"));
            out.push(cylinder_step(
                0,
                [bx, by, round(r.base_thickness + (boss_h - 8.0).max(1.0))],
                hole_d,
                9.0,
                "cut",
            ));
        }
    }

    // Optional PCB standoffs
    if r.pcb_preset != "none" {
        let cx = round(origin_x + ol / 2.0);
        let cy = round(ow / 2.0);
        let dx = round(r.pcb_x_pitch / 2.0);
        let dy = round(r.pcb_y_pitch / 2.0);
        for [sx, sy] in [
            [cx - dx, cy - dy],
            [cx + dx, cy - dy],
            [cx + dx, cy + dy],
            [cx - dx, cy + dy],
        ] {
            out.push(cylinder_step(0, [round(sx), round(sy), r.base_thickness], 6.0, r.standoff_height, "join"));
            out.push(cylinder_step(0, [round(sx), round(sy), round(r.base_thickness + 0.8)], 2.6, r.standoff_height, "cut"));
        }
    }

    // Optional side mounting ears
    if r.mount_ears {
        let ear_w = 12.0;
        let ear_d = ow.min(28.0);
        let ear_y = round((ow - ear_d) / 2.0);
        for ex in [round(origin_x - ear_w), round(origin_x + ol)] {
            out.push(box_step(0, false, None, [ex, ear_y, 0.0], [ear_w, ear_d, r.base_thickness], Some("join")));
            out.push(cylinder_step(0, [round(ex + ear_w / 2.0), round(ow / 2.0), -OVERRUN], 4.5, r.base_thickness + 2.0 * OVERRUN, "cut"));
        }
    }

    // Optional ventilation slots on long walls
    if r.vents && r.inner_height >= 16.0 {
        let slots = 6_usize;
        let slot_w = 3.0;
        let pitch = ((r.inner_length - 24.0) / slots as f64).min(12.0);
        if pitch >= 5.5 {
            let span = (slots - 1) as f64 * pitch + slot_w;
            let sx0 = origin_x + (ol - span) / 2.0;
            let sz0 = r.base_thickness + 5.0;
            let sh = (r.inner_height - 11.0).min(18.0);
            for i in 0..slots {
                let sx = round(sx0 + i as f64 * pitch);
                out.push(box_step(0, false, None, [sx, -OVERRUN, sz0], [slot_w, ow + 2.0 * OVERRUN, sh], Some("cut")));
            }
        }
    }

    // Optional cable / gland pass-through hole on +X end wall
    if r.cable_hole_diameter >= 2.0 {
        out.push(cylinder_axis_step(
            0,
            [round(origin_x + ol - r.wall - OVERRUN), round(ow / 2.0), round(r.base_thickness + r.inner_height / 2.0)],
            r.cable_hole_diameter,
            round(r.wall + 2.0 * OVERRUN),
            Some([1.0, 0.0, 0.0]),
            "cut",
        ));
    }

    // 2. Lid (Part 1) laid flat next to base on Z = 0
    let lx0 = round(origin_x + ol + LID_GAP);
    out.push(box_step(1, true, Some(LID), [lx0, 0.0, 0.0], [ol, ow, r.lid_thickness], None));

    // Inner alignment rim on lid (+Z)
    let rim_l = round(r.inner_length - 2.0 * r.clearance);
    let rim_w = round(r.inner_width - 2.0 * r.clearance);
    let rim_t = 1.8_f64.min(r.wall);
    let rim_x = round(lx0 + r.wall + r.clearance);
    let rim_y = round(r.wall + r.clearance);
    out.push(box_step(1, false, None, [rim_x, rim_y, r.lid_thickness], [rim_l, rim_w, r.lip_height], Some("join")));
    out.push(box_step(
        1,
        false,
        None,
        [round(rim_x + rim_t), round(rim_y + rim_t), r.lid_thickness],
        [round(rim_l - 2.0 * rim_t), round(rim_w - 2.0 * rim_t), round(r.lip_height + OVERRUN)],
        Some("cut"),
    ));

    // Lid corner screw holes
    if r.screw_style != "none" && boss_h >= 4.0 {
        for [bx, by] in screw_corners {
            let lhx = round(lx0 + (bx - origin_x));
            out.push(cylinder_step(1, [lhx, by, -OVERRUN], 3.4, r.lid_thickness + r.lip_height + 2.0 * OVERRUN, "cut"));
        }
    }

    out
}

pub fn reply(r: &Request, base: &str, lid: &str) -> Value {
    json!({
        "base": base,
        "lid": lid,
        "outer_mm": [round(r.inner_length + 2.0 * r.wall), round(r.inner_width + 2.0 * r.wall), round(r.base_thickness + r.inner_height + r.lid_thickness)],
        "screw_style": r.screw_style,
        "pcb_preset": r.pcb_preset,
        "notes": [
            "Base and lid are placed side-by-side on Z = 0; print without supports.",
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_split_box_variants() {
        let r = request(&json!({"pcb_preset": "rpi", "vents": true, "mount_ears": true})).unwrap();
        assert_eq!(steps(&r, 0.0).iter().filter(|x| x.creates).count(), 2);
        assert!(request(&json!({"inner_length": 25.0, "pcb_preset": "rpi"})).is_err());
    }
}
