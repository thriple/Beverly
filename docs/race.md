# The race, built from parts: triggers, logic, panels and noodles (design, 2026-12-03)

The user (2026-12-03): the START screen, the 3-2-1 countdown, the lap-counting finish line and the WINNER overlay are
not to be pre-made, typed elements. They are **general parts the user places, sets and strings together with
noodles**, so the same pieces make a door code, a timed bomb, a checkpoint run, a shop sign or a boss's health bar.
This plan says what those parts are, how they look, how they're placed, how noodles join them, and how they can be part
of the world (diegetic) rather than only drawn over it.

Status: **a proposal.** Nothing here is built. The user's answers (2026-12-03) are in section 10; the concept
still open (the panel as one part or two) are drawn at https://claude.ai/artifact/X6vaj8YG5wpnoN3zbHFdcs.

## 1. The idea in one line

**Things happen (events), things hold values (readouts), and noodles carry both.** Five kinds of part do all of it:

| Part | What it is | Sends (events) | Takes (inputs) | Shows (readouts) |
|---|---|---|---|---|
| **Zone** (built) | A box in the world | Entered, Left, **Crossed ▶**, **Crossed ◀** | Switch on, Switch off | who is inside |
| **Counter** | Holds a whole number | Changed, Reached target, Went past target | Add, Take away, Reset | Count |
| **Timer** | Counts time | Started, Ticked, Finished | Start, Stop, Reset | Time left, Whole seconds left, Time gone |
| **Panel** | A card of text and buttons, on the screen or in the world | each button's Pressed | Show, Hide | — (it *shows* readouts) |
| **The player's controls** (on the vehicle, and on the walker) | Who drives | — | Hold, Let go | speed, and so on |

Nothing in that table knows about racing. The race is how they're noodled.

## 2. The race, as the user would build it

```
 Panel "Welcome" (on screen, middle, shown at start)
   "TRACK DAY"   [ START ]──Pressed──▶ Hide (Welcome)
                                   ├──▶ Show (Countdown)
                                   └──▶ Start (Timer "Count in", 3 s, ticks every 1 s)

 Timer "Count in" ── Whole seconds left ┄┄value┄┄▶ Panel "Countdown" text "{}"   (shows 3, 2, 1)
                  └─ Finished ──▶ Hide (Countdown)
                               ├──▶ Let go (Truck's controls)        the truck starts Held (a setting)
                               └──▶ Show (Laps)

 Zone "Finish line" (across the road, one way ▶) ── Crossed ▶ ──▶ Add (Counter "Lap", start 1, target 3)

 Counter "Lap" ── Count ┄┄value┄┄▶ Panel "Laps" text "Lap {} of 3"   (on screen, top left)
               ├─ Reached target ──▶ Show (Panel "Final lap", which hides itself after 2 s)
               └─ Went past target ──▶ Show (Panel "Winner")  ──▶ Hold (Truck's controls)

 Panel "Winner" (on screen, middle, hidden at start): "WINNER"  [ AGAIN ]──Pressed──▶ Restart level
```

Every name, word, size, colour, number and place in that is the user's: "Lap {} of 3" could be "Round {}", the
countdown could be 5 seconds, the welcome card could be a sign over the grid instead of a screen.

**Why the counter starts at 1 and wins when it goes past 3:** the panel shows the lap you're *on* (Lap 1 of 3), and
the third crossing finishes lap 3. The counter's two events give both moments: Reached target is "final lap",
Went past target is "finished". (The car starts on the grid just past the line.)

**Later, without changing any of this:** a checkpoint zone halfway round, so a lap only counts if you went round
(the planned Gate/Relay part in `flow`: a noodle that passes pulses only while it's open); a Timer counting up for a
lap time; a best-lap readout saved with the level; a second car.

## 3. How each part looks

The overhaul's rule holds: **a clean stage.** Nothing here shows in the game unless it's meant to; in the editor,
labels, ports and noodles show only for the selection and what it's noodled to.

- **Zone:** the see-through box in the trigger colour, as today. A zone set to **One way** gets a big flat arrow on
  its floor, the way through that counts as Crossed ▶. Never seen in the game: the chequered line the player sees is
  the user's own paint or part, which is the point (the look and the logic are separate, so either can change).
- **Counter and Timer (logic chips):** a small rounded badge standing in the world, with its icon (a tally, a
  clock) and its name; while testing it shows its live value ("2", "1.4 s"). Editor only, like zones. They go
  wherever makes sense to the user, usually next to what they're about, and can be **attached** (a part's parent)
  to it, so the lap counter travels with the finish line when the track is moved.
