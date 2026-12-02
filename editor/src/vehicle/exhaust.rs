//! Exhaust smoke (user, 2026-12-02: "more realistic (and performant)" than the prototype's puffs). Each puff leaves
//! the pipe at the vehicle's own speed plus the gas's push, then the air slows it (so the smoke trails behind a moving
//! vehicle), it rises and spreads as it cools, thickens then fades, and it is darker and denser under throttle; while
//! an engine cranks it coughs a burst. An idle engine wisps gently. Electric vehicles have none.
//!
//! Performance: no textures and no entity per puff. All of a vehicle's puffs are one mesh (each a soft round disc
//! facing the camera: a fan of 8 triangles whose rim fades to clear), rebuilt each frame from at most [`MOST`] puffs
//! in a fixed ring: one draw call, a few thousand vertices at most.
use super::drive::{Driving, PowerState};
use super::{Fitting, Power};
use crate::play::{Play, PlayCamera};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

/// The most puffs one vehicle has in the air at once.
pub const MOST: usize = 240;
/// Segments round each puff's rim.
const RIM: usize = 8;

#[derive(Clone, Copy, Debug, Default)]
struct Puff { at: Vec3, vel: Vec3, age: f32, life: f32, size: f32, shade: f32, thick: f32, spin: f32 }

/// A vehicle's smoke: its puffs (a ring), the mesh they are drawn as, and what is left over of the next puff.
#[derive(Component)]
pub struct Smoke { part: u64, puffs: Vec<Puff>, next: usize, owed: f32, seed: u32 }

impl Smoke {
    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed % 10_000) as f32 / 10_000.0
    }
}

/// Where a vehicle's exhausts are in the world, and which way each puffs: pipes found by name, and Exhaust fittings.
fn pipes(d: &Driving, sockets: &[crate::level::Socket], at: Vec3, rot: Quat) -> Vec<(Vec3, Vec3)> {
    let size = d.eff_size();
    let mut out: Vec<(Vec3, Vec3)> = d.layout.exhausts.iter().map(|(p, dir)| (at + rot * (*p * size), rot * *dir)).collect();
    for s in sockets.iter().filter(|s| Fitting::of(&s.kind) == Some(Fitting::Exhaust)) {
        let turn = Quat::from_array(s.rot);
        out.push((at + rot * (Vec3::from(s.at) * size), rot * (turn * Vec3::Y)));
    }
    out
}

