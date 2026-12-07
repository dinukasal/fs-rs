# SubQ Flight

A small Microsoft-Flight-Simulator-style flight simulator written from scratch in **Rust** on top of
[macroquad](https://github.com/not-fl3/macroquad). Fly a Cessna 172, a Boeing 737 or a Bell 206
helicopter over a procedurally generated island, with a real 6-DOF flight model, HUD, chase /
cockpit / orbit cameras and a main menu.

No game engine, no external assets: terrain, sky, airport, trees, clouds, all three aircraft and
every sound are generated procedurally at startup.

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
| `W` / `↑` | Pitch up (pull) |
| `S` / `↓` | Pitch down (push) |
| `A` / `←` , `D` / `→` | Roll left / right |
| `Q` , `E` | Rudder left / right |
| `Shift` / `Ctrl` | Throttle up / down |
| `Space` | Wheel brakes (on ground) |
| `C` | Cycle camera (chase / cockpit / orbit) |
| `P` | Pause |
| `R` | Reset to runway |
| `H` | Toggle help panel |
| `M` | Mute audio |
| `1` / `2` / `3` | Switch aircraft |
| `Esc` | Main menu |

### Helicopter

`W/S` cyclic back/forward, `A/D` cyclic left/right, `Q/E` pedals, `Shift/Ctrl` collective,
`Space` brakes - everything else is the same.

### Menu

`↑`/`↓` or `1`-`3` select an aircraft, `Enter` fly, `Esc` quit.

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
  audio.rs      procedural sound synthesis and the audio mixer
  noise.rs      deterministic value noise / FBM / ridged noise
  camera.rs     chase / cockpit / orbit camera rig
  mesh_util.rs  mesh builder with baked directional lighting
```

## Testing

```sh
cargo test      # 39 unit + integration tests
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
