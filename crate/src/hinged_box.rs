use serde_json::{Value, json};

use crate::common::{
    PlanError, Step, boolean, box_step, cylinder_axis_step, field, number, round,
};
use crate::cutouts::{self, Cutout, EDGE, Face, Rect, Rib, Shell, Turned};

const OVERRUN: f64 = 1.0;
const LID_GAP: f64 = 14.0;
/// How far the lid's latch tab hangs down over the base wall.
const LATCH_TAB: f64 = 6.5;
/// No cutouts in the +Y wall: the hinge covers it.
const CUTOUT_FACES: [&str; 4] = ["front", "back", "left", "lid"];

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
    pub cutouts: Vec<Cutout>,
}

impl Request {
    fn latch_width(&self) -> f64 {
        (round(self.inner_length + 2.0 * self.wall) * 0.28).clamp(12.0, 26.0)
    }

    /// Where a cutout may go on a face, in box coordinates (the box's -X/-Y/bottom corner is 0).
    fn face(&self, name: &str) -> Face {
        let ol = round(self.inner_length + 2.0 * self.wall);
        let ow = round(self.inner_width + 2.0 * self.wall);
        let side = self.wall + EDGE;
        if name == "lid" {
            return Face {
                center: [ol / 2.0, ow / 2.0],
                area: Rect { min: [side, side], max: [ol - side, ow - side] },
                obstacles: Vec::new(),
            };
        }
        let rim = self.wall + self.inner_height;
        let mut obstacles = Vec::new();
        if name == "left" && self.latch {
            let half = self.latch_width() / 2.0;
            let latch = Rect { min: [ol / 2.0 - half, rim - LATCH_TAB], max: [ol / 2.0 + half, rim] };
            obstacles.push((latch, "latch"));
        }
        let length = if name == "left" { ol } else { ow };
        Face {
            center: [length / 2.0, self.wall + self.inner_height / 2.0],
            area: Rect { min: [side, side], max: [length - side, rim - EDGE] },
            obstacles,
        }
    }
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

    let cutouts = cutouts::request(params, &CUTOUT_FACES)?;

    let r = Request {
        inner_length,
        inner_width,
        inner_height,
        wall,
        lid_height,
        pin_diameter,
        knuckles,
        clearance,
        latch,
        cutouts,
    };
    cutouts::check_all(&r.cutouts, |name| r.face(name))?;
    let outer = [round(r.inner_length + 2.0 * r.wall), round(r.inner_width + 2.0 * r.wall)];
    cutouts::check_ribs(&r.cutouts, outer, &[], |name| r.face(name), |_| Rib::on_wall(r.wall, r.wall))?;
    Ok(r)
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
        let latch_w = r.latch_width();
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
        let latch_w = r.latch_width();
        let lx = round(lx0 + (ol - latch_w) / 2.0);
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
            [latch_w, 1.8, LATCH_TAB],
            Some("join"),
        ));
    }

    // Cutouts, last so that nothing fills them again
    let shell = Shell { origin_x, outer: [ol, ow], wall: r.wall };
    let lid_shell = Shell { origin_x: lx0, ..shell };
    for c in &r.cutouts {
        let face = r.face(&c.face);
        out.extend(if c.face == "lid" {
            cutouts::lid_steps(1, c, &face, &lid_shell, r.wall, Turned::AboutY)
        } else {
            cutouts::wall_steps(0, c, &face, &shell)
        });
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
            round(2.0 * r.wall + r.inner_height + r.lid_height)
        ],
        "pin_diameter": r.pin_diameter,
        "knuckles": r.knuckles,
        "notes": [
            "Base and lid are placed side-by-side on Z = 0; print without supports.",
            "Align the rear knuckles and push a piece of 1.75 mm filament or an M2/M3 pin through the hinge bore.",
        ],
    });
    cutouts::add_to_reply(&mut v, &r.cutouts, |name| r.face(name));
    v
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

#[cfg(test)]
mod output_pins {
    use super::*;
    use crate::common::fingerprint;

    /// Designs made before the box had cutouts must come out unchanged.
    #[test]
    fn output_without_cutouts_is_unchanged() {
        let cases = [
            json!({}),
            json!({"latch": false, "knuckles": 3}),
            json!({"inner_length": 35.0, "inner_width": 25.0, "inner_height": 10.0, "wall": 1.6}),
            json!({"inner_length": 260.0, "inner_width": 220.0, "inner_height": 120.0, "wall": 8.0, "knuckles": 9, "lid_height": 60.0}),
        ];
        let got: Vec<u64> = cases.iter().map(|p| fingerprint(&steps(&request(p).unwrap(), 137.5))).collect();
        assert_eq!(got, vec![15297084105630221138, 9768942359362045797, 9934139230133412085, 2192019442199649701]);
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
        let all = ["front", "back", "left", "lid"];
        for face in all {
            let got = open(json!({"inner_height": 32.0, "cutout_1": "button-12", "cutout_1_face": face}), &all);
            assert_eq!(got, all.map(|f| f == face), "{face}");
        }
    }

    /// The lid keeps its hinge at +Y when it is laid beside the box, so left and right swap.
    #[test]
    fn a_lid_cutout_is_mirrored_along_the_hinge() {
        let r = request(&json!({"cutout_1": "button-12", "cutout_1_face": "lid", "cutout_1_across": 20.0, "cutout_1_up": 10.0})).unwrap();
        let lid = Model::new(&steps(&r, 0.0), 1);
        let (ol, ow) = (r.inner_length + 2.0 * r.wall, r.inner_width + 2.0 * r.wall);
        let mid = ol + LID_GAP + ol / 2.0;
        let open = |dx: f64, dy: f64| lid.clear([mid + dx, ow / 2.0 + dy, -0.2], Z, r.wall + 0.5);
        assert!(open(-20.0, 10.0));
        assert!(!open(20.0, 10.0) && !open(-20.0, -10.0));
    }

    #[test]
    fn cutouts_that_hit_something_are_field_errors() {
        assert_eq!(field_of(json!({"cutout_1": "usb-c", "cutout_1_face": "right"})), "cutout_1_face", "hinge");
        assert_eq!(field_of(json!({"cutout_1": "button-16", "cutout_1_face": "left"})), "cutout_1", "latch");
        assert_eq!(field_of(json!({"cutout_1": "button-16", "cutout_1_face": "left", "latch": false})), "accepted");
        assert_eq!(field_of(json!({"cutout_1": "button-16", "cutout_1_face": "left", "cutout_1_across": 25.0})), "accepted");
        assert_eq!(field_of(json!({"cutout_1": "lcd-1602", "cutout_1_face": "lid"})), "cutout_1");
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