- **Panel:** a card: a background (colour, see-through, rounded corners) holding rows of **text** and **buttons**,
  in the redesign's type unless the user picks another font. It is one part with a **Where** setting:
  - **On screen:** anchored to the game window (middle, a corner, an edge) with an offset and a size that scale
    with the window. In the editor it's drawn inside a **game-window frame** over the stage while it (or something
    noodled to it) is selected, and always in test mode.
  - **In the world:** the same card as a flat sign standing in 3D: placed, turned and scaled like any part, lit
    or glowing, facing its own way or always facing the camera. A countdown on a gantry over the start line, a lap
    board by the road, a shop's price on its counter.
- **Text** in a panel can hold `{}` gaps. Each gap gets a **value port**, and a value noodle fills it (the
  counter's Count, the timer's Whole seconds left). A number can be formatted: whole, 1 decimal, time (1:05.3).
- **Buttons** in a panel each send their own **Pressed** (named after the button: "START Pressed"). While a panel
  with buttons shows on screen, the pointer appears and Enter / the gamepad's A presses the first button.

## 4. Noodles, ports and sockets

Three different things join parts. Keeping them apart keeps each simple:

| | Sockets (built) | Event noodles | Value noodles |
|---|---|---|---|
| Joins | where things physically attach | "this happened" → "do this" | "this number" → "show / use it here" |
| Drawn | pins on the part (ring, stalk, dot) | a solid curve; a pulse runs along it when it fires (test mode) | a thinner, dashed curve with the live value riding on it |
| Ends | a pin on each part | an **output port** → an **input port** | a **readout port** → a **value port** |

**Where ports are:** on the selected thing's **label**, not on its body: outputs down the label's right side
(Entered ●, Crossed ▶ ●), inputs down its left (● Show, ● Hide). Drag from a port to another thing (its label pops
open to show its ports as you come near) and let go on a port that fits: an event onto an input, a value onto a
value port. A noodle that doesn't fit isn't made, and the island says why. Clicking a noodle selects it (Delete
removes it); a noodle can have a **delay** (a pulse arrives later) as its own setting.

**Why not sockets for this:** a socket is a place on a body (the wheel goes *here*); a port is a name (Crossed
happened). A counter has no meaningful place on itself to plug into, and an on-screen panel has no body in the
world. So ports live on labels, sockets stay physical, and both use the same pin look so they read as one family.

**Off-stage ends:** a noodle to an on-screen panel runs to the panel's place in the game-window frame. A noodle to
a thing far away (or off screen) ends at the view's edge with the thing's name; clicking the name flies there.

## 5. Diegetic, or on the screen

The same parts work either way, which is the main reason a Panel has a Where setting rather than being two parts:

- **On the screen** (HUD style): the welcome card, the lap readout, WINNER.
- **In the world** (diegetic): a countdown sign over the grid lighting 3, 2, 1; a lap board by the pit wall; WINNER
  on a banner over the finish line; a button on a wall the player walks up to and presses (its Pressed is the
  same event as a screen button's, so the walker's Interact presses an in-world button).
- **Lights and sounds** are the plainest diegetic outputs and already noodle: Ticked → a beep and a red lamp
  for 3, 2, 1, Finished → a horn and the green lamp. That's a real start-light gantry, with no panel at all.

## 6. Placement

- **The parts pop-up today, the Tab menu's library after the overhaul**: a **Triggers** folder (Zone, Counter,
  Timer) and a **UI** folder (Panel: on screen; Panel: in the world; the same part with Where set).
