//! Ready-made openings for connectors, switches, buttons and displays.
//!
//! A cutout sits on one flat face and is described in that face's own two coordinates: `u` runs
//! along +Y on the end walls and along +X on the side walls and the lid; `v` runs up (+Z) on the
//! walls and along +Y on the lid. All of them are box coordinates of the closed box.

use serde_json::{Value, json};

use crate::common::{PlanError, Step, box_step, choice, cylinder_axis_step, field, number, round};

pub const SLOTS: usize = 3;
/// Material that must stay between two openings, or between an opening and an obstacle.
const MIN_WEB: f64 = 1.0;
/// Room between the usable area of a face and its walls, floor and lid rim.
pub const EDGE: f64 = 1.0;
const OVERRUN: f64 = 1.0;

/// Wall a cable gland can clamp: its thread is 8 mm long (9 mm on M20) and its nut 5 mm (6 mm)
/// thick. A thicker wall gets a pocket for the nut on the inside.
pub const GLAND_WALL: f64 = 3.0;
/// The strain relief rib: how far it reaches in from the wall, where the tie's tunnel starts and
/// its length and height. It takes cable ties up to 4.8 mm wide.
const RIB_REACH: f64 = 11.7;
const TUNNEL_START: f64 = 4.0;
const TUNNEL: [f64; 2] = [5.2, 2.5];
/// Material above and least material below the tunnel.
const RIB_TOP: f64 = 2.0;
const RIB_FOOT: f64 = 1.0;
/// The rib ends a little below the hole, so their surfaces do not touch along a line.
const RIB_DROP: f64 = 0.3;
/// How far the rib reaches into the wall it grows out of.
const RIB_OVERLAP: f64 = 0.5;

const KINDS: [&str; 21] = [
    "none",
    "usb-c",
    "dc-jack-8",
    "dc-jack-11",
    "rocker-kcd1",
    "toggle-6",
    "button-12",
    "button-16",
    "button-19",
    "button-22",
    "oled-0.96",
    "oled-1.3",
    "lcd-1602",
    "gland-m12",
    "gland-m16",
    "gland-m20",
    "cable-5",
    "cable-7",
    "cable-10",
    "custom-rect",
    "custom-round",
];
pub const FACES: [&str; 5] = ["front", "back", "left", "right", "lid"];

struct Keys {
    kind: &'static str,
    face: &'static str,
    u: &'static str,
    v: &'static str,
    width: &'static str,
    height: &'static str,
}

const KEYS: [Keys; SLOTS] = [
    Keys {
        kind: "cutout_1",
        face: "cutout_1_face",
        u: "cutout_1_across",
        v: "cutout_1_up",
        width: "cutout_1_width",
        height: "cutout_1_height",
    },
    Keys {
        kind: "cutout_2",
        face: "cutout_2_face",
        u: "cutout_2_across",
        v: "cutout_2_up",
        width: "cutout_2_width",
        height: "cutout_2_height",
    },
    Keys {
        kind: "cutout_3",
        face: "cutout_3_face",
        u: "cutout_3_across",
        v: "cutout_3_up",
        width: "cutout_3_width",
        height: "cutout_3_height",
    },
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// Width along `u`, height along `v`.
    Rect(f64, f64),
    Round(f64),
}

impl Shape {
    fn size(self) -> [f64; 2] {
        match self {
            Shape::Rect(w, h) => [w, h],
            Shape::Round(d) => [d, d],
        }
    }
}

/// One opening of a cutout: its shape and its centre relative to the cutout's centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Opening {
    pub shape: Shape,
    pub at: [f64; 2],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cutout {
    /// The parameter an error about this cutout names.
    pub key: &'static str,
    pub kind: String,
    pub face: String,
    /// Offset of the centre from the middle of the face.
    pub offset: [f64; 2],
    pub openings: Vec<Opening>,
    /// Room the part itself takes on the face, at least as large as its openings.
    pub room: [f64; 2],
}

/// An axis-aligned rectangle on a face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub min: [f64; 2],
    pub max: [f64; 2],
}

impl Rect {
    pub fn around(center: [f64; 2], size: [f64; 2]) -> Rect {
        Rect {
            min: [center[0] - size[0] / 2.0, center[1] - size[1] / 2.0],
            max: [center[0] + size[0] / 2.0, center[1] + size[1] / 2.0],
        }
    }

