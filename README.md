# SubQ Flight

A small Microsoft-Flight-Simulator-style flight simulator written from scratch in **Rust** on top of
[macroquad](https://github.com/not-fl3/macroquad). Fly a Cessna 172, a Boeing 737 or a Bell 206
helicopter over a procedurally generated island, with a real 6-DOF flight model, HUD, chase /
cockpit / orbit cameras, rebindable controls and a main menu.

No game engine, no external assets: terrain, sky, airport, trees, clouds, all three aircraft and
every sound are generated procedurally at startup.

## Screenshots

![Main menu](shots/menu.png)

*Main menu - pick an aircraft and fly.*

![Cessna 172 parked on the runway](shots/cessna_parked.png)

*Cessna 172S Skyhawk lined up on the runway.*

![Key binding screen](shots/controls.png)

*Every flight key can be rebound in game (`K` from the menu or the pause screen).*

## Visuals

Everything is generated procedurally and lit with baked per-vertex directional lighting:

- island terrain with a beach and foam coastline, a depth-graded ocean and a gradient sky with a sun disc and halo
- runway markings plus edge and threshold lights, apron, helipad, hangars, tower and a windsock that points with the live wind
- low-poly Cessna, Boeing and Bell 206 models with navigation lights, an anti-collision beacon and strobes
- a soft ground shadow under the aircraft, and chase / cockpit / orbit cameras with a speed-dependent field of view and shake on touchdown and stall

## Aircraft

| # | Aircraft | Class | Notes |
|---|----------|-------|-------|
| 1 | Cessna 172S Skyhawk | Light single-engine prop | Forgiving trainer, short take-off |
| 2 | Boeing 737-800 | Twin-engine airliner | Heavy, fast, needs a long runway and a firm hand |
| 3 | Bell 206 JetRanger | Light utility helicopter | Hovers, climbs vertically, collective = throttle |

## Build & run

Requires a Rust toolchain (edition 2024, tested on 1.99).

```sh
cargo run --release
```

For development `cargo run` is fine - dependencies are compiled with optimisations.

## Controls

### Fixed wing (Cessna / Boeing)

| Key | Action |
|-----|--------|
| `S` / `↓` | Pitch up (pull) |
| `W` / `↑` | Pitch down (push) |
| `A` / `←` , `D` / `→` | Roll left / right |
| `Q` , `E` | Rudder left / right |
| `Shift` / `Ctrl` | Throttle up / down |
| `,` / `.` | Pitch trim down / up |
| `F` | Flaps (0° → 15° → 30°) |
| `Space` | Wheel brakes (on ground) |
| `C` | Cycle camera (chase / cockpit / orbit) |
| `P` | Pause |
| `R` | Reset to runway |
| `H` | Toggle help panel |
| `M` | Mute audio |
| `1` / `2` / `3` | Switch aircraft |
| `Esc` | Main menu |

Pitch follows joystick convention: push forward (`W` / `↑`) to lower the nose, pull back
(`S` / `↓`) to raise it.

Every flight key can be rebound in game - press `K` from the main menu or the pause screen,
then `↑`/`↓` + `Enter` on the key-binding screen. Bindings are saved to
`~/.config/subq-flight/keybinds.conf` (override the location with `SUBQ_FLIGHT_CONFIG`).
The same file can be edited by hand: one `action = key, key` line per action.

### HUD

The flight HUD shows airspeed, altitude, vertical speed, heading, the attitude indicator with a
pitch ladder and bank arc, plus a flight timer, maximum altitude, angle of attack, flap and trim
settings and the current wind. Touchdowns are graded (`BUTTER` / `SMOOTH` / `FIRM` / `HARD`) from
sink rate, bank angle and runway centreline offset in a short debrief panel.

### Helicopter

`S/↓` cyclic back (nose up), `W/↑` cyclic forward (nose down), `A/D` cyclic left/right,
`Q/E` pedals, `Shift/Ctrl` collective, `Space` brakes - everything else is the same.

### Menu

`↑`/`↓` or `W`/`S` select an aircraft, `1`-`3` quick pick, `K` controls, `Enter` fly, `Esc` quit.

## Sound

All audio is synthesised in memory at startup (16-bit PCM WAV fed to macroquad's mixer) - there are
no sound files:

- piston-engine loop for the Cessna, turbofan loop for the Boeing, blade-slap rotor loop for the
  helicopter, each split into a low/high layer crossfaded by throttle
- airspeed-driven wind noise, repeating stall horn, touchdown thud, crash explosion and menu clicks

Press `M` in flight to mute. `cargo run -- --audio-test` initialises the audio device, plays a click
and exits - useful to check that sound works on the current machine.

## Command line

```
cargo run -- [options]
  --aircraft <cessna|boeing|helicopter>
  --camera <chase|cockpit|orbit>
  --demo                 spawn airborne instead of parked
  --menu                 start in the main menu
  --controls             start on the key-binding screen
  --screenshot <file>    render N frames, save a PNG and exit
  --frames <n>           frames to render before the screenshot (default 90)
  --seed <n>             terrain seed (default 7)
```

Examples:

```sh
cargo run -- --aircraft boeing --demo --frames 60          # fly the 737
cargo run -- --menu                                       # main menu
cargo run -- --aircraft cessna --demo --screenshot cessna.png --frames 90
```

Screenshot mode runs the real simulator for N frames at a fixed 60 Hz timestep and captures the
framebuffer to a PNG - handy for automated visual checks (see `shots/`).

## What is simulated

- **6-DOF rigid body** for every aircraft (position, velocity, orientation quaternion, angular velocity).
- **Fixed-wing aerodynamics**: angle-of-attack dependent lift with a post-stall decay, drag
  (parasitic + induced), side force, static pitch/yaw stability, dihedral effect, control-surface
  authority scaled by dynamic pressure, rotary damping, density altitude effects on thrust and lift.
- **Helicopter model**: collective thrust along the tilted rotor disc, cyclic control of disc tilt and
  body torque, tail-rotor yaw, auto-level stability augmentation when the cyclic is neutral.
- **Atmosphere**: airspeed is measured relative to a slowly shifting, gusting wind, so headwinds add
  lift and crosswinds matter on take-off and landing; density altitude affects thrust and lift.
- **Flaps and trim**: flaps add lift and drag (lowering the usable approach speed), pitch trim offsets
  the elevator so you can fly hands-off at a chosen attitude.
- **Ground handling**: wheel/skid contact, rolling resistance and brakes, steerable nosewheel,
  rotation on the runway, take-off, gentle landings, hard-landing and wing-strike detection,
  terrain and ocean impacts.
- **Procedural world**: island heightmap (value-noise FBM + ridged mountains), airport plateau,
  3 km runway with threshold/aiming/touchdown markings, taxiway, apron, helipad, hangars,
  control tower, terminal, fuel tanks, ~900 trees, cloud banks, gradient sky dome and sun.

## Project layout

```
src/
  main.rs       window setup, CLI, main loop, screenshot capture
  game.rs       game state machine (menu / flying / paused / crashed), input, ground & crash logic
  physics.rs    rigid body + fixed-wing / helicopter aerodynamics, ground contact
  aircraft.rs   the three aircraft specifications
  models.rs     procedural low-poly aircraft models
  world.rs      terrain, runway, airport, trees, clouds, sky
  hud.rs        HUD, pitch ladder, menu, overlays
  input.rs      configurable key bindings, saved to the user config directory
  audio.rs      procedural sound synthesis and the audio mixer
  noise.rs      deterministic value noise / FBM / ridged noise
  camera.rs     chase / cockpit / orbit camera rig
  mesh_util.rs  mesh builder with baked directional lighting
```

## Testing

```sh
cargo test      # 46 unit + integration tests
cargo clippy    # clean
```

Coverage includes: lift/weight balance at cruise, stall behaviour, control-response directions,
quaternion integration stability, helicopter hover, ground clamping, and full end-to-end
integration tests that take off the Cessna and Boeing from the runway, lift the helicopter off the
pad, land gently, and crash on hard landings or when ditching in the ocean.

## Limitations

- Single player, no ATC, no autopilot, no multiplayer.
- The world is a finite 16 km island; terrain physics is analytic everywhere but the mesh ends at
  the map edge.
- Aerodynamics are tuned for playability, not certification-level accuracy.
