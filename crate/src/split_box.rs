use serde_json::{Value, json};

use crate::battery::{self, Battery};
use crate::common::{
    PlanError, Step, boolean, box_step, choice, cylinder_axis_step, cylinder_step, din_clip_span,
    din_clip_steps, field, number, round,
};
use crate::cutouts::{self, Cutout, EDGE, Face, Rect, Rib, Shape, Shell, Turned, opening_step};

const OVERRUN: f64 = 1.0;
const LID_GAP: f64 = 12.0;
/// How far a mounting ear reaches beyond its end wall.
const EAR_REACH: f64 = 12.0;
const BOSS_D: f64 = 7.6;
/// Wall material that must stay behind an end-panel groove, in the side walls and the floor.
const MIN_GROOVE_SKIN: f64 = 0.8;
/// Width of the end-wall frame left around the window in front of an end panel.
const PANEL_FRAME: f64 = 1.0;
/// Gap between an end-panel groove and the screw boss moved behind it.
const BOSS_GAP: f64 = 1.0;
const STANDOFF_D: f64 = 6.0;
const MIN_PANEL_HEIGHT: f64 = 5.0;
/// Wall material on each side of the gasket groove.
const MIN_GASKET_LAND: f64 = 0.8;
/// Groove width and depth per mm of cord: 25 % squeeze, and the cord fills about 80 % of the groove.
const GASKET_WIDTH: f64 = 1.3;
const GASKET_DEPTH: f64 = 0.75;
/// Screw lugs of a gasketed box: they stand on the two end walls, flush with the side walls, and
/// are joined over their full width. Distance of the screw from the end wall, reach and width.
const LUG_SCREW: f64 = 3.3;
const LUG_REACH: f64 = LUG_SCREW + BOSS_D / 2.0;
const LUG_WIDTH: f64 = 9.0;
/// How far a lug reaches into the wall it is joined to; less than the land beside the groove.
const LUG_OVERLAP: f64 = 0.5;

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
    pub cutouts: Vec<Cutout>,
    /// A cord groove in the base rim, with the lid screws in lugs outside it.
    pub gasket_groove: bool,
    pub gasket_cord: f64,
    /// A compartment for battery cells along the -Y wall.
    pub battery: Option<Battery>,
}

impl Request {
    fn outer(&self) -> [f64; 2] {
        [round(self.inner_length + 2.0 * self.wall), round(self.inner_width + 2.0 * self.wall)]
    }

    /// How far the screw lugs of a gasketed box reach beyond its end walls.
    fn lug_reach(&self) -> f64 {
        if self.gasket_groove { LUG_REACH } else { 0.0 }
    }

    /// How far the base reaches beyond its end walls: screw lugs or mounting ears.
    fn base_reach(&self) -> f64 {
        let ears = if self.mount_ears { EAR_REACH } else { 0.0 };
        self.lug_reach().max(ears)
    }

    fn gasket_width(&self) -> f64 {
        round(self.gasket_cord * GASKET_WIDTH)
    }

    /// Length of the groove's centre line, which runs along the middle of the walls.
    fn gasket_length(&self) -> f64 {
        let [ol, ow] = self.outer();
        round(2.0 * (ol + ow - 2.0 * self.wall))
    }

    fn boss_height(&self) -> f64 {
        round(self.inner_height - self.lip_height - self.clearance)
    }

    fn has_inner_bosses(&self) -> bool {
        self.screw_style != "none" && !self.gasket_groove && self.boss_height() >= 4.0
    }

    /// Distance of the screw bosses from the outer faces of the -X and +X ends and the side walls.
    fn boss_offsets(&self) -> (f64, f64, f64) {
        let plain = round(self.wall + BOSS_D * 0.45);
        let behind_panel = round(self.wall + self.slot_width() + BOSS_GAP + BOSS_D / 2.0);
        (
            if self.front_panel() { behind_panel } else { plain },
            if self.back_panel() { behind_panel } else { plain },
            plain,
        )
    }

    /// The ventilation slots in one long wall as (x, z) corner and size, from the box's -X end.
    fn vent_slots(&self, preview: bool) -> Vec<([f64; 2], [f64; 2])> {
        if !self.vents || self.inner_height < 16.0 {
            return Vec::new();
        }
        let [ol, _] = self.outer();
        let (front_off, _, side_off) = self.boss_offsets();
        let boss_shift = if self.front_panel() { front_off - side_off } else { 0.0 };
        let slots = if preview { 3_usize } else { 6_usize };
        let slot_w = 3.0;
        let pitch = ((self.inner_length - 24.0 - 2.0 * boss_shift) / slots as f64).min(12.0);
        if pitch < 5.5 {
            return Vec::new();
        }
        let span = (slots - 1) as f64 * pitch + slot_w;
        let x0 = (ol - span) / 2.0;
        let height = (self.inner_height - 11.0).min(18.0);
        (0..slots)
            .map(|i| ([x0 + i as f64 * pitch, self.base_thickness + 5.0], [slot_w, height]))
            .collect()
    }

