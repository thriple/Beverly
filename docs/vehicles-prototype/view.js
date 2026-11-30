// Vehicle prototype: the 3D view: model, lights, parts, hinges, Adjust, camera (README.md). Plain scripts sharing one scope, loaded in order: vehicle.js, view.js, panel.js.
// ---------- The stage ----------
const stage = document.getElementById("stage");
const renderer = new THREE.WebGLRenderer({ antialias: true });
renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
renderer.shadowMap.enabled = true;
stage.prepend(renderer.domElement);
const scene = new THREE.Scene();
scene.background = new THREE.Color("#16161a");
scene.fog = new THREE.Fog("#16161a", 90, 260);
const camera = new THREE.PerspectiveCamera(60, 1, 0.1, 600);
scene.add(new THREE.HemisphereLight("#d8dcff", "#2a2a30", 0.7));
const sun = new THREE.DirectionalLight("#fff1dc", 1.15);
sun.castShadow = true; sun.shadow.mapSize.set(1024, 1024);
Object.assign(sun.shadow.camera, { left: -12, right: 12, top: 12, bottom: -12 });
scene.add(sun, sun.target);

const land = new THREE.PlaneGeometry(800, 800, 200, 200).rotateX(-Math.PI / 2);
const lp = land.attributes.position;
for (let i = 0; i < lp.count; i++) lp.setY(i, hills(lp.getX(i), lp.getZ(i)));
land.computeVertexNormals();
const floor = new THREE.Mesh(land, new THREE.MeshStandardMaterial({ color: "#2a2a32", roughness: 1 }));
floor.receiveShadow = true; scene.add(floor);
{
  const len = Math.hypot(RAMP.z1 - RAMP.z0, RAMP.top), tilt = Math.atan2(RAMP.top, RAMP.z1 - RAMP.z0);
  const r = new THREE.Mesh(new THREE.BoxGeometry(RAMP.x1 - RAMP.x0, 0.2, len), new THREE.MeshStandardMaterial({ color: "#B34DFF", roughness: 0.7 }));
  r.rotation.x = -tilt; r.position.set((RAMP.x0 + RAMP.x1) / 2, RAMP.top / 2 - 0.1, (RAMP.z0 + RAMP.z1) / 2);
  r.castShadow = r.receiveShadow = true; scene.add(r);
  const ice = new THREE.Mesh(new THREE.PlaneGeometry(ICE.x1 - ICE.x0, ICE.z1 - ICE.z0), new THREE.MeshStandardMaterial({ color: "#bfe6ff", roughness: 0.15, metalness: 0.1, transparent: true, opacity: 0.7 }));
  ice.rotation.x = -Math.PI / 2; ice.position.set((ICE.x0 + ICE.x1) / 2, 0.03, (ICE.z0 + ICE.z1) / 2); ice.receiveShadow = true; scene.add(ice);
}
const grid = new THREE.GridHelper(800, 160, "#3a3a42", "#2c2c33"); grid.position.y = 0.01; scene.add(grid);
const track = new THREE.Mesh(new THREE.RingGeometry(46, 58, 96), new THREE.MeshStandardMaterial({ color: "#34343c", roughness: 0.9 }));
track.rotation.x = -Math.PI / 2; track.position.y = 0.02; track.receiveShadow = true; scene.add(track);
const line = new THREE.Mesh(new THREE.PlaneGeometry(12, 0.6), new THREE.MeshBasicMaterial({ color: "#F3F3F1" }));
line.rotation.x = -Math.PI / 2; line.position.set(52, 0.03, 0); scene.add(line);
for (let i = 0; i < 24; i++) {                                 // cones to read speed by (no collision yet)
  const a = i / 24 * Math.PI * 2, r = i % 2 ? 44 : 60;
  const cone = new THREE.Mesh(new THREE.ConeGeometry(0.3, 0.8, 12), new THREE.MeshStandardMaterial({ color: "#B34DFF" }));
  cone.position.set(Math.cos(a) * r, 0.4, Math.sin(a) * r); cone.castShadow = true; scene.add(cone);
}

const model = new THREE.Group(); scene.add(model);
const wheelMeshes = [];
function buildModel() {
  model.clear(); wheelMeshes.length = 0;
  const e = effective(vehicle), [w, h, l] = e.size;
  const paint = new THREE.MeshStandardMaterial({ color: vehicle.body.paint, roughness: 0.45, metalness: 0.1 });
  const dark = new THREE.MeshStandardMaterial({ color: "#1A1A1E", roughness: 0.6 });
  if (prism) model.add(prism.holder);
  else {
    const body = new THREE.Mesh(new THREE.BoxGeometry(w, h, l), paint);
    const cabin = new THREE.Mesh(new THREE.BoxGeometry(w * 0.82, h * 0.8, l * 0.45), dark);
    cabin.position.set(0, h * 0.9, l * 0.06);
    for (const m of [body, cabin]) { m.castShadow = true; model.add(m); }
  }
  const tyre = new THREE.CylinderGeometry(e.radius, e.radius, 0.26, 20).rotateZ(Math.PI / 2);
  const rubber = new THREE.MeshStandardMaterial({ color: "#0E0E10", roughness: 0.9 });
  const hub = new THREE.MeshStandardMaterial({ color: "#8E8E95", metalness: 0.6, roughness: 0.4 });
  const free = prism ? [...prism.wheels] : [];
  for (const wd of e.wheels) {
    const pivot = new THREE.Group(), spinner = new THREE.Group();
    if (free.length) {                                          // the model's own wheel nearest this spot
      free.sort((a, b) => a.at.distanceToSquared(wd.at) - b.at.distanceToSquared(wd.at));
      spinner.add(free.shift().obj);
    } else if (!prism || !prism.wheels.length) {
      const t = new THREE.Mesh(tyre, rubber); t.castShadow = true;
      const spoke = new THREE.Mesh(new THREE.BoxGeometry(0.28, e.radius * 1.5, 0.12), hub);
      spinner.add(t, spoke);
    }
    pivot.add(spinner); model.add(pivot);
    wheelMeshes.push({ pivot, spinner, wd });
  }
  fitSignals(e);
  buildXray(e);
}

