# Enclosures for SolidCraft

![Enclosures overview](images/workshop-card.png)

Parametric 3D-printable electronics enclosures for [SolidCraft](https://solidcraft.io/): two-piece screw-mount boxes with optional Raspberry Pi / Arduino standoffs, mounting ears, ventilation slots, exchangeable end panels and a DIN-rail clip, sliding-lid boxes, hinged cases, screwless snap-fit boxes, and 35 mm TH35 DIN-rail enclosures.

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
| `enclosures.split-box` | 2-piece electronics box (base + lid side-by-side on `Z = 0`) with M3 heat-set or self-tap corner bosses, lip-and-groove rim, optional mounting ears, vents, end-wall cable hole, PCB standoffs (`RPi`, `RPi Zero`, `RPi Pico`, `ESP32 DevKit`, `Arduino Uno/Nano`, `custom`), exchangeable slide-in end panels, and a 35 mm DIN-rail clip. |
| `enclosures.snap-box` | Screwless snap-fit 2-piece enclosure with cantilever snap tabs and wall catch windows. |
| `enclosures.sliding-lid-box` | Sliding-lid box with side slide grooves, optional vents, and matching sliding lid with thumb grip notch. |
| `enclosures.hinged-box` | Hinged electronics case with interleaved rear hinge knuckles (filament or bolt pin) and optional front snap latch. |
| `enclosures.din-enclosure` | 35 mm EN 60715 (TH35) DIN-rail electronics enclosure with integrated rail clip, terminal cutout, and vents. |

### `split-box` parameters

All lengths in mm. The last four options are new in 0.3.0 and off by default, so earlier designs come out unchanged.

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

## In SolidCraft

![Enclosures in SolidCraft](images/in-app.png)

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
