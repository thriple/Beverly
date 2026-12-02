# Handoff: where Beverly is (2026-12-02)

Read this first, then `CLAUDE.md` (the rules) and `docs/overhaul.md` (the plan). Open other files only as the task
needs them.

## Where we are

- **Main** is at the Sockets release (build 150) plus the merged `vehicles` branch: driving, lights and hinges (not a
  release yet: `vehicle-drive` isn't finished). Everything is pushed.
- **The plan (user, 2026-12-02):** build the **track game first, in today's editor**, then the overhaul's new layout
  (`docs/overhaul.md`, mock-up `docs/ui/overhaul-draft.html`), switched over in one release.
- **The rule that matters most now:** Beverly has to put the game together itself. The user places and sets every piece
  in Beverly (parts, settings, noodles), never game code written for this game, and exports it with File > Export.
  The check is `tests/track`, built only through the MCP server and played to the WINNER overlay by a scripted test.

## The overhaul draft (the layout to build towards)

- **File:** `docs/ui/overhaul-draft.html`, **draft 8**, the last version the user approved ("let's work in what we've
  got with Draft 7"; 8 only moved the scale control and the key tooltip). It's one self-contained page (about 740 lines,
  70 KB): open it in a browser or Playwright to see it. It's also published privately at
  https://claude.ai/artifact/FyyhGeBdhz48pqeteyFjfP.
- **What it shows:**
  - the start screen (Character, Vehicle, Landscape, Interior);
  - the top bar (Beverly ▾, Modes ▾, mode pills, then UI, Screens and Animatics);
  - a clean stage, where labels, sockets and noodles show only for the selection;
  - the floating V/P/B toolbar and its tool options window (a Draws/Paints drawer, then the procedural settings);
  - number sliders with a typed box and scale notches (Macro to X-large) beside the section header;
  - the Tab menu as a library (strip, pop-ups, breadcrumbs, "Load a ___…"; keys ← → ↑ Enter ↓ Esc 1–9);
  - floating windows that remember their place and size;
  - sky, clouds and a follow camera noodled to what it follows.
- **Where to look in it:** grep for these rather than reading it whole:
  - `SETS` / `setting` / `sliders`: the settings beside the selection;
  - `SCALES` / `scaleCtl`: the scale notches;
  - `strokeArt`: what the pen draws (Road, Path, Fence…);
  - `LIB`: the Tab menu's folders;
  - `layout`: window places;
  - `#start`, `#popover`, `#proc`: the screens.
- **How it's used:** it sets the **layout only**. Colours, type, icons and controls still come from `docs/ui/`
  (HANDOFF.md, tokens, icons). The written plan built from it is `docs/overhaul.md` (the target table and the shell's
  six parts). The track game is built in today's editor first, but anything new (for example sockets' pins, the road's
  width slider with scales, the race's screens) should be shaped so it drops into this layout later.

## The track game: what's left, in order (`python3 tools/roadmap.py` gives the same order)

1. ~~`world-settings`~~ **done** (build 149): Level > Lighting > Ground (Endless / None, colour) and Sky (black).
   Code: `level/world.rs` (`GroundKind`, `WORLD_GROUND`, `WORLD_SKY`), `world.rs` (`StageGround`, `follow_ground`,
   `sky_and_ground`, `Geometry::ground`), `physics.rs` (half-space only when Endless). Test `tests/world`.
2. ~~`sockets`~~ **done** (build 150): named attachment points on a part, drawn as pins; drag a pin onto a pin that
   fits to snap and attach. Code: `level/socket.rs` (data, fit, `snap`, `joined`), `editor/sockets.rs` (pins, Add a
   socket, the drag), the panel's Sockets group, MCP `add_socket` / `change_socket` / `remove_socket` / `snap_socket`.
   Test `tests/sockets`. Not done yet: a socket's twist (spin about its out axis) and capacity; wheels will need the twist.
3. **`vehicle-drive`** (L), **in progress**, built on the `vehicles` branch and merged into main 2026-12-02. Decided
   with the user (docs/vehicles.md, decisions 8 to 10): a **Vehicle setting on a model part** (the full Vehicles mode
   comes with the overhaul); SketchUp models come in through `tools/dae2glb.py`; driving is a **port of the prototype,
   not a new design** ("the setting and feel work well for me": read `docs/vehicles-prototype/*.js` before changing
   anything they'd notice). Code: `editor/src/vehicle/` (`mod.rs`: settings and `Layout::find` for wheels, axles,
   front, lamps, hinges from names; `drive.rs`: `effective`, `control`, `step` on an Avian body; `show.rs`: follow
   camera, wheels, hinges, lamps, beams), `editor/vehicles.rs` (the selected vehicle's overlay). Test `tests/vehicle`
   (the user's truck). Left: placed lights and exhausts (on sockets), turn signals and the interior light, exhaust
   puffs, Adjust's drag handles; then release it.
4. **`roads`** (M): the pen draws a simple road (asphalt, centre markings, edges, width with scales, solid to vehicles).
5. **`race`** (M): a START screen, a 3-2-1 countdown, a finish-line zone counting laps (3 by default) and a WINNER
   overlay, built on zones' Entered events and wires.
6. Then `overhaul` (XL, 6 parts), then `roadway-detail`, `sky` and terrain.

## How to work here

- **A fresh container** needs: `apt-get install -y libudev-dev libasound2-dev libxkbcommon-dev libxkbcommon-x11-0
  libwayland-dev pkg-config xvfb mesa-vulkan-drivers xdotool` (xdotool drives the mouse for hand checks).
- **Build:** `cd editor && cargo build`. **Unit tests:** `cargo test` (123 pass). Clippy isn't installed in this
  container.
- **Scripted tests:** `BEVERLY_LITE=1 xvfb-run -a tools/run-tests.sh` (all 29 pass). One test:
  `BEVERLY_LITE=1 xvfb-run -a editor/target/debug/beverly-player tests/world --test tests/world.ron`.
  Screenshots land in `tests/<name>/test-output/` (not committed); look at them.
- **After each finished part:** update the feature's note in `editor/features.json`, run `python3 tools/roadmap.py`
  and commit both with the work.
- **Release** only finished features: put `[release]` in the commit message and set `status: done`, `built` (the
  date) and `build` (the next Windows build number: check
  `gh api repos/thriple/Beverly/actions/workflows/windows.yml/runs -q '.workflow_runs[0].run_number'` and add 1).
- **Commits** go to `main` (except the vehicles and tessera branches), with the session's trailers.
- **Too big:** when a file passes about 1,200 lines, tell the user and ask before splitting; a split gets its own
  commit.

## The user

- They're not a programmer. Give short, plain replies, work in small playable steps, and ask when a choice is theirs.
- Their latest words: "finish lights and hinges first, then merge" (done). They try builds from the Windows run's
  artifacts on the Actions tab when there's no release.
- Nothing is waiting on them. The vehicle prototype is settled for now; more feedback on it may come.

## Loose ends

- World settings sit in the Lighting topic for now; they move when the new layout comes.
- The `tessera` and `virtual-geometry` branches exist on the remote; they belong to other sessions.