    pub fn at(min: [f64; 2], size: [f64; 2]) -> Rect {
        Rect { min, max: [min[0] + size[0], min[1] + size[1]] }
    }

    fn holds(&self, other: &Rect) -> bool {
        (0..2).all(|i| {
            other.min[i] >= self.min[i] - 1e-6 && other.max[i] <= self.max[i] + 1e-6
        })
    }

    pub fn closer_than(&self, other: &Rect, gap: f64) -> bool {
        (0..2).all(|i| {
            other.min[i] < self.max[i] + gap - 1e-6 && self.min[i] < other.max[i] + gap - 1e-6
        })
    }
}

/// What a face offers: the middle that offsets count from, the usable area and what is in the way.
#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    pub center: [f64; 2],
    pub area: Rect,
    pub obstacles: Vec<(Rect, &'static str)>,
}

/// Ventilation slots, given as corner and size, as obstacles.
pub fn slot_obstacles(slots: &[([f64; 2], [f64; 2])]) -> Vec<(Rect, &'static str)> {
    slots.iter().map(|(at, size)| (Rect::at(*at, *size), "ventilation slots")).collect()
}

/// The openings of a preset and the room its part takes. Openings include a printing allowance.
fn preset(kind: &str) -> Option<(Vec<Opening>, [f64; 2])> {
    let one = |shape: Shape| (vec![Opening { shape, at: [0.0, 0.0] }], shape.size());
    Some(match kind {
        // Passes the whole plug housing (at most 12.85 x 7.0 mm), so the plug seats fully in a
        // receptacle that sits behind the wall.
        "usb-c" => one(Shape::Rect(13.6, 7.8)),
        // Threaded 5.5 x 2.1 mm barrel jacks for 8 mm and 11 mm (DC-099) panel holes.
        "dc-jack-8" => one(Shape::Round(8.2)),
        "dc-jack-11" => one(Shape::Round(11.2)),
        // Panel hole 19.2 x 13.2 mm; the bezel is 21 x 15 mm.
        "rocker-kcd1" => (one(Shape::Rect(19.4, 13.4)).0, [21.0, 15.0]),
        "toggle-6" => one(Shape::Round(6.5)),
        "button-12" => one(Shape::Round(12.2)),
        "button-16" => one(Shape::Round(16.2)),
        "button-19" => one(Shape::Round(19.2)),
        "button-22" => one(Shape::Round(22.3)),
        // Windows over the lit area (21.7 x 10.9 and 29.4 x 14.7 mm); the room is the glass
        // and the module behind it.
        "oled-0.96" => (one(Shape::Rect(24.0, 13.0)).0, [26.7, 19.3]),
        "oled-1.3" => (one(Shape::Rect(31.5, 17.0)).0, [39.5, 30.0]),
        // The metal bezel comes through; four M3 screws at 75 x 31 mm; the board is 80 x 36 mm.
        "lcd-1602" => {
            let mut openings = one(Shape::Rect(72.6, 25.4)).0;
            for at in [[-37.5, -15.5], [37.5, -15.5], [37.5, 15.5], [-37.5, 15.5]] {
                openings.push(Opening { shape: Shape::Round(3.2), at });
            }
            (openings, [80.0, 36.0])
        }
        // Hole and nut of polyamide glands with a metric thread (Legrand 3 815 58 to 60 and
        // 3 866 71 to 73): holes 12.7, 16.2 and 20.4 mm, nuts 19, 24 and 28 mm across.
        "gland-m12" => (one(Shape::Round(12.7)).0, [20.0, 20.0]),
        "gland-m16" => (one(Shape::Round(16.4)).0, [25.0, 25.0]),
        "gland-m20" => (one(Shape::Round(20.6)).0, [29.0, 29.0]),
        // Cables up to 5, 7 and 10 mm; the room is that of the tie around cable and rib.
        "cable-5" => (one(Shape::Round(5.4)).0, [10.4, 9.4]),
        "cable-7" => (one(Shape::Round(7.4)).0, [12.4, 11.4]),
        "cable-10" => (one(Shape::Round(10.4)).0, [15.4, 14.4]),
        _ => return None,
    })
}

