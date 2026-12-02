//! Vehicles (`docs/vehicles.md`; the track game's first part, `vehicle-drive`): a model part with a Vehicle
//! setting is driven in play. Its wheels, axles, front and lights are found from the model's own names
//! ([`Layout::find`], as the prototype settled in section 11b): groups named wheel, tyre or tire are the wheels, a
//! model lying lengthwise along X faces -X (Turn around flips it), and pieces or materials named headlight, tail
//! light, brake light or reverse light are its lights.
//!
//! Orderliness (`docs/orderliness.md`): the Vehicle setting is the user's own (step 0); the layout is worked out from
//! the model whenever it is needed and never stored; while playing the vehicle's body is physics' (C4: play never
//! writes the level).
use crate::models::PieceInfo;
use crate::settings::{Label, Setting};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub mod drive;
pub mod show;

/// The Vehicle setting's sections, as the prototype's dock tabs (Controls, Speed, Handling, Body, Suspension, Feel,
/// Camera).
pub const VEHICLE: &str = "VEHICLE";
pub const SPEED: &str = "VEHICLE SPEED";
pub const HANDLING: &str = "VEHICLE HANDLING";
pub const BODY: &str = "VEHICLE BODY";
pub const SUSPENSION: &str = "VEHICLE SUSPENSION";
pub const FEEL: &str = "VEHICLE FEEL";
pub const CAMERA: &str = "VEHICLE CAMERA";

/// What moves it (the prototype's `power.kind`).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default, Reflect)]
pub enum Power {
    /// Cranks for its start time, rumbles, puffs.
    #[default]
    Engine,
    /// On at once, full pull until near its top speed, a faint shiver.
    Electric,
}

/// How the throttle works (the prototype's `controls.scheme`).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default, Reflect)]
pub enum Scheme {
    /// Forward held: throttle.
    #[default]
    Hold,
    /// Always throttle, Back brakes.
    #[reflect(@Label("Auto-forward"))]
    AutoForward,
    /// Forward and Back move a lever that stays put.
    Lever,
}

/// Which way an axle's wheels turn with the steering.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default, Reflect)]
pub enum Steers {
    #[default]
    No,
    Yes,
    /// Against the front ones, for tight turns.
    Opposite,
}

