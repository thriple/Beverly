// Vehicle prototype: the vehicle file, input, events and physics (README.md). Plain scripts sharing one scope, loaded in order: vehicle.js, view.js, panel.js.
// Wiring that carries over to Beverly (docs/vehicles-prototype/README.md):
//   vehicle        -> vehicles/NAME.bev (same field names, snake_case)
//   ACTIONS        -> input-map (named actions with bindings)
//   effective()    -> the one step that turns settings (and later parts and upgrades) into numbers
//   step()         -> a FixedUpdate system applying forces, 60 Hz
//   emit()/on()    -> Bevy events; the panel, lights, puffs and rumble listen, never drive.
// Units: metres, kilograms, seconds. Y up, forward is -Z (as in Bevy).
const V = (x = 0, y = 0, z = 0) => new THREE.Vector3(x, y, z);

// ---------- The vehicle (the file) ----------
const vehicle = {
  format: 1, name: "Runabout", kind: "Ground",
  body: { weight: 1200, size: [1.8, 0.7, 4.0], centre_of_mass: [0, -0.15, 0], drag: 0.42, paint: "#C6FF1A" },
  drive: {
    moves_on: "Wheels",
    wheel_radius: 0.36,
    axles: [
      { at: -1.35, track: 1.6, steers: "Yes", driven: false, brakes: true },
      { at: 1.3, track: 1.6, steers: "No", driven: true, brakes: true },
    ],
    top_speed: 34,      // m/s
    pickup: 0.55,       // 0 gentle .. 1 instant
    grip: 1.15,         // tyre friction
    steering: 34,       // degrees at standstill
    less_steering_at_speed: true,
    ride_height: 0.32,  // m, body bottom to ground at rest
    stiffness: 0.5,     // 0 soft .. 1 firm
    damping: 0.5,       // 0 bouncy .. 1 stiff
    brakes: 1.0,
    reverse_speed: 8,   // m/s
  },
  power: { kind: "Engine", start_time: 0.6 },   // Engine or Electric; s from tapping F at Accessory to the engine running
  controls: {
    scheme: "Hold",             // Hold, Auto-forward or Lever
    advanced: false,            // shows the action table to rebind keys
    actions: {
      Throttle: ["KeyW", "ArrowUp"], Brake: ["KeyS", "ArrowDown"],
      SteerLeft: ["KeyA", "ArrowLeft"], SteerRight: ["KeyD", "ArrowRight"],
      Handbrake: ["Space"], Power: ["KeyF"], Reset: ["KeyR"], Doors: ["KeyO"],
    },
  },
  camera: { rumble: 0.5, lag: 0.4, look_ahead: 0.5, wider_at_speed: 0.5 },   // follow camera, 0 .. 1
  signals: [                    // what each effect follows
    { part: "Headlights", follows: "Powered" },
    { part: "Tail lights", follows: "Powered" },
    { part: "Brake lights", follows: "Braking" },
    { part: "Reverse lights", follows: "Reversing" },
    { part: "Exhaust", follows: "Running", amount: 0.5 },
    { part: "Interior light", follows: "Doors open" },
  ],
  extras: [],                   // placed parts: { part, at: [x, y, z] m, turn: [x, y, z] degrees }; they point along +Z
};
const DEFAULTS = structuredClone(vehicle);   // fills in what older files leave out

// ---------- Named actions (input-map) ----------
const held = new Set();
let rebinding = null;                                          // an action waiting for its new key
const actions = () => vehicle.controls.actions;
const down = (a) => (actions()[a] || []).some((k) => held.has(k)) || held.has("Pad." + a);
addEventListener("keydown", (e) => {
  if (rebinding) { e.preventDefault(); rebinding(e.code); return; }
  if (Object.values(actions()).flat().includes(e.code)) { e.preventDefault(); held.add(e.code); }
});
addEventListener("keyup", (e) => held.delete(e.code));
addEventListener("blur", () => held.clear());
document.querySelectorAll("[data-act]").forEach((b) => {
  const k = "Pad." + b.dataset.act;
  b.addEventListener("pointerdown", (e) => { e.preventDefault(); held.add(k); });
  for (const ev of ["pointerup", "pointercancel", "pointerleave"]) b.addEventListener(ev, () => held.delete(k));
});

