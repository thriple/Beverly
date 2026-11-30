# Vehicle editor prototype (standalone HTML)

A small, playable stand-in for the Vehicles tab, so the user can feel the direction early (user, 2026-11-24). One HTML
file, built in about 3 turns, published as a private page to try in the browser. Its pieces mirror Beverly's, so it
translates one to one when the real tab is built (`docs/vehicles.md`).

## Bookmark (2026-11-24)

Where it stands: turns 1 to 5 are built and published as a private page
(https://claude.ai/artifact/9XR7kQGiL1ggvmQJ8PDrLn, source `docs/vehicles-prototype/` (index.html, style.css, vehicle.js, view.js, panel.js)); turn 6 (2026-11-29) took
the user's electric truck (DAE) with its hinges. The user found the
feel good with little tweaking. Waiting on: the user's test vehicle from Prism, which needs Prism's hinges (a couple of
Prism sessions). When it arrives: load it with *Load Prism model*, check the wheel, light and exhaust names are found,
and tune. Open questions to bring back then: a slider for how strongly steering lessens at speed (today half at about
50 km/h, a third at 100); whether the mouse should do more in Follow camera. The real Vehicles tab is built on the
`vehicles` branch after `input-map` and `sockets` on main (docs/vehicles.md).

## Scope: a drivable 4-wheeled car you can tune

**Turn 1: drive it**
- The page: a 3D view (three.js) and a settings panel on the right.
- Flat ground with a grid; a box body with 4 wheels.
- Physics: raycast suspension (spring and damper), tyre grip on a simple slip curve, front-wheel steering, a fixed
  60 Hz step. Its own small code, no physics library.
- Keys: W, A, S, D, Space (handbrake), R (reset).
- A plain camera behind the car.
- **Prism models** (user, 2026-11-24): *Load Prism model* takes a GLB from Prism (`docs/prism-glb.md`). Groups whose
  name, role or tag has the word *wheel* (or tyre, tire) become the wheels; a *Wheels* group holding several is opened
  up. Axles, track, wheel size, ride height and body size come from the model; the front axle steers, the back one
  drives. Collider, node, editor and lod pieces are hidden. The front is -Z as in Beverly, with *Turn around* to flip it.
  Later turns read more words the same way (lights, exhausts, seats).

**Turn 2: tune it**
- The panel is drawn from a settings table with word sliders: Top speed, Pickup, Grip, Weight, Stiffness, Damping,
  Ride height, Steering, and which axles steer.
- Changes apply live while driving.
- Save and load the vehicle as a file, plus a speed readout.
- Built (2026-11-24): a settings table (label, key, words, low, high, step, unit, help) draws the panel in sections
  Speed, Handling, Body, Suspension; each axle has No / Yes / Opposite steering. Save asks to save
  `NAME.vehicle.json` (copies it where saving isn't allowed); Load takes a vehicle file back. Loading a model rebuilds
  the panel for its axles.

**Turn 3: power and feel**
- Power with F: Off, Accessory, On.
- Head, tail, brake and reverse lights that follow the driving.
- Throttle schemes: Hold, Auto-forward, Lever.
- Camera rumble from throttle.
- Simple exhaust puffs.
- The Basic and Advanced toggle for controls.
- Built (2026-11-24): `control()` runs in the fixed tick and turns named actions into driving input: power (tap F
  steps Off, Accessory, On after `power.start_time`; hold F switches off) and the throttle scheme. Lights and the
  exhaust come from `signals` (each names what it follows: Powered, Running, Braking, Reversing) and update on the
  Power, Braking and Reversing events. A Prism model's pieces named headlight, tail light, brake light, reverse light
  and exhaust are used; stand-ins otherwise. Rumble (`camera.rumble`) shakes the camera with the engine and throttle.
  Controls: Basic shows the scheme and keys, Advanced rebinds each action (`controls.actions`, saved in the file).
  Older files load with the new fields filled in from the defaults.

**Turn 4: play, follow camera, terrain** (built 2026-11-24, at the user's request)
- Play / Pause, Reset position and Power as overlay buttons at the bottom centre of the view; it opens paused, and
  tuning works playing or paused. P plays and pauses, Esc pauses. A hint says what to press next (keys only reach
  the page after a click into it, and the engine starts off).
- Follow camera: lag, swings toward the direction of travel, looks into turns, pulls back and widens at speed
  (`camera.lag`, `look_ahead`, `wider_at_speed`, sliders in a Camera section with Rumble).
- Ground: flat around the track, rolling hills beyond, a kicker ramp on the track and an ice patch (grip by surface,
  `ground.grip`), warmer sunlight with shadows.

**Turn 5: layout, orbit view, x-ray** (built 2026-11-24)
- Top centre: Reset, Play / Pause and Power to the left of the readouts and tips. Bottom centre: a dock with one tab
  per settings section (Controls, Speed, Handling, Body, Suspension, Feel, Camera) plus Events; clicking the open tab
  folds it. Right: only the vehicle file and the model (assets).
- V (or the camera button) switches Follow and Free camera, playing or paused. Free: orbit (left drag), pan (right
  drag), zoom (wheel), riding along with the car; back to Follow it glides into place.
- X-ray (button or X): the body turns see-through and shows the collision box, the centre of mass and each wheel's
  suspension ray (lime on the ground, grey in the air).

**Turn 6: the user's truck, hinges, electric** (built 2026-11-29)
- *Load model* takes a DAE (SketchUp, Collada) as well as a GLB. Units and Z-up come from the file; a model lying
  lengthwise along X is turned to face -Z (Turn around flips it).
- Hinges: a piece named "hinge" (hinge2 ...) is a turning axis (its longest side the axis, its middle the pivot). It
  turns the group it sits in, or, sitting loose beside the parts, the smallest named part it touches; inside a wheel
  it is the axle. The part's name says what it does: door, hood, trunk, hatch, lid or tailgate opens with the Doors
  action (O, or the Doors button) outward or upward; arm, suspension, link or wishbone follows its nearest wheel up
  and down; anything else on a level axis swings like a mud flap (air and speeding up push it back).
- Lights are also found by material name (the truck's "Headlight" and "Tail-light"). No brake lights: the tail
  lights brighten when braking.
- Power: Engine or Electric (Feel tab). Electric switches on at once (no cranking), pulls fully until near top speed,
  has no exhaust (pipe, puffs and its slider go) and only a faint shiver with throttle. The prototype has no sound.
- Centre of mass (user, 2026-11-29): in X-ray the purple ball has arrows (in the vehicle's own directions) to drag it
  anywhere inside the body; the Body tab has Weight height, front to back and side to side. A loaded model starts
  with it a fifth of its height below the middle (it felt top-heavy in the middle).
- Tail lights double as brake lights when a model has none: lamp lenses are darkened while off, tail lights glow
  dimly, braking makes them bright with a red glow behind (it was too subtle on the truck's bright red material).

**Turn 7: parts and Adjust** (user, 2026-11-30)
- No stand-in lamps or pipe on a loaded model (the box car keeps its own); a model has what it names plus placed parts.
- Parts (right panel): Headlight, Brake light, Reverse light, Turn signal, Interior light, Exhaust. Drag one onto the
  vehicle (it sits where the pointer meets the surface, facing out of it; an interior light faces down) or click it
  for a usual spot; as many as you like. Saved in the file as `extras: [{ part, at, turn }]`, each pointing along +Z.
- X-ray is now Adjust (X). Click a part or the centre of mass to select it: arrows move it, rings turn a part
  (Shift snaps to 45°), Delete or Remove takes a part off.
- What they do: headlights and reverse lights throw a beam; a brake light glows dimly as a tail light and brightly
  when braking; turn signals blink on the side you steer toward while the power is on; the interior light comes on
  with the doors open; each exhaust puffs out the way it points (engine only).

**Turn 8: folder, undo, arrows, brakes per axle** (user, 2026-11-30)
- Split into this folder: `index.html` (the page), `style.css`, `vehicle.js` (the file, input, events, physics),
  `view.js` (the 3D view: model, lights, parts, hinges, Adjust, camera), `panel.js` (panel, dock, save and load,
  undo, the loop). Plain scripts sharing one scope, loaded in that order.
- Undo and redo (Ctrl+Z, Ctrl+Shift+Z or Ctrl+Y, and buttons by Save): one step per finished change to the vehicle
  file, as Beverly's editor does (docs/vehicles.md, 11b). Loading a model or a file starts a fresh history.
- Placed parts show an arrow (violet) for the way they point while Adjust is on.
- Each axle has *Brakes* Yes / No (Handling); the brake force is shared among the braking axles. From 72 km/h the
  truck stops in 19 m with both axles braking, 29 m with the back only.
- What carries over to the Vehicles tab is written up in docs/vehicles.md, section 11b.
- `electric-truck.dae` here is the user's own test vehicle (SketchUp export): load it with *Load model*.

**Follow-ups** (only if the 3 turns run out first):
- A follow camera: chase with lag, looking into turns, wider at speed.
- Simple terrain: rolling hills, a ramp, an ice patch, sunlight and shadows.

## Wiring that carries over to Beverly

| Prototype | Beverly |
|---|---|
| The vehicle as JSON, with the field names of `docs/vehicles.md` section 4 | `vehicles/NAME.bev` (RON) |
| A settings table: label, words, low, high, unit, section, help | `Setting` attributes (auto-panels, MCP) |
| Named actions with bindings (Throttle, Brake, Steer, Handbrake, Power, Reset) | `input-map` |
| A fixed-step `step(vehicle, input, dt)` that applies forces | A `FixedUpdate` system with Avian forces |
| Events (Started, Stopped, Braking, Reversing) that lights, puffs and rumble listen to | Bevy events and signals |
| `effective(vehicle)`: the one step that works out the settings | The same step, ready for parts and upgrades |

Metres, kilograms, seconds, Y up, as in Bevy.

## Not in the prototype

Body building from parts, seats, cargo, decals, tracks, hover, rails, legs, sounds, and MCP. These come on the
`vehicles` branch.
