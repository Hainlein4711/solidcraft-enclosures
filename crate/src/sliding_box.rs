use serde_json::{Value, json};

use crate::common::{PlanError, Step, boolean, box_step, field, number, round};
use crate::cutouts::{self, Cutout, EDGE, Face, Rect, Rib, Shell};

const OVERRUN: f64 = 1.0;
const LID_GAP: f64 = 12.0;
const TOP_RAIL_H: f64 = 1.8;
/// No cutouts in the lid: it slides over the front wall, which a part under it would hit.
const CUTOUT_FACES: [&str; 4] = ["front", "back", "left", "right"];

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
    pub cutouts: Vec<Cutout>,
}

impl Request {
    /// The ventilation slots in both side walls as (x, z) corner and size.
    fn vent_slots(&self, preview: bool) -> Vec<([f64; 2], [f64; 2])> {
        if !self.vents || self.inner_height < 14.0 {
            return Vec::new();
        }
        let ol = round(self.inner_length + 2.0 * self.wall);
        let slots = if preview { 3_usize } else { 5_usize };
        let slot_w = 3.0;
        let pitch = ((self.inner_length - 20.0) / slots as f64).min(12.0);
        if pitch < 5.5 {
            return Vec::new();
        }
        let span = (slots - 1) as f64 * pitch + slot_w;
        let x0 = (ol - span) / 2.0;
        let height = (self.inner_height - 8.0).min(16.0);
        (0..slots)
            .map(|i| ([x0 + i as f64 * pitch, self.wall + 4.0], [slot_w, height]))
            .collect()
    }

    /// Where a cutout may go on a wall, in box coordinates (the box's -X/-Y/bottom corner is 0).
    fn face(&self, name: &str) -> Face {
        let end = matches!(name, "front" | "back");
        let length = round(if end { self.inner_width } else { self.inner_length } + 2.0 * self.wall);
        // From above the floor to below the lid and its grooves.
        let z = [self.wall + EDGE, self.wall + self.inner_height - EDGE];
        Face {
            center: [length / 2.0, self.wall + self.inner_height / 2.0],
            area: Rect { min: [self.wall + EDGE, z[0]], max: [length - self.wall - EDGE, z[1]] },
            obstacles: if end { Vec::new() } else { cutouts::slot_obstacles(&self.vent_slots(false)) },
        }
    }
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

    let cutouts = cutouts::request(params, &CUTOUT_FACES)?;

