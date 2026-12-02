# The overhaul: Beverly built around the game you're making

Written 2026-12-02 from the user's overhaul drafts (`docs/ui/overhaul-draft.html`, draft 8, published as a private
page). Status: **plan, waiting for the user's go-ahead.**

## Why

The editor's foundations are in place (41 features, about a fifth of the roadmap), but the roadmap grew one feature at
a time and nothing tested it against actually making a game. From here:

- **Work from a game:** start from a small playable game and build what it needs, as it needs it.
- **Start from an idea:** the user starts from their idea (a Character, a Vehicle, a Landscape or an Interior) and
  adds the rest when they choose.
- **A clean stage:** the editor stays out of the way. There is no frame or side panel; things show their labels,
  sockets and noodles when selected; menus and windows float.
- **The roadmap becomes a parts bin:** features are pulled in when the game needs them. Nothing is deleted.

## What stays

- **Foundations:** projects as RON, change tracking and undo, the part hierarchy, physics, the input map, the MCP
  server, the bake cache, shaders, GpuCaps and the performance meter.
- **Tools:** the pen with its strips and fills, the brush, grass and scatter, zones, lights, cameras, wires (shown
  as noodles), audio, test mode and export.
- **The look:** the redesign's colours, type, icons and Motion kit (`docs/ui/`). Each mode keeps its tab colour.
  Only the layout changes.
- **The rules in CLAUDE.md,** with the two updates under *Rule changes* below.

## The target (draft 8)

| Piece | What it is | Replaces |
|---|---|---|
| **Start screen** | "What's your idea?": Character, Vehicle, Landscape (on land, underwater, in the sky, in space), Interior. Each opens a starter scene. | The empty level |
| **Full-bleed stage** | The 3D view fills the window. A new scene opens with nothing selected. | The frame and its notches |
| **Top bar** | **Beverly ▾** (New, Open recent, Save, settings, Reset window layout, Quit). **Modes ▾** lists every mode: those in the scene, then those to add, then those always present. Next come text pills for the modes in the scene (World always first), then **UI, Screens, Animatics**, which are always shown. The island stays. | The menus and tabs |
| **Toolbar** | Floating, movable: Select (V), Pen (P), Brush (B). | The tool buttons |
| **Tool options** | A floating window for Pen and Brush that follows the tool and the mode. On top, a drawer that toggles from its header (*Draws* or *Paints*). Below, the procedural settings of what it makes. Number sliders move in steps of 1 and have a box to type the number. Sizes have a notched scale beside the section header (Macro mm, Small cm, Medium m, Large 10 m steps, X-large km). Brush: Size `[ ]`, Strength, Edge hardness `Shift+[ ]`, and Opacity 1–100% for brushes that lay paint. Key hints are tooltips. | The pen and brush panels |
| **Selection** | Clicking a thing shows its label, its sockets as pins, and noodles to what it's wired to (with their labels), and its settings beside it. Esc or empty space lets go. Saving keeps the selection, and reopening restores it. | The Inspect panel, labels that are always shown |
| **Tab menu** | A horizontal strip of the current mode's library. Folders become cards (with a count); a card pops up its files and subfolders, and a subfolder opens in the strip with breadcrumbs. Every pop-up ends with **Load a ___…**. Keys: ← → browse, ↑ or Enter open, ↓ or Esc back, 1–9 mode. | The parts pop-up and the Assets panel |
| **Library** | Folders on disk: Beverly's starters, then the project's own (`library/<Mode>/<folder>/<file>`). Names become the cards. | Hard-coded part lists |
| **Thumbnails** | One small file per library file in the bake cache, never in the project. They load after the scene is open, at low priority, the folder in view first. Cards show a symbol until their picture arrives. A thumbnail is remade only when its file changes. | The Assets thumbnails (`thumbs.rs`, extended) |
| **Floating windows** | Dragged by the header and resized from the corner. Position and size (once resized by hand) are remembered between sessions in the user's own settings, not the project. | |

## Order

Each part is a session or two, ends with every check passing, and is its own release. The editor stays usable
throughout: what hasn't moved yet keeps working where it is.

### The shell (about 7–9 sessions)

1. **The pieces:**
   - Floating windows, with places and sizes remembered.
   - Toggle drawers.
   - Number sliders with a typed box and scale notches.
   - All drawn from the redesign's tokens (`ui/widgets.rs`). Tooltips carry the key hints.
2. **Full-bleed stage and top bar:**
   - Beverly ▾, Modes ▾ and the pills. Today's tabs map to modes: Level → World, UI/HUD → UI, and Audio, Effects,
     Screens and Animatics keep their names. Modes that aren't built show as *Coming later*.
   - The frame and notches go. Whatever hasn't been moved yet waits in one floating window, so nothing is lost on
     the way.