/// The cutouts asked for, on one of the `faces` the box offers.
pub fn request(params: &Value, faces: &[&str]) -> Result<Vec<Cutout>, PlanError> {
    let mut out = Vec::new();
    for keys in &KEYS {
        let kind = choice(params, keys.kind, "none", &KINDS)?;
        if kind == "none" {
            continue;
        }
        let face = choice(params, keys.face, "back", faces)?;
        let u = number(params, keys.u, 0.0, (-150.0, 150.0))?;
        let v = number(params, keys.v, 0.0, (-125.0, 125.0))?;
        let (openings, room) = match preset(&kind) {
            Some(p) => p,
            None => {
                let w = number(params, keys.width, 20.0, (2.0, 200.0))?;
                let shape = if kind == "custom-round" {
                    Shape::Round(w)
                } else {
                    Shape::Rect(w, number(params, keys.height, 10.0, (2.0, 200.0))?)
                };
                (vec![Opening { shape, at: [0.0, 0.0] }], shape.size())
            }
        };
        out.push(Cutout { key: keys.kind, kind, face, offset: [u, v], openings, room });
    }
    Ok(out)
}

impl Cutout {
    pub fn center(&self, face: &Face) -> [f64; 2] {
        [round(face.center[0] + self.offset[0]), round(face.center[1] + self.offset[1])]
    }

    /// Whether a rib for a cable tie stands behind the cutout.
    pub fn has_rib(&self) -> bool {
        self.kind.starts_with("cable-")
    }

    /// Diameter of the nut pocket of a cable gland.
    fn nut_pocket(&self) -> Option<f64> {
        self.kind.starts_with("gland-").then_some(self.room[0])
    }

    /// The part of the face the cutout takes; a rib takes the wall below its hole as well.
    fn claim(&self, face: &Face) -> Rect {
        let mut own = Rect::around(self.center(face), self.room);
        if self.has_rib() {
            own.min[1] = own.min[1].min(face.area.min[1]);
        }
        own
    }

    /// The nut pocket in a plate that lies on its outer face; `base` is its centre above it.
    pub fn nut_pocket_step(&self, part: usize, base: [f64; 3], thickness: f64) -> Option<Step> {
        let d = self.nut_pocket().filter(|_| thickness > GLAND_WALL)?;
        Some(opening_step(part, Shape::Round(d), base, [0.0, 0.0, 1.0], round(thickness - GLAND_WALL + OVERRUN)))
    }

    fn hole(&self) -> f64 {
        self.openings.first().map_or(0.0, |o| o.shape.size()[1])
    }

    fn rib_top(&self, face: &Face) -> f64 {
        round(self.center(face)[1] - self.hole() / 2.0 - RIB_DROP)
    }

    /// The nearest offset that brings `own` into the usable area, if it is small enough for it.
    fn fitting_offset(&self, face: &Face, own: &Rect) -> Option<[f64; 2]> {
        let mut out = self.offset;
        for (i, value) in out.iter_mut().enumerate() {
            let (below, above) = (face.area.min[i] - own.min[i], own.max[i] - face.area.max[i]);
            if below > 1e-6 {
                *value = ((*value + below - 1e-6) * 10.0).ceil() / 10.0;
            } else if above > 1e-6 {
                *value = ((*value - above + 1e-6) * 10.0).floor() / 10.0;
            }
        }
        let moved = Cutout { offset: out, ..self.clone() };
        face.area.holds(&Rect::around(moved.center(face), self.room)).then_some(out)
    }

    /// Checks that the cutout lies in the usable area, clear of obstacles and of `earlier` ones.
    pub fn check(&self, face: &Face, earlier: &[Cutout]) -> Result<(), PlanError> {
        if self.has_rib() && self.face == "lid" {
            return Err(field(self.key, "has its strain relief on the floor; choose a wall instead of the lid"));
        }
        let own = Rect::around(self.center(face), self.room);
        if !face.area.holds(&own) {
            if let Some(offset) = self.fitting_offset(face, &own) {
                let hints: Vec<String> = ["across", "up"]
                    .iter()
                    .zip(offset)
                    .zip(self.offset)
                    .filter(|((_, new), old)| new != old)
                    .map(|((name, new), _)| format!("offset {name} = {new} mm"))
                    .collect();
                return Err(field(
                    self.key,
                    format!("is too close to the edge of the {} face; it fits with {}", self.face, hints.join(" and ")),
                ));
            }
            let free = [face.area.max[0] - face.area.min[0], face.area.max[1] - face.area.min[1]];
            return Err(field(
                self.key,
                format!(
                    "does not fit on the {} face: it needs {} x {} mm and the usable area is {} x {} mm; move it, enlarge the box or choose another face",
                    self.face, self.room[0], self.room[1], tenth(free[0].max(0.0)), tenth(free[1].max(0.0)),
                ),
            ));
        }
        let own = self.claim(face);
        for (rect, what) in &face.obstacles {
            if rect.closer_than(&own, MIN_WEB) {
                return Err(field(
                    self.key,
                    format!("runs into the {what} on the {} face; move it or choose another face", self.face),
                ));
            }
        }
        for other in earlier.iter().filter(|o| o.face == self.face) {
            if other.claim(face).closer_than(&own, MIN_WEB) {
                return Err(field(
                    self.key,
                    format!("overlaps {} on the {} face; move one of them", other.key, self.face),
                ));
            }
        }
        Ok(())
    }

