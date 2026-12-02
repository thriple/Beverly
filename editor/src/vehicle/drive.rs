//! Driving a vehicle in play: the prototype's `effective()`, `control()` and `step()` (docs/vehicles-prototype/
//! vehicle.js), ported as they are (user, 2026-12-02: "don't go inventing a totally new setup"). The differences are
//! only where Beverly differs: the body is an Avian rigid body (its collider takes the place of the prototype's body
//! corners, and Avian adds gravity and integrates), the ground is whatever the suspension rays hit (a Slippery part
//! grips as the prototype's ice), the input is the game's named actions, and the step is Beverly's fixed one.
use super::{HingeKind, Layout, Power, Scheme, Steers, Vehicle};
use crate::input::Actions;
use crate::physics::PartBody;
use avian3d::prelude::*;
use bevy::prelude::*;

pub const G: f32 = 9.81;
/// The prototype's fixed numbers: air drag, brake strength, top speed backwards (m/s), how quickly the body's spin
/// dies away.
const DRAG: f32 = 0.42;
const BRAKES: f32 = 1.0;
const REVERSE: f32 = 8.0;
pub const SPIN_DAMPING: f32 = 0.5;

/// One wheel as the physics sees it: where its spring is attached (the modelled wheel's middle, in the body's frame),
/// how far the spring reaches, and what it does.
#[derive(Clone, Debug)]
pub struct EffWheel { pub at: Vec3, pub radius: f32, pub reach: f32, pub steers: Steers, pub driven: bool, pub brakes: bool, pub rear: bool }

/// The settings and the model turned into physics numbers: the prototype's `effective()`.
#[derive(Clone, Debug)]
pub struct Eff {
    pub mass: f32,
    pub com: Vec3,
    pub inertia: Vec3,
    pub k: f32,
    pub c: f32,
    pub share: f32,
    pub grip: f32,
    pub steer: f32,
    pub top: f32,
    pub push: f32,
    pub brake: f32,
    pub forward: Vec3,
    pub up: Vec3,
    pub wheels: Vec<EffWheel>,
}

/// `size`: the part's size (a model's scale).
pub fn effective(v: &Vehicle, l: &Layout, size: Vec3) -> Eff {
    let mass = v.weight.max(1.0);
    let (lo, hi) = (l.body.0 * size, l.body.1 * size);
    let ext = hi - lo;
    let n = l.wheels.len().max(1) as f32;
    let share = mass / n;
    let freq = 1.1 + v.stiffness * 1.4;
    let k = share * (std::f32::consts::TAU * freq).powi(2);
    let c = (0.15 + v.damping * 0.75) * 2.0 * (k * share).sqrt();
    let sag = share * G / k;
    let last = l.axles.len().saturating_sub(1);
    let mut wheels = vec![];
    for (ai, axle) in l.axles.iter().enumerate() {
        let front = ai == 0;
        for &wi in axle {
            let w = &l.wheels[wi];
            let radius = w.radius * size.max_element();
            wheels.push(EffWheel {
                at: w.centre * size, radius, reach: radius + v.ride_height + sag,
                steers: if front { v.front_steers } else { v.back_steers },
                driven: ai == last, brakes: if front { v.front_brakes } else { v.back_brakes }, rear: !front,
            });
        }
    }
    Eff {
        mass, com: l.centre_of_mass(v) * size,
        inertia: Vec3::new(mass / 12.0 * (ext.y * ext.y + ext.z * ext.z), mass / 12.0 * (ext.x * ext.x + ext.z * ext.z), mass / 12.0 * (ext.x * ext.x + ext.y * ext.y)),
        k, c, share, grip: v.grip, steer: v.steering.to_radians(), top: v.top_speed / 3.6,
        push: mass * (3.0 + v.pickup * 9.0), brake: mass * 9.0 * BRAKES, forward: l.forward, up: l.up, wheels,
    }
}

/// Off, Accessory, Starting (an engine cranking), On.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PowerState { #[default] Off, Accessory, Starting, On }

#[derive(Clone, Debug, Default)]
pub struct WheelState { pub out: f32, pub roll: f32, pub contact: bool }

