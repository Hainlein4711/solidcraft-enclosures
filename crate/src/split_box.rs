use serde_json::{Value, json};

use crate::common::{
    PlanError, Step, boolean, box_step, choice, cylinder_axis_step, cylinder_step, din_clip_span,
    din_clip_steps, field, number, round,
};

const OVERRUN: f64 = 1.0;
const LID_GAP: f64 = 12.0;
const BOSS_D: f64 = 7.6;
/// Wall material that must stay behind an end-panel groove, in the side walls and the floor.
const MIN_GROOVE_SKIN: f64 = 0.8;
/// Width of the end-wall frame left around the window in front of an end panel.
const PANEL_FRAME: f64 = 1.0;
/// Gap between an end-panel groove and the screw boss moved behind it.
const BOSS_GAP: f64 = 1.0;
const MIN_PANEL_HEIGHT: f64 = 5.0;

pub const BASE: &str = "Enclosure base";
pub const LID: &str = "Enclosure lid";
pub const FRONT_PANEL: &str = "Enclosure front panel";
pub const BACK_PANEL: &str = "Enclosure back panel";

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
    /// "none", "front" (the -X end) or "front-back" (both ends).
    pub end_panels: String,
    pub panel_thickness: f64,
    pub panel_groove_depth: f64,
    pub din_clip: bool,
}

impl Request {
    fn front_panel(&self) -> bool {
        self.end_panels != "none"
    }

    fn back_panel(&self) -> bool {
        self.end_panels == "front-back"
    }

    /// Width of an end-panel groove: the panel plus the fit clearance on both faces.
    fn slot_width(&self) -> f64 {
        round(self.panel_thickness + 2.0 * self.clearance)
    }

    /// End-panel blank as printed: height (from the groove bottom to below the lid rim), width
    /// (into both side-wall grooves) and thickness.
    fn panel_size(&self) -> [f64; 3] {
        [
            round(self.inner_height - self.lip_height - self.clearance + self.panel_groove_depth),
            round(self.inner_width + 2.0 * self.panel_groove_depth - 2.0 * self.clearance),
            round(self.panel_thickness),
        ]
    }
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
    let end_panels = choice(params, "end_panels", "none", &["none", "front", "front-back"])?;
    let panel_thickness = number(params, "panel_thickness", 2.0, (1.2, 5.0))?;
    let panel_groove_depth = number(params, "panel_groove_depth", 1.2, (0.6, 4.0))?;
    let din_clip = boolean(params, "din_clip", false)?;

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

    let r = Request {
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
        end_panels,
        panel_thickness,
        panel_groove_depth,
        din_clip,
    };
    check_end_panels(&r)?;
    if r.din_clip {
        let need = round(din_clip_span(r.clearance) + 1.0);
        if r.inner_length + 2.0 * r.wall < need {
            return Err(field(
                "din_clip",
                format!("needs an outer length of at least {need} mm (inner length + 2 x wall)"),
            ));
        }
    }
    Ok(r)
}

fn check_end_panels(r: &Request) -> Result<(), PlanError> {
    if !r.front_panel() {
        return Ok(());
    }
    let d = r.panel_groove_depth;
    if r.wall - d < MIN_GROOVE_SKIN {
        return Err(field(
            "panel_groove_depth",
            format!("must leave at least {MIN_GROOVE_SKIN} mm of wall behind the groove (wall {} mm)", r.wall),
        ));
    }
    if r.base_thickness - d < MIN_GROOVE_SKIN {
        return Err(field(
            "panel_groove_depth",
            format!(
                "must leave at least {MIN_GROOVE_SKIN} mm of floor under the groove (base thickness {} mm)",
                r.base_thickness
            ),
        ));
    }
    let [panel_h, panel_w, _] = r.panel_size();
    if panel_h < MIN_PANEL_HEIGHT {
        return Err(field(
            "end_panels",
            format!("panels would be only {panel_h} mm high; raise inner_height or lower lip_height"),
        ));
    }
    if r.pcb_preset != "none" {
        let standoff_room = (r.inner_length - r.pcb_x_pitch) / 2.0 - 3.0;
        if standoff_room < r.slot_width() + 1.0 {
            return Err(field(
                "end_panels",
                "PCB standoffs would hit an end panel; raise inner_length or choose a smaller pitch",
            ));
        }
    }
    if r.back_panel()
        && r.cable_hole_diameter > 0.0
        && (r.cable_hole_diameter > panel_h - 4.0 || r.cable_hole_diameter > panel_w - 4.0)
    {
        return Err(field(
            "cable_hole_diameter",
            format!("must leave 2 mm around the hole in the back panel ({panel_h} mm high)"),
        ));
    }
    Ok(())
}