    /// Where a cutout may go on a face, in box coordinates (the box's -X/-Y/bottom corner is 0).
    fn face(&self, name: &str) -> Face {
        let [ol, ow] = self.outer();
        let (front_off, back_off, side_off) = self.boss_offsets();
        let r = BOSS_D / 2.0;
        // Walls: from above the floor to below the lid rim.
        let z = [
            self.base_thickness + EDGE,
            self.base_thickness + self.inner_height - self.lip_height - self.clearance - EDGE,
        ];
        let mid_z = self.base_thickness + self.inner_height / 2.0;
        let column = |at: f64| Rect { min: [at - r, 0.0], max: [at + r, self.base_thickness + self.inner_height] };
        let mut obstacles = Vec::new();
        match name {
            "front" | "back" => {
                let has_panel = if name == "front" { self.front_panel() } else { self.back_panel() };
                // A panel shows only through the window in its frame.
                let side = self.wall + if has_panel { PANEL_FRAME + EDGE } else { EDGE };
                let bottom = if has_panel { z[0] + PANEL_FRAME } else { z[0] };
                if self.has_inner_bosses() && !has_panel {
                    obstacles.push((column(side_off), "screw boss"));
                    obstacles.push((column(ow - side_off), "screw boss"));
                }
                if self.gasket_groove {
                    // Outside the wall, where a nut or a bezel needs its room.
                    let top = self.base_thickness + self.inner_height;
                    obstacles.push((Rect { min: [0.0, 0.0], max: [LUG_WIDTH, top] }, "screw lug"));
                    obstacles.push((Rect { min: [ow - LUG_WIDTH, 0.0], max: [ow, top] }, "screw lug"));
                }
                if name == "back" && self.cable_hole_diameter >= 2.0 {
                    let at = if has_panel {
                        self.base_thickness - self.panel_groove_depth + self.panel_size()[0] / 2.0
                    } else {
                        mid_z
                    };
                    let d = self.cable_hole_diameter;
                    obstacles.push((Rect::around([ow / 2.0, at], [d, d]), "cable hole"));
                }
                Face {
                    center: [ow / 2.0, mid_z],
                    area: Rect { min: [side, bottom], max: [ow - side, z[1]] },
                    obstacles,
                }
            }
            "left" | "right" => {
                let end = |has_panel: bool| self.wall + EDGE + if has_panel { self.slot_width() } else { 0.0 };
                if self.has_inner_bosses() {
                    obstacles.push((column(front_off), "screw boss"));
                    obstacles.push((column(ol - back_off), "screw boss"));
                }
                obstacles.extend(cutouts::slot_obstacles(&self.vent_slots(false)));
                if let Some(b) = self.battery.as_ref().filter(|_| name == "left") {
                    obstacles.push((b.wall_area(ol, self.base_thickness), "battery compartment"));
                }
                if name == "left" && self.din_clip {
                    // The rail runs over the full height between the clip's hooks.
                    let half = din_clip_span(self.clearance) / 2.0;
                    let rail = Rect { min: [ol / 2.0 - half, 0.0], max: [ol / 2.0 + half, z[1] + EDGE] };
                    obstacles.push((rail, "DIN rail"));
                }
                Face {
                    center: [ol / 2.0, mid_z],
                    area: Rect {
                        min: [end(self.front_panel()), z[0]],
                        max: [ol - end(self.back_panel()), z[1]],
                    },
                    obstacles,
                }
            }
            _ => {
                let side = self.wall + self.clearance + self.rim_thickness() + EDGE;
                if self.has_inner_bosses() {
                    for x in [front_off, ol - back_off] {
                        for y in [side_off, ow - side_off] {
                            obstacles.push((Rect::around([x, y], [BOSS_D, BOSS_D]), "screw boss"));
                        }
                    }
                }
                Face {
                    center: [ol / 2.0, ow / 2.0],
                    area: Rect { min: [side, side], max: [ol - side, ow - side] },
                    obstacles,
                }
            }
        }
    }

    /// The body a cutout goes into: 0 base, 1 lid, 2 front panel, 3 back panel.
    fn cutout_part(&self, c: &Cutout) -> usize {
        match c.face.as_str() {
            "lid" => 1,
            "front" if self.front_panel() => 2,
            "back" if self.back_panel() => 3,
            _ => 0,
        }
    }

    /// The strain relief rib behind a cable hole in a face; it stays clear of an end panel.
    fn rib(&self, face: &str) -> Rib {
        let panel = match face {
            "front" => self.front_panel(),
            "back" => self.back_panel(),
            _ => false,
        };
        if panel {
            Rib::behind_panel(round(self.wall + self.slot_width() + EDGE), self.base_thickness)
        } else {
            Rib::on_wall(self.wall, self.base_thickness)
        }
    }

    /// Middle of the PCB standoffs along Y: that of the room the battery compartment leaves.
    fn pcb_center_y(&self) -> f64 {
        let taken = self.battery.as_ref().map_or(0.0, Battery::width);
        round((self.outer()[1] + taken) / 2.0)
    }

