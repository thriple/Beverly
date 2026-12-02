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
pub mod exhaust;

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
    #[reflect(@Setting::feel("Exhaust", &["None", "Light", "Smoky"], 0.0, 1.0, "").section(FEEL).help("How much smoke comes out of the exhaust (an engine only)."))]
    pub exhaust: f32,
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
            weight_back: 0.0, weight_side: 0.0, ride_height: 0.0, stiffness: 0.5, damping: 0.5, power: Power::Engine, start_time: 0.6, exhaust: 0.5,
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
    /// Parts that turn on hinges (doors, arms, flaps).
    pub hinges: Vec<Hinge>,
    /// Where the headlights' beams come from (the outermost headlight on each side), in the model's space.
    pub beams: Vec<Vec3>,
    /// Exhaust pipes found by name: where each one's middle is and which way it puffs (backward), in the model's space.
    pub exhausts: Vec<(Vec3, Vec3)>,
}

/// A part placed on a vehicle (the prototype's Parts: `EXTRAS`): a socket of one of these types on the vehicle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fitting { Headlight, BrakeLight, ReverseLight, TurnSignal, InteriorLight, Exhaust }

impl Fitting {
    pub const ALL: [Fitting; 6] = [Fitting::Headlight, Fitting::BrakeLight, Fitting::ReverseLight, Fitting::TurnSignal, Fitting::InteriorLight, Fitting::Exhaust];
    /// Its name, as a socket's type.
    pub fn label(self) -> &'static str {
        match self { Fitting::Headlight => "Headlight", Fitting::BrakeLight => "Brake light", Fitting::ReverseLight => "Reverse light", Fitting::TurnSignal => "Turn signal", Fitting::InteriorLight => "Interior light", Fitting::Exhaust => "Exhaust" }
    }
    /// The fitting a socket's type names, if any (in any case, with or without spaces).
    pub fn of(kind: &str) -> Option<Fitting> { let k = plain(kind); Fitting::ALL.into_iter().find(|f| plain(f.label()) == k) }
}

/// What a hinged part does, from its name (the prototype's `fitHinge`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HingeKind {
    /// A door, hood, bonnet, trunk, boot, hatch, lid or tailgate: opens with the Doors action.
    Opens,
    /// An arm, suspension, link or wishbone: follows its nearest wheel up and down.
    Arm,
    /// Anything else on a level axis swings (mud flaps, chains): a damped pendulum pushed by the air and speeding up.
    Swings,
    /// On an upright axis and none of those: stays put.
    Still,
}

/// A part that turns on a hinge: the pieces that turn, the pivot (the hinge's middle) and axis (its longest side),
/// in the model's space, what it does and which way is open.
#[derive(Clone, Debug, PartialEq)]
pub struct Hinge {
    pub name: String,
    pub pieces: Vec<usize>,
    pub pivot: Vec3,
    pub axis: Vec3,
    pub kind: HingeKind,
    pub sign: f32,
}

/// A node above a piece, told apart from others of the same name by the model's own node numbers (several nodes are
/// often all called "hinge" or "wheel"): the numbers of the nodes down to the `k`th.
fn node_key(p: &PieceInfo, k: usize) -> String { node_ids(p)[..=k].iter().map(|n| n.to_string()).collect::<Vec<_>>().join("/") }

/// The nodes above a piece as numbers: the model's own, or (a model without them) each from the names down to it.
fn node_ids(p: &PieceInfo) -> Vec<usize> {
    if p.nodes.len() == p.path.len() { return p.nodes.clone(); }
    use std::hash::{Hash, Hasher};
    (1..=p.path.len()).map(|k| { let mut h = std::collections::hash_map::DefaultHasher::new(); p.path[..k].hash(&mut h); h.finish() as usize }).collect()
}

/// A name's words, split as the prototype does (on spaces, underscores, dots and dashes).
fn words(name: &str) -> Vec<String> { name.to_lowercase().split(|c: char| c.is_whitespace() || "_.-".contains(c)).filter(|w| !w.is_empty()).map(str::to_string).collect() }

fn is_hinge(name: &str) -> bool {
    words(name).iter().any(|w| w.strip_prefix("hinge").is_some_and(|rest| { let r = rest.trim_end_matches('s'); r.chars().all(|c| c.is_ascii_digit()) }))
}

fn kind_of(name: &str, axis: Vec3, up: Vec3) -> HingeKind {
    let ws = words(name);
    let opens = ["door", "doors", "hood", "bonnet", "trunk", "boot", "hatch", "lid", "tailgate"];
    if ws.iter().any(|w| opens.contains(&w.as_str()) || w.ends_with("door")) { HingeKind::Opens }
    else if ws.iter().any(|w| ["arm", "arms", "suspension", "link", "wishbone"].contains(&w.as_str())) { HingeKind::Arm }
    else if axis.dot(up).abs() < 0.5 { HingeKind::Swings }
    else { HingeKind::Still }
}