#[cfg(test)]
pub fn steps(r: &Request, origin_x: f64) -> Vec<Step> {
    steps_with_preview(r, origin_x, false)
}

pub fn steps_with_preview(r: &Request, origin_x: f64, preview: bool) -> Vec<Step> {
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

    // Optional end-panel grooves: the end wall becomes a frame and a vertical slot runs through
    // the side walls and the floor behind it, so a flat panel slides in from above.
    let slot = r.slot_width();
    let d = r.panel_groove_depth;
    let groove_starts = [
        r.front_panel().then_some(round(origin_x + r.wall)),
        r.back_panel().then_some(round(origin_x + ol - r.wall - slot)),
    ];
    for gx in groove_starts.into_iter().flatten() {
        out.push(box_step(
            0,
            false,
            None,
            [gx, round(r.wall - d), round(r.base_thickness - d)],
            [slot, round(r.inner_width + 2.0 * d), round(r.inner_height + d + OVERRUN)],
            Some("cut"),
        ));
    }
    let window_len = round(OVERRUN + r.wall + slot / 2.0);
    let window_starts = [
        r.front_panel().then_some(round(origin_x - OVERRUN)),
        r.back_panel().then_some(round(origin_x + ol - r.wall - slot / 2.0)),
    ];
    for wx in window_starts.into_iter().flatten() {
        out.push(box_step(
            0,
            false,
            None,
            [wx, round(r.wall + PANEL_FRAME), round(r.base_thickness + PANEL_FRAME)],
            [window_len, round(r.inner_width - 2.0 * PANEL_FRAME), round(r.inner_height - PANEL_FRAME + OVERRUN)],
            Some("cut"),
        ));
    }

    // Corner screw bosses (behind the groove at an end that has a panel)
    let boss_d = BOSS_D;
    let boss_off = round(r.wall + boss_d * 0.45);
    let panel_boss_off = round(r.wall + slot + BOSS_GAP + boss_d / 2.0);
    let front_off = if r.front_panel() { panel_boss_off } else { boss_off };
    let back_off = if r.back_panel() { panel_boss_off } else { boss_off };
    let boss_shift = if r.front_panel() { panel_boss_off - boss_off } else { 0.0 };
    let boss_h = round(r.inner_height - r.lip_height - r.clearance);
    let screw_corners = [
        [round(origin_x + front_off), boss_off],
        [round(origin_x + ol - back_off), boss_off],
        [round(origin_x + ol - back_off), round(ow - boss_off)],
        [round(origin_x + front_off), round(ow - boss_off)],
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
        let slots = if preview { 3_usize } else { 6_usize };
        let slot_w = 3.0;
        let pitch = ((r.inner_length - 24.0 - 2.0 * boss_shift) / slots as f64).min(12.0);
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

    // Optional cable / gland pass-through hole on +X end wall (in the back panel when it has one)
    if r.cable_hole_diameter >= 2.0 && !r.back_panel() {
        out.push(cylinder_axis_step(
            0,
            [round(origin_x + ol - r.wall - OVERRUN), round(ow / 2.0), round(r.base_thickness + r.inner_height / 2.0)],
            r.cable_hole_diameter,
            round(r.wall + 2.0 * OVERRUN),
            Some([1.0, 0.0, 0.0]),
            "cut",
        ));
    }

    // Optional TH35 DIN-rail clip on the outside of the -Y side wall, shared with din-enclosure
    if r.din_clip {
        out.extend(din_clip_steps(0, round(origin_x + ol / 2.0), r.clearance, 18.0_f64.min(bh)));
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

    // 3. End panels (Parts 2 and 3) laid flat beyond the lid, height along X and width along Y
    let [panel_h, panel_w, panel_t] = r.panel_size();
    let mut px = round(lx0 + ol + LID_GAP);
    for (part, name, wanted) in [(2, FRONT_PANEL, r.front_panel()), (3, BACK_PANEL, r.back_panel())] {
        if !wanted {
            continue;
        }
        out.push(box_step(part, true, Some(name), [px, 0.0, 0.0], [panel_h, panel_w, panel_t], None));
        if part == 3 && r.cable_hole_diameter >= 2.0 {
            out.push(cylinder_step(
                part,
                [round(px + panel_h / 2.0), round(panel_w / 2.0), -OVERRUN],
                r.cable_hole_diameter,
                round(panel_t + 2.0 * OVERRUN),
                "cut",
            ));
        }
        px = round(px + panel_h + LID_GAP);
    }

    out
}

pub fn reply(r: &Request, base: &str, lid: &str, panels: &[String]) -> Value {
    let mut v = json!({
        "base": base,
        "lid": lid,
        "outer_mm": [round(r.inner_length + 2.0 * r.wall), round(r.inner_width + 2.0 * r.wall), round(r.base_thickness + r.inner_height + r.lid_thickness)],
        "screw_style": r.screw_style,
        "pcb_preset": r.pcb_preset,
        "notes": [
            "Base and lid are placed side-by-side on Z = 0; print without supports.",
        ],
    });
    let mut notes = Vec::new();
    if r.front_panel() {
        v["end_panels"] = json!(r.end_panels);
        v["panels"] = json!(panels);
        v["panel_mm"] = json!(r.panel_size());
        notes.push("End panels slide into the grooves from above; the lid rim holds them down.");
    }
    if r.din_clip {
        v["din_clip"] = json!(true);
        v["rail_standard"] = json!("EN 60715 TH35 (35 mm)");
        notes.push("The DIN-rail clip stands out of the -Y side wall from Z = 0; print flat without supports.");
    }
    if let Some(list) = v["notes"].as_array_mut() {
        list.extend(notes.into_iter().map(Value::from));
    }
    v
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

#[cfg(test)]
mod output_pins {
    use super::*;
    use crate::common::fingerprint;

    /// Inputs that existed before end panels and the DIN clip: their steps and replies must not change.
    fn existing_inputs() -> Vec<Value> {
        vec![
            json!({}),
            json!({"inner_length": 90.0, "inner_width": 60.0, "inner_height": 35.0, "screw_style": "heat-set-m3"}),
            json!({"inner_length": 55.0, "inner_width": 40.0, "inner_height": 20.0, "screw_style": "none"}),
            json!({"inner_length": 90.0, "inner_width": 60.0, "inner_height": 35.0, "mount_ears": true, "vents": true}),
            json!({"inner_length": 80.0, "inner_width": 50.0, "inner_height": 30.0, "pcb_preset": "esp32-devkit", "cable_hole_diameter": 8.0}),
            json!({"inner_length": 95.0, "inner_width": 70.0, "inner_height": 32.0, "pcb_preset": "rpi", "standoff_height": 5.0}),
            json!({"inner_length": 57.0, "wall": 1.4, "base_thickness": 1.4, "vents": true, "screw_style": "self-tap-m3", "clearance": 0.8}),
            json!({"inner_length": 300.0, "inner_width": 250.0, "inner_height": 150.0, "wall": 8.0, "vents": true, "mount_ears": true, "pcb_preset": "custom", "pcb_x_pitch": 250.0, "pcb_y_pitch": 200.0, "cable_hole_diameter": 40.0}),
        ]
    }

    #[test]
    fn split_box_output_is_unchanged_with_new_options_off() {
        let got: Vec<u64> = existing_inputs()
            .iter()
            .map(|p| request(p).map(|r| fingerprint(&steps(&r, 137.5))).unwrap_or(0))
            .collect();
        assert_eq!(
            got,
            vec![
                7916719139372730239,
                7916719139372730239,
                17391956349185079239,
                4377044825095435536,
                6017003444991258504,
                4916572734508780626,
                16664210469064191217,
                12231051105844187085,
            ]
        );
    }

    #[test]
    fn split_box_reply_is_unchanged_with_new_options_off() {
        let r = request(&json!({})).unwrap();
        let text = reply(&r, BASE, LID, &[]).to_string();
        assert_eq!(
            text,
            r#"{"base":"Enclosure base","lid":"Enclosure lid","notes":["Base and lid are placed side-by-side on Z = 0; print without supports."],"outer_mm":[94.8,64.8,39.8],"pcb_preset":"none","screw_style":"heat-set-m3"}"#
        );
    }
}

#[cfg(test)]
mod end_panel_and_din_clip_tests {
    use super::*;
    use crate::common::{din_clip_steps, fingerprint};

    fn field_of(result: Result<Request, PlanError>) -> &'static str {
        match result {
            Err(PlanError::Field { field, .. }) => field,
            Ok(_) => "accepted",
        }
    }

    fn creates(steps: &[Step]) -> Vec<(usize, String)> {
        steps
            .iter()
            .filter(|s| s.creates)
            .map(|s| (s.part, s.params["body_name"].as_str().unwrap_or("").to_string()))
            .collect()
    }

    fn has_box(steps: &[Step], part: usize, op: Option<&str>, corner: [f64; 3], size: [f64; 3]) -> bool {
        steps.iter().any(|s| {
            s.command == "solid.box"
                && s.part == part
                && s.params.get("operation").and_then(Value::as_str) == op
                && s.params["corner"] == json!(corner)
                && s.params["length"] == json!(size[0])
                && s.params["width"] == json!(size[1])
                && s.params["height"] == json!(size[2])
        })
    }

    #[test]
    fn new_options_default_off() {
        let r = request(&json!({})).unwrap();
        assert_eq!(r.end_panels, "none");
        assert!(!r.din_clip);
        assert_eq!(r.panel_thickness, 2.0);
        assert_eq!(r.panel_groove_depth, 1.2);
    }

    #[test]
    fn front_panel_cuts_a_groove_opens_the_end_and_lays_the_panel_beside_the_lid() {
        let r = request(&json!({"end_panels": "front"})).unwrap();
        let s = steps(&r, 0.0);
        assert_eq!(creates(&s), vec![(0, BASE.into()), (1, LID.into()), (2, FRONT_PANEL.into())]);
        // Groove: slot = 2.0 + 2 x 0.25 behind the 2.4 mm end wall, 1.2 mm into side walls and floor.
        assert!(has_box(&s, 0, Some("cut"), [2.4, 1.2, 1.2], [2.5, 62.4, 37.2]));
        // Window through the end wall, leaving a 1 mm frame at the sides and bottom.
        assert!(has_box(&s, 0, Some("cut"), [-1.0, 3.4, 3.4], [4.65, 58.0, 35.0]));
        // Panel: (35 - 3 - 0.25 + 1.2) high, (60 + 2.4 - 0.5) wide, 2.0 thick, beyond the lid.
        assert!(has_box(&s, 2, None, [213.6, 0.0, 0.0], [32.95, 61.9, 2.0]));
        assert!(!s.iter().any(|x| x.part == 3));
    }

    #[test]
    fn front_and_back_panels_with_din_clip() {
        let r = request(&json!({"end_panels": "front-back", "din_clip": true})).unwrap();
        let s = steps(&r, 0.0);
        assert_eq!(
            creates(&s),
            vec![(0, BASE.into()), (1, LID.into()), (2, FRONT_PANEL.into()), (3, BACK_PANEL.into())]
        );
        assert!(has_box(&s, 0, Some("cut"), [89.9, 1.2, 1.2], [2.5, 62.4, 37.2]));
        assert!(has_box(&s, 0, Some("cut"), [91.15, 3.4, 3.4], [4.65, 58.0, 35.0]));
        assert!(has_box(&s, 3, None, [258.55, 0.0, 0.0], [32.95, 61.9, 2.0]));
        let clip = din_clip_steps(0, 47.4, 0.25, 18.0);
        assert!(clip.iter().all(|c| s.contains(c)), "the shared din-enclosure clip is on the base");
    }

    #[test]
    fn screw_bosses_move_behind_an_end_panel() {
        let r = request(&json!({"end_panels": "front-back"})).unwrap();
        let s = steps(&r, 0.0);
        let boss_x: Vec<f64> = s
            .iter()
            .filter(|x| x.command == "solid.cylinder" && x.part == 0 && x.params["operation"] == "join")
            .filter_map(|x| x.params["base"][0].as_f64())
            .collect();
        assert_eq!(boss_x.len(), 4);
        // The groove ends at 2.4 + 2.5 = 4.9 mm; a 7.6 mm boss starts 1 mm behind it.
        for x in boss_x {
            assert!((x - 9.7).abs() < 1e-9 || (x - 85.1).abs() < 1e-9, "boss at {x}");
        }
        let lid_holes: Vec<f64> = s
            .iter()
            .filter(|x| x.command == "solid.cylinder" && x.part == 1)
            .filter_map(|x| x.params["base"][0].as_f64())
            .collect();
        assert!(lid_holes.iter().all(|x| (x - 116.5).abs() < 1e-9 || (x - 191.9).abs() < 1e-9));
    }

    #[test]
    fn back_panel_takes_the_cable_hole() {
        let r = request(&json!({"end_panels": "front-back", "cable_hole_diameter": 8.0})).unwrap();
        let s = steps(&r, 0.0);
        assert!(!s.iter().any(|x| x.part == 0 && x.params.get("axis").is_some()), "no hole in the open end");
        let hole = s.iter().find(|x| x.part == 3 && x.command == "solid.cylinder");
        let hole = hole.map(|h| h.params.clone()).unwrap_or(Value::Null);
        assert_eq!(hole["base"], json!([275.025, 30.95, -1.0]));
        assert_eq!(hole["diameter"], json!(8.0));
        assert_eq!(hole["operation"], json!("cut"));
        // A front panel alone keeps the hole in the +X end wall.
        let r = request(&json!({"end_panels": "front", "cable_hole_diameter": 8.0})).unwrap();
        assert!(steps(&r, 0.0).iter().any(|x| x.part == 0 && x.params.get("axis").is_some()));
    }

    #[test]
    fn groove_must_leave_wall_and_floor_material() {
        assert_eq!(field_of(request(&json!({"end_panels": "front", "wall": 1.6, "panel_groove_depth": 1.2}))), "panel_groove_depth");
        assert_eq!(field_of(request(&json!({"end_panels": "front", "base_thickness": 1.6}))), "panel_groove_depth");
        assert_eq!(field_of(request(&json!({"end_panels": "front-back", "wall": 2.0, "panel_groove_depth": 1.2}))), "accepted");
        // Without panels the groove depth is not used, so thin walls stay valid.
        assert_eq!(field_of(request(&json!({"wall": 1.4, "base_thickness": 1.4}))), "accepted");
    }

    #[test]
    fn options_that_do_not_fit_are_field_errors() {
        assert_eq!(field_of(request(&json!({"din_clip": true, "inner_length": 25.0, "wall": 1.4}))), "din_clip");
        assert_eq!(field_of(request(&json!({"din_clip": true, "inner_length": 40.0, "wall": 2.4}))), "accepted");
        assert_eq!(field_of(request(&json!({"end_panels": "front", "inner_height": 12.0, "lip_height": 9.5}))), "end_panels");
        assert_eq!(
            field_of(request(&json!({"end_panels": "front-back", "inner_height": 20.0, "lip_height": 6.0, "cable_hole_diameter": 14.0}))),
            "cable_hole_diameter"
        );
        assert_eq!(field_of(request(&json!({"end_panels": "front", "pcb_preset": "custom", "pcb_x_pitch": 70.0, "inner_length": 82.0}))), "end_panels");
        assert_eq!(field_of(request(&json!({"end_panels": "left"}))), "end_panels");
    }

    #[test]
    fn reply_names_the_panels_and_the_clip() {
        let r = request(&json!({"end_panels": "front-back", "din_clip": true})).unwrap();
        let v = reply(&r, BASE, LID, &["P1".to_string(), "P2".to_string()]);
        assert_eq!(v["end_panels"], json!("front-back"));
        assert_eq!(v["panels"], json!(["P1", "P2"]));
        assert_eq!(v["panel_mm"], json!([32.95, 61.9, 2.0]));
        assert_eq!(v["din_clip"], json!(true));
        assert_eq!(v["rail_standard"], json!("EN 60715 TH35 (35 mm)"));
    }

    #[test]
    fn hostile_params_never_panic() {
        let bad = [
            json!(null),
            json!(42),
            json!("front"),
            json!([1, 2]),
            json!(-1e308),
            json!(1e308),
            json!(f64::MIN_POSITIVE),
            json!({}),
            json!(true),
            json!(""),
        ];
        let keys = [
            "end_panels",
            "panel_thickness",
            "panel_groove_depth",
            "din_clip",
            "inner_length",
            "inner_height",
            "wall",
            "base_thickness",
            "lip_height",
            "clearance",
            "cable_hole_diameter",
            "pcb_x_pitch",
        ];
        let mut built = 0_u32;
        for key in keys {
            for v in &bad {
                for panels in ["front", "front-back"] {
                    let mut p = json!({"end_panels": panels, "din_clip": true});
                    p[key] = v.clone();
                    if let Ok(r) = request(&p) {
                        let s = steps(&r, 0.0);
                        built += 1;
                        for step in &s {
                            for n in ["length", "width", "height", "diameter"] {
                                if let Some(x) = step.params.get(n).and_then(Value::as_f64) {
                                    assert!(x.is_finite() && x > 0.0, "{key}={v}: {n} = {x}");
                                }
                            }
                        }
                        let _ = fingerprint(&s);
                    }
                }
            }
        }
        assert!(built > 0);
        assert!(request(&json!([])).is_err());
        assert!(request(&json!({"end_panels": "front", "panel_thickness": f64::NAN})).is_ok());
    }
}