// ---------- Adjust (was X-ray): see-through body with the physics drawn on top, and handles to move things ----------
let xray = false, xrayLines = null, rays = [], comBall = null, moveHandle = null, turnHandle = null;
let selected = null;                                           // null: the centre of mass; a number: that placed part
function buildXray(e) {
  xrayLines = new THREE.Group(); rays = [];
  const top = (m) => Object.assign(m, { depthTest: false, transparent: true });
  const box = new THREE.LineSegments(new THREE.EdgesGeometry(new THREE.BoxGeometry(...e.size)), top(new THREE.LineBasicMaterial({ color: "#B0B0B6" })));
  const com = new THREE.Mesh(new THREE.SphereGeometry(0.09, 12, 8), top(new THREE.MeshBasicMaterial({ color: "#B34DFF" })));
  com.position.copy(e.com); xrayLines.add(box, com); comBall = com;
  for (const w of e.wheels) {
    const line = new THREE.Line(new THREE.BufferGeometry().setFromPoints([w.at, w.at]), top(new THREE.LineBasicMaterial({ color: "#C6FF1A" })));
    const dot = new THREE.Mesh(new THREE.SphereGeometry(0.06, 10, 6), top(new THREE.MeshBasicMaterial({ color: "#C6FF1A" })));
    xrayLines.add(line, dot); rays.push({ line, dot, at: w.at });
  }
  xrayLines.traverse((o) => { o.renderOrder = 10; o.userData.helper = true; });
  model.add(xrayLines); applyXray();
}
function applyXray() {
  const inWheel = (o) => wheelMeshes.some(({ spinner }) => { for (let p = o; p; p = p.parent) if (p === spinner) return true; return false; });
  model.traverse((o) => {
    if (!o.isMesh || o.userData.helper || o.userData.extra != null || inWheel(o)) return;
    for (const m of [].concat(o.material)) {
      const s = (m.userData.solid ||= { transparent: m.transparent, opacity: m.opacity, depthWrite: m.depthWrite });
      Object.assign(m, xray ? { transparent: true, opacity: 0.15, depthWrite: false } : s);
      m.needsUpdate = true;
    }
  });
  xrayLines.visible = xray;
  for (const g of extraObjs) g.userData.arrow.visible = xray;
  showSelection();
  const b = document.getElementById("xray"); if (b) b.setAttribute("aria-pressed", xray);
}
function drawXray() {                                          // suspension rays: lime on the ground, grey in the air
  if (!xray) return;
  rays.forEach((r, i) => {
    const st = car.wheels[i], end = r.at.clone().add(V(0, -st.out, 0));
    r.line.geometry.setFromPoints([r.at, end]);
    r.dot.position.copy(end); r.dot.visible = st.contact;
    r.line.material.color.set(st.contact ? "#C6FF1A" : "#8E8E95");
  });
}
document.getElementById("xray").addEventListener("click", () => { xray = !xray; applyXray(); });
addEventListener("keydown", (e) => {
  if (e.code === "KeyX" && !rebinding && !e.repeat && !Object.values(actions()).flat().includes("KeyX")) { xray = !xray; applyXray(); }
  if ((e.code === "Delete" || e.code === "Backspace") && xray && selected != null && !rebinding) { e.preventDefault(); removePart(); }
  if (e.key === "Shift" && turnHandle) turnHandle.setRotationSnap(Math.PI / 4);
});
addEventListener("keyup", (e) => { if (e.key === "Shift" && turnHandle) turnHandle.setRotationSnap(null); });
const partNote = document.getElementById("part-note"), removeBtn = document.getElementById("remove-part");
function showSelection() {
  if (!moveHandle) return;
  if (selected != null && !extraObjs[selected]) selected = null;
  const obj = selected == null ? comBall : extraObjs[selected];
  if (xray) moveHandle.attach(obj); else moveHandle.detach();
  if (xray && selected != null) turnHandle.attach(obj); else turnHandle.detach();
  const x = selected != null && vehicle.extras[selected];
  removeBtn.hidden = !(xray && x);
  partNote.textContent = xray && x ? `${x.part} selected: arrows move it, rings turn it (Shift snaps to 45°). Delete removes it.`
    : xray ? "Click a part (or the purple centre of mass) to move it. Drag a part here onto the vehicle to add one."
    : "Drag a part onto the vehicle (or click it). Place as many as you like.";
}
function removePart() { vehicle.extras.splice(selected, 1); selected = null; buildModel(); showFile(); }
removeBtn.addEventListener("click", () => { removePart(); stage.focus(); });

