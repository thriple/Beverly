// Vehicle prototype: the panel, dock, file save and load, and the loop (README.md). Plain scripts sharing one scope, loaded in order: vehicle.js, view.js, panel.js.
// ---------- Panel listens to events ----------
const say = (text) => { const li = document.createElement("li"); li.textContent = text; log.prepend(li); while (log.children.length > 6) log.lastChild.remove(); };
const chip = (id, onoff) => document.getElementById(id).classList.toggle("on", onoff);
on("Braking", (v) => { chip("c-brake", v); if (v) say("Braking"); });
on("Reversing", (v) => { chip("c-rev", v); if (v) say("Reversing"); });
on("Handbrake", (v) => { chip("c-hand", v); if (v) say("Handbrake"); });
on("Airborne", (v) => { chip("c-air", v); say(v ? "Left the ground" : "Landed"); });
on("Reset", () => say("Reset"));
on("Power", (p) => say({ Off: "Switched off", Accessory: "Accessory", Starting: "Starting", On: "Started" }[p]));
const POWER_TEXT = { Off: "Off · tap F for accessory power", Accessory: "Accessory · tap F to start", Starting: "Starting…", On: "Engine on · hold F to switch off" };
const powerText = () => electric() && car.power === "On" ? "Ready · hold F to switch off" : POWER_TEXT[car.power];
const showFile = () => {
  document.getElementById("file").textContent = JSON.stringify(vehicle, null, 2);
  document.getElementById("name").textContent = vehicle.name;
};

// ---------- Settings table (Beverly: Setting attributes -> auto panels and MCP) ----------
// Values live in the file in metres, kilograms, seconds; `show` only formats them for people.
const pct = (v) => Math.round(v * 100) + "%";
const SETTINGS = [
  { section: "Speed", label: "Top speed", key: "drive.top_speed", words: ["Slow", "Brisk", "Fast", "Blistering"], low: 8, high: 60, step: 0.5, unit: "km/h", show: (v) => Math.round(v * 3.6), help: "The most it can do on flat ground." },
  { section: "Speed", label: "Pickup", key: "drive.pickup", words: ["Gentle", "Punchy", "Instant"], low: 0, high: 1, step: 0.01, unit: "", show: pct, help: "How hard it pulls away." },
  { section: "Handling", label: "Grip", key: "drive.grip", words: ["Icy", "Loose", "Firm", "Glued"], low: 0.2, high: 2.2, step: 0.05, unit: "", show: (v) => v.toFixed(2), help: "How much the tyres hold before they slide." },
  { section: "Handling", label: "Steering", key: "drive.steering", words: ["Lazy", "Normal", "Sharp"], low: 10, high: 50, step: 1, unit: "°", show: (v) => v, help: "The most the wheels turn, at a standstill. Less at speed." },
  { section: "Body", label: "Weight", key: "body.weight", words: ["Light", "Medium", "Heavy"], low: 300, high: 4000, step: 50, unit: "kg", show: (v) => v, help: "Heavier is slower to start, stop and turn." },
  { section: "Suspension", label: "Ride height", key: "drive.ride_height", words: ["Low", "Normal", "Tall"], low: 0.05, high: 1, step: 0.01, unit: "m", show: (v) => v.toFixed(2), help: "From the bottom of the body to the ground, at rest." },
  { section: "Suspension", label: "Stiffness", key: "drive.stiffness", words: ["Soft", "Medium", "Firm"], low: 0, high: 1, step: 0.01, unit: "", show: pct, help: "Soft springs soak up bumps and lean more." },
  { section: "Feel", label: "Start time", key: "power.start_time", when: () => !electric(), words: ["Instant", "Quick", "Slow"], low: 0, high: 2, step: 0.1, unit: "s", show: (v) => v.toFixed(1), help: "How long it cranks before the engine runs." },
  { section: "Camera", label: "Rumble", key: "camera.rumble", words: ["Off", "Light", "Strong"], low: 0, high: 1, step: 0.01, unit: "", show: pct, help: "How much the camera shakes with the engine and throttle." },
  { section: "Camera", label: "Lag", key: "camera.lag", words: ["Tight", "Smooth", "Floaty"], low: 0, high: 1, step: 0.01, unit: "", show: pct, help: "How far the camera trails behind when the car moves." },
  { section: "Camera", label: "Look into turns", key: "camera.look_ahead", words: ["Off", "Some", "Lots"], low: 0, high: 1, step: 0.01, unit: "", show: pct, help: "How far ahead of the car the camera aims." },
  { section: "Camera", label: "Wider at speed", key: "camera.wider_at_speed", words: ["Off", "Some", "Lots"], low: 0, high: 1, step: 0.01, unit: "", show: pct, help: "How much the camera pulls back and widens as you go faster." },
  { section: "Feel", label: "Exhaust", key: "signals.4.amount", when: () => !electric(), words: ["None", "Light", "Smoky"], low: 0, high: 1, step: 0.01, unit: "", show: pct, help: "How many puffs come out of the exhaust." },
  { section: "Body", label: "Weight height", key: "body.centre_of_mass.1", words: ["Low", "Middle", "High"], low: -1.5, high: 1.5, step: 0.01, unit: "m", show: (v) => v.toFixed(2), help: "Where the weight sits, up or down from the middle of the body. Lower is steadier in turns; high tips over. Also in Adjust: drag the arrows." },
  { section: "Body", label: "Weight front to back", key: "body.centre_of_mass.2", words: ["Front", "Middle", "Back"], low: -3, high: 3, step: 0.01, unit: "m", show: (v) => v.toFixed(2), help: "Weight toward the front grips the steering wheels; toward the back helps the driven wheels." },
  { section: "Body", label: "Weight side to side", key: "body.centre_of_mass.0", words: ["Left", "Middle", "Right"], low: -1.5, high: 1.5, step: 0.01, unit: "m", show: (v) => v.toFixed(2), help: "Off to one side makes it lean and pull that way." },
  { section: "Suspension", label: "Damping", key: "drive.damping", words: ["Bouncy", "Settled", "Stiff"], low: 0, high: 1, step: 0.01, unit: "", show: pct, help: "How quickly bouncing dies away." },
];
const getAt = (key) => key.split(".").reduce((o, k) => o[k], vehicle);
const setAt = (key, v) => { const ks = key.split("."), last = ks.pop(); ks.reduce((o, k) => o[k], vehicle)[last] = v; };
const wordFor = (s, v) => s.words[Math.min(s.words.length - 1, Math.floor((v - s.low) / (s.high - s.low) * s.words.length))];
const axleName = (i, n) => i === 0 ? "Front axle" : i === n - 1 ? "Back axle" : `Axle ${i + 1}`;