type Box3 = (Vec3, Vec3);
fn vol(b: Box3) -> f32 { let s = (b.1 - b.0).max(Vec3::ZERO); s.x * s.y * s.z }
fn meets(a: Box3, b: Box3, pad: f32) -> bool { (a.0 - pad).cmple(b.1).all() && (b.0 - pad).cmple(a.1).all() }

/// The prototype's `findHinges` and `fitHinge` over a model's pieces: each outermost node named hinge (hinge2...) not
/// inside a wheel turns the node it sits in, or, sitting loose beside the parts (its node holds a wheel or half the
/// model), the smallest node beside it that it touches. A part with several hinges turns on the first.
fn find_hinges(pieces: &[PieceInfo], wheel_nodes: &[Vec<usize>], forward: Vec3, up: Vec3, body: Box3) -> Vec<Hinge> {
    use std::collections::HashMap;
    // every node (by the model's node numbers down to it): its box and its name, in the order nodes first appear
    let ids = |p: &PieceInfo| -> Vec<usize> { node_ids(p) };
    let mut boxes: HashMap<Vec<usize>, Box3> = HashMap::new();
    let mut names: HashMap<Vec<usize>, String> = HashMap::new();
    let mut order: Vec<Vec<usize>> = vec![];
    for p in pieces.iter().filter(|p| p.bounds.0.x <= p.bounds.1.x) {
        let id = ids(p);
        for k in 1..=id.len() {
            let key = id[..k].to_vec();
            match boxes.get_mut(&key) {
                Some(b) => { b.0 = b.0.min(p.bounds.0); b.1 = b.1.max(p.bounds.1); }
                None => { boxes.insert(key.clone(), p.bounds); names.insert(key.clone(), p.path[k - 1].clone()); order.push(key); }
            }
        }
    }
    let all = pieces.iter().filter(|p| p.bounds.0.x <= p.bounds.1.x).fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(p.bounds.0), h.max(p.bounds.1)));
    let within = |inner: &[usize], outer: &[usize]| inner.len() >= outer.len() && inner[..outer.len()] == *outer;
    let holds_wheel = |n: &[usize]| wheel_nodes.iter().any(|w| within(w, n));
    let in_wheel = |n: &[usize]| wheel_nodes.iter().any(|w| within(n, w));
    let hinged = |n: &[usize]| names.get(n).is_some_and(|x| is_hinge(x));
    let hinges: Vec<&Vec<usize>> = order.iter().filter(|n| hinged(n) && !(1..n.len()).any(|k| hinged(&n[..k]))).collect();
    let centre = (body.0 + body.1) * 0.5;
    let right = forward.cross(up);
    let mut out: Vec<Hinge> = vec![];
    let mut taken: Vec<Vec<usize>> = vec![];
    for h in hinges {
        if in_wheel(h) { continue; }
        let hb = boxes[h];
        let parent = &h[..h.len() - 1];
        let part: Option<Vec<usize>> = if !parent.is_empty() && !holds_wheel(parent) && vol(boxes[parent]) <= vol(all) / 2.0 {
            Some(parent.to_vec())
        } else {
            order.iter().filter(|o| o.len() == h.len() && o[..o.len() - 1] == *parent && !hinged(o) && !holds_wheel(o) && !in_wheel(o) && meets(boxes[*o], hb, 0.02))
                .min_by(|a, b| vol(boxes[*a]).total_cmp(&vol(boxes[*b]))).cloned()
        };
        let Some(part) = part else { continue };
        // a part with several hinges turns on the first
        if taken.contains(&part) { continue; }
        taken.push(part.clone());
        let name = names[&part].clone();
        let size = hb.1 - hb.0;
        let axis = if size.x >= size.y && size.x >= size.z { Vec3::X } else if size.y >= size.z { Vec3::Y } else { Vec3::Z };
        let pivot = (hb.0 + hb.1) * 0.5;
        let pb = boxes[&part];
        let at = pivot - centre;
        let mid = (pb.0 + pb.1) * 0.5 - pivot;
        let turned = Quat::from_axis_angle(axis, 0.3) * mid;
        let kind = kind_of(&name, axis, up);
        let level = axis.dot(up).abs() < 0.5;
        let sign = match kind {
            // flaps swing to the back; lids on a level axis lift; doors on an upright one swing outward
            HingeKind::Swings => (turned - mid).dot(-forward),
            _ if level => (turned - mid).dot(up),
            _ => (turned + at).dot(right).abs() - (mid + at).dot(right).abs(),
        };
        let sign = if sign < 0.0 { -1.0 } else { 1.0 };
        let turning: Vec<usize> = pieces.iter().enumerate().filter(|(_, p)| within(&ids(p), &part)).map(|(i, _)| i).collect();
        out.push(Hinge { name, pieces: turning, pivot, axis, kind, sign });
    }
    out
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
                    let key = node_key(p, k);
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
        let wheel_nodes: Vec<Vec<usize>> = keys.iter().map(|k| k.split('/').filter_map(|x| x.parse().ok()).collect()).collect();
        let hinges = find_hinges(pieces, &wheel_nodes, forward, Vec3::Y, body);
        // the beams: the headlight pieces furthest left and right
        let right = forward.cross(Vec3::Y);
        let heads: Vec<Vec3> = lamps.iter().filter(|(k, _)| *k == Lamp::Head).flat_map(|(_, v)| v.iter().map(|i| (pieces[*i].bounds.0 + pieces[*i].bounds.1) * 0.5)).collect();
        let mut beams = vec![];
        if let (Some(l), Some(r)) = (heads.iter().min_by(|a, b| a.dot(right).total_cmp(&b.dot(right))), heads.iter().max_by(|a, b| a.dot(right).total_cmp(&b.dot(right)))) {
            beams.push(*l);
            if l.distance(*r) > 0.1 { beams.push(*r); }
        }
        // exhaust pipes by name: the middle of each outermost node whose words say exhaust, puffing backward
        let mut exhausts: Vec<(Vec3, Vec3)> = vec![];
        let mut seen: Vec<String> = vec![];
        for p in pieces.iter().filter(|p| p.bounds.0.x <= p.bounds.1.x) {
            let Some(k) = p.path.iter().position(|n| words(n).iter().any(|w| w == "exhaust" || w == "exhausts")) else { continue };
            let key = node_key(p, k);
            if seen.contains(&key) { continue; }
            seen.push(key.clone());
            let b = pieces.iter().filter(|q| q.path.len() > k && node_key(q, k) == key).fold((Vec3::MAX, Vec3::MIN), |(l, h), q| (l.min(q.bounds.0), h.max(q.bounds.1)));
            exhausts.push(((b.0 + b.1) * 0.5, -forward));
        }
        Layout { forward, up: Vec3::Y, wheels, axles, body, lamps, hinges, beams, exhausts }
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
        PieceInfo { path: path.iter().map(|s| s.to_string()).collect(), material: material.map(str::to_string), bounds: (Vec3::from(lo), Vec3::from(hi)), nodes: vec![] }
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
    fn hinges_turn_doors_arms_and_flaps_as_the_prototype_finds_them() {
        let mut p = truck();
        // a door on the left (-z) side with its hinge inside it, upright, at its front edge
        p.push(piece(&["truck", "driverdoor", "ID10"], None, [-0.8, 0.6, -0.82], [0.2, 1.8, -0.78]));
        p.push(piece(&["truck", "driverdoor", "hinge", "ID11"], None, [-0.82, 0.7, -0.84], [-0.78, 1.7, -0.8]));
        // a suspension arm, its hinge loose beside it (the root holds the wheels), lying along z
        p.push(piece(&["truck", "front-suspension-arm-driver", "ID12"], None, [-1.3, 0.25, -0.7], [-1.1, 0.35, -0.2]));
        p.push(piece(&["truck", "hinge2", "ID13"], None, [-1.25, 0.28, -0.25], [-1.15, 0.32, 0.1]));
        // a mud flap behind the back wheel on a level hinge across the truck
        p.push(piece(&["truck", "flap", "ID14"], None, [1.6, 0.2, 0.6], [1.62, 0.6, 0.9]));
        p.push(piece(&["truck", "flap", "hinge", "ID15"], None, [1.59, 0.58, 0.58], [1.63, 0.62, 0.92]));
        let l = Layout::find(&p, false);
        let by = |n: &str| l.hinges.iter().find(|h| h.name == n).unwrap_or_else(|| panic!("{n}: {:?}", l.hinges.iter().map(|h| &h.name).collect::<Vec<_>>()));
        assert_eq!(l.hinges.len(), 3, "the hinges inside the tires are their axles");
        let door = by("driverdoor");
        assert_eq!((door.kind, door.axis), (HingeKind::Opens, Vec3::Y));
        assert_eq!(door.pieces.len(), 2, "the door turns with its hinge");
        // opening swings it outward (away from the middle, to -z)
        let tip = Quat::from_axis_angle(door.axis, 0.5 * door.sign) * (Vec3::new(0.2, 1.2, -0.8) - door.pivot) + door.pivot;
        assert!(tip.z < -0.8, "{tip}");
        let arm = by("front-suspension-arm-driver");
        assert_eq!((arm.kind, arm.axis), (HingeKind::Arm, Vec3::Z));
        let flap = by("flap");
        assert_eq!((flap.kind, flap.axis), (HingeKind::Swings, Vec3::Z));
        // it swings to the back (+x, the truck faces -x)
        let tip = Quat::from_axis_angle(flap.axis, 0.5 * flap.sign) * (Vec3::new(1.61, 0.2, 0.75) - flap.pivot) + flap.pivot;
        assert!(tip.x > 1.61, "{tip}");
        // the headlights' beams: one from each side
        assert_eq!(l.beams.len(), 2);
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
