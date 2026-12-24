use serde_json::{Value, json};

use crate::common::{
    PlanError, Step, boolean, box_step, din_clip_span, din_clip_steps, field, number, round,
};
use crate::cutouts::{self, Cutout, EDGE, Face, Rect, Rib, Shell, Turned};

const OVERRUN: f64 = 1.0;
const LID_GAP: f64 = 12.0;
const LID_RIM: f64 = 3.0;

pub const BASE: &str = "DIN enclosure base";
pub const LID: &str = "DIN enclosure lid";

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub inner_length: f64,
    pub inner_width: f64,
    pub inner_height: f64,
    pub wall: f64,
    pub clearance: f64,
    pub terminal_cutout_width: f64,
    pub vents: bool,
    pub cutouts: Vec<Cutout>,
}

impl Request {
    /// The terminal cutout in the +Y wall as (x, z) corner and size.
    fn terminal_cutout(&self) -> Option<([f64; 2], [f64; 2])> {
        if self.terminal_cutout_width < 6.0 {
            return None;
        }
        let ol = round(self.inner_length + 2.0 * self.wall);
        let height = round((self.inner_height - 6.0).max(6.0));
        Some((
            [(ol - self.terminal_cutout_width) / 2.0, round(self.wall + 4.0)],
            [self.terminal_cutout_width, height],
        ))
    }

    /// The ventilation slots in both end walls as (y, z) corner and size.
    fn vent_slots(&self, preview: bool) -> Vec<([f64; 2], [f64; 2])> {
        if !self.vents || self.inner_height < 16.0 {
            return Vec::new();
        }
        let ow = round(self.inner_width + 2.0 * self.wall);
        let slots = if preview { 2_usize } else { 4_usize };
        let slot_w = 2.8;
        let pitch = 8.0;
        let span = (slots - 1) as f64 * pitch + slot_w;
        let sy0 = (ow - span) / 2.0;
        (0..slots)
            .map(|i| {
                let at = [round(sy0 + i as f64 * pitch), round(self.wall + 4.0)];
                (at, [slot_w, round(self.inner_height - 9.0)])
            })
            .collect()
    }

    /// Where a cutout may go on a face, in box coordinates (the box's -X/-Y/bottom corner is 0).
    fn face(&self, name: &str) -> Face {
        let ol = round(self.inner_length + 2.0 * self.wall);
        let ow = round(self.inner_width + 2.0 * self.wall);
        let rim = self.wall + self.inner_height;
        // Walls: from above the floor to below the lid's rim.
        let z = [self.wall + EDGE, rim - LID_RIM - EDGE];
        let mid_z = self.wall + self.inner_height / 2.0;
        let wall = |length: f64, obstacles: Vec<(Rect, &'static str)>| Face {
            center: [length / 2.0, mid_z],
            area: Rect { min: [self.wall + EDGE, z[0]], max: [length - self.wall - EDGE, z[1]] },
            obstacles,
        };
        match name {
            // Inside the lid's rim, where a part finds room.
            "lid" => {
                let side = self.wall + self.clearance + 1.8_f64.min(self.wall) + EDGE;
                Face {
                    center: [ol / 2.0, ow / 2.0],
                    area: Rect { min: [side, side], max: [ol - side, ow - side] },
                    obstacles: Vec::new(),
                }
            }
            "front" | "back" => wall(ow, cutouts::slot_obstacles(&self.vent_slots(false))),
            // The rail runs over the full height between the clip's hooks.
            "left" => {
                let half = din_clip_span(self.clearance) / 2.0;
                let rail = Rect { min: [ol / 2.0 - half, 0.0], max: [ol / 2.0 + half, rim] };
                wall(ol, vec![(rail, "DIN rail")])
            }
            _ => {
                let opening = self.terminal_cutout().map(|(at, size)| (Rect::at(at, size), "terminal cutout"));
                wall(ol, opening.into_iter().collect())
            }
        }
    }
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    let inner_length = number(params, "inner_length", 70.0, (45.0, 200.0))?;
    let inner_width = number(params, "inner_width", 50.0, (25.0, 160.0))?;
    let inner_height = number(params, "inner_height", 30.0, (15.0, 100.0))?;
    let wall = number(params, "wall", 2.4, (1.6, 6.0))?;
    let clearance = number(params, "clearance", 0.25, (0.05, 0.8))?;
    let terminal_cutout_width = number(params, "terminal_cutout_width", 25.0, (0.0, 180.0))?;
    let vents = boolean(params, "vents", true)?;