/// A model part as a vehicle: how it drives, with the prototype's settings, words, ranges and defaults
/// (`docs/vehicles-prototype/panel.js`, user 2026-12-02: "the setting and feel work well for me").
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Reflect)]
#[reflect(Default)]
#[serde(default)]
pub struct Vehicle {
    #[reflect(@Setting::toggle("Player drives").section(VEHICLE).help("In play the player drives it instead of walking: Forward throttle, Back brake and reverse, Left and Right steer, Jump handbrake, Power (F) on and off, Reset (R)"))]
    pub driven: bool,
    #[reflect(@Setting::toggle("Turn around").section(VEHICLE).help("Its front is the other end (the model was made facing backwards)"))]
    pub turn_around: bool,
    #[reflect(@Setting::choice("Throttle").section(VEHICLE).help("Hold: Forward held · Auto-forward: always, Back brakes · Lever: Forward and Back move a lever that stays put"))]
    pub scheme: Scheme,
    #[reflect(@Setting::feel("Top speed", &["Slow", "Brisk", "Fast", "Blistering"], 28.8, 216.0, "km/h").section(SPEED).help("The most it can do on flat ground."))]
    pub top_speed: f32,
    #[reflect(@Setting::feel("Pickup", &["Gentle", "Punchy", "Instant"], 0.0, 1.0, "").section(SPEED).help("How hard it pulls away."))]
    pub pickup: f32,
    #[reflect(@Setting::feel("Grip", &["Icy", "Loose", "Firm", "Glued"], 0.2, 2.2, "").section(HANDLING).help("How much the tyres hold before they slide."))]
    pub grip: f32,
    #[reflect(@Setting::feel("Steering", &["Lazy", "Normal", "Sharp"], 10.0, 50.0, "°").section(HANDLING).help("The most the wheels turn, at a standstill. Less at speed."))]
    pub steering: f32,
    #[reflect(@Setting::choice("Front steers").section(HANDLING).help("Opposite turns these wheels against the front ones, for tight turns."))]
    pub front_steers: Steers,
    #[reflect(@Setting::choice("Back steers").section(HANDLING).help("Opposite turns these wheels against the front ones, for tight turns."))]
    pub back_steers: Steers,
    #[reflect(@Setting::toggle("Front brakes").section(HANDLING).help("Whether the brake pedal works on these wheels. The braking force is shared among the axles that brake."))]
    pub front_brakes: bool,
    #[reflect(@Setting::toggle("Back brakes").section(HANDLING).help("Whether the brake pedal works on these wheels. The braking force is shared among the axles that brake."))]
    pub back_brakes: bool,
    #[reflect(@Setting::feel("Weight", &["Light", "Medium", "Heavy"], 300.0, 4000.0, "kg").section(BODY).help("Heavier is slower to start, stop and turn."))]
    pub weight: f32,
    /// Where the weight sits, from where it starts for a model (a fifth of the body's height below its middle).
    #[reflect(@Setting::feel("Weight height", &["Low", "Middle", "High"], -1.5, 1.5, "m").section(BODY).help("Where the weight sits, up or down. Lower is steadier in turns; high tips over."))]
    pub weight_height: f32,
    #[reflect(@Setting::feel("Weight front to back", &["Front", "Middle", "Back"], -3.0, 3.0, "m").section(BODY).help("Weight toward the front grips the steering wheels; toward the back helps the driven wheels."))]
    pub weight_back: f32,
    #[reflect(@Setting::feel("Weight side to side", &["Left", "Middle", "Right"], -1.5, 1.5, "m").section(BODY).help("Off to one side makes it lean and pull that way."))]
    pub weight_side: f32,
    /// How much higher (or lower) the body rides than the model has it.
    #[reflect(@Setting::feel("Ride height", &["Low", "Normal", "Tall"], -0.3, 0.5, "m").section(SUSPENSION).help("From the bottom of the body to the ground, at rest: higher or lower than the model has it."))]
    pub ride_height: f32,
    #[reflect(@Setting::feel("Stiffness", &["Soft", "Medium", "Firm"], 0.0, 1.0, "").section(SUSPENSION).help("Soft springs soak up bumps and lean more."))]
    pub stiffness: f32,
    #[reflect(@Setting::feel("Damping", &["Bouncy", "Settled", "Stiff"], 0.0, 1.0, "").section(SUSPENSION).help("How quickly bouncing dies away."))]
    pub damping: f32,
    #[reflect(@Setting::choice("Power").section(FEEL).help("Engine: cranks, rumbles · Electric: on at once, full pull until near its top speed"))]
    pub power: Power,
    #[reflect(@Setting::feel("Start time", &["Instant", "Quick", "Slow"], 0.0, 2.0, "s").section(FEEL).help("How long it cranks before the engine runs."))]
    pub start_time: f32,
    #[reflect(@Setting::feel("Rumble", &["Off", "Light", "Strong"], 0.0, 1.0, "").section(CAMERA).help("How much the camera shakes with the engine and throttle."))]
    pub rumble: f32,
    #[reflect(@Setting::feel("Lag", &["Tight", "Smooth", "Floaty"], 0.0, 1.0, "").section(CAMERA).help("How far the camera trails behind when the car moves."))]
    pub lag: f32,
    #[reflect(@Setting::feel("Look into turns", &["Off", "Some", "Lots"], 0.0, 1.0, "").section(CAMERA).help("How far ahead of the car the camera aims."))]
    pub look_ahead: f32,
    #[reflect(@Setting::feel("Wider at speed", &["Off", "Some", "Lots"], 0.0, 1.0, "").section(CAMERA).help("How much the camera pulls back and widens as you go faster."))]
    pub wider_at_speed: f32,
}

impl Default for Vehicle {
    /// The prototype's defaults (`vehicle.js`).
    fn default() -> Self {
        Vehicle {
            driven: true, turn_around: false, scheme: Scheme::Hold, top_speed: 34.0 * 3.6, pickup: 0.55, grip: 1.15, steering: 34.0,
            front_steers: Steers::Yes, back_steers: Steers::No, front_brakes: true, back_brakes: true, weight: 1200.0, weight_height: 0.0,
            weight_back: 0.0, weight_side: 0.0, ride_height: 0.0, stiffness: 0.5, damping: 0.5, power: Power::Engine, start_time: 0.6,
            rumble: 0.5, lag: 0.4, look_ahead: 0.5, wider_at_speed: 0.5,
        }
    }
}

/// One wheel found in the model: its middle and size in the model's space, its axle's direction there, and the pieces
/// (indices into the model's pieces) that turn with it.
#[derive(Clone, Debug, PartialEq)]
pub struct Wheel {
    pub name: String,
    pub centre: Vec3,
    pub radius: f32,
    pub width: f32,
    pub pieces: Vec<usize>,
}

/// What a light piece does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lamp {
    Head,
    Tail,
    Brake,
    Reverse,
}

