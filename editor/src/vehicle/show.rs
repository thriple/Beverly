//! What driving shows: the prototype's follow camera (`cameraWant`, `follow` in docs/vehicles-prototype/view.js) and
//! the wheels turning, steering and riding on their springs (its `spinner`).
use super::drive::{Driving, PowerState};
use super::{HingeKind, Lamp, Power, Steers};
use crate::models::ModelPiece;
use crate::play::{Play, PlayCamera};
use crate::world::PartId;
use avian3d::prelude::*;
use bevy::prelude::*;

/// Where the follow camera is and looks, as the prototype has them; and which run they belong to.
#[derive(Default)]
pub struct Chase { base: Vec3, look: Vec3, run: u32 }

/// The prototype's `cameraWant()`: behind and above the vehicle, swung toward where it is going, pulled back and
/// widened at speed; looking a little ahead of it.
fn want(d: &Driving, centre: Vec3, rot: Quat, vel: Vec3, size: Vec3, ground: f32) -> (Vec3, Vec3, f32) {
    let v = &d.vehicle;
    let (h, l) = (size.dot(d.layout.up).abs(), size.dot(d.layout.forward).abs());
    let mut ahead = (rot * d.layout.forward).with_y(0.0);
    if ahead.length_squared() < 1e-4 { ahead = Vec3::NEG_Z; }
    ahead = ahead.normalize();
    let travel = vel.with_y(0.0);
    if travel.length() > 4.0 && travel.dot(ahead) > 0.0 { ahead = ahead.lerp(travel.normalize(), 0.5).normalize(); }
    let speed = vel.length();
    let mut want = centre - ahead * (7.5f32).max(l * 1.8) * (1.0 + v.wider_at_speed * speed.min(40.0) / 50.0) + Vec3::Y * (3.0f32).max(h * 2.0);
    want.y = want.y.max(ground + 1.2);
    let look = centre + Vec3::Y * 0.8 + vel * v.look_ahead * 0.35;
    (want, look, 60.0 + v.wider_at_speed * (speed * 0.5).min(18.0))
}

/// The follow camera, each frame while driving: the prototype's `follow()`, with its rumble.
#[allow(clippy::type_complexity)]
pub fn chase(time: Res<Time>, play: Res<Play>, ray: SpatialQuery, mut state: Local<Chase>, cars: Query<(Entity, &Driving, &Transform, &LinearVelocity), Without<PlayCamera>>, mut cam: Query<(&mut Transform, &mut Projection), With<PlayCamera>>) {
    let Some((me, d, t, vel)) = cars.iter().find(|c| Some(c.1.part) == play.driving) else { return };
    let Ok((mut ct, mut proj)) = cam.single_mut() else { return };
    let dt = time.delta_secs();
    let rot = t.rotation;
    let (lo, hi) = (d.layout.body.0 * d.eff_size(), d.layout.body.1 * d.eff_size());
    let centre = t.translation + rot * ((lo + hi) * 0.5);
    // the ground under where the camera wants to be (it stays 1.2 m above it)
    let filter = SpatialQueryFilter::from_excluded_entities([me]);
    let ground = |at: Vec3| ray.cast_ray(at + Vec3::Y * 50.0, Dir3::NEG_Y, 200.0, true, &filter).map_or(0.0, |h| at.y + 50.0 - h.distance);
    let first = state.run != play.run;
    let (mut w, look, fov) = want(d, centre, rot, vel.0, hi - lo, 0.0);
    w.y = w.y.max(ground(w) + 1.2);
    if first {
        *state = Chase { base: w, look, run: play.run };
    }
    state.base = state.base.lerp(w, 1.0 - (-dt * (1.5 + (1.0 - d.vehicle.lag) * 10.0)).exp());
    state.look = state.look.lerp(look, 1.0 - (-dt * 8.0).exp());
    if let Projection::Perspective(p) = &mut *proj {
        let f = fov.to_radians();
        if (p.fov - f).abs() > 0.001 { p.fov += (f - p.fov) * (dt * 3.0).min(1.0); }
    }
    // rumble: an idle shiver while the engine runs, stronger with throttle, a kick while it starts
    let s = time.elapsed_secs();
    let electric = d.vehicle.power == Power::Electric;
    let amp = d.vehicle.rumble * match d.power { PowerState::On if electric => d.drive * 0.015, PowerState::On => 0.012 + d.drive * 0.05, PowerState::Starting => 0.05, _ => 0.0 };
    ct.translation = state.base + Vec3::new((s * 53.0).sin() + (s * 31.0).sin(), (s * 47.0).sin() + (s * 23.0).sin(), 0.0) * amp;
    ct.look_at(state.look, Vec3::Y);
}