    if terminal_cutout_width > inner_length - 6.0 {
        return Err(field("terminal_cutout_width", "must fit within inner length"));
    }

    let cutouts = cutouts::request(params, &cutouts::FACES)?;

    let r = Request {
        inner_length,
        inner_width,
        inner_height,
        wall,
        clearance,
        terminal_cutout_width,
        vents,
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
    let bh = round(r.wall + r.inner_height);
    let mut out = Vec::new();

    // Base box
    out.push(box_step(0, true, Some(BASE), [origin_x, 0.0, 0.0], [ol, ow, bh], None));
    out.push(box_step(
        0,
        false,
        None,
        [round(origin_x + r.wall), r.wall, r.wall],
        [r.inner_length, r.inner_width, round(r.inner_height + OVERRUN)],
        Some("cut"),
    ));

    // Integrated 35 mm TH35 DIN-rail clip on the -Y wall, printed flat on Z = 0; the 35 mm rail
    // span runs along X, which is at least 45 mm here.
    let cx = round(origin_x + ol / 2.0);
    out.extend(din_clip_steps(0, cx, r.clearance, 18.0_f64.min(bh)));

    // Optional terminal cutout on +Y wall
    if let Some(([tx, tz], [tw, th])) = r.terminal_cutout() {
        out.push(box_step(
            0,
            false,
            None,
            [round(origin_x + tx), round(ow - r.wall - OVERRUN), tz],
            [tw, r.wall + 2.0 * OVERRUN, th],
            Some("cut"),
        ));
    }

    // Optional vents on X walls
    for ([sy, sz], [sw, sh]) in r.vent_slots(preview) {
        out.push(box_step(0, false, None, [round(origin_x - OVERRUN), sy, sz], [ol + 2.0 * OVERRUN, sw, sh], Some("cut")));
    }

    // Lid laid flat beside base
    let lx0 = round(origin_x + ol + LID_GAP);
    out.push(box_step(1, true, Some(LID), [lx0, 0.0, 0.0], [ol, ow, r.wall], None));
    let rim_l = round(r.inner_length - 2.0 * r.clearance);
    let rim_w = round(r.inner_width - 2.0 * r.clearance);
    let rim_t = 1.8_f64.min(r.wall);
    let rim_x = round(lx0 + r.wall + r.clearance);
    let rim_y = round(r.wall + r.clearance);
    out.push(box_step(1, false, None, [rim_x, rim_y, r.wall], [rim_l, rim_w, LID_RIM], Some("join")));
    out.push(box_step(
        1,
        false,
        None,
        [round(rim_x + rim_t), round(rim_y + rim_t), r.wall],
        [round(rim_l - 2.0 * rim_t), round(rim_w - 2.0 * rim_t), round(LID_RIM + OVERRUN)],
        Some("cut"),
    ));

    // Cutouts, last so that nothing fills them again
    let shell = Shell { origin_x, outer: [ol, ow], wall: r.wall };
    let lid_shell = Shell { origin_x: lx0, ..shell };
    for c in &r.cutouts {
        let face = r.face(&c.face);
        out.extend(if c.face == "lid" {
            cutouts::lid_steps(1, c, &face, &lid_shell, r.wall, Turned::AboutX)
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
        "rail_standard": "EN 60715 TH35 (35 mm)",
        "notes": [
            "DIN-rail clip is integrated along Z = 0 on the back wall; print flat without supports.",
        ],
    });
    cutouts::add_to_reply(&mut v, &r.cutouts, |name| r.face(name));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_din_enclosure() {
        let r = request(&json!({})).unwrap();
        assert_eq!(steps(&r, 0.0).iter().filter(|x| x.creates).count(), 2);
        assert!(request(&json!({"inner_length": 50.0, "terminal_cutout_width": 48.0})).is_err());
    }
}

#[cfg(test)]
mod output_pins {
    use super::*;
    use crate::common::fingerprint;

    #[test]
    fn din_enclosure_output_is_unchanged() {
        let cases = [
            json!({}),
            json!({"inner_length": 70.0, "inner_width": 50.0, "inner_height": 30.0, "terminal_cutout_width": 25.0, "vents": true}),
            json!({"inner_length": 45.0, "inner_height": 15.0, "terminal_cutout_width": 0.0, "vents": false, "clearance": 0.8}),
            json!({"inner_length": 200.0, "inner_width": 160.0, "inner_height": 100.0, "wall": 6.0}),
        ];
        let got: Vec<u64> = cases
            .iter()
            .map(|p| request(p).map(|r| fingerprint(&steps(&r, 137.5))).unwrap_or(0))
            .collect();
        assert_eq!(
            got,
            vec![14771802503444366492, 14771802503444366492, 10438044489908953197, 11147355297374086553]
        );
    }
}

#[cfg(test)]
mod function_tests {
    use super::*;
    use crate::probe::{Model, X};

    const OUT: [f64; 3] = [0.0, -1.0, 0.0];

    /// EN 60715 TH35-7.5: flanges 1 mm thick, front face 7.5 mm above the mounting surface.
    #[test]
    fn th35_rail_is_held_without_rattling_or_hitting_the_wall() {
        for p in [
            json!({}),
            json!({"clearance": 0.05}),
            json!({"clearance": 0.8, "inner_length": 45.0, "inner_height": 15.0, "vents": false, "terminal_cutout_width": 0.0}),
        ] {
            let r = request(&p).unwrap();
            let m = Model::new(&steps(&r, 0.0), 0);
            let cx = r.inner_length / 2.0 + r.wall;
            let mut fronts = Vec::new();
            for u in [-16.8, 16.8] {
                // Measured from 1 mm inside the wall.
                let from = [cx + u, 1.0, 6.0];
                let (front, lip) = *m.gaps(from, OUT, 40.0).last().unwrap();
                assert!((1.05..=2.4).contains(&(lip - front)), "{p} at {u}: slot {}", lip - front);
                let end = m.runs(from, OUT, 40.0).last().unwrap().1;
                assert!(end - front <= 7.0, "{p} at {u}: reaches {} mm behind the rail front", end - front);
                fronts.push(front);
            }
            assert!((fronts[0] - fronts[1]).abs() < 0.05, "{p}: rail sits crooked {fronts:?}");
            // The 35 mm wide flange fits between hook and latch.
            assert!(m.clear([cx - 17.49, -(fronts[0] - 1.0 + 0.5), 6.0], X, 34.97), "{p}: rail does not fit");
        }
    }

    /// The latch hangs on an arm that runs along the wall and can bend.
    #[test]
    fn latch_arm_can_bend() {
        let r = request(&json!({})).unwrap();
        let m = Model::new(&steps(&r, 0.0), 0);
        let cx = r.inner_length / 2.0 + r.wall;
        let arm = |u: f64| {
            let runs = m.runs([cx + u, 0.003, 6.0], OUT, 40.0);
            runs.iter().any(|(a, b)| *a > 0.9 && (1.0..=1.8).contains(&(b - a)))
        };
        let length = (0..200).filter(|i| arm(f64::from(*i) * 0.1)).count() as f64 * 0.1;
        assert!(length >= 8.0, "free arm length {length}");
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
        let all = ["front", "back", "right", "lid"];
        for face in all {
            let p = json!({"vents": false, "terminal_cutout_width": 0.0, "cutout_1": "button-16", "cutout_1_face": face});
            assert_eq!(open(p, &all), all.map(|f| f == face), "{face}");
        }
    }

    #[test]
    fn cutouts_that_hit_something_are_field_errors() {
        assert_eq!(field_of(json!({"cutout_1": "usb-c"})), "cutout_1", "ventilation slots");
        assert_eq!(field_of(json!({"cutout_1": "usb-c", "vents": false})), "accepted");
        assert_eq!(field_of(json!({"cutout_1": "usb-c", "cutout_1_face": "right"})), "cutout_1", "terminals");
        assert_eq!(field_of(json!({"cutout_1": "usb-c", "cutout_1_face": "right", "cutout_1_across": 24.0})), "accepted");
        // The rail covers the middle of the -Y wall over its full height; a long box has room beside it.
        assert_eq!(field_of(json!({"cutout_1": "usb-c", "cutout_1_face": "left"})), "cutout_1");
        assert_eq!(field_of(json!({"cutout_1": "usb-c", "cutout_1_face": "left", "cutout_1_across": 40.0, "inner_length": 120.0})), "accepted");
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