// ---------- Events ----------
const listeners = {};
const on = (name, fn) => (listeners[name] ||= []).push(fn);
const emit = (name, data) => (listeners[name] || []).forEach((fn) => fn(data));

// ---------- effective(): settings to physics numbers ----------
const G = 9.81;
function effective(v) {
  const d = v.drive, b = v.body;
  const mass = b.weight, [w, h, l] = b.size;
  const wheels = d.axles.length * 2;
  const share = mass / wheels;                                 // mass each spring carries
  const freq = 1.1 + d.stiffness * 1.4;                        // Hz: soft 1.1 .. firm 2.5
  const k = share * (2 * Math.PI * freq) ** 2;
  const c = (0.15 + d.damping * 0.75) * 2 * Math.sqrt(k * share);
  const sag = share * G / k;                                   // how far it settles under its weight
  return {
    mass, size: b.size, com: V(...b.centre_of_mass), drag: b.drag,
    inertia: V(mass / 12 * (h * h + l * l), mass / 12 * (w * w + l * l), mass / 12 * (w * w + h * h)),
    k, c, share, radius: d.wheel_radius,
    reach: d.ride_height + sag,                                // spring fully out, attach point to tyre bottom
    grip: d.grip, steer: d.steering * Math.PI / 180, lessAtSpeed: d.less_steering_at_speed,
    top: d.top_speed, reverse: d.reverse_speed,
    push: mass * (3 + d.pickup * 9),                           // N of drive at standstill
    brake: mass * 9 * d.brakes,
    wheels: d.axles.flatMap((a) => [-1, 1].map((s) => ({
      at: V(s * a.track / 2, -h / 2, a.at), steers: a.steers, driven: a.driven, brakes: a.brakes !== false, rear: a.at > 0,
    }))),
  };
}

// ---------- Ground (swap for terrain later) ----------
// Flat inside 72 m (the track), rolling hills beyond; a kicker ramp on the track at x -52; an ice patch at z -52.
const smooth = (a, b, x) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); };
const hills = (x, z) => smooth(72, 115, Math.hypot(x, z)) * (5 + 3 * Math.sin(x * 0.045) * Math.cos(z * 0.05) + 2 * Math.sin(x * 0.11 + z * 0.07));
const RAMP = { x0: -58, x1: -46, z0: -6, z1: 6, top: 1.6 };
const ramp = (x, z) => x >= RAMP.x0 && x <= RAMP.x1 && z >= RAMP.z0 && z <= RAMP.z1 ? RAMP.top * (z - RAMP.z0) / (RAMP.z1 - RAMP.z0) : 0;
const ICE = { x0: -7, x1: 7, z0: -58, z1: -46 };
const ground = {
  height: (x, z) => hills(x, z) + ramp(x, z),
  normalAt(x, z) {
    const e = 0.25, h = ground.height;
    return V(h(x - e, z) - h(x + e, z), 2 * e, h(x, z - e) - h(x, z + e)).normalize();
  },
  grip: (x, z) => (x >= ICE.x0 && x <= ICE.x1 && z >= ICE.z0 && z <= ICE.z1 ? 0.25 : 1),   // the surface's grip
};

// ---------- The car's state (what play would sync) ----------
const car = {
  pos: V(), vel: V(), rot: new THREE.Quaternion(), spin: V(),
  steer: 0, wheels: [], braking: false, reversing: false, handbrake: false, air: false,
  power: "Off", powerHeld: 0, starting: 0, lever: 0, drive: 0,
};
function reset() {
  const e = effective(vehicle);
  car.pos.set(52, e.size[1] / 2 + vehicle.drive.ride_height + 0.05, 6);
  car.vel.set(0, 0, 0); car.spin.set(0, 0, 0); car.rot.identity(); car.steer = 0;
  car.wheels = e.wheels.map(() => ({ out: e.reach, roll: 0, contact: false }));
}

