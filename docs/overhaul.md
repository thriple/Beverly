# The overhaul: Beverly built around the game you're making

Written 2026-12-02 from the user's overhaul drafts (`docs/ui/overhaul-draft.html`, draft 8, published as a private
page). Status: **agreed with the user 2026-12-02**; building the shell.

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

Each part is a session or two and ends with every check passing. **The whole layout switches at once** (user): the
shell is built on main with the new layout off, and released when all six parts are done. Until then the current
editor is what ships.

### The shell (about 7–9 sessions)

1. **The pieces:**
   - Floating windows, with places and sizes remembered.
   - Toggle drawers.
   - Number sliders with a typed box and scale notches.
   - All drawn from the redesign's tokens (`ui/widgets.rs`). Tooltips carry the key hints.
2. **Full-bleed stage and top bar:**
   - Beverly ▾, Modes ▾ and the pills. Today's tabs map to modes: Level → World, UI/HUD → UI, and Audio, Effects,
     Screens and Animatics keep their names. Modes that aren't built show as *Coming later*.
   - The frame, notches and dock go. The scene list's code stays, not shown, until we find where it belongs (user).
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
6. **Start screen and the switch:**
   - The four starts. Each opens its starter scene once its systems exist, and shows *Coming later* until then.
   - Landscape (on land) works first, on today's ground, grass and lights.
   - Then the new layout becomes the editor, in one release.

### The first game: the truck around a track (about 12–14 sessions)

The user makes a vehicle that goes around a track, with things placed along the sides (the user provides trees). The
road has to look good: everything a real roadway has, not just asphalt and paint. Terrain comes after.

7. **Endless ground** (`world-settings`): endless, solid ground as the starters' default.
8. **Sky and clouds** (`sky`): a sky from the Tab menu with sun, time of day and day length; a cloud system with
   cover, height and wind; a *Sky* pill.
9. **Sockets** (`sockets`), then **Drive a vehicle** (`vehicle-drive`, on the `vehicles` branch, spec
   `docs/vehicles.md` with section 11b):
   - The user's model with wheels, hinges and lights found from names, placed parts with arrows, the centre of mass,
     Adjust, and undo like the level's.
   - Driving as in the prototype; a chase camera noodled to the truck; Play drives it.
10. **Roads and tracks** (`roads`, four parts):
    1. The roadway from a pen curve: a cross-section of asphalt, paint, kerbs and rumble strips, shoulders, gravel and
       grass verges; width (with scales), lanes and markings; banking and smooth rises; solid to vehicles.
    2. Detail that makes it look right: wear, patches, tyre marks, cracks and edge breakup where it meets the ground.
    3. Things alongside: barriers, posts, signs, cones and the user's trees, placed along the road with the scatter's
       rules and kept off the roadway.
    4. The track: a closed loop, start and finish, checkpoints, laps and lap times.
11. **Then terrain** (`terrain`): the next big system, with its presets for driving and roads that cut and fill.

The pen's other makers in the draft (path, fence, row of trees, river) come when a game needs them; the fence and
the trees along a road are part 3 above.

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

## Rule changes (CLAUDE.md, done)

- **The editor's look:** the layout comes from `docs/ui/overhaul-draft.html` (and this plan). The colours, type,
  icons and Motion kit still come from `docs/ui/`.
- **Keys:** Tab opens the **Tab menu** (no longer the parts pop-up); V, P and B are the tools; `[ ]` is brush size
  and `Shift+[ ]` edge hardness.

## The roadmap (done 2026-12-02)

- **Two new stages at the top** of the build ladder (`tools/roadmap.py`): *The overhaul* (`overhaul`, XL, parts 1–6)
  and *The track game* (`world-settings`, `sky`, `sockets`, `vehicle-drive`, `roads`).
- **`vehicle-drive`** is the first part of `vehicles`, split off; `roads` is reworked for small levels with the four
  parts above (cutting into terrain stays with terrain's curve tools).
- **Everything else stays where it is,** as the parts bin.

## Answers (user, 2026-12-02)

1. **Scene list:** its code stays; we find where it belongs as we go.
2. **Switching over:** the whole layout at once.
3. **The first game:** yes: the truck around a track, with things along the sides and a road that looks good. Then
   terrain.