/// A vehicle being driven: its numbers, the car's state (what play would sync) and where it started.
#[derive(Component, Clone, Debug)]
pub struct Driving {
    pub part: u64,
    pub vehicle: Vehicle,
    pub layout: Layout,
    pub eff: Eff,
    pub steer: f32,
    pub wheels: Vec<WheelState>,
    pub power: PowerState,
    power_held: f32,
    starting: f32,
    lever: f32,
    /// How hard it is driving (0 to 1), for the rumble.
    pub drive: f32,
    pub braking: bool,
    pub reversing: bool,
    pub handbrake: bool,
    pub air: bool,
    pub speed: f32,
    pub start: (Vec3, Quat),
    /// The part's size (a model's scale).
    size: Vec3,
    /// The vehicle's sockets (its fittings: placed lights and exhausts).
    pub sockets: Vec<crate::level::Socket>,
    /// The doors are open (the Doors action toggles them).
    pub doors: bool,
    /// Each hinge's angle and how fast it is turning (`layout.hinges`' order).
    pub hinge_angles: Vec<(f32, f32)>,
    last_speed: f32,
}

impl Driving {
    pub fn new(part: u64, vehicle: Vehicle, layout: Layout, size: Vec3, start: (Vec3, Quat)) -> Driving {
        let eff = effective(&vehicle, &layout, size);
        let wheels = eff.wheels.iter().map(|w| WheelState { out: w.reach, roll: 0.0, contact: false }).collect();
        let hinges = layout.hinges.len();
        Driving { part, vehicle, layout, eff, steer: 0.0, wheels, power: PowerState::Off, power_held: 0.0, starting: 0.0, lever: 0.0, drive: 0.0, braking: false, reversing: false, handbrake: false, air: false, speed: 0.0, start, size, sockets: vec![], doors: false, hinge_angles: vec![(0.0, 0.0); hinges], last_speed: 0.0 }
    }
    fn electric(&self) -> bool { self.vehicle.power == Power::Electric }

    /// Whether a signal is on: what each light follows (the prototype's `isOn`).
    pub fn powered(&self) -> bool { self.power != PowerState::Off }

    /// The prototype's `moveHinges`, on the fixed step: doors ease open and shut, arms follow their nearest wheel, flaps
    /// swing like damped pendulums pushed by the air and by speeding up.
    pub fn move_hinges(&mut self, dt: f32) {
        let accel = (self.speed - self.last_speed) / dt;
        self.last_speed = self.speed;
        let size = self.size;
        for (i, h) in self.layout.hinges.iter().enumerate() {
            let (angle, spin) = &mut self.hinge_angles[i];
            match h.kind {
                HingeKind::Opens => *angle += ((if self.doors { 1.2 } else { 0.0 }) - *angle) * (dt * 5.0).min(1.0),
                HingeKind::Arm => {
                    // the arm's far end rises and falls with its wheel
                    let pivot = h.pivot * size;
                    let Some((near, w)) = self.eff.wheels.iter().enumerate().min_by(|a, b| a.1.at.distance(pivot).total_cmp(&b.1.at.distance(pivot))) else { continue };
                    let r = w.at - pivot;
                    let lift = h.axis.cross(r).dot(self.layout.up);
                    let rise = (w.radius + self.vehicle.ride_height) - self.wheels[near].out;
                    if lift.abs() > 0.05 { *angle = (rise / lift).clamp(-1.0, 1.0).asin(); }
                }
                HingeKind::Swings => {
                    let want = (self.speed.abs() * 0.025 + accel * 0.04).clamp(-0.4, 1.2);
                    *spin += ((want - *angle) * 60.0 - *spin * 6.0) * dt;
                    *angle += *spin * dt;
                }
                HingeKind::Still => {}
            }
        }
    }
    /// The part's size (a model's scale).
    pub fn eff_size(&self) -> Vec3 { self.size }
}

/// The driving input after `control()`.
struct Input { throttle: f32, brake: bool, running: bool, handbrake: bool, steer: f32 }

/// The raw actions: Forward (throttle), Back (brake), Left, Right, Jump (handbrake), Power.
#[derive(Default, Clone, Copy)]
pub struct Raw { pub throttle: bool, pub brake: bool, pub left: bool, pub right: bool, pub handbrake: bool, pub power: bool }