/// What a vehicle's model has, worked out from its names (never stored).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    /// Its front and up, in the model's space.
    pub forward: Vec3,
    pub up: Vec3,
    /// The wheels, and the axles as wheel indices, front first.
    pub wheels: Vec<Wheel>,
    pub axles: Vec<Vec<usize>>,
    /// The body's box (everything but the wheels) in the model's space.
    pub body: (Vec3, Vec3),
    /// Light pieces by what they do.
    pub lamps: Vec<(Lamp, Vec<usize>)>,
}

/// A name with case, spaces, dashes and underscores gone ("Tail-light" → "taillight").
fn plain(s: &str) -> String { s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase() }

fn is_wheel(name: &str) -> bool { let n = plain(name); ["wheel", "tyre", "tire"].iter().any(|w| n.contains(w)) && !n.contains("arch") && !n.contains("well") }

fn lamp(name: &str) -> Option<Lamp> {
    let n = plain(name);
    if n.contains("headlight") || n.contains("headlamp") { Some(Lamp::Head) }
    else if n.contains("brakelight") || n.contains("stoplight") { Some(Lamp::Brake) }
    else if n.contains("reverselight") || n.contains("backuplight") { Some(Lamp::Reverse) }
    else if n.contains("taillight") || n.contains("taillamp") || n.contains("rearlight") { Some(Lamp::Tail) }
    else { None }
}