- A **Zone** is placed standing on what's under the pointer and stretched with the scale handles, as now; One way
  points along the road when dropped on a road (its arrow follows the road's direction there).
- A **Counter or Timer** goes where the pointer is, at about eye height, as a small chip; Ctrl+drop onto a part
  attaches it there.
- An **on-screen Panel** drops into the game-window frame at the middle and snaps to the anchors (middle, edges,
  corners) as it's dragged; its text is typed on the card itself (click the text, type), its buttons added with +.
- An **in-world Panel** stands on the surface under the pointer, facing the camera, sized about 2 × 1 m.

## 7. What each step owns (orderliness)

These are **play-time** pieces: they change nothing in the level. Their state (a count, a timer's time, a panel
shown or hidden, the controls held) is game state in data (components and resources), stepped on the fixed clock
with the rest of play, so a saved game or a network could carry it (the multiplayer rule). Each event goes through
`script.rs` in one written order per tick: zones (Entered, Left, Crossed), then timers, then noodles in the order
their events happened, then counters and panels. A test shows a pulse arriving the tick after it was sent, never
twice, and never lost when two fire at once.

## 8. What the MCP server gets

- `add_part` / `change_part` for Counter, Timer and Panel (their settings from their descriptions, as every part).
- `wire` takes value noodles too (`{from, readout, to, port}`) and a delay; `list_wires` lists both kinds.
- A panel's rows: `change_part` with `{"Panel": {"Rows": [{"Text": "Lap {} of 3"}, {"Button": "START"}]}}`.
- `get_play` lists the counters' counts, the timers' times and which panels are showing; `press_keys` and a new
  `press_button {panel, button}` drive a test to WINNER (`tests/track`).

## 9. What this means for the roadmap

This is bigger than the `race` entry's M: it's the first slice of `triggers`, `flow`, `readouts`, `ui-core` and
`hud`, each kept small but built so the full versions grow out of them rather than replace them:

1. **Zone: One way and Crossed ▶/◀**, and "the player" meaning whatever the player drives. (S)
2. **Counter and Timer** chips, with their readouts. (M)
3. **Value noodles** and ports on labels, beside today's wires; a delay on a noodle. (M)
4. **Panel** with text rows (`{}` gaps) and buttons, on screen and in the world, on Bevy's own UI so the exported game
   carries no editor code. (L)
5. **Hold / Let go** on the player's controls, a Held at start setting, and **Restart level**. (S)
6. **The race made from them** in `tests/track` through the MCP, played to WINNER, exported. (S)

## 10. Decided, and still open

Answered by the user (2026-12-03):

- **Lap counter:** shows the lap you're on: starts at 1, "Reached target" is the final lap, "Went past target" wins.
- **Styling:** basic tools now: a card's background (colour, see-through, corners) and size, and each text row's
  font, size, colour and weight; a button's colours. Later, and not now: transitions, passive animations,
  particles and effects on cards.
- **Scope:** the bigger plan (section 9) is right.

- **Ports on the label** (concept A, like ComfyUI's nodes): each port's dot sits on the label's edge, half in and
  half out, always drawn whole (never clipped by the label's corners or edge).

- **One Panel part with a Where setting** (concept A): an on-screen panel is overlaid on the stage inside the
  game-window frame with handles to size it and snapping to the window's middle, edges and corners.
- **Text is styled in a floating bar** above the text being edited (as modern editors and chat apps do): font,
  size, bold, italic, colour, alignment, and `{ }` to put in a value gap. Text is typed on the card itself; the
  side settings keep only the panel's own (where, size, background, rows).

Drawn at https://claude.ai/artifact/X6vaj8YG5wpnoN3zbHFdcs.

## 11. Other racers (AI cars), when they come

The user (2026-12-03): most games track every racer, but show only the player's own laps while racing, and
everyone's places and times on a leaderboard at the end. The parts above grow into that without a "race manager":

- **An event says who.** Every event carries who set it off (the zone's Crossed ▶ knows which car went through).
  A zone's Sets off gains **Vehicles** (the player's and the AI's) beside Player and Anything.
- **A counter can keep one count per racer.** A Counter setting, **Keeps: one count / one per racer**. Per racer,
  Add adds to whoever the pulse came from, and its events say who ("Went past target: Blue car"). Its readouts
  split the same way: **Count (you)**, the one the lap panel shows, and **Standings**, a list of every racer
  (name, count, time when they went past target, place).
- **Places come from the track itself.** Between crossings, who is ahead is how far along the road's curve each car
  is (the pen curve the road is laid on is already the race line), so a **Place (you)** readout ("2nd of 4") can
  show while racing without any extra zones.
- **A noodle can be for you only.** An event noodle gets a **Who** filter: anyone, or only the player. The
  WINNER panel is noodled from Went past target with Who: only the player, and shows "{Place (you)}"
  formatted as 1st / 2nd / 3rd, so the same card says WINNER or "3rd place" with a style per place.
- **The leaderboard is a panel row.** A third row type beside Text and Button: **List**, filled by a list readout
  (Standings), one line per racer in place order, with which columns show (name, time, gap).
- **The timer gives the times.** One Timer counting up from GO, noodled into the counter's **Time from** value
  port, so each racer's finishing time is stamped as they go past the target.

None of this is in the first build; the first build just keeps it possible: events carry who, and the counter's
one-count mode is the per-racer mode with one racer.