    /// What already stands on the floor, in box coordinates.
    fn floor_blocks(&self) -> Vec<(Rect, &'static str)> {
        let [ol, ow] = self.outer();
        let mut out = Vec::new();
        if let Some(b) = &self.battery {
            out.push((b.area(ol, self.wall), "the battery compartment"));
        }
        if self.has_inner_bosses() {
            let (front, back, side) = self.boss_offsets();
            for x in [front, ol - back] {
                for y in [side, ow - side] {
                    out.push((Rect::around([x, y], [BOSS_D, BOSS_D]), "a screw boss"));
                }
            }
        }
        if self.pcb_preset != "none" {
            for sx in [-0.5, 0.5] {
                for sy in [-0.5, 0.5] {
                    let at = [ol / 2.0 + sx * self.pcb_x_pitch, self.pcb_center_y() + sy * self.pcb_y_pitch];
                    out.push((Rect::around(at, [STANDOFF_D, STANDOFF_D]), "a PCB standoff"));
                }
            }
        }
        out
    }

    fn rim_thickness(&self) -> f64 {
        1.8_f64.min(self.wall)
    }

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
    let cutouts = cutouts::request(params, &cutouts::FACES)?;
    let gasket_groove = boolean(params, "gasket_groove", false)?;
    let gasket_cord = number(params, "gasket_cord", 2.0, (1.5, 4.0))?;
    let battery = battery::request(params)?;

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
        cutouts,
        gasket_groove,
        gasket_cord,
        battery,
    };
    check_end_panels(&r)?;
    check_gasket(&r)?;
    if r.din_clip {
        let need = round(din_clip_span(r.clearance) + 1.0);
        if r.inner_length + 2.0 * r.wall < need {
            return Err(field(
                "din_clip",
                format!("needs an outer length of at least {need} mm (inner length + 2 x wall)"),
            ));
        }
    }
    check_battery(&r)?;
    cutouts::check_all(&r.cutouts, |name| r.face(name))?;
    cutouts::check_ribs(&r.cutouts, r.outer(), &r.floor_blocks(), |name| r.face(name), |name| r.rib(name))?;
    Ok(r)
}

fn check_battery(r: &Request) -> Result<(), PlanError> {
    let Some(b) = &r.battery else {
        return Ok(());
    };
    // Both ends stay clear of the screw bosses or the end walls, with room for the wires.
    let (front_off, back_off, _) = r.boss_offsets();
    let end = if r.has_inner_bosses() {
        front_off.max(back_off) + BOSS_D / 2.0
    } else {
        r.wall + if r.front_panel() { r.slot_width() } else { 0.0 }
    };
    let need = up(b.length() + 2.0 * (end + battery::WIRE_ROOM - r.wall));
    if r.inner_length < need - 1e-6 {
        return Err(field("inner_length", format!("must be at least {need} mm for the battery compartment")));
    }
    let pcb = if r.pcb_preset == "none" { 0.0 } else { r.pcb_y_pitch + 10.0 };
    let need = up(b.width() + pcb);
    if r.inner_width < need - 1e-6 {
        let what = if pcb > 0.0 { "the battery compartment beside the PCB standoffs" } else { "the battery compartment" };
        return Err(field("inner_width", format!("must be at least {need} mm for {what}")));
    }
    let need = up(b.head() + r.lip_height + r.clearance);
    if r.inner_height < need - 1e-6 {
        return Err(field("inner_height", format!("must be at least {need} mm, so that the cells fit under the lid's rim")));
    }
    Ok(())
}

/// One decimal, rounded up: a size asked for must be enough.
fn up(v: f64) -> f64 {
    ((v - 1e-6) * 10.0).ceil() / 10.0
}