/// Each frame: a driven vehicle's wheels spin, steer and ride on their springs; any other model's pieces sit where the
/// model has them.
pub fn wheels(play: Res<Play>, cars: Query<&Driving>, mut pieces: Query<(&ModelPiece, &ChildOf, &mut Transform)>, roots: Query<&PartId>) {
    let driving = cars.iter().find(|d| play.on && Some(d.part) == play.driving);
    for (piece, parent, mut t) in &mut pieces {
        let want = match driving.filter(|d| roots.get(parent.parent()).is_ok_and(|id| id.0 == d.part)) {
            Some(d) => wheel_pose(d, piece),
            None => piece.base,
        };
        if *t != want { *t = want; }
    }
}

/// Where a vehicle's piece is drawn: a wheel's pieces turn about the wheel's middle (steer about up, roll about its
/// axle) and drop with its spring; a hinged part's turn about its hinge; the rest stay as modelled.
fn wheel_pose(d: &Driving, piece: &ModelPiece) -> Transform {
    let l = &d.layout;
    if let Some((hi, h)) = l.hinges.iter().enumerate().find(|(_, h)| h.pieces.contains(&piece.index)) {
        let angle = d.hinge_angles.get(hi).map_or(0.0, |a| a.0);
        // an arm's angle is its own (it follows its wheel); the others turn the way that opens
        let turn = if h.kind == HingeKind::Arm { angle } else { angle * h.sign };
        let to = Transform::from_translation(h.pivot) * Transform::from_rotation(Quat::from_axis_angle(h.axis, turn)) * Transform::from_translation(-h.pivot);
        return to * piece.base;
    }
    let Some(wi) = l.wheels.iter().position(|w| w.pieces.contains(&piece.index)) else { return piece.base };
    let w = &l.wheels[wi];
    // the physics' wheel for this one (effective() lists them axle by axle)
    let Some(ei) = l.axles.iter().flatten().position(|x| *x == wi) else { return piece.base };
    let (ew, st) = (&d.eff.wheels[ei], &d.wheels[ei]);
    let steer = match ew.steers { Steers::Yes => d.steer, Steers::Opposite => -d.steer, Steers::No => 0.0 };
    // the spring: its wheel's middle drops from where it is modelled by how far it is out beyond its radius (model space)
    let scale = d.eff_size().max_element().max(1e-6);
    let drop = (st.out - ew.radius) / scale;
    let turn = Quat::from_axis_angle(l.up, steer) * Quat::from_axis_angle(l.right(), -st.roll);
    let to = Transform::from_translation(w.centre - l.up * drop) * Transform::from_rotation(turn) * Transform::from_translation(-w.centre);
    to * piece.base
}

/// Each lamp's look (the prototype's LOOK): its colour and how strongly it glows when lit.
fn look(l: Lamp) -> (Color, f32) {
    match l {
        Lamp::Head => (Color::srgb_u8(0xff, 0xf4, 0xd6), 2.2),
        Lamp::Tail => (Color::srgb_u8(0xff, 0x2a, 0x1a), 0.3),
        Lamp::Brake => (Color::srgb_u8(0xff, 0x2a, 0x1a), 2.6),
        Lamp::Reverse => (Color::WHITE, 2.0),
    }
}

/// How bright a glow of 1 is in Beverly's light units (the prototype's emissive intensity 1).
const GLOW: f32 = 1.5;

/// A lamp's piece while its vehicle is driven: the material it had, and the darkened one that glows in its place.
#[derive(Component)]
pub struct LampGlow { original: Handle<StandardMaterial>, glow: Handle<StandardMaterial>, lit: f32 }