/// The prototype's `control()`: power with one key (tap steps Off, Accessory, On; hold switches off), the throttle
/// scheme.
fn control(d: &mut Driving, raw: Raw, dt: f32) -> Input {
    if raw.power {
        d.power_held += dt;
        if d.power_held >= 0.5 { set_power(d, PowerState::Off); }
    } else {
        if d.power_held > 0.0 && d.power_held < 0.5 {
            let next = match d.power { PowerState::Off => PowerState::Accessory, PowerState::Accessory if d.electric() => PowerState::On, PowerState::Accessory => PowerState::Starting, p => p };
            set_power(d, next);
        }
        d.power_held = 0.0;
    }
    if d.power == PowerState::Starting {
        d.starting += dt;
        if d.starting >= d.vehicle.start_time { set_power(d, PowerState::On); }
    }
    let mut brake = raw.brake;
    let throttle = match d.vehicle.scheme {
        Scheme::Hold => if raw.throttle { 1.0 } else { 0.0 },
        Scheme::AutoForward => if raw.brake { 0.0 } else { 1.0 },
        Scheme::Lever => {
            d.lever = (d.lever + ((raw.throttle as i32 - raw.brake as i32) as f32) * dt * 0.8).clamp(0.0, 1.0);
            brake = raw.brake && d.lever == 0.0;
            d.lever
        }
    };
    let running = d.power == PowerState::On;
    Input { throttle: if running { throttle } else { 0.0 }, brake, running, handbrake: raw.handbrake, steer: (raw.left as i32 - raw.right as i32) as f32 }
}

fn set_power(d: &mut Driving, p: PowerState) {
    if d.power != p { d.power = p; d.starting = 0.0; }
}

/// The tyres' slip curve: rises to a peak, eases into a slide.
fn curve(slip: f32) -> f32 { (1.5 * (7.0 * slip).atan()).sin() }

/// What the suspension rays need from the world: a ray straight down from a wheel, and how well the surface it hits
/// grips (1, or the prototype's ice for a Slippery part).
pub struct Ground<'a> { pub ray: &'a dyn Fn(Vec3, Dir3, f32) -> Option<(f32, Vec3, f32)> }

/// The prototype's `step()`: one fixed tick. Reads the body's place and speeds, returns the forces to apply as
/// (force, world point) pairs, and the force at the body's middle (drag).
#[allow(clippy::type_complexity)]
pub fn step(d: &mut Driving, raw: Raw, dt: f32, pos: Vec3, rot: Quat, vel: Vec3, spin: Vec3, ground: &Ground) -> (Vec<(Vec3, Vec3)>, Vec3) {
    let input = control(d, raw, dt);
    let e = d.eff.clone();
    let up = rot * e.up;
    let fwd = rot * e.forward;
    let com_w = pos + rot * e.com;
    let speed = vel.dot(fwd);
    d.speed = speed;

    // Arcade throttle: Back brakes while rolling forward, then reverses; Forward brakes while rolling back.
    let (mut throttle, mut brake) = (0.0f32, 0.0f32);
    if input.throttle > 0.0 { if speed < -0.5 { brake = 1.0 } else { throttle = input.throttle } }
    if input.brake { if speed > 0.5 || !input.running { brake = 1.0 } else { throttle = -1.0 } }
    d.drive = throttle.abs();
    let idle = input.throttle == 0.0 && !input.brake;

    let lean = 1.0 / (1.0 + speed.abs() / 14.0);
    d.steer += (input.steer * e.steer * lean - d.steer) * (dt * 10.0).min(1.0);

    let driven = e.wheels.iter().filter(|w| w.driven).count().max(1) as f32;
    let braking = e.wheels.iter().filter(|w| w.brakes).count().max(1) as f32;
    let mut out = vec![];
    let mut contacts = 0;
    let electric = d.electric();
    for (i, w) in e.wheels.iter().enumerate() {
        let at = pos + rot * w.at;
        let hit = Dir3::new(-up).ok().and_then(|down| (ground.ray)(at, down, w.reach));
        let Some((dist, n, surface)) = hit.filter(|(_, n, _)| up.dot(*n) > 0.3) else {
            d.wheels[i].out = w.reach;
            d.wheels[i].contact = false;
            continue;
        };
        d.wheels[i].out = dist.max(0.05);
        d.wheels[i].contact = true;
        contacts += 1;

        let r = at - com_w;
        let pv = vel + spin.cross(r);
        let squeeze = w.reach - dist;
        let load = (e.k * squeeze - e.c * pv.dot(up) + if squeeze > w.reach * 0.8 { 4.0 * e.k * (squeeze - w.reach * 0.8) } else { 0.0 }).max(0.0);
        out.push((up * load, at));

        let angle = match w.steers { Steers::Yes => d.steer, Steers::Opposite => -d.steer, Steers::No => 0.0 };
        let wf = (Quat::from_axis_angle(up, angle) * fwd).reject_from(n).normalize_or_zero();
        let ws = wf.cross(n);
        let (vl, vs) = (pv.dot(wf), pv.dot(ws));
        let locked = input.handbrake && w.rear;
        let grip = e.grip * if locked { 0.45 } else { 1.0 } * surface;
        let stop = e.share / dt;

        let mut side = -grip * load * curve(vs.atan2(vl.abs().max(1.5)));
        side = side.signum() * side.abs().min(stop * vs.abs());

        let mut along = 0.0;
        if w.driven && throttle > 0.0 {
            let fall = if electric { ((1.0 - speed / e.top).max(0.0) / 0.15).min(1.0) } else { (1.0 - (speed / e.top).powi(2)).max(0.0) };
            along += e.push / driven * throttle * fall;
        }
        if w.driven && throttle < 0.0 { along -= e.push / driven * 0.6 * (1.0 - (-speed / REVERSE).powi(2)).max(0.0); }
        let foot = if w.brakes { e.brake / braking } else { 0.0 };
        let stopping = if brake > 0.0 && foot > 0.0 && speed.abs() > 0.5 { foot } else if brake > 0.0 && foot > 0.0 { foot / 2.0 } else if locked { e.brake / 2.0 } else if idle && vl.abs() < 0.6 { e.brake / 8.0 } else { 0.0 };
        along -= vl.signum() * stopping.min(stop * vl.abs());
        along -= vl * 12.0;

        let most = grip * load * 1.05;
        let total = side.hypot(along);
        if total > most { side *= most / total; along *= most / total; }
        out.push((wf * along + ws * side, at));
        if !locked { d.wheels[i].roll += vl / w.radius * dt; }
    }
    d.braking = brake > 0.0 && speed.abs() > 0.5;
    d.reversing = throttle < 0.0 && speed < -0.3;
    d.handbrake = input.handbrake;
    d.air = contacts == 0;
    (out, -vel * DRAG * vel.length())
}