    pub fn reply(&self, face: &Face) -> Value {
        let size = self.openings.first().map_or([0.0, 0.0], |o| o.shape.size());
        json!({
            "type": self.kind,
            "face": self.face,
            "opening_mm": size,
            "center_mm": self.center(face),
        })
    }
}

/// Checks every cutout against its face and the cutouts before it.
pub fn check_all(cutouts: &[Cutout], face: impl Fn(&str) -> Face) -> Result<(), PlanError> {
    for (i, c) in cutouts.iter().enumerate() {
        c.check(&face(&c.face), &cutouts[..i])?;
    }
    Ok(())
}

/// Adds the cutouts to a tool's reply, if there are any.
pub fn add_to_reply(reply: &mut Value, cutouts: &[Cutout], face: impl Fn(&str) -> Face) {
    if cutouts.is_empty() {
        return;
    }
    reply["cutouts"] = cutouts.iter().map(|c| c.reply(&face(&c.face))).collect();
    if let Some(notes) = reply["notes"].as_array_mut() {
        notes.push(json!(REPLY_NOTE));
        if cutouts.iter().any(Cutout::has_rib) {
            notes.push(json!(RIB_NOTE));
        }
        if cutouts.iter().any(|c| c.nut_pocket().is_some()) {
            notes.push(json!(GLAND_NOTE));
        }
    }
}

const RIB_NOTE: &str = "Lay each cable on the rib behind its hole and hold it with a cable tie (up to 4.8 mm wide) through the rib's tunnel.";
const GLAND_NOTE: &str = "Cable glands seal only with their own sealing ring under the head; the box itself has no tested IP rating.";
const REPLY_NOTE: &str = "Cutout centres are box coordinates (Y, Z on the end walls, X, Z on the side walls, X, Y on the lid) from the box's lower -X/-Y corner.";

/// The box a cutout goes into: where it starts along X, its outer length and width, its wall.
#[derive(Debug, Clone, Copy)]
pub struct Shell {
    pub origin_x: f64,
    pub outer: [f64; 2],
    pub wall: f64,
}

/// A rib behind a cable hole, joined to the wall and the floor. The cable lies on it and a cable
/// tie through its tunnel holds the cable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rib {
    /// Where the rib starts, measured from the outer face of its wall.
    start: f64,
    floor: f64,
}

impl Rib {
    /// A rib that grows out of a wall of this thickness.
    pub fn on_wall(wall: f64, floor: f64) -> Rib {
        Rib { start: wall - RIB_OVERLAP, floor }
    }

    /// A rib that stands on the floor from `start` on, behind a slide-in panel.
    pub fn behind_panel(start: f64, floor: f64) -> Rib {
        Rib { start, floor }
    }

    /// The rib's floor area, or that of its tunnel, in box coordinates.
    fn plan(&self, c: &Cutout, face: &Face, outer: [f64; 2], from: f64, to: f64, side: f64) -> Rect {
        let u = c.center(face)[0];
        let half = c.hole() / 2.0 + 1.0 + side;
        let (a, b) = (self.start + from, self.start + to);
        match c.face.as_str() {
            "front" => Rect { min: [a, u - half], max: [b, u + half] },
            "back" => Rect { min: [outer[0] - b, u - half], max: [outer[0] - a, u + half] },
            "left" => Rect { min: [u - half, a], max: [u + half, b] },
            _ => Rect { min: [u - half, outer[1] - b], max: [u + half, outer[1] - a] },
        }
    }