// ---------- Lights and exhaust: the model's own named pieces, or stand-ins ----------
// signalParts[part] = { mats: [[material, strength]], spots: [lights] }; exhaustAt = [{ at, dir }] in the body frame.
// The box car has stand-in lamps and a pipe; a loaded model has only what it names, plus the parts placed on it.
let signalParts = {}, exhaustAt = [];
const ROLES = {
  "Headlights": (w) => w.includes("headlight") || w.includes("headlights") || (w.includes("head") && (w.includes("light") || w.includes("lights") || w.includes("lamp"))),
  "Tail lights": (w) => w.includes("taillight") || w.includes("taillights") || (w.includes("tail") && (w.includes("light") || w.includes("lights") || w.includes("lamp"))),
  "Brake lights": (w) => w.includes("brakelight") || w.includes("brakelights") || (w.includes("brake") && (w.includes("light") || w.includes("lights") || w.includes("lamp"))),
  "Reverse lights": (w) => w.includes("reverselight") || w.includes("reverselights") || (w.includes("reverse") && (w.includes("light") || w.includes("lights") || w.includes("lamp"))),
};
const LOOK = { "Headlights": ["#fff4d6", 2.2], "Tail lights": ["#ff2a1a", 0.3], "Brake lights": ["#ff2a1a", 2.6], "Reverse lights": ["#ffffff", 2] };
function fitSignals(e) {
  signalParts = {};
  const [w, h, l] = e.size;
  const named = {};
  let exhaustObj = null;
  const byMat = {};                                            // [mesh, slot] whose material is named for a light
  if (prism) prism.holder.traverse((o) => {
    const ws = wordsOf(o);
    for (const role in ROLES) if (ROLES[role](ws)) (named[role] ||= []).push(o);
    if (!exhaustObj && ws.includes("exhaust")) exhaustObj = o;
    if (o.isMesh) [].concat(o.material).forEach((m, slot) => {
      for (const role in ROLES) if (ROLES[role](splitWords(m.name || ""))) (byMat[role] ||= []).push([o, slot]);
    });
  });
  const glowMat = (m, colour) => { m = m.clone(); m.color.multiplyScalar(0.3); m.emissive = new THREE.Color(colour); m.emissiveIntensity = 0; return m; };
  const stand = {                                              // stand-in lamps: x list, y, z, size
    "Headlights": [[-w * 0.32, w * 0.32], h * 0.1, -l / 2 - 0.01, [0.34, 0.14, 0.04]],
    "Tail lights": [[-w * 0.38, w * 0.38], h * 0.15, l / 2 + 0.01, [0.2, 0.12, 0.04]],
    "Brake lights": [[-w * 0.24, w * 0.24], h * 0.15, l / 2 + 0.01, [0.14, 0.12, 0.04]],
    "Reverse lights": [[0], h * 0.15, l / 2 + 0.01, [0.22, 0.1, 0.04]],
  };
  for (const role in ROLES) {
    const [colour, strength] = LOOK[role], mats = [];
    if (named[role] || byMat[role]) {
      for (const o of named[role] || []) o.traverse((m) => {
        if (!m.isMesh) return;
        m.material = Array.isArray(m.material) ? m.material.map((x) => glowMat(x, colour)) : glowMat(m.material, colour);
        for (const x of [].concat(m.material)) mats.push([x, strength]);
      });
      for (const [o, slot] of byMat[role] || []) {
        const x = glowMat([].concat(o.material)[slot], colour);
        if (Array.isArray(o.material)) o.material[slot] = x; else o.material = x;
        mats.push([x, strength]);
      }
    } else if (role === "Brake lights" && signalParts["Tail lights"].found) {   // no brake lights: the tail lights brighten
      mats.push(...signalParts["Tail lights"].mats.map(([m]) => [m, strength]));
    } else if (!prism) {                                       // the box car's own lamps
      const [xs, y, z, size] = stand[role];
      const mat = new THREE.MeshStandardMaterial({ color: new THREE.Color(colour).multiplyScalar(0.25), emissive: colour, emissiveIntensity: 0 });
      for (const x of xs) { const m = new THREE.Mesh(new THREE.BoxGeometry(...size), mat); m.position.set(x, y, z); model.add(m); }
      mats.push([mat, strength]);
    }
    signalParts[role] = { mats, spots: [], found: !!(named[role] || byMat[role]) };
  }
  signalParts["Turn signals"] = { mats: [], spots: [] }; signalParts["Interior light"] = { mats: [], spots: [] };
  if (!prism) for (const x of [-w * 0.38, w * 0.38]) {         // braking throws a red glow behind
    const glow = new THREE.PointLight("#ff2a1a", 0, 4, 1.5);
    glow.position.set(x, h * 0.1, l / 2 + 0.3); model.add(glow); signalParts["Brake lights"].spots.push(glow);
  }
  if (!prism || signalParts["Headlights"].found) for (const x of [-w * 0.32, w * 0.32]) {   // the beams
    const spot = new THREE.SpotLight("#fff4d6", 0, 45, 0.42, 0.5, 1.2);
    spot.position.set(x, h * 0.1, -l / 2); spot.target.position.set(x, -h, -l / 2 - 12);
    model.add(spot, spot.target); signalParts["Headlights"].spots.push(spot);
  }
  exhaustAt = [];
  if (exhaustObj) exhaustAt.push({ at: new THREE.Box3().setFromObject(exhaustObj).getCenter(V()), dir: V(0, 0, 1) });
  else if (!prism && !electric()) {
    const at = V(-w * 0.3, -h / 2 + 0.08, l / 2 + 0.05);
    const pipe = new THREE.Mesh(new THREE.CylinderGeometry(0.05, 0.05, 0.2, 10).rotateX(Math.PI / 2), new THREE.MeshStandardMaterial({ color: "#8E8E95", metalness: 0.7, roughness: 0.4 }));
    pipe.position.copy(at).add(V(0, 0, -0.05)); model.add(pipe); exhaustAt.push({ at, dir: V(0, 0, 1) });
  }
  buildExtras();
  showSignals();
}
// Effects listen to events and read the state; they never drive the car.
const isOn = (follows) => ({ Powered: car.power !== "Off", Running: car.power === "On", Braking: car.braking, Reversing: car.reversing, "Doors open": doors }[follows] || false);
function showSignals() {
  const glow = new Map();
  for (const sig of vehicle.signals) {
    const part = signalParts[sig.part]; if (!part) continue;
    const lit = isOn(sig.follows);
    for (const [mat, strength] of part.mats) glow.set(mat, Math.max(glow.get(mat) || 0, lit ? strength : 0));
    for (const spot of part.spots) spot.intensity = lit ? 2.2 : 0;
  }
  for (const [mat, v] of glow) mat.emissiveIntensity = v;
}
for (const ev of ["Power", "Braking", "Reversing", "Doors"]) on(ev, showSignals);

