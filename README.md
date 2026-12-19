# Enclosures for SolidCraft

![Enclosures overview](images/workshop-card.png)

Parametric 3D-printable electronics enclosures for [SolidCraft](https://solidcraft.io/): two-piece screw-mount boxes with optional Raspberry Pi / Arduino standoffs, mounting ears and ventilation slots, screwless snap-fit boxes, and 35 mm TH35 DIN-rail enclosures.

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
| `enclosures.split-box` | 2-piece electronics box (base + lid side-by-side on `Z = 0`) with M3 heat-set or self-tap corner bosses, lip-and-groove rim, optional mounting ears, vents, end-wall cable hole, and PCB standoffs (`RPi`, `RPi Zero`, `RPi Pico`, `ESP32 DevKit`, `Arduino Uno/Nano`, `custom`). |
| `enclosures.snap-box` | Screwless snap-fit 2-piece enclosure with cantilever snap tabs and wall catch windows. |
| `enclosures.sliding-lid-box` | Sliding-lid box with side slide grooves, optional vents, and matching sliding lid with thumb grip notch. |
| `enclosures.hinged-box` | Hinged electronics case with interleaved rear hinge knuckles (filament or bolt pin) and optional front snap latch. |
| `enclosures.din-enclosure` | 35 mm EN 60715 (TH35) DIN-rail electronics enclosure with integrated rail clip, terminal cutout, and vents. |

### Preview (`v0.2.0`)

| Sliding-lid box | Hinged box | ESP32 DevKit + cable hole |
|---|---|---|
| ![Sliding-lid box](images/sliding-lid-box.png) | ![Hinged box](images/hinged-box.png) | ![ESP32 DevKit enclosure](images/split-box-esp32-cable.png) |

## Feedback

Found a bug or missing a board preset? Leave a comment on the [SolidCraft Workshop page](https://workshop.solidcraft.io/plugin/hainlein/enclosures) or open an issue on [GitHub Issues](https://github.com/Hainlein4711/solidcraft-enclosures/issues).

## Build & Test

```sh
./build.sh
```

## Support

[![Ko-fi](https://img.shields.io/badge/Ko--fi-support-FF5E5B.svg?logo=ko-fi&logoColor=white)](https://ko-fi.com/hainlein) [![Buy Me a Coffee](https://img.shields.io/badge/Buy%20Me%20a%20Coffee-support-FFDD00.svg?logo=buy-me-a-coffee&logoColor=black)](https://www.buymeacoffee.com/spookyger0)

Enclosures is free and open-source (`MIT OR Apache-2.0`). If it saves you time or helps with your projects, you can optionally support its development on [Ko-fi](https://ko-fi.com/hainlein) or [Buy Me a Coffee](https://www.buymeacoffee.com/spookyger0).

## Licence

MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`).