/// Each fixed tick: the driven vehicle's forces, from the game's actions. Reset puts it back where it started.
#[allow(clippy::type_complexity)]
pub fn drive(time: Res<Time>, actions: Res<Actions>, mut play: ResMut<crate::play::Play>, ray: SpatialQuery, parts: Query<&PartBody>, mut cars: Query<(Entity, &mut Driving, Forces, &ComputedMass)>) {
    let dt = time.delta_secs();
    if dt <= 0.0 { return; }
    let slippery = play.slippery.clone();
    for (me, mut d, mut f, mass) in &mut cars {
        if Some(d.part) != play.driving { continue; }
        // until the physics has taken in its mass (its first step), a force would be divided by the wrong one
        if (mass.value() - d.eff.mass).abs() > 1.0 { continue; }
        if actions.just_pressed("Reset") {
            let (p, r) = d.start;
            *f.linear_velocity_mut() = Vec3::ZERO;
            *f.angular_velocity_mut() = Vec3::ZERO;
            // the body's place is set through its components by `reset` (Forces can't move it)
            play.reset_vehicle = Some((me, p, r));
            continue;
        }
        if actions.just_pressed("Doors") && d.layout.hinges.iter().any(|h| h.kind == HingeKind::Opens) { d.doors = !d.doors; }
        let raw = Raw { throttle: actions.pressed("Forward"), brake: actions.pressed("Back"), left: actions.pressed("Left"), right: actions.pressed("Right"), handbrake: actions.pressed("Jump"), power: actions.pressed("Power") };
        let filter = SpatialQueryFilter::from_excluded_entities([me]);
        let cast = |at: Vec3, down: Dir3, reach: f32| {
            let h = ray.cast_ray(at, down, reach, true, &filter)?;
            let surface = parts.get(h.entity).ok().filter(|b| slippery.contains(&b.0)).map_or(1.0, |_| 0.25);
            Some((h.distance, h.normal, surface))
        };
        let (pos, rot, vel, spin) = (f.position(), f.rotation(), f.linear_velocity(), f.angular_velocity());
        let (forces, drag) = step(&mut d, raw, dt, pos, rot, vel, spin, &Ground { ray: &cast });
        for (force, at) in forces { f.apply_force_at_point(force, at); }
        f.apply_force(drag);
        d.move_hinges(dt);
        play.feet = pos;
    }
}