// ---------- Parts placed on the vehicle (vehicle.extras) ----------
// Each points along its own +Z: a lamp's face and beam, a pipe's puffs. Brake lights double as tail lights.
const EXTRAS = {
  "Headlight": { colour: "#fff4d6", lit: [["Headlights", 2.2]], beam: 45 },
  "Brake light": { colour: "#ff2a1a", lit: [["Tail lights", 0.3], ["Brake lights", 2.6]], glow: ["Brake lights", 4] },
  "Reverse light": { colour: "#ffffff", lit: [["Reverse lights", 2]], beam: 12 },
  "Turn signal": { colour: "#ffa31a", lit: [["Turn signals", 2.6]] },
  "Interior light": { colour: "#fff1cc", lit: [["Interior light", 1.5]], glow: ["Interior light", 3] },
  "Exhaust": {},
};
let extraObjs = [], turnLamps = [];
const LAMP = new THREE.BoxGeometry(0.2, 0.1, 0.04), DOME = new THREE.CylinderGeometry(0.1, 0.1, 0.03, 16).rotateX(Math.PI / 2);
const PIPE = new THREE.CylinderGeometry(0.05, 0.05, 0.2, 10).rotateX(Math.PI / 2).translate(0, 0, -0.08);
function buildExtras() {
  extraObjs = []; turnLamps = [];
  vehicle.extras.forEach((x, i) => {
    const kind = EXTRAS[x.part] || {}, g = new THREE.Group();
    g.position.fromArray(x.at); g.rotation.set(...x.turn.map((d) => d * Math.PI / 180));
    let mesh;
    if (x.part === "Exhaust") {
      mesh = new THREE.Mesh(PIPE, new THREE.MeshStandardMaterial({ color: "#8E8E95", metalness: 0.7, roughness: 0.4 }));
      exhaustAt.push({ g, at: g.position.clone(), dir: V(0, 0, 1).applyEuler(g.rotation) });
    } else {
      const mat = new THREE.MeshStandardMaterial({ color: new THREE.Color(kind.colour).multiplyScalar(0.25), emissive: kind.colour, emissiveIntensity: 0 });
      mesh = new THREE.Mesh(x.part === "Interior light" ? DOME : LAMP, mat);
      for (const [part, strength] of kind.lit) signalParts[part].mats.push([mat, strength]);
      if (x.part === "Turn signal") turnLamps.push({ mat, left: x.at[0] < 0 });
      if (kind.beam) {
        const spot = new THREE.SpotLight(kind.colour, 0, kind.beam, 0.45, 0.5, 1.2);
        spot.target.position.set(0, 0, 10); g.add(spot, spot.target); signalParts[kind.lit[0][0]].spots.push(spot);
      }
      if (kind.glow) {
        const glow = new THREE.PointLight(kind.colour, 0, kind.glow[1], 1.5);
        glow.position.set(0, 0, 0.3); g.add(glow); signalParts[kind.glow[0]].spots.push(glow);
      }
    }
    const arrow = new THREE.ArrowHelper(V(0, 0, 1), V(), 0.45, "#B34DFF", 0.12, 0.07);   // which way it points
    arrow.traverse((o) => { o.userData.helper = true; o.renderOrder = 10; if (o.material) Object.assign(o.material, { depthTest: false, transparent: true }); });
    arrow.visible = xray; g.add(arrow); g.userData.arrow = arrow;
    mesh.castShadow = true; mesh.userData.extra = i; g.add(mesh); model.add(g); extraObjs.push(g);
  });
}
// Turn signals blink on the side you steer toward while the power is on.
function blinkSignals() {
  const on = car.power !== "Off" && performance.now() % 800 < 400;
  for (const t of turnLamps) t.mat.emissiveIntensity = on && (t.left ? car.steer > 0.05 : car.steer < -0.05) ? 2.6 : 0;
}
// Dropping a part: where the pointer meets the vehicle, facing out of the surface (an interior light faces down).
const ray = new THREE.Raycaster();
function pointAt(cx, cy) {
  const b = renderer.domElement.getBoundingClientRect();
  ray.setFromCamera({ x: (cx - b.left) / b.width * 2 - 1, y: -(cy - b.top) / b.height * 2 + 1 }, camera);
  return ray;
}
function placePart(part, cx, cy) {
  const e = effective(vehicle), [w, h, l] = e.size, back = car.rot.clone().invert();
  let at, out;
  if (cx != null) {
    const solid = []; model.traverse((o) => { if (o.isMesh && !o.userData.helper && o.userData.extra == null) solid.push(o); });
    const hit = pointAt(cx, cy).intersectObjects(solid, false).find((x) => x.face);
    if (hit) {
      at = model.worldToLocal(hit.point.clone());
      out = hit.face.normal.clone().transformDirection(hit.object.matrixWorld).applyQuaternion(back);
      if (out.dot(ray.ray.direction.clone().applyQuaternion(back)) > 0) out.negate();   // faces seen from behind
    }
  }
  if (!at) ({ at, out } = part === "Headlight" ? { at: V(0, 0, -l / 2), out: V(0, 0, -1) }
    : part === "Interior light" ? { at: V(0, h / 2 - 0.15, 0), out: V(0, -1, 0) } : { at: V(0, part === "Exhaust" ? -h / 2 + 0.1 : 0, l / 2), out: V(0, 0, 1) });
  if (part === "Interior light") out = V(0, -1, 0);
  at.addScaledVector(out, 0.02);
  const turn = new THREE.Euler().setFromQuaternion(new THREE.Quaternion().setFromUnitVectors(V(0, 0, 1), out.normalize()));
  vehicle.extras.push({ part, at: at.toArray().map((n) => +n.toFixed(3)), turn: [turn.x, turn.y, turn.z].map((a) => +(a * 180 / Math.PI).toFixed(1)) });
  selected = vehicle.extras.length - 1; xray = true;
  buildModel(); showFile();
}
const partsRow = document.getElementById("parts");
for (const part in EXTRAS) {
  const b = Object.assign(document.createElement("button"), { className: "btn quiet part", textContent: part, draggable: true,
    title: "Drag onto the vehicle, or click to put one in a usual spot." });
  b.addEventListener("dragstart", (ev) => ev.dataTransfer.setData("text/plain", part));
  b.addEventListener("click", () => { placePart(part); stage.focus(); });
  partsRow.append(b);
}
stage.addEventListener("dragover", (ev) => ev.preventDefault());
stage.addEventListener("drop", (ev) => {
  ev.preventDefault(); const part = ev.dataTransfer.getData("text/plain");
  if (EXTRAS[part]) { placePart(part, ev.clientX, ev.clientY); stage.focus(); }
});

