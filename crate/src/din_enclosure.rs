use serde_json::{Value, json};

use crate::common::{PlanError, Step, boolean, box_step, din_clip_steps, field, number, round};

const OVERRUN: f64 = 1.0;
const LID_GAP: f64 = 12.0;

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

    Ok(Request {
        inner_length,
        inner_width,
        inner_height,
        wall,
        clearance,
        terminal_cutout_width,
        vents,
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
    if r.terminal_cutout_width >= 6.0 {
        let tx = round(origin_x + (ol - r.terminal_cutout_width) / 2.0);
        out.push(box_step(
            0,
            false,
            None,
            [tx, round(ow - r.wall - OVERRUN), round(r.wall + 4.0)],
            [r.terminal_cutout_width, r.wall + 2.0 * OVERRUN, round((r.inner_height - 6.0).max(6.0))],
            Some("cut"),
        ));
    }

    // Optional vents on X walls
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
    let lx0 = round(origin_x + ol + LID_GAP);
    out.push(box_step(1, true, Some(LID), [lx0, 0.0, 0.0], [ol, ow, r.wall], None));
    let rim_l = round(r.inner_length - 2.0 * r.clearance);
    let rim_w = round(r.inner_width - 2.0 * r.clearance);
    let rim_t = 1.8_f64.min(r.wall);
    let rim_x = round(lx0 + r.wall + r.clearance);
    let rim_y = round(r.wall + r.clearance);
    out.push(box_step(1, false, None, [rim_x, rim_y, r.wall], [rim_l, rim_w, 3.0], Some("join")));
    out.push(box_step(
        1,
        false,
        None,
        [round(rim_x + rim_t), round(rim_y + rim_t), r.wall],
        [round(rim_l - 2.0 * rim_t), round(rim_w - 2.0 * rim_t), round(3.0 + OVERRUN)],
        Some("cut"),
    ));

    out
}

pub fn reply(_r: &Request, base: &str, lid: &str) -> Value {
    json!({
        "base": base,
        "lid": lid,
        "rail_standard": "EN 60715 TH35 (35 mm)",
        "notes": [
            "DIN-rail clip is integrated along Z = 0 on the back wall; print flat without supports.",
        ],
    })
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