    fn area(&self, c: &Cutout, face: &Face, outer: [f64; 2]) -> Rect {
        self.plan(c, face, outer, 0.0, RIB_REACH + RIB_OVERLAP, 0.0)
    }

    pub fn steps(&self, part: usize, c: &Cutout, face: &Face, shell: &Shell) -> Vec<Step> {
        let top = c.rib_top(face);
        let block = |r: Rect, z0: f64, z1: f64, op: &str| {
            let corner = [shell.origin_x + r.min[0], r.min[1], z0];
            box_step(part, false, None, corner, [r.max[0] - r.min[0], r.max[1] - r.min[1], z1 - z0], Some(op))
        };
        let from = RIB_OVERLAP + TUNNEL_START;
        let tunnel = self.plan(c, face, shell.outer, from, from + TUNNEL[0], OVERRUN);
        vec![
            block(self.area(c, face, shell.outer), self.floor - RIB_OVERLAP, top, "join"),
            block(tunnel, top - RIB_TOP - TUNNEL[1], top - RIB_TOP, "cut"),
        ]
    }
}

/// Checks the ribs of all cable holes: high enough for the tunnel, and clear of each other and of
/// the `blocks` on the floor. `rib` gives the rib of a face.
pub fn check_ribs(
    cutouts: &[Cutout],
    outer: [f64; 2],
    blocks: &[(Rect, &'static str)],
    face: impl Fn(&str) -> Face,
    rib: impl Fn(&str) -> Rib,
) -> Result<(), PlanError> {
    let mut taken: Vec<(Rect, &str)> = blocks.to_vec();
    for c in cutouts.iter().filter(|c| c.has_rib()) {
        let (f, r) = (face(&c.face), rib(&c.face));
        let missing = r.floor + RIB_FOOT + TUNNEL[1] + RIB_TOP - c.rib_top(&f);
        if missing > 1e-6 {
            return Err(field(
                c.key,
                format!("is too low for its strain relief; move it up by {} mm or make the box higher", (missing * 10.0).ceil() / 10.0),
            ));
        }
        let own = r.area(c, &f, outer);
        if let Some((_, what)) = taken.iter().find(|(rect, _)| rect.closer_than(&own, MIN_WEB)) {
            return Err(field(c.key, format!("has its strain relief where {what} is; move it or choose another face")));
        }
        taken.push((own, c.key));
    }
    Ok(())
}

/// Cuts a cutout through its own wall of the box, which is `part`.
pub fn wall_steps(part: usize, c: &Cutout, face: &Face, shell: &Shell) -> Vec<Step> {
    let Shell { origin_x, outer: [ol, ow], wall } = *shell;
    let [u, v] = c.center(face);
    let depth = round(wall + 2.0 * OVERRUN);
    let mut out: Vec<Step> = c
        .openings
        .iter()
        .map(|o| {
            let (u, v) = (u + o.at[0], v + o.at[1]);
            let (along, base) = match c.face.as_str() {
                "front" => ([1.0, 0.0, 0.0], [origin_x - OVERRUN, u, v]),
                "back" => ([1.0, 0.0, 0.0], [origin_x + ol - wall - OVERRUN, u, v]),
                "left" => ([0.0, 1.0, 0.0], [origin_x + u, -OVERRUN, v]),
                _ => ([0.0, 1.0, 0.0], [origin_x + u, ow - wall - OVERRUN, v]),
            };
            opening_step(part, o.shape, base, along, depth)
        })
        .collect();
    if let Some(d) = c.nut_pocket().filter(|_| wall > GLAND_WALL) {
        let deep = round(wall - GLAND_WALL + OVERRUN);
        let (along, base) = match c.face.as_str() {
            "front" => ([1.0, 0.0, 0.0], [origin_x + GLAND_WALL, u, v]),
            "back" => ([1.0, 0.0, 0.0], [origin_x + ol - wall - OVERRUN, u, v]),
            "left" => ([0.0, 1.0, 0.0], [origin_x + u, GLAND_WALL, v]),
            _ => ([0.0, 1.0, 0.0], [origin_x + u, ow - wall - OVERRUN, v]),
        };
        out.push(opening_step(part, Shape::Round(d), base, along, deep));
    }
    out
}

/// How a lid printed on its outer face was turned over from its place on the box. The openings
/// are mirrored across that axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Turned {
    AboutX,
    AboutY,
}

/// Cuts a cutout through a lid plate that lies beside the box at `shell.origin_x`.
pub fn lid_steps(part: usize, c: &Cutout, face: &Face, shell: &Shell, thickness: f64, turned: Turned) -> Vec<Step> {
    let [ol, ow] = shell.outer;
    let [u, v] = c.center(face);
    let place = |at: [f64; 2], z: f64| {
        let (u, v) = (u + at[0], v + at[1]);
        let (x, y) = match turned {
            Turned::AboutX => (u, ow - v),
            Turned::AboutY => (ol - u, v),
        };
        [shell.origin_x + x, y, z]
    };
    let up = [0.0, 0.0, 1.0];
    let mut out: Vec<Step> = c
        .openings
        .iter()
        .map(|o| opening_step(part, o.shape, place(o.at, -OVERRUN), up, round(thickness + 2.0 * OVERRUN)))
        .collect();
    out.extend(c.nut_pocket_step(part, place([0.0, 0.0], GLAND_WALL), thickness));
    out
}

/// Cuts one opening through a plate. `base` is the opening's centre where the cut starts and
/// `along` the direction it runs. A rectangle's width lies along Y for X cuts, else along X.
pub fn opening_step(part: usize, shape: Shape, base: [f64; 3], along: [f64; 3], depth: f64) -> Step {
    match shape {
        Shape::Round(d) => cylinder_axis_step(part, base, d, depth, Some(along), "cut"),
        Shape::Rect(w, h) => {
            let size = if along[0] > 0.0 {
                [depth, w, h]
            } else if along[1] > 0.0 {
                [w, depth, h]
            } else {
                [w, h, depth]
            };
            let mut corner = base;
            for i in 0..3 {
                if along[i] == 0.0 {
                    corner[i] -= size[i] / 2.0;
                }
            }
            box_step(part, false, None, corner, size, Some("cut"))
        }
    }
}

/// One decimal, rounded down: a usable area must not read larger than it is.
fn tenth(v: f64) -> f64 {
    ((v + 1e-6) * 10.0).floor() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_that_only_sits_wrong_is_told_the_offset_that_fits() {
        let face = Face {
            center: [30.0, 17.4],
            area: Rect { min: [3.4, 3.4], max: [56.6, 28.4] },
            obstacles: Vec::new(),
        };
        let check = |params: Value| request(&params, &["front"]).unwrap()[0].check(&face, &[]);
        let gland = |across: f64, up: f64| {
            json!({"cutout_1": "gland-m16", "cutout_1_face": "front", "cutout_1_across": across, "cutout_1_up": up})
        };
        let told = |p: Value| format!("{:?}", check(p).unwrap_err());
        let message = told(gland(0.0, 0.0));
        assert!(message.contains("it fits with offset up = -1.5 mm"), "{message}");
        let message = told(gland(20.0, 0.0));
        assert!(message.contains("it fits with offset across = 14.1 mm and offset up = -1.5 mm"), "{message}");
        check(gland(14.1, -1.5)).unwrap();
        let message = told(json!({"cutout_1": "gland-m20", "cutout_1_face": "front"}));
        assert!(message.contains("does not fit on the front face"), "{message}");
    }

    #[test]
    fn every_ready_made_kind_has_a_preset_that_fits_its_room() {
        for kind in KINDS.iter().filter(|k| **k != "none" && !k.starts_with("custom")) {
            let (openings, room) = preset(kind).unwrap();
            let room = Rect::around([0.0, 0.0], room);
            for o in &openings {
                assert!(room.holds(&Rect::around(o.at, o.shape.size())), "{kind}");
            }
            // Separate openings of one preset must not touch.
            for (i, a) in openings.iter().enumerate() {
                for b in &openings[i + 1..] {
                    let (a, b) = (Rect::around(a.at, a.shape.size()), Rect::around(b.at, b.shape.size()));
                    assert!(!a.closer_than(&b, MIN_WEB), "{kind}");
                }
            }
        }
    }
}

#[cfg(test)]
mod gland_and_strain_relief_tests {
    use super::*;
    use crate::probe::{Model, X, Y, Z, along};
    use crate::{din_enclosure, hinged_box, sliding_box, snap_box, split_box};

    type Built = Result<(Vec<Step>, [f64; 3]), PlanError>;

    /// The steps of every box at X = 0 and its outer length, outer width and floor thickness.
    fn boxes(p: &Value) -> Vec<(&'static str, Built)> {
        macro_rules! build {
            ($m:ident, $floor:ident) => {
                $m::request(p).map(|r| ($m::steps(&r, 0.0), [r.inner_length + 2.0 * r.wall, r.inner_width + 2.0 * r.wall, r.$floor]))
            };
        }
        vec![
            ("split", build!(split_box, base_thickness)),
            ("snap", build!(snap_box, wall)),
            ("din", build!(din_enclosure, wall)),
            ("sliding", build!(sliding_box, wall)),
            ("hinged", build!(hinged_box, wall)),
        ]
    }

    fn field_of(r: Result<impl Sized, PlanError>) -> &'static str {
        match r {
            Err(PlanError::Field { field, .. }) => field,
            Ok(_) => "accepted",
        }
    }

    /// Middle of a wall's outer face at height `z`, the way in and the way across.
    fn wall_frame(face: &str, [ol, ow, _]: [f64; 3], z: f64) -> ([f64; 3], [f64; 3], [f64; 3]) {
        match face {
            "front" => ([0.0, ow / 2.0, z], X, Y),
            "back" => ([ol, ow / 2.0, z], [-1.0, 0.0, 0.0], Y),
            "left" => ([ol / 2.0, 0.0, z], Y, X),
            _ => ([ol / 2.0, ow, z], [0.0, -1.0, 0.0], X),
        }
    }

    #[test]
    fn a_cable_runs_straight_in_over_a_rib_with_a_tunnel_for_the_tie() {
        for kind in ["cable-5", "cable-7", "cable-10"] {
            for face in ["front", "back", "left", "right"] {
                let p = json!({"cutout_1": kind, "cutout_1_face": face, "inner_height": 50.0, "wall": 2.4,
                    "vents": false, "latch": false, "terminal_cutout_width": 0.0});
                for (name, built) in boxes(&p) {
                    if (name == "hinged" && face == "right") || (name == "din" && face == "left") {
                        continue; // hinge and rail
                    }
                    let what = format!("{name} {face} {kind}");
                    let (steps, size) = built.unwrap_or_else(|e| panic!("{what}: {e:?}"));
                    let m = Model::new(&steps, 0);
                    let d: f64 = kind.trim_start_matches("cable-").parse().unwrap();
                    let (at, inward, across) = wall_frame(face, size, size[2] + 25.0);
                    let down = [0.0, 0.0, -1.0];
                    // The cable itself, from outside to beyond the rib.
                    assert!(m.clear_box(along(at, inward, 7.0), [inward, across, Z], [8.0, d * 0.35, d * 0.35]), "{what}: cable");
                    // Over the tunnel: 2 mm of rib, the tunnel, and rib again down to the floor.
                    let over = along(at, inward, 2.4 + TUNNEL_START + TUNNEL[0] / 2.0);
                    let runs = m.runs(over, down, size[2] + 25.0);
                    assert_eq!(runs.len(), 2, "{what}: {runs:?}");
                    assert!((runs[0].1 - runs[0].0 - RIB_TOP).abs() < 0.05, "{what}: {runs:?}");
                    assert!(runs[0].0 - d / 2.0 < 0.6, "{what}: the cable hangs {} mm above the rib", runs[0].0 - d / 2.0);
                    // A 4.8 x 1.5 mm tie passes sideways through the tunnel.
                    let mid = along(over, down, (runs[0].1 + runs[1].0) / 2.0);
                    assert!(m.clear_box(mid, [across, inward, Z], [d / 2.0 + 3.0, 2.4, 0.75]), "{what}: tie");
                }
            }
        }
    }

    #[test]
    fn a_gland_nut_always_finds_a_wall_it_can_clamp() {
        for (kind, nut) in [("gland-m12", 19.0), ("gland-m16", 24.0), ("gland-m20", 28.0)] {
            for wall in [2.4_f64, 3.0, 5.0] {
                let p = json!({"cutout_1": kind, "inner_height": 50.0, "wall": wall, "base_thickness": wall, "vents": false});
                for (name, built) in boxes(&p) {
                    let (steps, size) = built.unwrap();
                    let m = Model::new(&steps, 0);
                    let (at, inward, across) = wall_frame("back", size, size[2] + 25.0);
                    for side in [-1.0, 1.0] {
                        let from = along(along(at, across, side * (nut / 2.0 - 0.1)), inward, -1.0);
                        let runs = m.runs(from, inward, 12.0);
                        assert_eq!(runs.len(), 1, "{name} {kind} {wall}: {runs:?}");
                        assert!((runs[0].1 - runs[0].0 - wall.min(GLAND_WALL)).abs() < 0.05, "{name} {kind} {wall}: {runs:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_gland_in_a_thick_lid_or_panel_gets_its_nut_pocket_inside() {
        let p = json!({"cutout_1": "gland-m16", "cutout_1_face": "lid", "cutout_1_across": 10.0, "cutout_1_up": 5.0,
            "wall": 5.0, "lid_thickness": 5.0, "cutout_2": "gland-m12", "cutout_2_face": "front", "cutout_2_across": 6.0,
            "end_panels": "front", "panel_thickness": 5.0, "base_thickness": 5.0});
        let r = split_box::request(&p).unwrap();
        let steps = split_box::steps(&r, 0.0);
        for (part, d) in [(1, 16.4), (2, 12.7)] {
            let hole = steps.iter().find(|s| s.part == part && s.command == "solid.cylinder" && s.params["diameter"] == json!(d)).unwrap();
            let c = |i: usize| hole.params["base"][i].as_f64().unwrap();
            let m = Model::new(&steps, part);
            assert!(m.clear([c(0), c(1), -0.5], Z, 7.0));
            let runs = m.runs([c(0) + d / 2.0 + 1.5, c(1), -0.5], Z, 7.0);
            assert_eq!(runs.len(), 1);
            assert!((runs[0].1 - runs[0].0 - GLAND_WALL).abs() < 0.05, "part {part}: {runs:?}");
        }
    }

    #[test]
    fn a_panel_can_slide_in_past_the_rib() {
        let r = split_box::request(&json!({"end_panels": "front-back", "cutout_1": "cable-7", "cutout_2": "cable-5", "cutout_2_face": "front"})).unwrap();
        let m = Model::new(&split_box::steps(&r, 0.0), 0);
        let [ol, ow] = [r.inner_length + 2.0 * r.wall, r.inner_width + 2.0 * r.wall];
        for x in [r.wall + 1.25, ol - r.wall - 1.25] {
            assert!(m.clear_box([x, ow / 2.0, 20.0], [X, Y, Z], [1.2, 28.0, 17.0]), "panel at {x}");
        }
    }

    #[test]
    fn what_does_not_fit_is_a_field_error() {
        let split = |p: Value| field_of(split_box::request(&p));
        let snap = |p: Value| field_of(snap_box::request(&p));
        assert_eq!(split(json!({"cutout_1": "cable-7", "cutout_1_face": "lid"})), "cutout_1");
        assert_eq!(split(json!({"cutout_1": "cable-7"})), "accepted");
        assert_eq!(split(json!({"cutout_1": "cable-7", "cutout_1_up": -9.0})), "cutout_1", "no height for the tunnel");
        assert_eq!(split(json!({"cutout_1": "gland-m20", "cutout_1_up": -1.5})), "accepted");
        assert_eq!(snap(json!({"cutout_1": "gland-m20"})), "cutout_1", "flat box");
        assert_eq!(snap(json!({"cutout_1": "cable-7"})), "accepted");
        // Another cutout below the cable, where the rib is.
        assert_eq!(split(json!({"inner_height": 60.0, "cutout_1": "cable-5", "cutout_1_up": 15.0, "cutout_2": "usb-c", "cutout_2_up": -10.0})), "cutout_2");
        // A PCB standoff right behind the wall.
        let board = json!({"pcb_preset": "custom", "pcb_x_pitch": 76.0, "pcb_y_pitch": 10.0, "cutout_1": "cable-7"});
        assert_eq!(split(board.clone()), "cutout_1");
        let mut moved = board;
        moved["cutout_1_across"] = json!(18.0);
        moved["screw_style"] = json!("none");
        assert_eq!(split(moved), "accepted");
        // Two ribs that meet in the middle of a narrow box.
        assert_eq!(snap(json!({"inner_width": 25.0, "inner_height": 40.0, "cutout_1": "cable-5", "cutout_1_face": "left", "cutout_2": "cable-5", "cutout_2_face": "right"})), "accepted");
        assert_eq!(snap(json!({"inner_length": 25.0, "inner_width": 25.0, "inner_height": 40.0, "cutout_1": "cable-5", "cutout_2": "cable-5", "cutout_2_face": "left"})), "cutout_2");
    }
}