// Exhaust puffs: a small pool in world space, more and faster with throttle.
const puffs = [], puffGeo = new THREE.SphereGeometry(0.13, 8, 6);
let puffClock = 0, puffPipe = 0;
function exhaust(dt) {
  const sig = vehicle.signals.find((s) => s.part === "Exhaust");
  if (sig && !electric() && exhaustAt.length && isOn(sig.follows) && sig.amount > 0) {
    puffClock += dt * (2 + car.drive * 16) * sig.amount * 2;
    while (puffClock >= 1) {
      puffClock -= 1;
      let p = puffs.find((x) => !x.visible);
      if (!p && puffs.length < 90) {
        p = new THREE.Mesh(puffGeo, new THREE.MeshBasicMaterial({ color: "#b8b8c0", transparent: true, depthWrite: false }));
        scene.add(p); puffs.push(p);
      }
      if (!p) break;
      const pipe = exhaustAt[puffPipe++ % exhaustAt.length];
      const back = pipe.dir.clone().applyQuaternion(car.rot);
      p.visible = true; p.userData = { age: 0, life: 0.9 + Math.random() * 0.6,
        vel: back.multiplyScalar(1 + car.drive * 2.5).add(V(Math.random() - 0.5, 0.4 + Math.random() * 0.4, Math.random() - 0.5).multiplyScalar(0.6)).addScaledVector(car.vel, 0.85) };
      p.position.copy(pipe.at).applyQuaternion(car.rot).add(car.pos);
    }
  }
  for (const p of puffs) {
    if (!p.visible) continue;
    const u = p.userData; u.age += dt;
    if (u.age >= u.life) { p.visible = false; continue; }
    p.position.addScaledVector(u.vel, dt); u.vel.multiplyScalar(1 - 1.5 * dt); u.vel.y += 0.6 * dt;
    p.scale.setScalar(1 + u.age * 3);
    p.material.opacity = 0.28 * (1 - u.age / u.life) * (0.5 + 0.5 * Math.min(1, sig ? sig.amount * 2 : 0));
  }
}

