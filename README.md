# Enclosures for SolidCraft

![Enclosures overview](images/workshop-card.png)

Parametric 3D-printable electronics enclosures for [SolidCraft](https://solidcraft.io/): two-piece screw-mount boxes with optional Raspberry Pi / Arduino standoffs, mounting ears, ventilation slots, a gasket groove, a battery compartment, exchangeable end panels and a DIN-rail clip, sliding-lid boxes, hinged cases, screwless snap-fit boxes, and 35 mm TH35 DIN-rail enclosures. Every box takes up to three ready-made cutouts for connectors, switches, buttons and displays.

**Requires SolidCraft 0.68.0 or newer.** If the install fails, update SolidCraft first.

## Install

1. **SolidCraft Workshop:** Open Enclosures on [SolidCraft Workshop](https://workshop.solidcraft.io) and click **Open in SolidCraft**.
2. **Or Install from URL:** In SolidCraft choose **Preferences › Plugins › Install from URL…** and enter:
   ```text
   Hainlein4711/solidcraft-enclosures
   ```

The plugin requests no folder access, no command groups, and no network permissions.

## Tools

| Tool | Description |
|---|---|
| `enclosures.split-box` | 2-piece electronics box (base + lid side-by-side on `Z = 0`) with M3 heat-set or self-tap corner bosses, lip-and-groove rim, optional mounting ears, vents, end-wall cable hole, PCB standoffs (`RPi`, `RPi Zero`, `RPi Pico`, `ESP32 DevKit`, `Arduino Uno/Nano`, `custom`), exchangeable slide-in end panels, up to three ready-made cutouts, a gasket groove, a battery compartment (AA, AAA, 18650), and a 35 mm DIN-rail clip. |
| `enclosures.snap-box` | Screwless snap-fit 2-piece enclosure with cantilever snap tabs that click into windows in the wall when the lid is fully down. |
| `enclosures.sliding-lid-box` | Sliding-lid box with side slide grooves, optional vents, and matching sliding lid with thumb grip notch. |
| `enclosures.hinged-box` | Hinged electronics case with interleaved rear hinge knuckles (filament or bolt pin) and optional front snap latch. |
| `enclosures.din-enclosure` | 35 mm EN 60715 (TH35) DIN-rail electronics enclosure with integrated rail clip (fixed hook on one side, spring latch on the other, for rail flanges 1.0 to 1.5 mm thick), terminal cutout, and vents. |
| `enclosures.edit-last` | **Edit Last Part** — Reopens the dialog of the last created enclosure pre-filled with its previous parameters. |
| `enclosures.save-defaults` | **Save Enclosure Defaults** — Saves your wall thickness, lid fit clearance, hinge clearance and corner screw bosses. Every box starts with them, in every design. See [Your own defaults](#your-own-defaults). |

### `split-box` parameters

All lengths in mm. Cutouts and the gasket groove are new in 0.4.0, the battery compartment in 0.7.0. All options are off by default, so earlier designs come out unchanged.

| Parameter | Default | Range | What it does |
|---|---|---|---|
| `inner_length`, `inner_width`, `inner_height` | 90, 60, 35 | 25–300, 25–250, 12–150 | Inside size of the base. |
| `wall`, `base_thickness`, `lid_thickness` | 2.4 | 1.4–8 | Side walls, floor and lid plate. |
| `lip_height` | 3 | 1.5–10 | Height of the lid's alignment rim; less than `inner_height` − 2. |
| `clearance` | 0.25 | 0.05–0.8 | Fit clearance of the lid rim and of the end panels in their grooves. |
| `screw_style` | `heat-set-m3` | `heat-set-m3`, `self-tap-m3`, `none` | Corner screw bosses (Ø 4.0 or Ø 2.7 holes) and matching lid holes. |
| `mount_ears` | `false` | | Flanges with screw holes on both X ends. |
| `vents` | `false` | | Ventilation slots through both long walls. |
| `pcb_preset` | `none` | `rpi`, `rpi-zero`, `rpi-pico`, `esp32-devkit`, `arduino-uno`, `arduino-nano`, `custom` | Four PCB standoffs; `custom` uses `pcb_x_pitch` × `pcb_y_pitch`. |
| `pcb_x_pitch`, `pcb_y_pitch` | 58, 49 | 10–250, 10–200 | Hole pitch for `custom`. |
| `standoff_height` | 5 | 2–25 | Height of the PCB standoffs. |
| `cable_hole_diameter` | 0 (none) | 0 or 2–40 | Cable hole in the +X end wall; with a back panel it is cut into the centre of that panel instead. |
| `end_panels` | `none` | `none`, `front`, `front-back` | Replaces the -X end wall (`front`) or both end walls with a frame and a vertical groove in the side walls and floor; a flat panel slides in from above and the lid rim holds it down. Each panel is an extra body laid flat beyond the lid. The corner screw bosses at a panelled end move behind the groove. |
| `panel_thickness` | 2.0 | 1.2–5 | Thickness of the end panels; the groove is this plus 2 × `clearance` wide. |
| `panel_groove_depth` | 1.2 | 0.6–4 | How far the groove reaches into the side walls and the floor. At least 0.8 mm of wall and of floor must remain, otherwise the entry reports an error on this field. |
| `din_clip` | `false` | | A 35 mm TH35 (EN 60715) rail clip on the outside of the -Y side wall, the same clip as `din-enclosure`; needs an outer length of about 45 mm. |
| `cutout_1` … `cutout_3` | `none` | see below | Up to three ready-made openings, each with its own face and position. |
| `gasket_groove` | `false` | | A groove for round gasket cord in the base rim; the lid screws move into lugs on the end walls, outside the seal. |
| `gasket_cord` | 2 | 1.5–4 | Diameter of the gasket cord. |
| `battery` | `none` | `aa`, `aaa`, `18650`, `18650-protected` | A [battery compartment](#battery-compartment) on the floor along the -Y wall. |
| `battery_count` | 2 | 1–4 | Number of cells, side by side. |
| `battery_contact_width` | 12 (AAA: 10) | 6–18 | Width of your contact plates. |
| `battery_contact_thickness` | 0.4 | 0.2–1.5 | Thickness of your contact plates. |
| `battery_spring_room` | 4 | 1–12 | Length of the pressed spring, measured from the lips in front of the plate. |

### Your own defaults

New in 0.9.0. `save-defaults` keeps the values that suit your printer and your screws:

| Setting | Used by | Values |
|---|---|---|
| `wall` | all five boxes | 0 or 1.4–8 mm |
| `fit_clearance` | `clearance` of `split-box`, `snap-box`, `sliding-lid-box`, `din-enclosure` | 0 or 0.05–0.8 mm |
| `hinge_clearance` | `clearance` of `hinged-box` | 0 or 0.1–0.8 mm |
| `screw_style` | `split-box` | `own`, `heat-set-m3`, `self-tap-m3`, `none` |

0 and `own` leave each box its own default. If a saved value is outside a box's range, that box keeps its own default and says so below the field. Values you type always win, and **Edit Last Part** keeps the values of the last part. Scripts and AI assistants that leave a field out get your saved value too.

### Cutouts

All five boxes take cutouts; `split-box` since 0.4.0, the others since 0.5.0. The parameters are the same everywhere.

Pick the part, then the face. The cutout sits in the middle of the face; `cutout_1_across` and `cutout_1_up` move it (along +Y / +Z on the end walls, +X / +Z on the side walls, +X / +Y on the lid). With exchangeable end panels, a cutout on that end goes into the panel. A cutout that would hit a screw boss, the lid rim, vents, the cable hole, the DIN rail or another cutout is refused with a message that names the obstacle.

| Box | Faces | What can be in the way |
|---|---|---|
| `split-box` | all | Screw bosses or lugs, vents, cable hole, DIN rail. |
| `snap-box` | all | The two snap tabs in the middle of the side walls, vents on both ends. |
| `sliding-lid-box` | not the lid: it slides over the front wall, which a part under it would hit | Vents on both side walls. |
| `hinged-box` | not the right side (+Y): the hinge covers it | The latch in the middle of the left side. |
| `din-enclosure` | all | Vents on both ends (on by default), the terminal cutout in the right side, the rail in the middle of the left side. |

| Cutout | Opening | Notes |
|---|---|---|
| `usb-c` | 13.6 × 7.8 mm | The whole plug housing passes, so the plug seats fully in a socket behind the wall. |
| `dc-jack-8`, `dc-jack-11` | Ø 8.2, Ø 11.2 mm | Threaded 5.5 × 2.1 mm barrel jacks for an 8 mm or an 11 mm (DC-099) hole. |
| `rocker-kcd1` | 19.4 × 13.4 mm | KCD1 snap-in rocker switch, 21 × 15 mm bezel. |
| `toggle-6` | Ø 6.5 mm | Mini toggle switch with 6 mm thread. |
| `button-12`, `button-16`, `button-19`, `button-22` | Ø 12.2, 16.2, 19.2, 22.3 mm | Panel push buttons. |
| `oled-0.96`, `oled-1.3` | 24 × 13, 31.5 × 17 mm | Window over the lit area. Modules differ in their screw holes, so none are cut. |
| `lcd-1602` | 72.6 × 25.4 mm | The metal bezel comes through; four Ø 3.2 mm holes at 75 × 31 mm. |
| `gland-m12`, `gland-m16`, `gland-m20` | Ø 12.7, 16.4, 20.6 mm | Hole for a plastic cable gland with metric thread and room for its nut (19, 24, 28 mm across). See [Cable glands](#cable-glands-and-strain-relief). |
| `cable-5`, `cable-7`, `cable-10` | Ø 5.4, 7.4, 10.4 mm | Cable up to 5, 7 or 10 mm, with a rib for a cable tie behind the hole. |
| `custom-rect`, `custom-round` | 2–200 mm | Your own size: `cutout_1_width`, `cutout_1_height`. |

Parts from different makers vary by a few tenths. Check yours against the opening before a long print.

### Cable glands and strain relief

New in 0.6.0, in all five boxes, as further kinds of cutout.

- **Glands** need a wall of at most 3 mm between head and nut. In thicker walls, lids and end panels the nut gets a round pocket on the inside that leaves 3 mm. The nut needs room: an inner height of about 26 mm for M12, 31 mm for M16 and 35 mm for M20 where the lid has a rim, so flat boxes refuse them. If a gland just misses the lid rim, the message names the `cutout_1_up` that fits.
- **Strain relief:** a rib grows out of the wall and the floor and ends just below the hole. Lay the cable on it, push a cable tie (up to 4.8 mm wide) sideways through the tunnel in the rib and pull it tight around cable and rib. The rib reaches 11.7 mm into the box and prints without supports. It needs a wall, not the lid. PCB standoffs, screw bosses and other ribs in its way are reported; the outline of your board is not known to the plugin, so check that yourself.

Do not rely on a printed rib alone for mains cables.

### Gasket groove

`gasket_groove` cuts a closed groove into the top of the base walls, 1.3 × cord wide and 0.75 × cord deep, so the closed lid squeezes the cord by 25 %. The walls need 1.3 × cord + 1.6 mm: 4.2 mm for a 2 mm cord. The reply gives the cord length. Use soft silicone or foam cord and a stiff lid (3 mm or more on larger boxes). It cannot be combined with vents or slide-in end panels.

This is splash protection. The box has no tested IP rating, and every cutout or cable hole needs a sealed part of its own. To print the seal itself in TPU, see [Joints / Gaskets](https://workshop.solidcraft.io/plugin/assodio89/joints) by assodio89.

### Battery compartment

New in 0.7.0, in `split-box` only. `battery` adds a compartment for 1 to 4 cells lying side by side along the -Y wall. Each end of a cell has a slot for a bought contact plate, pushed in from above, with an opening for its solder tab and wire. The walls are lowered in the middle, so fingers reach the cells.

| Cell | Largest cell | Inner length from | Inner height from | Compartment width for 1 / 2 / 3 / 4 cells |
|---|---|---|---|---|
| `aaa` | Ø 10.5 × 44.5 mm | 75.2 mm | 14.3 mm | 12.7 / 25.0 / 37.3 / 49.6 mm |
| `aa` | Ø 14.5 × 50.5 mm | 81.2 mm | 18.3 mm | 16.7 / 33.0 / 49.3 / 65.6 mm |
| `18650` | Ø 18.6 × 65.5 mm | 96.2 mm | 22.4 mm | 20.8 / 41.2 / 61.6 / 82.0 mm |
| `18650-protected` | Ø 19 × 70.5 mm | 101.2 mm | 22.8 mm | 21.2 / 42.0 / 62.8 / 83.6 mm |

The inner sizes hold for the default walls, screws and lid rim; a box that is too small is refused with the size it needs. PCB standoffs move into the room that is left, and vents are cut into the +Y wall only.

- **Contact plates differ between makers.** Measure yours and set width, thickness and spring room before you print. A short test print with one cell is worth it.
- **Wiring** sets series or parallel. The plugin does not mark the polarity.
- **18650 cells** need their own protection circuit against short circuit, overcharge and deep discharge, and a charger made for them. The compartment provides none of that. Do not close a charging circuit into a box without checking how warm it gets.

## In SolidCraft

![Enclosures in SolidCraft](images/in-app.png)

### Preview (`v0.4.0`)

| Cutouts for LCD, USB-C and a push button | Gasket groove with outside screw lugs |
|---|---|
| ![Split box with cutouts](images/split-box-cutouts.png) | ![Split box with gasket groove](images/split-box-gasket.png) |

### Preview (`v0.3.0`)

| Front and back end panels, DIN-rail clip and cable hole in the back panel |
|---|
| ![Split box with end panels and DIN-rail clip](images/split-box-panels.png) |

### Preview (`v0.2.0`)

| Sliding-lid box | Hinged box | ESP32 DevKit + cable hole |
|---|---|---|
| ![Sliding-lid box](images/sliding-lid-box.png) | ![Hinged box](images/hinged-box.png) | ![ESP32 DevKit enclosure](images/split-box-esp32-cable.png) |

## Works well with

- **[KiCad PCB Importer](https://workshop.solidcraft.io/plugin/hainlein/kicad-import)** — Import your `.kicad_pcb` board outline, mounting holes, and component keep-outs before sizing a case.
- **[Reference Parts](https://workshop.solidcraft.io/plugin/hainlein/reference-parts)** — Drop in dimensionally accurate Raspberry Pi, Arduino, ESP32, fan, or battery placeholders.
- **[FDM Mounts & Hardware](https://workshop.solidcraft.io/plugin/hainlein/fdm-mounts)** — Cut USB-C, RJ45, XLR, or switch panel openings and add PCB snap clips.
- **[FDM Toolkit](https://workshop.solidcraft.io/plugin/hainlein/fdm-toolkit)** — Add heat-set inserts, printable chamfers, and run a printability preflight check.
- **[Smart Home Mounts](https://workshop.solidcraft.io/plugin/hainlein/smarthome-mounts)** — Wall frames, sensor mounts and DIN-rail trays for the finished device.
- **[OLED Mockup](https://workshop.solidcraft.io/plugin/hainlein/oled-mockup)** — See the display of your device live on the case.

## More plugins by hainlein

All free and open source:

- **Electronics:** [Reference Parts](https://workshop.solidcraft.io/plugin/hainlein/reference-parts), [KiCad PCB Importer](https://workshop.solidcraft.io/plugin/hainlein/kicad-import), [OLED Mockup](https://workshop.solidcraft.io/plugin/hainlein/oled-mockup), [Rack Maker](https://workshop.solidcraft.io/plugin/hainlein/rack-maker), [Smart Home Mounts](https://workshop.solidcraft.io/plugin/hainlein/smarthome-mounts), [Fan & Airflow](https://github.com/Hainlein4711/solidcraft-fan-airflow)
- **Workshop:** [Brackets](https://workshop.solidcraft.io/plugin/hainlein/brackets), [Extrusion Kit](https://workshop.solidcraft.io/plugin/hainlein/extrusion-kit), [Wall Mounts](https://workshop.solidcraft.io/plugin/hainlein/wall-mounts), [Tool Inserts](https://workshop.solidcraft.io/plugin/hainlein/tool-inserts), [Workshop Jigs](https://workshop.solidcraft.io/plugin/hainlein/workshop-jigs), [Joinery](https://workshop.solidcraft.io/plugin/hainlein/joinery), [Vac Adapter](https://workshop.solidcraft.io/plugin/hainlein/vac-adapter), [Cable Chain](https://workshop.solidcraft.io/plugin/hainlein/cable-chain)
- **3D printing:** [FDM Toolkit](https://workshop.solidcraft.io/plugin/hainlein/fdm-toolkit), [FDM Mounts & Hardware](https://workshop.solidcraft.io/plugin/hainlein/fdm-mounts), [Project Bundle Exporter](https://workshop.solidcraft.io/plugin/hainlein/project-bundle-export), [OpenSCAD Subset Importer](https://workshop.solidcraft.io/plugin/hainlein/openscad-import), [ArcWeave](https://workshop.solidcraft.io/plugin/hainlein/arcweave), [ArcWeave Exporter](https://workshop.solidcraft.io/plugin/hainlein/arcweave-export)
- **Hobby:** [Board Game Inserts](https://workshop.solidcraft.io/plugin/hainlein/boardgame-inserts), [Keyboard Plates](https://workshop.solidcraft.io/plugin/hainlein/keyboard-plates), [KLE Keyboard Plate Importer](https://workshop.solidcraft.io/plugin/hainlein/kle-import), [Camera Rig](https://workshop.solidcraft.io/plugin/hainlein/camera-rig), [Astro Mounts](https://workshop.solidcraft.io/plugin/hainlein/astro-mounts), [FPV Parts](https://workshop.solidcraft.io/plugin/hainlein/fpv-parts), [Model Rocketry](https://workshop.solidcraft.io/plugin/hainlein/rocketry), [Sim Rig](https://workshop.solidcraft.io/plugin/hainlein/sim-rig), [Bike & Vanlife](https://workshop.solidcraft.io/plugin/hainlein/bike-vanlife), [Hydro & Aqua](https://workshop.solidcraft.io/plugin/hainlein/hydro-aqua)

## Feedback

Found a bug or missing a board preset? Leave a comment on the [SolidCraft Workshop page](https://workshop.solidcraft.io/plugin/hainlein/enclosures) or open an issue on [GitHub Issues](https://github.com/Hainlein4711/solidcraft-enclosures/issues). Every comment is read and answered.

## Build & Test

```sh
./build.sh
```

## Support

[![Ko-fi](https://img.shields.io/badge/Ko--fi-support-FF5E5B.svg?logo=ko-fi&logoColor=white)](https://ko-fi.com/hainlein) [![Buy Me a Coffee](https://img.shields.io/badge/Buy%20Me%20a%20Coffee-support-FFDD00.svg?logo=buy-me-a-coffee&logoColor=black)](https://www.buymeacoffee.com/spookyger0)

Enclosures is free and open-source (`MIT OR Apache-2.0`). If it saves you time or helps with your projects, you can optionally support its development on [Ko-fi](https://ko-fi.com/hainlein) or [Buy Me a Coffee](https://www.buymeacoffee.com/spookyger0).

## Licence

MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`).