/// Reset: the driven vehicle back where it started, still.
pub fn reset(mut play: ResMut<crate::play::Play>, mut bodies: Query<(&mut Position, &mut Rotation, &mut LinearVelocity, &mut AngularVelocity)>) {
    let Some((e, p, r)) = play.reset_vehicle.take() else { return };
    if let Ok((mut pos, mut rot, mut v, mut w)) = bodies.get_mut(e) {
        pos.0 = p;
        rot.0 = r;
        v.0 = Vec3::ZERO;
        w.0 = Vec3::ZERO;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box car as the prototype's Runabout: 4 wheels of 0.36 m, 1.8 m wide, 4 m long, facing -Z.
    fn runabout() -> Driving {
        let wheel = |name: &str, x: f32, z: f32| crate::models::PieceInfo { path: vec!["car".into(), name.into()], material: None, bounds: (Vec3::new(x - 0.12, 0.0, z - 0.36), Vec3::new(x + 0.12, 0.72, z + 0.36)), nodes: vec![] };
        let mut pieces = vec![crate::models::PieceInfo { path: vec!["car".into(), "body".into()], material: None, bounds: (Vec3::new(-0.9, 0.4, -2.0), Vec3::new(0.9, 1.1, 2.0)), nodes: vec![] }];
        pieces.extend([wheel("wheel fl", -0.8, -1.35), wheel("wheel fr", 0.8, -1.35), wheel("wheel bl", -0.8, 1.3), wheel("wheel br", 0.8, 1.3)]);
        let l = Layout::find(&pieces, false);
        Driving::new(1, Vehicle { power: Power::Electric, ..Vehicle::default() }, l, Vec3::ONE, (Vec3::ZERO, Quat::IDENTITY))
    }

    /// Flat ground at y = 0, gripping fully.
    fn flat(at: Vec3, down: Dir3, reach: f32) -> Option<(f32, Vec3, f32)> {
        let t = at.y / -down.y;
        (t >= 0.0 && t <= reach).then_some((t, Vec3::Y, 1.0))
    }

    #[test]
    fn the_runabout_matches_the_prototypes_numbers() {
        let d = runabout();
        let e = &d.eff;
        // vehicle.js effective(): 4 wheels share 1200 kg; springs at 1.8 Hz (stiffness 0.5); push 1200 * (3 + 0.55 * 9)
        assert_eq!(e.wheels.len(), 4);
        assert!((e.share - 300.0).abs() < 1e-3);
        assert!((e.k - 300.0 * (std::f32::consts::TAU * 1.8).powi(2)).abs() < 1.0);
        assert!((e.push - 1200.0 * 7.95).abs() < 1e-2);
        assert!((e.top - 34.0).abs() < 1e-4);
        assert_eq!(e.forward, Vec3::NEG_Z);
        assert!(e.wheels.iter().filter(|w| w.steers == Steers::Yes).all(|w| !w.rear) && e.wheels.iter().filter(|w| w.driven).all(|w| w.rear), "the front steers, the back drives");
    }

    #[test]
    fn power_steps_off_accessory_on_and_throttle_pushes_it_forward() {
        let mut d = runabout();
        let dt = 1.0 / 60.0;
        let ground = Ground { ray: &flat };
        // resting on its springs: the wheels hold it up
        let at = Vec3::new(0.0, 0.0, 0.0);
        let (f, _) = step(&mut d, Raw::default(), dt, at, Quat::IDENTITY, Vec3::ZERO, Vec3::ZERO, &ground);
        let lift: f32 = f.iter().map(|(v, _)| v.y).sum();
        assert!(lift > 0.0 && d.wheels.iter().all(|w| w.contact), "{lift}");
        // throttle with the power off does nothing
        let (f, _) = step(&mut d, Raw { throttle: true, ..default() }, dt, at, Quat::IDENTITY, Vec3::ZERO, Vec3::ZERO, &ground);
        assert!(f.iter().map(|(v, _)| v.z).sum::<f32>().abs() < 1.0);
        // tap Power twice (electric: Off, Accessory, On)
        for _ in 0..2 {
            step(&mut d, Raw { power: true, ..default() }, dt, at, Quat::IDENTITY, Vec3::ZERO, Vec3::ZERO, &ground);
            step(&mut d, Raw::default(), dt, at, Quat::IDENTITY, Vec3::ZERO, Vec3::ZERO, &ground);
        }
        assert_eq!(d.power, PowerState::On);
        let (f, _) = step(&mut d, Raw { throttle: true, ..default() }, dt, at, Quat::IDENTITY, Vec3::ZERO, Vec3::ZERO, &ground);
        assert!(f.iter().map(|(v, _)| v.z).sum::<f32>() < -1000.0, "forward is -Z");
        // steering left turns the front wheels toward +x... left
        for _ in 0..30 { step(&mut d, Raw { left: true, ..default() }, dt, at, Quat::IDENTITY, Vec3::ZERO, Vec3::ZERO, &ground); }
        assert!((d.steer - 34f32.to_radians()).abs() < 0.01, "full lock at a standstill: {}", d.steer);
    }
}