// ---------- Prism model (GLB, docs/prism-glb.md) ----------
// Words come from names (split at space _ - .), Prism roles and Prism tags. A group with the word "wheel"
// (or tyre / tire) is a wheel; a "Wheels" group holding several is opened up. Collider, node, editor and lod
// pieces are hidden. The model's front is -Z, as in Beverly; "Turn around" flips it.
let prism = null, prismSource = null;
const splitWords = (s) => s.toLowerCase().split(/[\s_.\-]+/).filter(Boolean);
const wordsOf = (o) => {
  const p = (o.userData && o.userData.prism) || {};
  return [...splitWords(o.name || ""), ...(p.roles || []).flatMap(splitWords), ...splitWords(p.tag || "")];
};
const has = (o, re) => wordsOf(o).some((w) => re.test(w));
const WHEEL = /^(wheel|tyre|tire)s?$/, HINGE = /^hinge\d*s?$/, HIDDEN = /^(collider|node|editor|lod1|lod2|trigger|nocollide)$/;
function findWheels(o, out) {
  if (has(o, WHEEL)) {
    const inner = [];
    o.children.forEach((c) => findWheels(c, inner));
    if (inner.length >= 2) out.push(...inner); else out.push(o);
    return;
  }
  o.children.forEach((c) => findWheels(c, out));
}
function useModel(source, turned) {
  prismSource = source;
  const root = new THREE.Group(); root.add(source.scene.clone(true));
  root.traverse((o) => { if (has(o, HIDDEN)) o.visible = false; if (o.isMesh) o.castShadow = true; });
  const raw = new THREE.Box3().setFromObject(root).getSize(V());
  const side = raw.x > raw.z ? -Math.PI / 2 : 0;               // lengthwise along X (SketchUp and others): turn it to face -Z
  root.rotation.y = side + (turned ? Math.PI : 0);
  const holder = new THREE.Group(); holder.add(root); holder.updateMatrixWorld(true);

  const wheelObjs = []; findWheels(root, wheelObjs);
  const hinged = findHinges(root, wheelObjs);
  const inWheel = (o) => { for (let p = o; p; p = p.parent) if (wheelObjs.includes(p)) return true; return false; };
  const shown = (o) => { for (let p = o; p; p = p.parent) if (!p.visible) return false; return true; };
  const bodyBox = new THREE.Box3();
  root.traverse((o) => { if (o.isMesh && shown(o) && !inWheel(o)) bodyBox.expandByObject(o); });
  if (bodyBox.isEmpty()) wheelObjs.forEach((o) => bodyBox.expandByObject(o));
  const centre = bodyBox.getCenter(V()), size = bodyBox.getSize(V());
  holder.position.copy(centre).negate(); holder.updateMatrixWorld(true);

  const wheels = wheelObjs.map((obj) => {
    const box = new THREE.Box3().setFromObject(obj), at = box.getCenter(V());   // already centred by the holder
    const m = obj.matrixWorld.clone().premultiply(new THREE.Matrix4().makeTranslation(-at.x, -at.y, -at.z));
    obj.parent.remove(obj); m.decompose(obj.position, obj.quaternion, obj.scale);
    return { obj, at, radius: box.getSize(V()).y / 2 };
  });
  prism = { holder, wheels, turned, hinges: hinged.map((h) => fitHinge(h, holder, centre)) };

  const d = vehicle.drive;
  vehicle.model = source.file;
  vehicle.body.size = [size.x, size.y, size.z].map((n) => +n.toFixed(3));
  vehicle.body.centre_of_mass = [0, +(-0.2 * size.y).toFixed(3), 0];      // a start: low, as most of a vehicle's weight is
  if (wheels.length >= 2) {
    const sorted = [...wheels].sort((a, b) => a.at.z - b.at.z), axles = [];
    for (const w of sorted) {
      const a = axles[axles.length - 1];
      if (a && Math.abs(w.at.z - a[0].at.z) < 0.4) a.push(w); else axles.push([w]);
    }
    const avg = (xs) => xs.reduce((s, x) => s + x, 0) / xs.length;
    d.wheel_radius = +Math.max(...wheels.map((w) => w.radius)).toFixed(3);
    d.axles = axles.map((a, i) => ({
      at: +avg(a.map((w) => w.at.z)).toFixed(3),
      track: +(2 * avg(a.map((w) => Math.abs(w.at.x)))).toFixed(3),
      steers: i === 0 ? "Yes" : "No", driven: i === axles.length - 1, brakes: true,
    }));
    const wy = avg(wheels.map((w) => w.at.y));
    d.ride_height = +Math.max(0.05, -size.y / 2 - (wy - d.wheel_radius)).toFixed(3);
  }
  const count = (k) => prism.hinges.filter((h) => h.kind === k).map((h) => h.name);
  const list = (xs) => [...new Set(xs)].join(", ");
  const opens = count("Opens"), arms = count("Arm"), swings = count("Swings"), axles = wheelObjs.filter(hasHinge).length;
  modelNote.textContent = (wheels.length >= 2
    ? `${source.file}: ${wheels.length} wheels on ${d.axles.length} axles. The front axle steers, the back one drives.`
    : `${source.file}: no groups named "wheel" or "tire" found, so it rolls on stand-in wheels.`)
    + (opens.length ? ` Opens with O: ${list(opens)}.` : "")
    + (arms.length ? ` Follow their wheels: ${list(arms)}.` : "")
    + (swings.length ? ` Swing freely: ${list(swings)}.` : "")
    + (axles ? ` ${axles} wheel hinges are axles.` : "")
    + (hinged.loose ? ` ${hinged.loose} hinges touch no part.` : "");
  doors = false; doorsBtn.hidden = !opens.length; doorsBtn.setAttribute("aria-pressed", false);
  turnBtn.hidden = false;
  reset(); buildModel(); buildPanel(); showFile(); freshHistory();
}
const modelNote = document.getElementById("model-note"), turnBtn = document.getElementById("turn");
document.getElementById("glb").addEventListener("change", (ev) => {
  const f = ev.target.files[0]; if (!f) return;
  const fail = (err) => { modelNote.textContent = `Couldn't read ${f.name}: ${err.message || err}. Export it as a GLB or a DAE.`; };
  if (/\.dae$/i.test(f.name)) f.text().then((text) => {
    try { useModel({ scene: new THREE.ColladaLoader().parse(text, "").scene, file: f.name }, false); } catch (err) { fail(err); }
  });
  else f.arrayBuffer().then((buf) => new THREE.GLTFLoader().parse(buf, "", (g) => useModel({ scene: g.scene, file: f.name }, false), fail));
  ev.target.value = "";
});
turnBtn.addEventListener("click", () => useModel(prismSource, !prism.turned));