/// How brightly a lamp piece glows now, and in which colour: the strongest of its roles that is on (the prototype's
/// `showSignals`). Tail lights double as brake lights on a model with none.
fn lamp_glow(d: &Driving, index: usize) -> Option<(Color, f32)> {
    let has = |k: Lamp| d.layout.lamps.iter().any(|(r, _)| *r == k);
    let mut best: Option<(Color, f32)> = None;
    for (role, pieces) in &d.layout.lamps {
        if !pieces.contains(&index) { continue; }
        let mut roles = vec![*role];
        if *role == Lamp::Tail && !has(Lamp::Brake) { roles.push(Lamp::Brake); }
        for r in roles {
            let on = match r { Lamp::Head | Lamp::Tail => d.powered(), Lamp::Brake => d.braking, Lamp::Reverse => d.reversing };
            let (c, strength) = look(r);
            let v = if on { strength } else { 0.0 };
            if best.is_none_or(|b| v > b.1) { best = Some((c, v)); }
        }
    }
    best
}

/// Each frame: a driven vehicle's lamp pieces glow with what they follow (lenses darkened while off); other pieces
/// get their own material back.
#[allow(clippy::type_complexity)]
pub fn lamps(mut commands: Commands, play: Res<Play>, cars: Query<&Driving>, mut pieces: Query<(Entity, &ModelPiece, &ChildOf, &mut MeshMaterial3d<StandardMaterial>, Option<&mut LampGlow>)>, roots: Query<&PartId>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let driving = cars.iter().find(|d| play.on && Some(d.part) == play.driving);
    for (e, piece, parent, mut mat, glow) in &mut pieces {
        let lamp = driving.filter(|d| roots.get(parent.parent()).is_ok_and(|id| id.0 == d.part)).and_then(|d| lamp_glow(d, piece.index));
        match (lamp, glow) {
            (Some((colour, v)), Some(mut g)) => {
                if g.lit != v {
                    g.lit = v;
                    if let Some(mut m) = mats.get_mut(&g.glow) { m.emissive = LinearRgba::from(colour) * v * GLOW; }
                }
            }
            (Some((colour, v)), None) => {
                let original = mat.0.clone();
                let mut m = mats.get(&original).cloned().unwrap_or_default();
                let b = m.base_color.to_linear();
                m.base_color = Color::LinearRgba(LinearRgba { red: b.red * 0.3, green: b.green * 0.3, blue: b.blue * 0.3, alpha: b.alpha });
                m.emissive = LinearRgba::from(colour) * v * GLOW;
                let glow = mats.add(m);
                mat.0 = glow.clone();
                commands.entity(e).insert(LampGlow { original, glow, lit: v });
            }
            (None, Some(g)) => {
                mat.0 = g.original.clone();
                commands.entity(e).remove::<LampGlow>();
            }
            (None, None) => {}
        }
    }
}

/// A headlight's beam, while its vehicle is driven.
#[derive(Component)]
pub struct Beam(u64);

/// The headlights' beams (the prototype's: a spot from each side's headlight, 45 m, aimed 12 m ahead and down), on
/// while the power is. Made when driving starts, gone when it stops.
pub fn beams(mut commands: Commands, play: Res<Play>, cars: Query<&Driving>, roots: Query<(Entity, &PartId), With<crate::models::ModelRoot>>, mut beams: Query<(Entity, &Beam, &mut SpotLight)>) {
    let driving = cars.iter().find(|d| play.on && Some(d.part) == play.driving);
    let mut have = false;
    for (e, b, mut spot) in &mut beams {
        match driving.filter(|d| d.part == b.0) {
            Some(d) => {
                have = true;
                let want = if d.powered() { BEAM } else { 0.0 };
                if spot.intensity != want { spot.intensity = want; }
            }
            None => commands.entity(e).despawn(),
        }
    }
    let Some(d) = driving.filter(|_| !have) else { return };
    let Some((root, _)) = roots.iter().find(|(_, id)| id.0 == d.part) else { return };
    let l = &d.layout;
    let h = (l.body.1 - l.body.0).dot(l.up).abs();
    for at in &l.beams {
        let target = *at + l.forward * 12.0 - l.up * h;
        commands.spawn((
            Beam(d.part),
            SpotLight { color: Color::srgb_u8(0xff, 0xf4, 0xd6), intensity: 0.0, range: 45.0, outer_angle: 0.42, inner_angle: 0.21, shadow_maps_enabled: false, ..default() },
            Transform::from_translation(*at).looking_at(target, l.up),
            ChildOf(root),
        ));
    }
}

/// A beam's brightness (lumens) while lit: the prototype's 2.2 in Beverly's light units.
const BEAM: f32 = 400_000.0;