// ---------- control(): actions to driving input, in the fixed tick ----------
const electric = () => vehicle.power.kind === "Electric";
// Power (one key): tap F to step Off, Accessory, On; hold it to switch off.
function setPower(state) {
  if (car.power === state) return;
  car.power = state; car.starting = 0;
  emit("Power", state);
}
function control(raw, dt) {
  if (raw.Power) {
    car.powerHeld += dt;
    if (car.powerHeld >= 0.5) setPower("Off");
  } else {
    if (car.powerHeld > 0 && car.powerHeld < 0.5) setPower({ Off: "Accessory", Accessory: electric() ? "On" : "Starting" }[car.power] || car.power);
    car.powerHeld = 0;
  }
  if (car.power === "Starting" && (car.starting += dt) >= vehicle.power.start_time) setPower("On");

  const scheme = vehicle.controls.scheme;
  let throttle = 0, brake = raw.Brake;
  if (scheme === "Hold") throttle = raw.Throttle ? 1 : 0;
  else if (scheme === "Auto-forward") throttle = raw.Brake ? 0 : 1;
  else {                                                       // Lever: W and S move it, it stays put
    car.lever = Math.min(1, Math.max(0, car.lever + ((raw.Throttle ? 1 : 0) - (raw.Brake ? 1 : 0)) * dt * 0.8));
    throttle = car.lever; brake = raw.Brake && car.lever === 0;
  }
  const running = car.power === "On";
  return {
    throttle: running ? throttle : 0, brake, running, handbrake: raw.Handbrake,
    steer: (raw.SteerLeft ? 1 : 0) - (raw.SteerRight ? 1 : 0),
  };
}

