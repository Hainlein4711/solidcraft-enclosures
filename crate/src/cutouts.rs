//! Ready-made openings for connectors, switches, buttons and displays.
//!
//! A cutout sits on one flat face and is described in that face's own two coordinates: `u` runs
//! along +Y on the end walls and along +X on the side walls and the lid; `v` runs up (+Z) on the
//! walls and along +Y on the lid. All of them are box coordinates of the closed box.

use serde_json::{Value, json};

use crate::common::{PlanError, choice, field, number, round};

pub const SLOTS: usize = 3;
/// Material that must stay between two openings, or between an opening and an obstacle.
const MIN_WEB: f64 = 1.0;

const KINDS: [&str; 15] = [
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
    "custom-rect",
    "custom-round",
];
const FACES: [&str; 5] = ["front", "back", "left", "right", "lid"];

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

    fn holds(&self, other: &Rect) -> bool {
        (0..2).all(|i| {
            other.min[i] >= self.min[i] - 1e-6 && other.max[i] <= self.max[i] + 1e-6
        })
    }

    fn closer_than(&self, other: &Rect, gap: f64) -> bool {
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
        _ => return None,
    })
}

pub fn request(params: &Value) -> Result<Vec<Cutout>, PlanError> {
    let mut out = Vec::new();
    for keys in &KEYS {
        let kind = choice(params, keys.kind, "none", &KINDS)?;
        if kind == "none" {
            continue;
        }
        let face = choice(params, keys.face, "back", &FACES)?;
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

    /// Checks that the cutout lies in the usable area, clear of obstacles and of `earlier` ones.
    pub fn check(&self, face: &Face, earlier: &[Cutout]) -> Result<(), PlanError> {
        let own = Rect::around(self.center(face), self.room);
        if !face.area.holds(&own) {
            let free = [face.area.max[0] - face.area.min[0], face.area.max[1] - face.area.min[1]];
            return Err(field(
                self.key,
                format!(
                    "does not fit on the {} face: it needs {} x {} mm and the usable area is {} x {} mm; move it, enlarge the box or choose another face",
                    self.face, self.room[0], self.room[1], tenth(free[0].max(0.0)), tenth(free[1].max(0.0)),
                ),
            ));
        }
        for (rect, what) in &face.obstacles {
            if rect.closer_than(&own, MIN_WEB) {
                return Err(field(
                    self.key,
                    format!("runs into the {what} on the {} face; move it or choose another face", self.face),
                ));
            }
        }
        for other in earlier.iter().filter(|o| o.face == self.face) {
            if Rect::around(other.center(face), other.room).closer_than(&own, MIN_WEB) {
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

/// One decimal, rounded down: a usable area must not read larger than it is.
fn tenth(v: f64) -> f64 {
    ((v + 1e-6) * 10.0).floor() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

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