// ---------- Hinges ----------
// A piece named "hinge" (hinge2 ...) is a turning axis: its longest side is the axis, its middle the pivot. It turns
// the group it sits in, or, when it sits loose beside the parts, the smallest named part it touches. Inside a wheel it is
// the axle (the wheel already spins). What the part does comes from its name: door, hood, bonnet, trunk, boot, hatch,
// lid or tailgate opens with the Doors action; arm, suspension, link or wishbone follows the nearest wheel up and
// down; anything else on a level axis swings (mud flaps, chains).
const OPENS = /^(door|doors|hood|bonnet|trunk|boot|hatch|lid|tailgate|\w*door)$/, ARM = /^(arm|arms|suspension|link|wishbone)$/;
const hasHinge = (o) => { let f = false; o.traverse((c) => { if (c !== o && has(c, HINGE)) f = true; }); return f; };
function findHinges(root, wheelObjs) {
  const within = (o, a) => { for (let p = o; p; p = p.parent) if (p === a) return true; return false; };
  const holdsWheel = (o) => wheelObjs.some((w) => within(w, o));
  const inWheel = (o) => wheelObjs.some((w) => within(o, w));
  const hinges = []; root.traverse((o) => { if (has(o, HINGE) && !hinges.some((h) => within(o, h))) hinges.push(o); });
  const model = new THREE.Box3().setFromObject(root).getSize(V()), modelVol = model.x * model.y * model.z;
  const vol = (b) => { const s = b.getSize(V()); return s.x * s.y * s.z; };
  const byPart = new Map(); let loose = 0;
  for (const hinge of hinges) {
    if (inWheel(hinge)) continue;
    const hb = new THREE.Box3().setFromObject(hinge);
    let part = hinge.parent;
    if (!part || holdsWheel(part) || vol(new THREE.Box3().setFromObject(part)) > modelVol / 2) {
      part = null; let best = Infinity;
      for (const o of hinge.parent.children) {
        if (o === hinge || !o.name || has(o, HINGE) || holdsWheel(o) || inWheel(o)) continue;   // named parts only
        const b = new THREE.Box3().setFromObject(o);
        if (b.isEmpty() || !b.clone().expandByScalar(0.02).intersectsBox(hb)) continue;
        if (vol(b) < best) { best = vol(b); part = o; }
      }
    }
    if (!part) { loose++; continue; }
    if (!byPart.has(part)) byPart.set(part, hb);              // a part with several hinges turns on the first
  }
  const out = [...byPart].map(([part, box]) => ({ part, box })); out.loose = loose; return out;
}
// Re-hangs the part on a pivot at the hinge; angles are then set on the pivot. Positions are in the body frame.
function fitHinge({ part, box }, holder, centre) {
  const s = box.getSize(V()), local = box.getCenter(V()), at = local.clone().sub(centre);   // box measured before centring
  const axis = s.x >= s.y && s.x >= s.z ? V(1, 0, 0) : s.y >= s.z ? V(0, 1, 0) : V(0, 0, 1);
  const pivot = new THREE.Group(); pivot.position.copy(local);
  holder.add(pivot); holder.updateMatrixWorld(true); pivot.attach(part);
  const mid = new THREE.Box3().setFromObject(part).getCenter(V()).sub(at);
  const ws = wordsOf(part), level = Math.abs(axis.y) < 0.5;
  const kind = ws.some((w) => OPENS.test(w)) ? "Opens" : ws.some((w) => ARM.test(w)) ? "Arm" : level ? "Swings" : "Still";
  // Which way is "open": doors on an upright axis swing outward, lids on a level axis lift; flaps swing to the back.
  const turned = mid.clone().applyAxisAngle(axis, 0.3);
  const sign = kind === "Swings" ? Math.sign(turned.z - mid.z) || 1
    : level ? Math.sign(turned.y - mid.y) || 1 : Math.sign(Math.abs(turned.x + at.x) - Math.abs(mid.x + at.x)) || 1;
  return { pivot, axis, at, mid, kind, sign, name: part.name || "part", angle: 0, spin: 0 };
}
let doors = false, doorsHeld = false, lastSpeed = 0;
const doorsBtn = document.getElementById("doors");
const toggleDoors = () => { doors = !doors; doorsBtn.setAttribute("aria-pressed", doors); emit("Doors", doors); };
doorsBtn.addEventListener("click", () => { toggleDoors(); stage.focus(); });
function moveHinges(dt) {
  if (!prism || !dt) return;
  const e = effective(vehicle), fwd = V(0, 0, -1).applyQuaternion(car.rot);
  const speed = car.vel.dot(fwd), accel = (speed - lastSpeed) / dt; lastSpeed = speed;
  for (const h of prism.hinges) {
    if (h.kind === "Opens") h.angle += ((doors ? 1.2 : 0) - h.angle) * Math.min(1, dt * 5);
    else if (h.kind === "Arm") {                               // the arm's far end rises and falls with its wheel
      let near = 0;
      e.wheels.forEach((w, i) => { if (w.at.distanceTo(h.at) < e.wheels[near].at.distanceTo(h.at)) near = i; });
      const w = e.wheels[near], st = car.wheels[near]; if (!st) continue;
      const r = V(w.at.x, w.at.y - vehicle.drive.ride_height + e.radius, w.at.z).sub(h.at);
      const lift = h.axis.clone().cross(r).y;                  // how much the end rises per radian
      if (Math.abs(lift) > 0.05) h.angle = Math.asin(Math.max(-1, Math.min(1, (vehicle.drive.ride_height - st.out) / lift)));
      h.pivot.quaternion.setFromAxisAngle(h.axis, h.angle); continue;
    } else if (h.kind === "Swings") {                          // a damped pendulum pushed by the air and by speeding up
      const want = Math.max(-0.4, Math.min(1.2, Math.abs(speed) * 0.025 + accel * 0.04));
      h.spin += ((want - h.angle) * 60 - h.spin * 6) * dt; h.angle += h.spin * dt;
    }
    h.pivot.quaternion.setFromAxisAngle(h.axis, h.angle * h.sign);
  }
}

