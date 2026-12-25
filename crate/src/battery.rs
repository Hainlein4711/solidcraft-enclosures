//! A battery compartment on the floor of the split box: 1 to 4 cells side by side along the -Y
//! wall, with pockets at both ends for bought contact plates.

use serde_json::{Value, json};

use crate::common::{PlanError, Step, box_step, choice, field, number, round};
use crate::cutouts::Rect;

const OVERRUN: f64 = 1.0;
/// Room around a cell of the largest allowed diameter.
const CELL_PLAY: f64 = 0.6;
/// Walls between two cells, towards the electronics and at the ends.
const DIVIDER: f64 = 1.2;
const PARTITION: f64 = 1.6;
const END_WALL: f64 = 1.6;
/// Lips that hold a contact plate against the end wall: thickness, and overlap on each side.
const LIP: f64 = 0.8;
const LIP_OVERLAP: f64 = 1.2;
/// Room around a contact plate in its pocket: across, and in its thickness.
const PLATE_PLAY: f64 = 0.4;
const PLATE_GAP: f64 = 0.3;
/// Slot in the end wall for the plate's solder tab and wire.
const WIRE_SLOT: f64 = 3.0;
/// Room for wires between an end of the compartment and what is next to it.
pub const WIRE_ROOM: f64 = 3.0;
/// Length of the lowered middle part, where fingers reach the cells.
const FINGER: f64 = 20.0;
/// How far the compartment reaches into the wall and the floor it is joined to.
const OVERLAP: f64 = 0.5;
/// Least height between a cell and the lid's rim.
const HEAD_ROOM: f64 = 0.5;

const KINDS: [&str; 5] = ["none", "aa", "aaa", "18650", "18650-protected"];

#[derive(Debug, Clone, PartialEq)]
pub struct Battery {
    kind: String,
    count: usize,
    /// Largest diameter and length of a cell.
    cell: [f64; 2],
    plate_width: f64,
    plate_thickness: f64,
    spring_room: f64,
}

pub fn request(params: &Value) -> Result<Option<Battery>, PlanError> {
    let kind = choice(params, "battery", "none", &KINDS)?;
    let count = match params.get("battery_count") {
        None | Some(Value::Null) => 2,
        Some(v) => v
            .as_i64()
            .filter(|n| (1..=4).contains(n))
            .ok_or_else(|| field("battery_count", "must be a whole number from 1 to 4"))? as usize,
    };
    // Largest sizes: AA and AAA from Energizer's data sheets E91 and EN92; protected 18650 cells
    // reach 70.1 x 18.9 mm (Nitecore NL1836HP).
    let (cell, usual_plate) = match kind.as_str() {
        "aa" => ([14.5, 50.5], 12.0),
        "aaa" => ([10.5, 44.5], 10.0),
        "18650" => ([18.6, 65.5], 12.0),
        "18650-protected" => ([19.0, 70.5], 12.0),
        _ => return Ok(None),
    };
    let plate_width = number(params, "battery_contact_width", usual_plate, (6.0, 18.0))?;
    let plate_thickness = number(params, "battery_contact_thickness", 0.4, (0.2, 1.5))?;
    let spring_room = number(params, "battery_spring_room", 4.0, (1.0, 12.0))?;
    if plate_width + PLATE_PLAY > cell[0] + CELL_PLAY {
        return Err(field(
            "battery_contact_width",
            format!("must be at most {} mm for this cell", round(cell[0] + CELL_PLAY - PLATE_PLAY)),
        ));
    }
    Ok(Some(Battery { kind, count, cell, plate_width, plate_thickness, spring_room }))
}

impl Battery {
    fn pocket(&self) -> f64 {
        round(self.cell[0] + CELL_PLAY)
    }

    fn plate_slot(&self) -> f64 {
        round(self.plate_thickness + PLATE_GAP)
    }

    /// Length between the lips of both ends.
    fn cell_room(&self) -> f64 {
        round(self.cell[1] + self.spring_room)
    }

    /// Outer length along X.
    pub fn length(&self) -> f64 {
        round(self.cell_room() + 2.0 * (LIP + self.plate_slot() + END_WALL))
    }

    /// Width along Y from the inside of the -Y wall.
    pub fn width(&self) -> f64 {
        let n = self.count as f64;
        round(n * self.pocket() + (n - 1.0) * DIVIDER + PARTITION)
    }