function buildPanel() {
  const sections = {};
  const section = (name) => sections[name] ||= Object.assign(document.createElement("div"), { className: "pane" });
  const choice = (label, help, options, get, set) => {
    const row = document.createElement("div"), lab = document.createElement("label"), seg = document.createElement("div");
    row.className = "set"; row.title = help; lab.textContent = label; seg.className = "seg";
    for (const opt of options) {
      const b = document.createElement("button");
      b.textContent = opt; b.setAttribute("aria-pressed", get() === opt);
      b.addEventListener("click", () => { set(opt); seg.querySelectorAll("button").forEach((x) => x.setAttribute("aria-pressed", x === b)); showFile(); });
      seg.append(b);
    }
    row.append(lab, seg); return row;
  };
  // Controls: Basic shows the scheme and the keys; Advanced lets you rebind each action.
  const c = vehicle.controls, controls = section("Controls");
  controls.append(choice("Controls", "Advanced lets you change the key for each action.", ["Basic", "Advanced"],
    () => (c.advanced ? "Advanced" : "Basic"), (v) => { c.advanced = v === "Advanced"; buildPanel(); }));
  controls.append(choice("Throttle", "Hold: drive while W is held. Auto-forward: always drives, S brakes. Lever: W and S move a lever that stays where you leave it.",
    ["Hold", "Auto-forward", "Lever"], () => c.scheme, (v) => { c.scheme = v; car.lever = 0; }));
  const NAMES = { Throttle: "Throttle", Brake: "Brake, then reverse", SteerLeft: "Steer left", SteerRight: "Steer right", Handbrake: "Handbrake", Power: "Power (tap, or hold for off)", Reset: "Reset", Doors: "Open and close doors" };
  const keyName = (k) => ({ ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→", Space: "Space" }[k] || k.replace(/^(Key|Digit)/, ""));
  const keys = document.createElement("dl"); keys.className = "keys";
  for (const a in NAMES) {
    const dt = document.createElement("dt"), dd = document.createElement("dd"), codes = c.actions[a] || [];
    dt.textContent = NAMES[a];
    if (c.advanced) {
      const b = document.createElement("button");
      b.textContent = codes.map(keyName).join(" ") || "None";
      b.title = "Click, then press the new key. Esc keeps the old one.";
      b.addEventListener("click", () => {
        b.textContent = "Press a key…"; b.classList.add("wait");
        rebinding = (code) => { rebinding = null; if (code !== "Escape") c.actions[a] = [code]; held.clear(); buildPanel(); showFile(); };
      });
      dd.append(b);
    } else for (const k of codes) { const kb = document.createElement("kbd"); kb.textContent = keyName(k); dd.append(kb, " "); }
    keys.append(dt, dd);
  }
  controls.append(keys);
  section("Feel").append(choice("Power", "Engine: cranks to start, rumbles and puffs exhaust. Electric: switches on at once, pulls fully from a standstill, no exhaust.",
    ["Engine", "Electric"], () => vehicle.power.kind, (v) => { vehicle.power.kind = v; if (car.power === "Starting") setPower("On"); buildModel(); buildPanel(); }));
  for (const st of SETTINGS) {
    if (st.when && !st.when()) continue;
    const row = document.createElement("div"), id = "set-" + st.key.replaceAll(".", "-");
    row.className = "set"; row.title = st.help;
    const label = document.createElement("label"), out = document.createElement("output"), input = document.createElement("input");
    label.textContent = st.label; label.htmlFor = id;
    Object.assign(input, { id, type: "range", min: st.low, max: st.high, step: st.step, value: getAt(st.key) });
    const paint = () => {
      const v = getAt(st.key), word = document.createElement("b");
      word.textContent = wordFor(st, v);
      out.replaceChildren(word, ` · ${st.show(v)}${/^\w/.test(st.unit) ? " " : ""}${st.unit}`);
    };
    input.addEventListener("input", () => { setAt(st.key, +input.value); paint(); showFile(); if (comBall && st.key.startsWith("body.centre_of_mass")) comBall.position.fromArray(vehicle.body.centre_of_mass); });
    paint(); row.append(label, out, input); section(st.section).append(row);
  }
  // Which axles steer: No, Yes or Opposite (rear wheels turning against the front).
  const n = vehicle.drive.axles.length;
  vehicle.drive.axles.forEach((axle, i) => section("Handling").append(choice(axleName(i, n) + " steers",
    "Opposite turns these wheels against the front ones, for tight turns.", ["No", "Yes", "Opposite"], () => axle.steers, (v) => { axle.steers = v; })));
  // Which axles the foot brake works on (any number of axles; the handbrake stays on the back wheels).
  vehicle.drive.axles.forEach((axle, i) => section("Handling").append(choice(axleName(i, n) + " brakes",
    "Whether the brake pedal works on these wheels. The braking force is shared among the axles that brake.", ["Yes", "No"],
    () => (axle.brakes === false ? "No" : "Yes"), (v) => { axle.brakes = v === "Yes"; })));
  sections.Events = logPane;
  dockPanes = sections; showDock();
}

// ---------- The dock: one tab per settings section, plus Events. Clicking the open tab folds it away. ----------
const log = document.createElement("ul"); log.id = "log";
const logPane = document.createElement("div"); logPane.append(log);
let dockPanes = {}, dockTab = "Controls", dockOpen = !matchMedia("(pointer: coarse)").matches;
function showDock() {
  const tabs = document.getElementById("dock-tabs"), body = document.getElementById("dock-body");
  tabs.replaceChildren(...Object.keys(dockPanes).map((name) => {
    const b = document.createElement("button");
    b.textContent = name; b.setAttribute("role", "tab"); b.setAttribute("aria-selected", dockOpen && name === dockTab);
    b.addEventListener("click", () => { dockOpen = !(dockOpen && name === dockTab); dockTab = name; showDock(); });
    return b;
  }));
  body.replaceChildren(dockPanes[dockTab]); body.hidden = !dockOpen;
}

// ---------- Save and load the vehicle file ----------
const fileNote = document.getElementById("file-note");
const note = (text) => { fileNote.textContent = text; fileNote.hidden = false; };
document.getElementById("save").addEventListener("click", async () => {
  const text = JSON.stringify(vehicle, null, 2), filename = vehicle.name.replace(/[^\w -]+/g, "") + ".vehicle.json";
  const downloads = await window.claude?.use?.("downloads");
  if (downloads) {
    try { await downloads.save({ filename, data: text }); note(`Saved ${filename}.`); }
    catch (err) { note(err.code === "declined" ? "Not saved." : `Couldn't save: ${err.message}`); }
    return;
  }
  try { await navigator.clipboard.writeText(text); note("Saving files isn't available here, so the file was copied. Paste it into a .json file."); }
  catch { document.querySelector("details").open = true; getSelection().selectAllChildren(document.getElementById("file")); note("Copy the selected text below into a .json file."); }
});
document.getElementById("load").addEventListener("change", async (ev) => {
  const f = ev.target.files[0]; ev.target.value = "";
  if (!f) return;
  try {
    const v = JSON.parse(await f.text());
    if (v.kind !== "Ground" || !v.drive || !v.body || !Array.isArray(v.drive.axles)) throw new Error("it isn't a ground vehicle file");
    for (const k of Object.keys(vehicle)) delete vehicle[k];
    const base = structuredClone(DEFAULTS);
    for (const k in v) base[k] = base[k] && typeof base[k] === "object" && !Array.isArray(base[k]) ? { ...base[k], ...v[k] } : v[k];
    Object.assign(vehicle, base);
    vehicle.controls.actions = { ...DEFAULTS.controls.actions, ...vehicle.controls.actions };
    for (const sig of DEFAULTS.signals) if (!vehicle.signals.some((x) => x.part === sig.part)) vehicle.signals.push(structuredClone(sig));
    if (prism && v.model !== prismSource.file) { prism = null; prismSource = null; turnBtn.hidden = true; modelNote.textContent = "A box stand-in."; }
    note(v.model && !prism ? `Loaded ${f.name}. It was made for ${v.model}: load that model too to see it.` : `Loaded ${f.name}.`);
    reset(); buildModel(); buildPanel(); showFile(); freshHistory();
  } catch (err) { note(`Couldn't load ${f.name}: ${err.message}.`); }
});
// ---------- Undo and redo, as in Beverly (editor/src/editor/edit.rs) ----------
// One step per finished change: each frame, when nothing is being dragged (no pointer held, no handle moving), a
// vehicle file that differs from the last step becomes a new step. Panels, handles, keys and parts all just change
// the file. Beverly stores each step as a difference (Delta::between); the prototype keeps whole copies. Loading a
// model or a vehicle file starts a fresh history, as opening a file does.
let committed = JSON.stringify(vehicle), undoSteps = [], redoSteps = [], pointerHeld = false;
addEventListener("pointerdown", () => { pointerHeld = true; }, true);
for (const ev of ["pointerup", "pointercancel"]) addEventListener(ev, () => { pointerHeld = false; }, true);
const undoBtn = document.getElementById("undo"), redoBtn = document.getElementById("redo");
function freshHistory() { committed = JSON.stringify(vehicle); undoSteps = []; redoSteps = []; showHistory(); }
function showHistory() { undoBtn.disabled = !undoSteps.length; redoBtn.disabled = !redoSteps.length; }
function commitChange() {
  if (pointerHeld || moveHandle?.dragging || turnHandle?.dragging || rebinding) return;
  const now = JSON.stringify(vehicle);
  if (now === committed) return;
  undoSteps.push(committed); if (undoSteps.length > 300) undoSteps.shift();
  redoSteps = []; committed = now; showHistory();
}
function restore(state) {
  const v = JSON.parse(state), wheels = effective(vehicle).wheels.length;
  for (const k of Object.keys(vehicle)) delete vehicle[k];
  Object.assign(vehicle, v); committed = state;
  if (effective(vehicle).wheels.length !== wheels) reset();
  buildModel(); buildPanel(); showFile(); showHistory();
}
function undo() {
  commitChange();
  if (!undoSteps.length) return note("Nothing to undo.");
  redoSteps.push(committed); restore(undoSteps.pop()); note(`Undo · ${undoSteps.length} more`);
}
function redo() {
  if (!redoSteps.length) return;
  undoSteps.push(committed); restore(redoSteps.pop()); note(`Redo · ${redoSteps.length} more`);
}
undoBtn.addEventListener("click", () => { undo(); stage.focus(); });
redoBtn.addEventListener("click", () => { redo(); stage.focus(); });
addEventListener("keydown", (e) => {
  if (!(e.ctrlKey || e.metaKey) || rebinding) return;
  if (e.code === "KeyZ") { e.preventDefault(); e.shiftKey ? redo() : undo(); }
  else if (e.code === "KeyY") { e.preventDefault(); redo(); }
});

showFile(); buildPanel();

// ---------- Loop: fixed 60 Hz physics, draw every frame ----------
const DT = 1 / 60;
let last = performance.now(), acc = 0, resetHeld = false, playing = false, glide = 0;
reset(); buildModel(); resize();
const camBase = V(), camLook = V(); snapCamera();
// V switches the camera, playing or paused. Free: orbit (left drag), pan (right drag), zoom (wheel), and it rides
// along with the car. Back to Follow, it glides into place from wherever it is.
const orbit = new THREE.OrbitControls(camera, renderer.domElement);
Object.assign(orbit, { enabled: false, enableDamping: true, dampingFactor: 0.12, minDistance: 2, maxDistance: 120, maxPolarAngle: Math.PI * 0.495 });
camera.position.copy(camBase); camera.lookAt(camLook);
let freeCam = false;
// Adjust: arrows move the selection (in the vehicle's own directions), rings around them turn a placed part.
moveHandle = new THREE.TransformControls(camera, renderer.domElement);
turnHandle = new THREE.TransformControls(camera, renderer.domElement);
turnHandle.setMode("rotate"); turnHandle.setSize(1.6);
{ const pick = turnHandle.children[0].picker.rotate;           // no free-spin ball: it would catch every click inside the rings
  pick.children.filter((c) => c.name === "XYZE").forEach((c) => pick.remove(c)); }
let handleUsed = false;
for (const [hd, other] of [[moveHandle, turnHandle], [turnHandle, moveHandle]]) {
  hd.setSpace("local"); scene.add(hd);
  if (hd === moveHandle) hd.setSize(1.2);
  hd.addEventListener("dragging-changed", (ev) => {
    orbit.enabled = !ev.value && freeCam; other.enabled = !ev.value;
    if (ev.value) handleUsed = true; else if (selected == null) buildPanel();
  });
  hd.addEventListener("objectChange", () => {
    if (selected == null) {
      const half = V(...vehicle.body.size).multiplyScalar(0.5);
      comBall.position.clamp(half.clone().negate(), half);
      vehicle.body.centre_of_mass = comBall.position.toArray().map((n) => +n.toFixed(3));
    } else {
      const g = extraObjs[selected], x = vehicle.extras[selected];
      x.at = g.position.toArray().map((n) => +n.toFixed(3));
      x.turn = [g.rotation.x, g.rotation.y, g.rotation.z].map((a) => +(a * 180 / Math.PI).toFixed(1));
      const pipe = x.part === "Exhaust" && exhaustAt.find((p) => p.g === g);
      if (pipe) { pipe.at.copy(g.position); pipe.dir.set(0, 0, 1).applyEuler(g.rotation); }
    }
    showFile();
  });
}
// Click (not drag) in Adjust picks a placed part or the centre of mass.
let downAt = null;
renderer.domElement.addEventListener("pointerdown", (ev) => { downAt = [ev.clientX, ev.clientY]; });
renderer.domElement.addEventListener("pointerup", (ev) => {
  const still = downAt && Math.hypot(ev.clientX - downAt[0], ev.clientY - downAt[1]) < 4;
  if (xray && still && !handleUsed) {
    const meshes = extraObjs.map((g) => g.children.find((c) => c.isMesh));
    const hit = pointAt(ev.clientX, ev.clientY).intersectObjects([...meshes, comBall], false)[0];
    if (hit) { selected = hit.object === comBall ? null : hit.object.userData.extra; showSelection(); }
  }
  handleUsed = false; downAt = null;
});
applyXray();
const carWas = car.pos.clone();
const camBtn = document.getElementById("cam");
function setFreeCam(on) {
  freeCam = on; orbit.enabled = on;
  if (on) orbit.target.copy(camLook);
  else { camBase.copy(camera.position); camLook.copy(orbit.target); glide = 1; }
  camBtn.textContent = on ? "Free camera" : "Follow camera";
  camBtn.setAttribute("aria-pressed", on);
}
camBtn.addEventListener("click", () => { setFreeCam(!freeCam); stage.focus(); });
const playBtn = document.getElementById("play");
function setPlaying(on) {
  playing = on; held.clear();
  playBtn.classList.toggle("on", on);
  document.getElementById("play-text").textContent = on ? "Pause" : "Play";
  document.getElementById("play-icon").setAttribute("d", on ? "M3.5 2.5h3v11h-3zM9.5 2.5h3v11h-3z" : "M4 2.5v11l9-5.5z");
  stage.focus();
}
const resetPosition = () => {
  reset(); snapCamera(); emit("Reset");
};
playBtn.addEventListener("click", () => setPlaying(!playing));
document.getElementById("reset-pos").addEventListener("click", () => { resetPosition(); stage.focus(); });
stage.addEventListener("pointerdown", (e) => { if (e.target === renderer.domElement) stage.focus(); });
addEventListener("keydown", (e) => {                           // P plays and pauses, Esc pauses
  if (rebinding || e.repeat) return;
  if (e.code === "KeyP" && !Object.values(actions()).flat().includes("KeyP")) setPlaying(!playing);
  if (e.code === "Escape" && playing) setPlaying(false);
  if (e.code === "KeyV" && !Object.values(actions()).flat().includes("KeyV")) setFreeCam(!freeCam);
});
function frame(now) {
  const dt = Math.min((now - last) / 1000, 0.1); last = now; acc += dt;
  if (down("Doors") && !doorsHeld && prism && prism.hinges.some((h) => h.kind === "Opens")) toggleDoors();
  doorsHeld = down("Doors");
  if (playing && down("Reset") && !resetHeld) resetPosition();
  resetHeld = down("Reset");
  if (playing) {
    const raw = Object.fromEntries(Object.keys(vehicle.controls.actions).map((a) => [a, down(a)]));
    while (acc >= DT) { step(vehicle, control(raw, DT), DT); acc -= DT; }
    exhaust(dt);
  } else acc = 0;
  draw(); moveHinges(dt); blinkSignals(); commitChange();
  if (freeCam) {                                               // ride along: keep the view where it is relative to the car
    const moved = car.pos.clone().sub(carWas);
    camera.position.add(moved); orbit.target.add(moved); orbit.update();
  } else follow(dt);
  carWas.copy(car.pos);
  sun.position.copy(car.pos).add(V(25, 30, 10)); sun.target.position.copy(car.pos);
  const hint = !playing ? "Paused. Press Play (or P) to drive; you can tune either way. V: free camera."
    : car.power === "Off" ? `Tap F twice: once for accessory power, again to ${electric() ? "switch on" : "start the engine"}.`
    : car.power === "Accessory" ? `Tap F again to ${electric() ? "switch on" : "start the engine"}.` : "";
  const hintEl = document.getElementById("hint");
  if (hintEl.textContent !== hint) hintEl.textContent = hint;
  hintEl.hidden = !hint;
  document.getElementById("state").textContent = powerText() + (vehicle.controls.scheme === "Lever" ? ` · lever ${Math.round(car.lever * 100)}%` : "");
  document.getElementById("kmh").textContent = Math.round(Math.abs(car.vel.dot(V(0, 0, -1).applyQuaternion(car.rot))) * 3.6);
  renderer.render(scene, camera);
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
stage.focus();
