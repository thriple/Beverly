# Handoff: where Beverly is (2026-12-02)

Read this first, then `CLAUDE.md` (the rules) and `docs/overhaul.md` (the plan). Open other files only as the task
needs them.

## Where we are

- **Main** is at the World settings release, Windows build **149** (built and passed). Everything is pushed.
- **The plan (user, 2026-12-02):** build the **track game first, in today's editor**, then the overhaul's new layout
  (`docs/overhaul.md`, mock-up `docs/ui/overhaul-draft.html`), switched over in one release.
- **The rule that matters most now:** Beverly has to put the game together itself. The user places and sets every piece
  in Beverly (parts, settings, noodles), never game code written for this game, and exports it with File > Export.
  The check is `tests/track`, built only through the MCP server and played to the WINNER overlay by a scripted test.

## The track game: what's left, in order (`python3 tools/roadmap.py` gives the same order)

1. ~~`world-settings`~~ **done** (build 149): Level > Lighting > Ground (Endless / None, colour) and Sky (black).
   Code: `level/world.rs` (`GroundKind`, `WORLD_GROUND`, `WORLD_SKY`), `world.rs` (`StageGround`, `follow_ground`,
   `sky_and_ground`, `Geometry::ground`), `physics.rs` (half-space only when Endless). Test `tests/world`.
2. **`sockets`** (M, needs part-hierarchy), **next:** named attachment frames on a part, with a type and rules for what
   fits, drawn as small pins. Vehicles use them for wheels, placed lights and the exhaust. Start by stating the plan
   (step, what it owns, tolerance: Orderliness rule) and what the MCP server gets.
3. **`vehicle-drive`** (L, 2 parts), built on the **`vehicles` branch** (create it from main; only the `vehicles` and
   `vehicle-drive` entries of features.json are edited there, and main runs roadmap.py after each merge). Spec:
   `docs/vehicles.md` section 11b. The working prototype is `docs/vehicles-prototype/` (three.js; `README.md` there
   explains it, and the user's model `electric-truck.dae` is there; it's large, so don't read it whole).
   It also needs `models-split` and `cameras` (check their status in features.json).
4. **`roads`** (M): the pen draws a simple road (asphalt, centre markings, edges, width with scales, solid to vehicles).
5. **`race`** (M): a START screen, a 3-2-1 countdown, a finish-line zone counting laps (3 by default) and a WINNER
   overlay, built on zones' Entered events and wires.
6. Then `overhaul` (XL, 6 parts), then `roadway-detail`, `sky` and terrain.

## How to work here

- **Build:** `cd editor && cargo build`. **Unit tests:** `cargo test` (115 pass). Clippy isn't installed in this
  container.
- **Scripted tests:** `BEVERLY_LITE=1 xvfb-run -a tools/run-tests.sh` (all 27 pass). One test:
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
- Their latest words: "Ok, begin" (start the track game), then a request for this handoff.
- Nothing is waiting on them. The vehicle prototype is settled for now; more feedback on it may come.

## Loose ends

- World settings sit in the Lighting topic for now; they move when the new layout comes.
- The `tessera` and `virtual-geometry` branches exist on the remote; they belong to other sessions.