function draw() {
  model.position.copy(car.pos); model.quaternion.copy(car.rot);
  const e = effective(vehicle);
  wheelMeshes.forEach(({ pivot, spinner, wd }, i) => {
    const st = car.wheels[i];
    pivot.position.set(wd.at.x, wd.at.y - st.out + e.radius, wd.at.z);
    const how = e.wheels[i].steers;
    pivot.rotation.y = how === "Yes" ? car.steer : how === "Opposite" ? -car.steer : 0;
    spinner.rotation.x = -st.roll;
  });
  drawXray();
}

// Follow camera: chases with lag, swings toward where the car is going, looks into turns, pulls back at speed.
function cameraWant() {
  const c = vehicle.camera, [, h, l] = vehicle.body.size;      // bigger models get a wider view
  const ahead = V(0, 0, -1).applyQuaternion(car.rot).setY(0);
  if (ahead.lengthSq() < 1e-4) ahead.set(0, 0, -1);
  ahead.normalize();
  const travel = car.vel.clone().setY(0);
  if (travel.length() > 4 && travel.dot(ahead) > 0) ahead.lerp(travel.normalize(), 0.5).normalize();
  const speed = car.vel.length();
  const want = car.pos.clone().addScaledVector(ahead, -Math.max(7.5, l * 1.8) * (1 + c.wider_at_speed * Math.min(speed, 40) / 50))
    .add(V(0, Math.max(3, h * 2), 0));
  want.y = Math.max(want.y, ground.height(want.x, want.z) + 1.2);
  const look = car.pos.clone().add(V(0, 0.8, 0)).addScaledVector(car.vel, c.look_ahead * 0.35);
  return { want, look, fov: 60 + c.wider_at_speed * Math.min(18, speed * 0.5) };
}
function snapCamera() { const w = cameraWant(); camBase.copy(w.want); camLook.copy(w.look); }
function follow(dt) {
  const c = vehicle.camera, w = cameraWant();
  const ease = 1 - 0.8 * glide; glide = Math.max(0, glide - dt / 1.2);  // after Play, glide in over about a second
  camBase.lerp(w.want, 1 - Math.exp(-dt * (1.5 + (1 - c.lag) * 10) * ease));
  camLook.lerp(w.look, 1 - Math.exp(-dt * 8 * ease));
  if (Math.abs(camera.fov - w.fov) > 0.05) { camera.fov += (w.fov - camera.fov) * Math.min(1, dt * 3); camera.updateProjectionMatrix(); }
  // Rumble: an idle shiver when the engine runs, stronger with throttle, a kick while it starts.
  const t = performance.now() / 1000, r = vehicle.camera.rumble;
  const amp = !playing ? 0 : r * (car.power === "On" ? (electric() ? car.drive * 0.015 : 0.012 + car.drive * 0.05) : car.power === "Starting" ? 0.05 : 0);
  camera.position.copy(camBase).add(V(Math.sin(t * 53) + Math.sin(t * 31), Math.sin(t * 47) + Math.sin(t * 23), 0).multiplyScalar(amp));
  camera.lookAt(camLook);
}

function resize() {
  const r = stage.getBoundingClientRect();
  renderer.setSize(r.width, r.height, false);
  camera.aspect = r.width / Math.max(r.height, 1); camera.updateProjectionMatrix();
}
new ResizeObserver(resize).observe(stage);