    let r = Request {
        inner_length,
        inner_width,
        inner_height,
        wall,
        lid_thickness,
        clearance,
        vents,
        thumb_notch,
        cutouts,
    };
    cutouts::check_all(&r.cutouts, |name| r.face(name))?;
    let outer = [round(r.inner_length + 2.0 * r.wall), round(r.inner_width + 2.0 * r.wall)];
    cutouts::check_ribs(&r.cutouts, outer, &[], |name| r.face(name), |_| Rib::on_wall(r.wall, r.wall))?;
    Ok(r)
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
    for ([sx, sz], [sw, sh]) in r.vent_slots(preview) {
        out.push(box_step(
            0,
            false,
            None,
            [round(origin_x + sx), -OVERRUN, sz],
            [sw, ow + 2.0 * OVERRUN, sh],
            Some("cut"),
        ));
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

    // Cutouts, last so that nothing fills them again
    let shell = Shell { origin_x, outer: [ol, ow], wall: r.wall };
    for c in &r.cutouts {
        out.extend(cutouts::wall_steps(0, c, &r.face(&c.face), &shell));
    }
    for c in r.cutouts.iter().filter(|c| c.has_rib()) {
        out.extend(Rib::on_wall(r.wall, r.wall).steps(0, c, &r.face(&c.face), &shell));
    }

    out
}

pub fn reply(r: &Request, base: &str, lid: &str) -> Value {
    let mut v = json!({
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
    });
    cutouts::add_to_reply(&mut v, &r.cutouts, |name| r.face(name));
    v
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

#[cfg(test)]
mod output_pins {
    use super::*;
    use crate::common::fingerprint;

    /// Designs made before the box had cutouts must come out unchanged.
    #[test]
    fn output_without_cutouts_is_unchanged() {
        let cases = [
            json!({}),
            json!({"vents": true}),
            json!({"inner_length": 25.0, "inner_width": 25.0, "inner_height": 10.0, "wall": 1.7, "thumb_notch": false}),
            json!({"inner_length": 300.0, "inner_width": 250.0, "inner_height": 150.0, "wall": 8.0, "vents": true}),
        ];
        let got: Vec<u64> = cases.iter().map(|p| fingerprint(&steps(&request(p).unwrap(), 137.5))).collect();
        assert_eq!(got, vec![14754511478373068468, 15021695899990008747, 15288895411774850407, 16247880464467806346]);
    }
}

#[cfg(test)]
mod cutout_tests {
    use super::*;
    use crate::probe::{Model, X, Y, Z};

    fn field_of(params: Value) -> &'static str {
        match request(&params) {
            Err(PlanError::Field { field, .. }) => field,
            Ok(_) => "accepted",
        }
    }

    /// Whether the middle of each face lets a straight line through, in the order asked for.
    fn open(params: Value, faces: &[&str]) -> Vec<bool> {
        let r = request(&params).unwrap();
        let s = steps(&r, 0.0);
        let (base, lid) = (Model::new(&s, 0), Model::new(&s, 1));
        let (ol, ow) = (r.inner_length + 2.0 * r.wall, r.inner_width + 2.0 * r.wall);
        let z = r.wall + r.inner_height / 2.0;
        let deep = r.wall + 0.5;
        faces
            .iter()
            .map(|f| match *f {
                "front" => base.clear([-0.2, ow / 2.0, z], X, deep),
                "back" => base.clear([ol - r.wall - 0.2, ow / 2.0, z], X, deep),
                "left" => base.clear([ol / 2.0, -0.2, z], Y, deep),
                "right" => base.clear([ol / 2.0, ow - r.wall - 0.2, z], Y, deep),
                _ => lid.clear([ol + LID_GAP + ol / 2.0, ow / 2.0, -0.2], Z, deep),
            })
            .collect()
    }

    #[test]
    fn a_cutout_opens_its_own_face_only() {
        let all = ["front", "back", "left", "right", "lid"];
        for face in &all[..4] {
            let got = open(json!({"cutout_1": "button-16", "cutout_1_face": face}), &all);
            assert_eq!(got, all.map(|f| f == *face), "{face}");
        }
    }

    #[test]
    fn cutouts_that_hit_something_are_field_errors() {
        assert_eq!(field_of(json!({"cutout_1": "usb-c", "cutout_1_face": "lid"})), "cutout_1_face");
        assert_eq!(field_of(json!({"cutout_1": "usb-c", "cutout_1_face": "left", "vents": true})), "cutout_1");
        assert_eq!(field_of(json!({"cutout_1": "usb-c", "vents": true})), "accepted");
        // Below the lid, not through its grooves.
        assert_eq!(field_of(json!({"cutout_1": "usb-c", "cutout_1_up": 10.0})), "accepted");
        assert_eq!(field_of(json!({"cutout_1": "usb-c", "cutout_1_up": 10.5})), "cutout_1");
    }

    #[test]
    fn hostile_params_never_panic() {
        for v in [json!(null), json!(1e308), json!(-1e308), json!("lid"), json!([1]), json!(150.0), json!(true)] {
            for key in ["cutout_1", "cutout_1_face", "cutout_1_across", "cutout_1_up", "cutout_1_width", "cutout_1_height", "inner_height", "wall"] {
                for face in cutouts::FACES {
                    let mut p = json!({"cutout_1": "custom-rect", "cutout_1_face": face});
                    p[key] = v.clone();
                    if let Ok(r) = request(&p) {
                        assert!(!steps(&r, 0.0).is_empty());
                    }
                }
            }
        }
    }
}
