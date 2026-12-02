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
use crate::settings::Setting;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub mod drive;

/// The Vehicle setting's sections.
pub const VEHICLE: &str = "VEHICLE";
pub const SPEED: &str = "VEHICLE SPEED";
pub const HANDLING: &str = "VEHICLE HANDLING";
pub const SUSPENSION: &str = "VEHICLE SUSPENSION";
pub const WEIGHT: &str = "VEHICLE WEIGHT";

/// What moves it.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default, Reflect)]
pub enum Power {
    /// Cranks when switched on, rumbles, pulls hardest in the middle of its speed.
    #[default]
    Engine,
    /// On at once, full pull until near its top speed, no exhaust.
    Electric,
}

/// A model part as a vehicle: how it drives. Every number is a word slider first; the numbers are under More.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Reflect)]
#[reflect(Default)]
#[serde(default)]
pub struct Vehicle {
    #[reflect(@Setting::toggle("Player drives").section(VEHICLE).help("In play the player drives it, with the game's move keys, instead of walking"))]
    pub driven: bool,
    #[reflect(@Setting::toggle("Turn around").section(VEHICLE).help("Its front is the other end (the model was made facing backwards)"))]
    pub turn_around: bool,
    #[reflect(@Setting::choice("Power").section(VEHICLE).help("Engine: cranks and rumbles · Electric: on at once, full pull until near its top speed"))]
    pub power: Power,
    #[reflect(@Setting::feel("Top speed", &["Slow", "Brisk", "Fast", "Blistering"], 20.0, 220.0, "km/h").section(SPEED).help("How fast it goes flat out"))]
    pub top_speed: f32,
    #[reflect(@Setting::feel("Pickup", &["Gentle", "Punchy", "Instant"], 1.0, 15.0, "m/s²").section(SPEED).help("How quickly it gets up to speed"))]
    pub pickup: f32,
    #[reflect(@Setting::feel("Grip", &["Icy", "Loose", "Firm", "Glued"], 0.2, 2.5, "").section(HANDLING).help("How hard its tyres hold the road before they slide"))]
    pub grip: f32,
    #[reflect(@Setting::feel("Steering", &["Gentle", "Sharp"], 10.0, 45.0, "°").section(HANDLING).help("How far its front wheels turn (less at speed)"))]
    pub steering: f32,
    #[reflect(@Setting::feel("Stiffness", &["Soft", "Firm", "Stiff"], 0.5, 4.0, "×").section(SUSPENSION).help("How stiff its springs are"))]
    pub stiffness: f32,
    #[reflect(@Setting::feel("Damping", &["Bouncy", "Settled", "Firm"], 0.1, 1.0, "").section(SUSPENSION).help("How quickly it stops bouncing"))]
    pub damping: f32,
    #[reflect(@Setting::feel("Travel", &["Short", "Long"], 0.05, 0.6, "m").section(SUSPENSION).help("How far its wheels move up and down"))]
    pub travel: f32,
    #[reflect(@Setting::feel("Weight", &["Light", "Medium", "Heavy"], 300.0, 6000.0, "kg").log().section(WEIGHT).help("How heavy it is"))]
    pub weight: f32,
    /// Where its weight sits, from where it starts (a fifth of its height below its middle): up, toward the front,
    /// to the right (metres, in its own directions).
    #[reflect(@Setting::number("Weight height", "m", 0.05, -3.0, 3.0).section(WEIGHT).help("Higher rolls more in turns"))]
    pub weight_up: f32,
    #[reflect(@Setting::number("Weight front to back", "m", 0.05, -5.0, 5.0).section(WEIGHT).help("Toward the front (more) or the back (less)"))]
    pub weight_front: f32,
    #[reflect(@Setting::number("Weight side to side", "m", 0.05, -3.0, 3.0).section(WEIGHT).help("Toward the right (more) or the left (less)"))]
    pub weight_right: f32,
}

impl Default for Vehicle {
    fn default() -> Self {
        Vehicle { driven: true, turn_around: false, power: Power::Engine, top_speed: 90.0, pickup: 6.0, grip: 1.2, steering: 32.0, stiffness: 1.5, damping: 0.45, travel: 0.25, weight: 1200.0, weight_up: 0.0, weight_front: 0.0, weight_right: 0.0 }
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
    /// top-heavy in the prototype), moved by the Weight settings.
    pub fn centre_of_mass(&self, v: &Vehicle) -> Vec3 {
        let (lo, hi) = self.body;
        let mid = (lo + hi) * 0.5 - self.up * (hi - lo).dot(self.up).abs() * 0.2;
        mid + self.up * v.weight_up + self.forward * v.weight_front + self.right() * v.weight_right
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