impl Layout {
    /// Work out a model's wheels, axles, front and lights from its pieces. A piece belongs to the wheel named by the
    /// innermost node above it whose name says wheel, tyre or tire (so a Wheels group holding several is opened up).
    pub fn find(pieces: &[PieceInfo], turn_around: bool) -> Layout {
        let mut wheels: Vec<Wheel> = vec![];
        let mut keys: Vec<String> = vec![];
        let (mut body, mut all) = ((Vec3::MAX, Vec3::MIN), (Vec3::MAX, Vec3::MIN));
        let grow = |b: &mut (Vec3, Vec3), p: &(Vec3, Vec3)| { b.0 = b.0.min(p.0); b.1 = b.1.max(p.1); };
        let mut lamps: Vec<(Lamp, Vec<usize>)> = vec![];
        for (i, p) in pieces.iter().enumerate() {
            if p.bounds.0.x > p.bounds.1.x { continue; }
            grow(&mut all, &p.bounds);
            // the innermost wheel-named node above it, with the path to it as its key (two wheels may share a name)
            match p.path.iter().rposition(|n| is_wheel(n)) {
                Some(k) => {
                    let key = p.path[..=k].join("/");
                    let w = match keys.iter().position(|x| *x == key) {
                        Some(w) => w,
                        None => { keys.push(key); wheels.push(Wheel { name: p.path[k].clone(), centre: Vec3::ZERO, radius: 0.0, width: 0.0, pieces: vec![] }); wheels.len() - 1 }
                    };
                    wheels[w].pieces.push(i);
                }
                None => grow(&mut body, &p.bounds),
            }
            if let Some(l) = p.path.iter().rev().find_map(|n| lamp(n)).or_else(|| p.material.as_deref().and_then(lamp)) {
                match lamps.iter_mut().find(|(k, _)| *k == l) { Some((_, v)) => v.push(i), None => lamps.push((l, vec![i])) }
            }
        }
        if body.0.x > body.1.x { body = all; }
        // each wheel's box: its middle, its axle along its thinnest side, its radius from the other two
        for w in &mut wheels {
            let b = w.pieces.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), i| (lo.min(pieces[*i].bounds.0), hi.max(pieces[*i].bounds.1)));
            let size = b.1 - b.0;
            w.centre = (b.0 + b.1) * 0.5;
            w.width = size.min_element();
            w.radius = (size.x + size.y + size.z - w.width) * 0.25;
        }
        // the front: along its longer side, seen from above (-X when it lies along X, as SketchUp draws them)
        let size = all.1 - all.0;
        let mut forward = if size.x > size.z { Vec3::NEG_X } else { Vec3::NEG_Z };
        if turn_around { forward = -forward; }
        // axles: wheels at about the same place along its length, front first
        let mut order: Vec<usize> = (0..wheels.len()).collect();
        order.sort_by(|a, b| wheels[*b].centre.dot(forward).total_cmp(&wheels[*a].centre.dot(forward)));
        let mut axles: Vec<Vec<usize>> = vec![];
        for w in order {
            let along = wheels[w].centre.dot(forward);
            match axles.last_mut().filter(|a| (wheels[a[0]].centre.dot(forward) - along).abs() < wheels[w].radius) {
                Some(a) => a.push(w),
                None => axles.push(vec![w]),
            }
        }
        Layout { forward, up: Vec3::Y, wheels, axles, body, lamps }
    }

    /// Its right, in the model's space.
    pub fn right(&self) -> Vec3 { self.forward.cross(self.up) }

    /// Where its weight sits in the model's space: a fifth of its height below the body's middle (the middle felt
    /// top-heavy in the prototype), moved by the Weight settings (metres, as the model is made).
    pub fn centre_of_mass(&self, v: &Vehicle) -> Vec3 {
        let (lo, hi) = self.body;
        let mid = (lo + hi) * 0.5 - self.up * (hi - lo).dot(self.up).abs() * 0.2;
        mid + self.up * v.weight_height - self.forward * v.weight_back + self.right() * v.weight_side
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(path: &[&str], material: Option<&str>, lo: [f32; 3], hi: [f32; 3]) -> PieceInfo {
        PieceInfo { path: path.iter().map(|s| s.to_string()).collect(), material: material.map(str::to_string), bounds: (Vec3::from(lo), Vec3::from(hi)) }
    }

    /// The user's truck, as its names come (SketchUp: lying along X, its cab toward -X).
    fn truck() -> Vec<PieceInfo> {
        let tire = |name: &str, x: f32, z: f32| vec![piece(&["truck", name, "ID1"], Some("Color_M08"), [x - 0.35, 0.0, z - 0.15], [x + 0.35, 0.7, z + 0.15]), piece(&["truck", name, "hinge", "ID2"], None, [x - 0.05, 0.3, z - 0.15], [x + 0.05, 0.4, z + 0.15])];
        let mut v = vec![
            piece(&["truck", "group_4", "ID3"], Some("material_0"), [-1.8, 0.4, -0.8], [1.8, 2.0, 0.8]),
            piece(&["truck", "bumper-step-wheelarch", "ID4"], None, [-1.9, 0.3, -0.8], [-1.6, 0.6, 0.8]),
            piece(&["truck", "group_2", "ID5"], Some("Headlight"), [-1.85, 1.0, 0.5], [-1.8, 1.1, 0.7]),
            piece(&["truck", "group_2", "ID6"], Some("Headlight"), [-1.85, 1.0, -0.7], [-1.8, 1.1, -0.5]),
            piece(&["truck", "bed", "ID7"], Some("Tail-light"), [1.8, 0.9, 0.6], [1.85, 1.0, 0.7]),
        ];
        v.extend(tire("front-driver-tire", -1.2, -0.75));
        v.extend(tire("front-passenger-tire", -1.2, 0.75));
        v.extend(tire("rear-driver-tire", 1.2, -0.75));
        v.extend(tire("rear-passenger-tire", 1.2, 0.75));
        v
    }

    #[test]
    fn the_trucks_wheels_axles_front_and_lights_come_from_its_names() {
        let l = Layout::find(&truck(), false);
        assert_eq!(l.forward, Vec3::NEG_X, "lying along X, it faces -X");
        assert_eq!(l.wheels.len(), 4, "{:?}", l.wheels.iter().map(|w| &w.name).collect::<Vec<_>>());
        assert!(l.wheels.iter().all(|w| w.pieces.len() == 2), "the hinge inside a tire turns with it");
        let w = &l.wheels[0];
        assert!((w.radius - 0.35).abs() < 1e-4 && (w.width - 0.3).abs() < 1e-4, "{w:?}");
        assert_eq!(l.axles.len(), 2);
        assert!(l.axles[0].iter().all(|i| l.wheels[*i].name.starts_with("front")), "front axle first");
        // the wheel arch is the body's, not a wheel
        assert!(l.body.0.x <= -1.9 && l.body.1.y >= 2.0, "{:?}", l.body);
        assert_eq!(l.lamps.iter().find(|(k, _)| *k == Lamp::Head).map(|(_, v)| v.len()), Some(2), "headlights by material");
        assert!(l.lamps.iter().any(|(k, _)| *k == Lamp::Tail));
        // Turn around: the other end is the front, and the axles swap
        let back = Layout::find(&truck(), true);
        assert_eq!(back.forward, Vec3::X);
        assert!(back.axles[0].iter().all(|i| back.wheels[*i].name.starts_with("rear")));
        // the weight starts a fifth of the body's height below its middle
        let c = l.centre_of_mass(&Vehicle::default());
        assert!((c.y - (1.15 - 0.34)).abs() < 1e-4, "{c}");
    }
}
