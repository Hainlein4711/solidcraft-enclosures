use serde_json::{Value, json};

use crate::common::{PlanError, Step, boolean, box_step, cylinder_step, field, number, round};
use crate::cutouts::{self, Cutout, EDGE, Face, Rect, Rib, Shell, Turned};

const OVERRUN: f64 = 1.0;
const LID_GAP: f64 = 12.0;
/// Lid snap tabs: their height and that of the catch nub at the tip, both measured from the lid plate.
const TAB_HEIGHT: f64 = 6.2;
const NUB_HEIGHT: f64 = 2.2;
/// Room around a nub in its window: little above, so the lid sits tight, more below.
const NUB_PLAY_TOP: f64 = 0.15;
const NUB_PLAY_BOTTOM: f64 = 0.35;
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
    pub cutouts: Vec<Cutout>,
}

impl Request {
    fn tab_width(&self) -> f64 {
        14.0_f64.min(self.inner_length * 0.35)
    }

    fn window_width(&self) -> f64 {
        round(self.tab_width() + 2.0 * self.clearance)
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
        let z = [self.wall + EDGE, rim - self.lid_lip - EDGE];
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
            // The lid's tab hangs from the rim down to the end of its window.
            _ => {
                let half = self.window_width() / 2.0;
                let low = rim - TAB_HEIGHT - NUB_PLAY_BOTTOM;
                let tab = Rect { min: [ol / 2.0 - half, low], max: [ol / 2.0 + half, rim] };
                wall(ol, vec![(tab, "snap tab")])
            }
        }
    }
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

    let cutouts = cutouts::request(params, &cutouts::FACES)?;

    let r = Request {
        inner_length,
        inner_width,
        inner_height,
        wall,
        clearance,
        lid_lip,
        vents,
        mount_ears,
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
    let tab_w = r.tab_width();
    let win_w = r.window_width();
    // The lid plate rests on the rim, so a nub ends up this far below it.
    let win_z = round(bh - TAB_HEIGHT - NUB_PLAY_BOTTOM);
    let win_h = round(NUB_HEIGHT + NUB_PLAY_TOP + NUB_PLAY_BOTTOM);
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

    for ([sy, sz], [sw, sh]) in r.vent_slots(preview) {
        out.push(box_step(0, false, None, [round(origin_x - OVERRUN), sy, sz], [ol + 2.0 * OVERRUN, sw, sh], Some("cut")));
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
    for ty in [rim_y, round(rim_y + rim_w - rim_t)] {
        out.push(box_step(1, false, None, [tx, ty, r.wall], [tab_w, rim_t, TAB_HEIGHT], Some("join")));
    }
    // Outward catch nubs
    out.push(box_step(1, false, None, [tx, round(rim_y - 1.0), round(r.wall + TAB_HEIGHT - NUB_HEIGHT)], [tab_w, 1.0, NUB_HEIGHT], Some("join")));
    out.push(box_step(1, false, None, [tx, round(rim_y + rim_w), round(r.wall + TAB_HEIGHT - NUB_HEIGHT)], [tab_w, 1.0, NUB_HEIGHT], Some("join")));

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
        "outer_mm": [round(r.inner_length + 2.0 * r.wall), round(r.inner_width + 2.0 * r.wall), round(2.0 * r.wall + r.inner_height)],
        "notes": [
            "Screwless snap-fit enclosure; base and lid print flat on Z = 0 without supports.",
        ],
    });
    cutouts::add_to_reply(&mut v, &r.cutouts, |name| r.face(name));
    v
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

#[cfg(test)]
mod function_tests {
    use super::*;
    use crate::probe::{Model, Y, Z};

    /// With the lid pushed fully down, the catch nubs must sit inside the wall windows.
    #[test]
    fn closed_lid_snaps_into_the_windows() {
        for p in [
            json!({}),
            json!({"inner_length": 25.0, "inner_width": 25.0, "inner_height": 12.0}),
            json!({"wall": 1.4, "clearance": 0.05}),
            json!({"wall": 6.0, "inner_height": 120.0, "clearance": 0.8, "lid_lip": 10.0}),
        ] {
            let r = request(&p).unwrap();
            let s = steps(&r, 0.0);
            let (base, lid) = (Model::new(&s, 0), Model::new(&s, 1));
            let ol = r.inner_length + 2.0 * r.wall;
            let top = r.wall + r.inner_height;
            // Depths below the rim of the base; the lid plate rests on the rim.
            let wall_mid = [ol / 2.0, r.wall / 2.0, 0.003];
            let (window_low, window_high) = base.gaps(wall_mid, Z, top)[0];
            let window = (top - window_high, top - window_low);
            let beside_rim = [ol + LID_GAP + ol / 2.0, r.wall + r.clearance - 0.5, r.wall + 0.003];
            let nub = *lid.runs(beside_rim, Z, 20.0).last().unwrap();
            assert!(nub.0 >= window.0 && nub.1 <= window.1, "{p}: nub {nub:?}, window {window:?}");
            // And it holds the lid down without noticeable play.
            assert!(nub.0 - window.0 <= 0.3, "{p}: {} mm play", nub.0 - window.0);
            // The nub still reaches into the wall once the rim clearance is used up.
            let reach = lid.runs([beside_rim[0], 0.003, r.wall + nub.0 + 1.0], Y, r.wall + 3.0)[0].0;
            assert!(reach < r.wall, "{p}: nub starts at {reach}");
        }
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
            json!({"vents": true, "mount_ears": true}),
            json!({"inner_length": 25.0, "inner_width": 25.0, "inner_height": 12.0, "wall": 1.4}),
            json!({"inner_length": 250.0, "inner_width": 200.0, "inner_height": 120.0, "wall": 6.0, "vents": true, "lid_lip": 10.0}),
        ];
        let got: Vec<u64> = cases.iter().map(|p| fingerprint(&steps(&request(p).unwrap(), 137.5))).collect();
        assert_eq!(got, vec![6327458422700614775, 16122148717293829999, 17722109885441078966, 15793307002907514709]);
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
        for face in all {
            let got = open(json!({"inner_height": 30.0, "cutout_1": "button-12", "cutout_1_face": face}), &all);
            assert_eq!(got, all.map(|f| f == face), "{face}");
        }
    }

    #[test]
    fn cutouts_that_hit_something_are_field_errors() {
        assert_eq!(field_of(json!({"cutout_1": "usb-c"})), "accepted");
        assert_eq!(field_of(json!({"cutout_1": "usb-c", "vents": true})), "cutout_1");
        // The lid's tab hangs 6.55 mm down in the middle of the side walls.
        assert_eq!(field_of(json!({"cutout_1": "button-12", "cutout_1_face": "left"})), "cutout_1");
        assert_eq!(field_of(json!({"cutout_1": "button-12", "cutout_1_face": "left", "cutout_1_across": 20.0})), "accepted");
        assert_eq!(field_of(json!({"cutout_1": "lcd-1602", "cutout_1_face": "lid"})), "cutout_1");
        assert_eq!(field_of(json!({"cutout_1": "lcd-1602", "cutout_1_face": "lid", "inner_length": 90.0})), "accepted");
        assert_eq!(field_of(json!({"cutout_1": "usb-c", "cutout_2": "button-12"})), "cutout_2");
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