    /// Height above the floor the cells need below the lid's rim.
    pub fn head(&self) -> f64 {
        self.cell[0] + HEAD_ROOM
    }

    /// Height of the walls: they hold the whole contact plate.
    fn height(&self) -> f64 {
        round((self.cell[0] * 0.7).max((self.cell[0] + self.plate_width) / 2.0))
    }

    /// The compartment's floor area in box coordinates, for a box with this outer length and wall.
    pub fn area(&self, outer_length: f64, wall: f64) -> Rect {
        Rect::at([(outer_length - self.length()) / 2.0, wall], [self.length(), self.width()])
    }

    /// What the cells take of the -Y wall.
    pub fn wall_area(&self, outer_length: f64, floor: f64) -> Rect {
        Rect::at([(outer_length - self.length()) / 2.0, 0.0], [self.length(), floor + self.cell[0]])
    }

    /// Joins the compartment to the base, `part`, whose box starts at `origin_x`.
    pub fn steps(&self, part: usize, origin_x: f64, outer_length: f64, wall: f64, floor: f64) -> Vec<Step> {
        let area = self.area(outer_length, wall);
        let [x0, x1] = [area.min[0], area.max[0]];
        let top = floor + self.height();
        let block = |x: [f64; 2], y: [f64; 2], z: [f64; 2], op: &str| {
            let size = [x[1] - x[0], y[1] - y[0], z[1] - z[0]];
            box_step(part, false, None, [origin_x + x[0], y[0], z[0]], size, Some(op))
        };
        let above = top + OVERRUN;
        let mut out = vec![block([x0, x1], [wall - OVERLAP, area.max[1]], [floor - OVERLAP, top], "join")];
        let inset = END_WALL + self.plate_slot() + LIP;
        let axis = floor + self.cell[0] / 2.0;
        let plate = [self.plate_width + PLATE_PLAY, self.plate_width - 2.0 * LIP_OVERLAP];
        let low = (axis - (self.plate_width + PLATE_PLAY) / 2.0).max(floor);
        for i in 0..self.count {
            let y0 = wall + i as f64 * (self.pocket() + DIVIDER);
            let mid = y0 + self.pocket() / 2.0;
            let across = |w: f64| [mid - w / 2.0, mid + w / 2.0];
            out.push(block([x0 + inset, x1 - inset], [y0, y0 + self.pocket()], [floor, above], "cut"));
            // Per end: the plate's slot, the opening between the lips and the wire's slot.
            for (at, inward) in [(x0, 1.0), (x1, -1.0)] {
                let span = |a: f64, b: f64| {
                    let (a, b) = (at + inward * a, at + inward * b);
                    [a.min(b), a.max(b)]
                };
                let slot_end = END_WALL + self.plate_slot();
                out.push(block(span(END_WALL, slot_end), across(plate[0]), [low, above], "cut"));
                out.push(block(span(slot_end - OVERLAP.min(self.plate_slot() / 2.0), inset + OVERRUN), across(plate[1]), [low, above], "cut"));
                out.push(block(span(-OVERRUN, slot_end - self.plate_slot() / 2.0), across(WIRE_SLOT), [low, above], "cut"));
            }
        }
        // Lowered in the middle, so that fingers reach the cells.
        let mid = (x0 + x1) / 2.0;
        out.push(block([mid - FINGER / 2.0, mid + FINGER / 2.0], [wall, area.max[1] + OVERRUN], [axis, above], "cut"));
        out
    }

    pub fn reply(&self) -> Value {
        json!({
            "type": self.kind,
            "cells": self.count,
            "compartment_mm": [self.length(), self.width(), self.height()],
            "contact_plates": 2 * self.count,
            "contact_plate_mm": [self.plate_width, self.plate_thickness],
        })
    }

    pub fn notes(&self) -> Vec<&'static str> {
        let mut out = vec![
            "Push the contact plates into their slots from above, each cell with a spring at one end. The wiring sets series or parallel; the plugin does not mark the polarity.",
        ];
        if self.kind.starts_with("18650") {
            out.push("Li-ion cells need their own protection circuit against short circuit, overcharge and deep discharge; the compartment does not provide it.");
        }
        out
    }
}