// ---------- step(): one fixed 60 Hz tick ----------
const curve = (slip) => Math.sin(1.5 * Math.atan(7 * slip));   // rises to a peak, eases into a slide
const tmp = { q: new THREE.Quaternion() };
function step(v, input, dt) {
  const e = effective(v);
  const up = V(0, 1, 0).applyQuaternion(car.rot);
  const fwd = V(0, 0, -1).applyQuaternion(car.rot);
  const comW = e.com.clone().applyQuaternion(car.rot).add(car.pos);
  const speed = car.vel.dot(fwd);

  // Arcade throttle: S brakes while rolling forward, then reverses; W brakes while rolling back.
  let throttle = 0, brake = 0;
  if (input.throttle) speed < -0.5 ? (brake = 1) : (throttle = input.throttle);
  if (input.brake) speed > 0.5 || !input.running ? (brake = 1) : (throttle = -1);
  car.drive = Math.abs(throttle);
  const idle = !input.throttle && !input.brake;

  const lean = e.lessAtSpeed ? 1 / (1 + Math.abs(speed) / 14) : 1;
  car.steer += ((input.steer || 0) * e.steer * lean - car.steer) * Math.min(1, dt * 10);

  const force = V(0, -G * e.mass, 0), torque = V();
  const add = (f, at) => { force.add(f); torque.add(at.clone().sub(comW).cross(f)); };
  const driven = e.wheels.filter((w) => w.driven).length;
  const braking = e.wheels.filter((w) => w.brakes).length;     // the foot brake shares its force among the braking wheels
  let contacts = 0;

  e.wheels.forEach((w, i) => {
    const st = car.wheels[i];
    const at = w.at.clone().applyQuaternion(car.rot).add(car.pos);
    const n = ground.normalAt(at.x, at.z), gy = ground.height(at.x, at.z);
    const facing = up.dot(n);                                  // how squarely the downward ray meets the ground
    const dist = facing > 0.3 ? (at.y - gy) / facing : Infinity;
    if (dist > e.reach) { st.out = e.reach; st.contact = false; return; }
    st.out = Math.max(dist, 0.05); st.contact = true; contacts++;

    const r = at.clone().sub(comW);
    const pv = car.vel.clone().add(car.spin.clone().cross(r));
    const squeeze = e.reach - dist;
    const load = Math.max(0, e.k * squeeze - e.c * pv.dot(up) + (squeeze > e.reach * 0.8 ? 4 * e.k * (squeeze - e.reach * 0.8) : 0));
    add(up.clone().multiplyScalar(load), at);

    const steerAngle = w.steers === "Yes" ? car.steer : w.steers === "Opposite" ? -car.steer : 0;
    tmp.q.setFromAxisAngle(up, steerAngle);
    const wf = fwd.clone().applyQuaternion(tmp.q).projectOnPlane(n).normalize();
    const ws = wf.clone().cross(n);
    const vl = pv.dot(wf), vs = pv.dot(ws);
    const locked = input.handbrake && w.rear;
    const grip = e.grip * (locked ? 0.45 : 1) * ground.grip(at.x, at.z);
    const stop = e.share / dt;                                 // force that stops this corner in one tick

    let side = -grip * load * curve(Math.atan2(vs, Math.max(Math.abs(vl), 1.5)));
    side = Math.sign(side) * Math.min(Math.abs(side), stop * Math.abs(vs));

    let along = 0;
    if (w.driven && throttle > 0) along += e.push / driven * throttle * (electric() ? Math.min(1, Math.max(0, 1 - speed / e.top) / 0.15) : Math.max(0, 1 - (speed / e.top) ** 2));
    if (w.driven && throttle < 0) along -= e.push / driven * 0.6 * Math.max(0, 1 - (-speed / e.reverse) ** 2);
    const foot = w.brakes ? e.brake / braking : 0;
    const stopping = brake && foot && Math.abs(speed) > 0.5 ? foot : brake && foot ? foot / 2 : locked ? e.brake / 2 : idle && Math.abs(vl) < 0.6 ? e.brake / 8 : 0;
    along -= Math.sign(vl) * Math.min(stopping, stop * Math.abs(vl));
    along -= vl * 12;                                           // rolling resistance

    const most = grip * load * 1.05, total = Math.hypot(side, along);
    if (total > most) { side *= most / total; along *= most / total; }
    add(wf.clone().multiplyScalar(along).add(ws.clone().multiplyScalar(side)), at);
    if (!locked) st.roll += vl / e.radius * dt;
  });

  // Body corners keep it from sinking into the ground when it rolls over.
  const [bw, bh, bl] = e.size;
  for (const sx of [-1, 1]) for (const sy of [-1, 1]) for (const sz of [-1, 1]) {
    const p = V(sx * bw / 2, sy * bh / 2, sz * bl / 2).applyQuaternion(car.rot).add(car.pos);
    const deep = ground.height(p.x, p.z) - p.y;
    if (deep <= 0) continue;
    const pv = car.vel.clone().add(car.spin.clone().cross(p.clone().sub(comW)));
    const f = V(-pv.x * e.mass * 0.6, Math.max(0, deep * e.mass * 400 - pv.y * e.mass * 8), -pv.z * e.mass * 0.6);
    add(f.multiplyScalar(1 / 8), p);
  }

  force.add(car.vel.clone().multiplyScalar(-e.drag * car.vel.length()));

  // Integrate (semi-implicit Euler).
  car.vel.addScaledVector(force, dt / e.mass);
  const inv = car.rot.clone().invert();
  const tl = torque.applyQuaternion(inv);
  car.spin.add(V(tl.x / e.inertia.x, tl.y / e.inertia.y, tl.z / e.inertia.z).applyQuaternion(car.rot).multiplyScalar(dt));
  car.spin.multiplyScalar(1 - 0.5 * dt);
  car.pos.addScaledVector(car.vel, dt);
  const a = car.spin.length();
  if (a > 1e-6) car.rot.premultiply(tmp.q.setFromAxisAngle(car.spin.clone().divideScalar(a), a * dt)).normalize();

  // Events: state changes only.
  const flag = (key, now, name) => { if (car[key] !== now) { car[key] = now; emit(name, now); } };
  flag("braking", brake > 0 && Math.abs(speed) > 0.5, "Braking");
  flag("reversing", throttle < 0 && speed < -0.3, "Reversing");
  flag("handbrake", input.handbrake, "Handbrake");
  flag("air", contacts === 0, "Airborne");
}