3. **Toolbar and tool options:**
   - V, P and B as above.
   - The pen and brush panels move into the tool options window with the draft's layout.
   - The brush's numbers move to the new sliders.
4. **Selection:**
   - Clean stage; labels, sockets and noodles only for the selection and what it's wired to.
   - Settings beside the thing, from the same `Setting` descriptions the panels use today.
   - The selection is saved in the project file.
5. **Tab menu and library:**
   - The strip, pop-ups, subfolders, breadcrumbs, Load a ___… and the keys.
   - Library folders: Beverly's starters as they are today (shapes, lights, cameras, zones…).
   - Thumbnails in the background.
6. **Start screen:**
   - The four starts. Each opens its starter scene once its systems exist, and shows *Coming later* until then.
   - Landscape (on land) works first, on today's ground, grass and lights.

### The first game: drive a truck down a road under a sky (about 11–13 sessions)

The user's own walk-through: a vehicle, then ground, then a road, then sky and clouds, then a camera, then play.

7. **Sky and clouds:**
   - A sky dropped from the Tab menu, with sun, time of day and day length.
   - A cloud system with cover, height and wind.
   - A *Sky* pill when there is one. (Roadmap `sky`.)
8. **Endless ground and the pen's makers:**
   - Endless, solid ground as the starters' default.
   - The pen draws **Road** (width, lanes, markings, kerbs, over bumps), **Path**, **Fence**, **Row of trees** and
     **River** along its curve, each with procedural settings.
   - The settings change the stroke just drawn or the selected one, and the next one starts from them.
   - Built on today's strips (`pen.rs`). Small levels only; a city grid for big levels comes later.
9. **Vehicles, chunk 1** (on the `vehicles` branch, spec `docs/vehicles.md` with section 11b), after **sockets**
   (one session on main, as already decided):
   - The prototype's driving, tuning, parts and Adjust mode in Beverly.
   - The Vehicles mode and pill.
   - The Vehicle starter on endless ground with a **chase camera** noodled to the truck (Cameras mode and pill).
10. **Terrain:** a terrain system in chunks with detail by distance and presets ready for driving (Rolling hills,
    Off-road, Flat track, Mountain pass). Sculpt and surfaces (each with its grip) through the brush. A *Terrain*
    pill. Solid to everything. (Roadmap `terrain`, `terrain-paint`.)
11. **Play it:** a Play button in the top bar drives what's built. Then the next game decides what comes next.

## What the MCP server gets

- **Modes:** named actions `mode.set` and `mode.add`.
- **Windows:** none; they are the user's own layout.
- **Library:** `list_library` (folders and files of a mode) and `place_from_library` (with position and turn).
  Loading a file is `place_from_library` with a path.
- **Selection:** today's selection tools, plus the saved selection.
- **Tool options and procedural settings:** free from their `Setting` descriptions, as now.
- **Sky, ground, the pen's makers, vehicles and terrain:** each lists its tools when it's built.

## Orderliness

The pen's makers change the level. Each says which step it runs in (after the pen lays its curves, beside the strips;
`docs/orderliness.md`), what it owns (the strokes and parts it makes along its curve), and which shared numbers it
uses (the project's precision for spacing). Each has a test showing no other step undoes it. Sky and ground own only
themselves.

## Rule changes (CLAUDE.md, on approval)

- **The editor's look:** the layout comes from `docs/ui/overhaul-draft.html` (and this plan). The colours, type,
  icons and Motion kit still come from `docs/ui/`.
- **Keys:** Tab opens the **Tab menu** (no longer the parts pop-up); V, P and B are the tools; `[ ]` is brush size
  and `Shift+[ ]` edge hardness.

## The roadmap

- **A new feature, `overhaul`:** XL, with parts 1–6 above.
- **The first game's features move up:** `sky`, `terrain`, `terrain-paint`, the pen makers and `vehicles` chunk 1.
  Everything else stays where it is, as the parts bin.
- **Help > Features and `docs/roadmap.html`:** they show the new order once `tools/roadmap.py` runs.

## Questions for the user

1. **Scene list and Assets panel:** the library replaces Assets. Should the scene list (everything in the level, by
   name) become a window from Beverly ▾, or go?
2. **During the switch:** move things in the order above and keep the rest in one floating window until it moves
   (the plan as written), or switch the whole layout in one go?
3. **The first game:** drive the truck down a road under a sky, as above? It brings Vehicles chunk 1 (and with it
   `sockets`) earlier than the old roadmap had it.