/// Each frame while driving: puffs are made, moved and drawn.
#[allow(clippy::too_many_arguments)]
pub fn smoke(mut commands: Commands, time: Res<Time>, play: Res<Play>, cars: Query<(&Driving, &Transform, &avian3d::prelude::LinearVelocity), Without<PlayCamera>>, cam: Query<&GlobalTransform, With<PlayCamera>>, mut smokes: Query<(Entity, &mut Smoke, &Mesh3d)>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let driving = cars.iter().find(|c| play.on && Some(c.0.part) == play.driving);
    // no vehicle driven: the smoke goes
    let Some((d, t, vel)) = driving else {
        for (e, _, _) in &smokes { commands.entity(e).despawn(); }
        return;
    };
    let dt = time.delta_secs().min(0.05);
    let Some(mut have) = smokes.iter_mut().find(|s| s.1.part == d.part) else {
        // made with (empty) positions, normals and colours, so the renderer can build its pipeline before any puff
        let mesh = meshes.add(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, Vec::<[f32; 3]>::new())
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, Vec::<[f32; 3]>::new())
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, Vec::<[f32; 4]>::new())
            .with_inserted_indices(Indices::U32(vec![])));
        let mat = mats.add(StandardMaterial { base_color: Color::WHITE, alpha_mode: AlphaMode::Blend, unlit: true, double_sided: true, cull_mode: None, ..default() });
        commands.spawn((Smoke { part: d.part, puffs: vec![], next: 0, owed: 0.0, seed: 0x9E37_79B9 ^ d.part as u32 }, Mesh3d(mesh), MeshMaterial3d(mat), Transform::default(), NoFrustumCulling, bevy::light::NotShadowCaster, bevy::light::NotShadowReceiver));
        return;
    };
    let smoke = &mut *have.1;
    // making: an engine that runs (or cranks), as much as the Exhaust setting says
    let sockets = d.sockets.clone();
    let engine = d.vehicle.power == Power::Engine;
    let rate = match d.power {
        PowerState::On if engine => 10.0 + d.drive * 60.0,
        PowerState::Starting if engine => 40.0,
        _ => 0.0,
    } * d.vehicle.exhaust;
    if rate > 0.0 {
        let outs = pipes(d, &sockets, t.translation, t.rotation);
        smoke.owed += rate * dt * outs.len() as f32;
        while smoke.owed >= 1.0 {
            smoke.owed -= 1.0;
            let (at, dir) = outs[(smoke.next) % outs.len().max(1)];
            let jitter = Vec3::new(smoke.rand() - 0.5, smoke.rand() - 0.5, smoke.rand() - 0.5);
            let push = 0.8 + d.drive * 2.6 + if d.power == PowerState::Starting { 1.5 } else { 0.0 };
            let puff = Puff {
                at: at + dir * 0.05,
                // the gas leaves at the vehicle's own speed plus its push out of the pipe
                vel: vel.0 + (dir + jitter * 0.35).normalize_or_zero() * push,
                age: 0.0,
                life: 1.4 + smoke.rand() * 1.2,
                size: 0.08 + smoke.rand() * 0.05,
                // darker and denser under throttle (rich), pale and thin at idle
                shade: 0.78 - d.drive * 0.32 + (smoke.rand() - 0.5) * 0.08,
                thick: (0.16 + d.drive * 0.3) * (0.8 + smoke.rand() * 0.4),
                spin: smoke.rand() * std::f32::consts::TAU,
            };
            let n = smoke.next % MOST;
            if smoke.puffs.len() < MOST { smoke.puffs.push(puff); } else { smoke.puffs[n] = puff; }
            smoke.next = smoke.next.wrapping_add(1);
        }
    }
    // moving: the air slows it toward still, it rises as it cools, wanders a little, and spreads
    let drag = (-3.2 * dt).exp();
    let mut wander = [0.0f32; 3];
    for p in smoke.puffs.iter_mut().filter(|p| p.age < p.life) {
        p.age += dt;
        p.vel = p.vel * drag + Vec3::Y * 0.45 * dt;
        p.at += p.vel * dt;
        wander[0] = (p.spin + p.age * 1.7).sin();
        wander[2] = (p.spin * 1.3 + p.age * 1.3).cos();
        p.at += Vec3::new(wander[0], 0.0, wander[2]) * 0.12 * dt;
    }
    // drawing: one mesh, each puff a disc facing the camera, solid in the middle and clear at its rim
    let Ok(cam) = cam.single() else { return };
    let (right, up) = (cam.right().as_vec3(), cam.up().as_vec3());
    let facing = cam.back().as_vec3();
    let alive: Vec<&Puff> = smoke.puffs.iter().filter(|p| p.age < p.life).collect();
    let mut pos: Vec<[f32; 3]> = Vec::with_capacity(alive.len() * (RIM + 1));
    let mut col: Vec<[f32; 4]> = Vec::with_capacity(alive.len() * (RIM + 1));
    let mut idx: Vec<u32> = Vec::with_capacity(alive.len() * RIM * 3);
    for p in alive {
        let k = p.age / p.life;
        let radius = p.size + 0.75 * (1.0 - (-p.age * 2.2).exp());
        let alpha = p.thick * (p.age * 12.0).min(1.0) * (1.0 - k).powf(1.6);
        let base = pos.len() as u32;
        pos.push(p.at.to_array());
        col.push([p.shade, p.shade, p.shade * 1.02, alpha]);
        for r in 0..RIM {
            let a = p.spin + std::f32::consts::TAU * r as f32 / RIM as f32;
            pos.push((p.at + (right * a.cos() + up * a.sin()) * radius).to_array());
            col.push([p.shade, p.shade, p.shade * 1.02, 0.0]);
            idx.extend([base, base + 1 + r as u32, base + 1 + ((r + 1) % RIM) as u32]);
        }
    }
    if let Some(mut m) = meshes.get_mut(&have.2.0) {
        let n = pos.len();
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
        m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![facing.to_array(); n]);
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
        m.insert_indices(Indices::U32(idx));
    }
}