fn check_gasket(r: &Request) -> Result<(), PlanError> {
    if !r.gasket_groove {
        return Ok(());
    }
    if r.screw_style == "none" {
        return Err(field("screw_style", "a gasket needs lid screws to press on it; choose a screw style"));
    }
    if r.end_panels != "none" {
        return Err(field("gasket_groove", "cannot go around slide-in end panels; set end_panels to none"));
    }
    if r.vents {
        return Err(field("gasket_groove", "makes no sense with ventilation slots; turn vents off"));
    }
    let need = round(r.gasket_width() + 2.0 * MIN_GASKET_LAND);
    if r.wall < need {
        return Err(field(
            "wall",
            format!("must be at least {need} mm for the groove of a {} mm gasket cord", r.gasket_cord),
        ));
    }
    Ok(())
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
    let [ol, ow] = r.outer();
    let bh = round(r.base_thickness + r.inner_height);
    // Screw lugs and mounting ears reach beyond the end walls: keep the usual gaps to earlier
    // bodies and the lid.
    let lug = r.lug_reach();
    let reach = r.base_reach();
    let origin_x = round(origin_x + reach);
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
    let (front_off, back_off, boss_off) = r.boss_offsets();
    let boss_h = r.boss_height();
    let screw_corners = [
        [round(origin_x + front_off), boss_off],
        [round(origin_x + ol - back_off), boss_off],
        [round(origin_x + ol - back_off), round(ow - boss_off)],
        [round(origin_x + front_off), round(ow - boss_off)],
    ];
    let hole_d = if r.screw_style == "heat-set-m3" { 4.0 } else { 2.7 };
    if r.has_inner_bosses() {
        for [bx, by] in screw_corners {
            out.push(cylinder_step(0, [bx, by, r.base_thickness], BOSS_D, boss_h, "join"));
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
        let cy = r.pcb_center_y();
        let dx = round(r.pcb_x_pitch / 2.0);
        let dy = round(r.pcb_y_pitch / 2.0);
        for [sx, sy] in [
            [cx - dx, cy - dy],
            [cx + dx, cy - dy],
            [cx + dx, cy + dy],
            [cx - dx, cy + dy],
        ] {
            out.push(cylinder_step(0, [round(sx), round(sy), r.base_thickness], STANDOFF_D, r.standoff_height, "join"));
            out.push(cylinder_step(0, [round(sx), round(sy), round(r.base_thickness + 0.8)], 2.6, r.standoff_height, "cut"));
        }
    }

    // Optional side mounting ears
    if r.mount_ears {
        let ear_w = EAR_REACH;
        let ear_d = ow.min(28.0);
        let ear_y = round((ow - ear_d) / 2.0);
        for ex in [round(origin_x - ear_w), round(origin_x + ol)] {
            out.push(box_step(0, false, None, [ex, ear_y, 0.0], [ear_w, ear_d, r.base_thickness], Some("join")));
            out.push(cylinder_step(0, [round(ex + ear_w / 2.0), round(ow / 2.0), -OVERRUN], 4.5, r.base_thickness + 2.0 * OVERRUN, "cut"));
        }
    }

    // Optional ventilation slots on long walls; only in the +Y wall when cells lie along the other
    let vents_from = if r.battery.is_some() { round(ow - r.wall - OVERRUN) } else { -OVERRUN };
    for ([vx, vz], [vw, vh]) in r.vent_slots(preview) {
        out.push(box_step(
            0,
            false,
            None,
            [round(origin_x + vx), vents_from, vz],
            [vw, round(ow + OVERRUN - vents_from), vh],
            Some("cut"),
        ));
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

    // Optional gasket: screw lugs outside the end walls and a cord groove along the base rim
    let lugs = screw_lugs(ol, ow);
    if r.gasket_groove {
        for (corner, [sx, sy]) in lugs {
            let size = [LUG_REACH + LUG_OVERLAP, LUG_WIDTH];
            out.push(box_step(0, false, None, [round(origin_x + corner[0]), corner[1], 0.0], [size[0], size[1], bh], Some("join")));
            out.push(cylinder_step(0, [round(origin_x + sx), sy, round(bh - 8.0)], hole_d, 9.0, "cut"));
        }
        let gw = r.gasket_width();
        let gd = round(r.gasket_cord * GASKET_DEPTH);
        let e = round((r.wall - gw) / 2.0);
        let (gl, gy) = (round(ol - 2.0 * e), round(ow - 2.0 * e));
        for (corner, size) in [
            ([e, e], [gl, gw]),
            ([e, ow - e - gw], [gl, gw]),
            ([e, e], [gw, gy]),
            ([ol - e - gw, e], [gw, gy]),
        ] {
            out.push(box_step(
                0,
                false,
                None,
                [round(origin_x + corner[0]), round(corner[1]), round(bh - gd)],
                [size[0], size[1], round(gd + OVERRUN)],
                Some("cut"),
            ));
        }
    }

    if let Some(b) = &r.battery {
        out.extend(b.steps(0, origin_x, ol, r.wall, r.base_thickness));
    }

    // Cutouts in the solid walls; those for an end panel or the lid follow with that part
    let shell = Shell { origin_x, outer: [ol, ow], wall: r.wall };
    for c in r.cutouts.iter().filter(|c| r.cutout_part(c) == 0) {
        out.extend(cutouts::wall_steps(0, c, &r.face(&c.face), &shell));
    }
    for c in r.cutouts.iter().filter(|c| c.has_rib()) {
        out.extend(r.rib(&c.face).steps(0, c, &r.face(&c.face), &shell));
    }

    // 2. Lid (Part 1) laid flat next to base on Z = 0
    let lx0 = round(origin_x + ol + LID_GAP + reach + lug);
    out.push(box_step(1, true, Some(LID), [lx0, 0.0, 0.0], [ol, ow, r.lid_thickness], None));

    // Inner alignment rim on lid (+Z)
    let rim_l = round(r.inner_length - 2.0 * r.clearance);
    let rim_w = round(r.inner_width - 2.0 * r.clearance);
    let rim_t = r.rim_thickness();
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

    if r.gasket_groove {
        for (corner, [sx, sy]) in lugs {
            let size = [LUG_REACH + LUG_OVERLAP, LUG_WIDTH];
            out.push(box_step(1, false, None, [round(lx0 + corner[0]), corner[1], 0.0], [size[0], size[1], r.lid_thickness], Some("join")));
            out.push(cylinder_step(1, [round(lx0 + sx), sy, -OVERRUN], 3.4, r.lid_thickness + 2.0 * OVERRUN, "cut"));
        }
    }

    // Cutouts in the lid. It lies on its outer face, turned over about X, so Y runs the other way.
    let lid_shell = Shell { origin_x: lx0, ..shell };
    for c in r.cutouts.iter().filter(|c| r.cutout_part(c) == 1) {
        out.extend(cutouts::lid_steps(1, c, &r.face(&c.face), &lid_shell, r.lid_thickness, Turned::AboutX));
    }

    // Lid corner screw holes
    if r.has_inner_bosses() {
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
        // Height runs along X from the groove bottom, width along Y from the side-wall groove.
        for c in r.cutouts.iter().filter(|c| r.cutout_part(c) == part) {
            let [u, v] = c.center(&r.face(&c.face));
            for o in &c.openings {
                let up = v + o.at[1] - (r.base_thickness - d);
                let across = u + o.at[0] - (r.wall - d + r.clearance);
                let turned = match o.shape {
                    Shape::Rect(w, h) => Shape::Rect(h, w),
                    round => round,
                };
                let base = [px + up, across, -OVERRUN];
                out.push(opening_step(part, turned, base, [0.0, 0.0, 1.0], round(panel_t + 2.0 * OVERRUN)));
            }
            let centre = [px + v - (r.base_thickness - d), u - (r.wall - d + r.clearance), cutouts::GLAND_WALL];
            out.extend(c.nut_pocket_step(part, centre, panel_t));
        }
        px = round(px + panel_h + LID_GAP);
    }

    out
}

/// The screw lugs as (corner of the lug's box, screw centre), from the box's -X/-Y corner.
fn screw_lugs(ol: f64, ow: f64) -> [([f64; 2], [f64; 2]); 4] {
    let mid = LUG_WIDTH / 2.0;
    let far_x = round(ol - LUG_OVERLAP);
    let far_y = round(ow - LUG_WIDTH);
    let screw_x = round(ol + LUG_SCREW);
    let screw_y = round(ow - mid);
    [
        ([-LUG_REACH, 0.0], [-LUG_SCREW, mid]),
        ([far_x, 0.0], [screw_x, mid]),
        ([far_x, far_y], [screw_x, screw_y]),
        ([-LUG_REACH, far_y], [-LUG_SCREW, screw_y]),
    ]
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
    if r.gasket_groove {
        let lugs = 2.0 * r.lug_reach();
        let [ol, _] = r.outer();
        v["outer_mm"][0] = json!(round(ol + lugs));
        v["gasket"] = json!({
            "cord_mm": r.gasket_cord,
            "groove_mm": [r.gasket_width(), round(r.gasket_cord * GASKET_DEPTH)],
            "cord_length_mm": r.gasket_length(),
        });
        notes.push("Lay soft round cord into the groove, ends butted along a straight side. Splash protection only: the box has no tested IP rating, and every cutout or cable hole needs a sealed part of its own.");
    }
    if let Some(b) = &r.battery {
        v["battery"] = b.reply();
        notes.extend(b.notes());
        if r.vents {
            notes.push("The ventilation slots are in the +Y side wall only; the cells lie along the other.");
        }
    }
    if let Some(list) = v["notes"].as_array_mut() {
        list.extend(notes.into_iter().map(Value::from));
    }
    cutouts::add_to_reply(&mut v, &r.cutouts, |name| r.face(name));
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

    #[test]
    fn mounting_ears_keep_the_gaps_to_earlier_bodies_and_the_lid() {
        let r = request(&json!({"mount_ears": true})).unwrap();
        let [ol, _] = r.outer();
        let s = steps(&r, 100.0);
        let corner = |x: &Step| x.params["corner"][0].as_f64().unwrap();
        let made: Vec<f64> = s.iter().filter(|x| x.creates).map(corner).collect();
        assert_eq!(made[0] - EAR_REACH, 100.0);
        assert_eq!(round(made[1] - (made[0] + ol + EAR_REACH)), LID_GAP);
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
                4644506784999372222, // mounting ears: moved to keep the gaps since 0.4.1
                6017003444991258504,
                4916572734508780626,
                16664210469064191217,
                4636917836534568015, // mounting ears, as above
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

#[cfg(test)]
mod cutout_and_gasket_tests {
    use super::*;

    fn field_of(params: Value) -> &'static str {
        match request(&params) {
            Err(PlanError::Field { field, .. }) => field,
            Ok(_) => "accepted",
        }
    }

    fn cuts(params: Value) -> Vec<Step> {
        // Only the steps the cutouts add to the same box without them.
        let with = steps(&request(&params).unwrap(), 0.0);
        let mut plain = params;
        for key in ["cutout_1", "cutout_2", "cutout_3"] {
            plain[key] = json!("none");
        }
        let without = steps(&request(&plain).unwrap(), 0.0);
        with.into_iter().filter(|s| !without.contains(s)).collect()
    }

    #[test]
    fn a_wall_cutout_goes_through_its_own_wall_only() {
        // Outer 94.8 x 64.8, wall 2.4; wall middle at Z = 2.4 + 17.5 = 19.9.
        let c = cuts(json!({"cutout_1": "usb-c", "cutout_1_across": 5.0, "cutout_1_up": -4.0}));
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].part, 0);
        assert_eq!(c[0].params["corner"], json!([91.4, 30.6, 12.0]));
        assert_eq!(c[0].params["length"], json!(4.4));
        assert_eq!(c[0].params["width"], json!(13.6));
        assert_eq!(c[0].params["height"], json!(7.8));

        let c = cuts(json!({"cutout_1": "button-16", "cutout_1_face": "left"}));
        assert_eq!(c[0].params["base"], json!([47.4, -1.0, 19.9]));
        assert_eq!(c[0].params["axis"], json!([0.0, 1.0, 0.0]));
        assert_eq!(c[0].params["diameter"], json!(16.2));
    }

    #[test]
    fn a_lid_cutout_is_mirrored_because_the_lid_prints_upside_down() {
        let c = cuts(json!({"cutout_1": "button-12", "cutout_1_face": "lid", "cutout_1_across": 10.0, "cutout_1_up": 8.0}));
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].part, 1);
        // Lid at X = 94.8 + 12; box centre (47.4, 32.4) + (10, 8), Y turned over: 64.8 - 40.4.
        assert_eq!(c[0].params["base"], json!([164.2, 24.4, -1.0]));
        let lcd = cuts(json!({"cutout_1": "lcd-1602", "cutout_1_face": "lid"}));
        assert_eq!(lcd.len(), 5, "window and four screw holes");
    }

    #[test]
    fn an_end_panel_takes_the_cutout_of_its_face() {
        let c = cuts(json!({"end_panels": "front", "cutout_1": "rocker-kcd1", "cutout_1_face": "front", "cutout_1_across": 6.0}));
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].part, 2);
        // Panel at X = 213.6, its bottom at box Z 1.2 and its side at box Y 1.45: centre (19.9 - 1.2, 38.4 - 1.45).
        assert_eq!(c[0].params["corner"], json!([225.6, 27.25, -1.0]));
        assert_eq!(c[0].params["length"], json!(13.4));
        assert_eq!(c[0].params["width"], json!(19.4));
        // The other end stays a solid wall.
        assert_eq!(cuts(json!({"end_panels": "front", "cutout_1": "usb-c"}))[0].part, 0);
    }

    #[test]
    fn cutouts_that_hit_something_are_field_errors() {
        assert_eq!(field_of(json!({"cutout_1": "lcd-1602"})), "cutout_1");
        assert_eq!(field_of(json!({"cutout_1": "usb-c", "cutout_1_up": 12.0})), "cutout_1");
        // Next to a corner boss: fine without screws.
        assert_eq!(field_of(json!({"cutout_1": "usb-c", "cutout_1_across": 20.0})), "cutout_1");
        assert_eq!(field_of(json!({"cutout_1": "usb-c", "cutout_1_across": 20.0, "screw_style": "none"})), "accepted");
        assert_eq!(field_of(json!({"cutout_1": "usb-c", "cable_hole_diameter": 6.0})), "cutout_1");
        assert_eq!(field_of(json!({"cutout_1": "usb-c", "cable_hole_diameter": 6.0, "cutout_1_across": 12.0})), "accepted");
        assert_eq!(field_of(json!({"cutout_1": "usb-c", "cutout_1_face": "right", "vents": true})), "cutout_1");
        assert_eq!(field_of(json!({"cutout_1": "usb-c", "cutout_1_face": "left", "din_clip": true})), "cutout_1");
        assert_eq!(field_of(json!({"cutout_1": "usb-c", "cutout_1_face": "right", "din_clip": true})), "accepted");
        // Two on one face.
        assert_eq!(field_of(json!({"cutout_1": "usb-c", "cutout_3": "button-12"})), "cutout_3");
        assert_eq!(field_of(json!({"cutout_1": "usb-c", "cutout_1_across": -9.0, "cutout_3": "button-12", "cutout_3_across": 9.0})), "accepted");
        assert_eq!(field_of(json!({"cutout_2": "custom-rect", "cutout_2_width": 1.0})), "cutout_2_width");
        assert_eq!(field_of(json!({"cutout_2": "vga"})), "cutout_2");
        assert_eq!(field_of(json!({"cutout_2": "usb-c", "cutout_2_face": "floor"})), "cutout_2_face");
    }

    #[test]
    fn gasket_puts_the_screws_outside_the_groove() {
        let r = request(&json!({"gasket_groove": true, "wall": 4.2})).unwrap();
        let s = steps(&r, 0.0);
        let round_cuts: Vec<&Step> = s.iter().filter(|x| x.command == "solid.cylinder").collect();
        assert_eq!(round_cuts.len(), 8, "a pilot and a lid hole per corner, no inner bosses");
        // The base moves by the 7.1 mm lug so that it keeps its distance to earlier bodies.
        assert_eq!(round_cuts[0].params["base"], json!([3.8, 4.5, 29.4]));
        // Groove: 2.6 wide with 0.8 on both sides, 1.5 deep from Z = 37.4.
        assert!(s.iter().any(|x| x.params["corner"] == json!([7.9, 0.8, 35.9]) && x.params["length"] == json!(96.8) && x.params["width"] == json!(2.6)));
        // Base and lid lugs keep the usual 12 mm between them.
        let lid = s.iter().find(|x| x.creates && x.part == 1).unwrap();
        assert_eq!(lid.params["corner"][0], json!(131.7));
        let v = reply(&r, BASE, LID, &[]);
        assert_eq!(v["gasket"], json!({"cord_mm": 2.0, "groove_mm": [2.6, 1.5], "cord_length_mm": 316.8}));
        assert_eq!(v["outer_mm"], json!([112.6, 68.4, 39.8]));
    }

    #[test]
    fn gasket_needs_a_thick_wall_screws_and_a_closed_box() {
        assert_eq!(field_of(json!({"gasket_groove": true})), "wall");
        assert_eq!(field_of(json!({"gasket_groove": true, "wall": 5.0, "gasket_cord": 3.0})), "wall");
        assert_eq!(field_of(json!({"gasket_groove": true, "wall": 5.5, "gasket_cord": 3.0})), "accepted");
        assert_eq!(field_of(json!({"gasket_groove": true, "wall": 4.2, "screw_style": "none"})), "screw_style");
        assert_eq!(field_of(json!({"gasket_groove": true, "wall": 4.2, "vents": true})), "gasket_groove");
        assert_eq!(field_of(json!({"gasket_groove": true, "wall": 4.2, "end_panels": "front"})), "gasket_groove");
        // Lugs on the end walls keep their distance to a cutout there.
        assert_eq!(field_of(json!({"gasket_groove": true, "wall": 4.2, "cutout_1": "button-16", "cutout_1_across": 17.0})), "cutout_1");
        assert_eq!(field_of(json!({"gasket_groove": true, "wall": 4.2, "cutout_1": "button-16", "cutout_1_across": 16.0})), "accepted");
        // Off, the cord diameter does not matter.
        assert_eq!(field_of(json!({"gasket_cord": 4.0})), "accepted");
    }

    #[test]
    fn hostile_params_never_panic() {
        for v in [json!(null), json!(1e308), json!(-1e308), json!("lid"), json!([1]), json!(150.0), json!(true)] {
            for key in ["cutout_1", "cutout_1_face", "cutout_1_across", "cutout_1_up", "cutout_1_width", "cutout_1_height", "gasket_groove", "gasket_cord", "inner_height", "wall"] {
                for face in ["front", "back", "left", "right", "lid"] {
                    let mut p = json!({"cutout_1": "custom-rect", "cutout_1_face": face, "wall": 5.0, "gasket_groove": true});
                    p[key] = v.clone();
                    if let Ok(r) = request(&p) {
                        assert!(!steps(&r, 0.0).is_empty());
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod battery_tests {
    use super::*;
    use crate::probe::{Model, X, Y, Z};

    const KINDS: [(&str, f64, f64, f64); 4] = [
        ("aa", 14.5, 50.5, 12.0),
        ("aaa", 10.5, 44.5, 10.0),
        ("18650", 18.6, 65.5, 12.0),
        ("18650-protected", 19.0, 70.5, 12.0),
    ];

    fn field_of(params: Value) -> &'static str {
        match request(&params) {
            Err(PlanError::Field { field, .. }) => field,
            Ok(_) => "accepted",
        }
    }

    fn big(kind: &str, count: usize) -> Value {
        json!({"battery": kind, "battery_count": count, "inner_length": 110.0, "inner_width": 110.0})
    }

    /// Outer length, and the axis of cell `i` as (y, z).
    fn axis(r: &Request, i: usize, d: f64) -> (f64, [f64; 2]) {
        (r.outer()[0], [r.wall + (d + 0.6) / 2.0 + i as f64 * (d + 0.6 + 1.2), r.base_thickness + d / 2.0])
    }

    #[test]
    fn every_cell_can_be_put_in_from_above() {
        for (kind, d, length, _) in KINDS {
            for count in 1..=4 {
                let r = request(&big(kind, count)).unwrap();
                let m = Model::new(&steps(&r, 0.0), 0);
                for i in 0..count {
                    let (ol, [y, z]) = axis(&r, i, d);
                    let height = r.base_thickness + r.inner_height - z;
                    // The cell with its spring, and the way up to the open top.
                    let mid = [ol / 2.0, y, z + height / 2.0];
                    assert!(m.clear_box(mid, [X, Y, Z], [length / 2.0 + 2.0 - 0.01, d / 2.0, height / 2.0]), "{kind} {i}/{count}");
                    // It lies on the floor between walls and does not roll away.
                    assert!(m.solid([ol / 2.0, y, r.base_thickness - 0.1]));
                    let low = r.base_thickness + d * 0.4;
                    for side in [-1.0, 1.0] {
                        assert!(m.solid([ol / 2.0, y + side * (d / 2.0 + 0.5), low]), "{kind} {i}/{count} side {side}");
                    }
                }
            }
        }
    }

    #[test]
    fn plates_go_in_from_above_and_the_lips_hold_them() {
        for (kind, d, length, plate) in KINDS {
            let r = request(&big(kind, 2)).unwrap();
            let m = Model::new(&steps(&r, 0.0), 0);
            for i in 0..2 {
                let (ol, [y, z]) = axis(&r, i, d);
                for side in [-1.0, 1.0] {
                    // The plate stands 0.8 mm lip + half its 0.7 mm slot behind the cell's room.
                    let x = ol / 2.0 + side * (length / 2.0 + 2.0 + 0.8 + 0.35);
                    let top = r.base_thickness + r.inner_height;
                    let bottom = z - plate / 2.0;
                    assert!(m.clear_box([x, y, (top + bottom) / 2.0], [X, Y, Z], [0.2, plate / 2.0, (top - bottom) / 2.0 - 0.01]), "{kind} plate");
                    let out = [side, 0.0, 0.0];
                    // Its edges are held on both faces over the whole height.
                    for edge in [-1.0, 1.0] {
                        for up in [-0.45, 0.0, 0.45] {
                            let at = [x, y + edge * (plate / 2.0 - 0.4), z + up * plate];
                            assert!(!m.clear(at, out, 1.5), "{kind}: end wall");
                            assert!(!m.clear(at, [-side, 0.0, 0.0], 1.0), "{kind}: lip");
                        }
                    }
                    // Spring and terminal reach the cell; the solder tab gets out behind the plate.
                    assert!(m.clear_box([x - side, y, z], [X, Y, Z], [0.9, 3.4, 3.4]), "{kind} spring");
                    assert!(m.clear([x, y, z], out, 4.0), "{kind} tab");
                }
            }
        }
    }

    #[test]
    fn a_two_cell_compartment_fits_the_standard_box() {
        assert_eq!(field_of(json!({"battery": "aa"})), "accepted");
        assert_eq!(field_of(json!({"battery": "aaa", "battery_count": 4})), "accepted");
        assert_eq!(field_of(json!({"battery": "18650"})), "inner_length");
        assert_eq!(field_of(json!({"battery": "18650", "inner_length": 100.0})), "accepted");
    }

    /// The size an error asks for is accepted.
    #[test]
    fn the_size_asked_for_is_enough() {
        for (kind, ..) in KINDS {
            for extra in [json!({}), json!({"screw_style": "none"}), json!({"end_panels": "front-back"}), json!({"pcb_preset": "rpi-pico"}), json!({"gasket_groove": true, "wall": 5.0}), json!({"inner_height": 15.0})] {
                let mut p = json!({"battery": kind, "battery_count": 4});
                p.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
                for _ in 0..4 {
                    let Err(PlanError::Field { field, reason }) = request(&p) else { break };
                    let size: f64 = reason.split("at least ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
                    p[field] = json!(size);
                }
                let r = request(&p).unwrap_or_else(|e| panic!("{p}: {e:?}"));
                let own = r.battery.as_ref().unwrap().area(r.outer()[0], r.wall);
                for (rect, what) in &r.floor_blocks()[1..] {
                    assert!(!rect.closer_than(&own, 0.9), "{p}: {what}");
                }
            }
        }
    }

    #[test]
    fn everything_else_keeps_out_of_the_compartment() {
        let with = |extra: Value| {
            let mut p = json!({"battery": "aa", "inner_width": 80.0});
            p.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            p
        };
        assert_eq!(field_of(with(json!({"cutout_1": "usb-c", "cutout_1_face": "left"}))), "cutout_1");
        assert_eq!(field_of(with(json!({"cutout_1": "usb-c", "cutout_1_face": "right"}))), "accepted");
        assert_eq!(field_of(with(json!({"cutout_1": "cable-7", "cutout_1_across": -22.0, "screw_style": "none", "inner_length": 75.0}))), "cutout_1", "rib");
        assert_eq!(field_of(with(json!({"cutout_1": "cable-7", "cutout_1_across": 10.0}))), "accepted");
        // Vents: open to the electronics, closed towards the cells.
        let r = request(&with(json!({"vents": true}))).unwrap();
        let m = Model::new(&steps(&r, 0.0), 0);
        let ([vx, vz], [vw, vh]) = r.vent_slots(false)[2];
        let (x, z) = (vx + vw / 2.0, vz + vh / 2.0);
        assert!(m.clear([x, r.outer()[1] - r.wall - 0.5, z], Y, r.wall + 1.0));
        assert!(!m.clear([x, -0.5, z], Y, r.wall + 1.0));
    }

    #[test]
    fn hostile_params_never_panic() {
        for v in [json!(null), json!(1e308), json!(-1), json!("aa"), json!([1]), json!(4), json!(2.5), json!(true)] {
            for key in ["battery", "battery_count", "battery_contact_width", "battery_contact_thickness", "battery_spring_room", "inner_length", "wall"] {
                let mut p = big("aa", 4);
                p[key] = v.clone();
                if let Ok(r) = request(&p) {
                    assert!(!steps(&r, 0.0).is_empty());
                }
            }
        }
        assert_eq!(field_of(json!({"battery": "aaa", "battery_contact_width": 12.0})), "battery_contact_width");
        assert_eq!(field_of(json!({"battery": "aa", "battery_count": 5})), "battery_count");
        // Off, the other fields do not matter.
        assert_eq!(field_of(json!({"battery_contact_width": 18.0})), "accepted");
    }
}
