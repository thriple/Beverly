//! Roads (`curve::Road`): asphalt laid along a pen curve's line, as wide as the road says, with paint down its middle
//! (a centre line, dashed or solid) and a white line along each edge. The road is a ribbon a little above what it is
//! laid on: each of its sides drapes onto the ground under it (so it follows a camber or a bump across), and a stretch
//! in the air stays level across (a bridge). The paint is bands of the ribbon in another colour, so the whole road is
//! one mesh and one draw call, and the same triangles are its collider while playing: vehicles drive on it and the
//! walker walks on it.
//!
//! Orderliness (`docs/orderliness.md` C3): a road is step 6, derived and never stored. It owns only its own mesh and
//! collider, worked out from the curve's laid line (the pen's, which the curve and the parts under it decide) and the
//! road's settings; it changes nothing in the level, and nothing else reads it except the play's physics. It uses the
//! walker profile's climb (how far a side may drape up or down from the line) and no other shared number.
use crate::curve::{Curve, Markings, Road, Stretch, Vert};
use crate::level::{Level, Tag};
use crate::world::{Geometry, Ground};
use avian3d::prelude::{Collider, RigidBody};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::collections::HashMap;

/// How far the road sits above what it is laid on (m): enough that the ground never shows through.
pub const LIFT: f32 = 0.03;
/// How long each piece of the road is (m), along it.
const STEP: f32 = 0.5;
/// The paint: how wide a line is, how far an edge line is in from the edge, and a dash and the gap after it (m).
const LINE: f32 = 0.15;
const INSET: f32 = 0.3;
const DASH: f32 = 3.0;
const GAP: f32 = 3.0;
const PAINT: [f32; 3] = [0.92, 0.92, 0.88];

/// A road's triangles: where each corner is, its colour (linear) and the triangles (three corners each).
#[derive(Clone, Debug, Default)]
pub struct Built { pub pos: Vec<Vec3>, pub col: Vec<[f32; 4]>, pub idx: Vec<u32> }

/// The line walked in even steps: each place, its stretch, and how far along the road it is.
fn even(line: &[Vert]) -> Vec<(Vec3, Stretch, f32)> {
    let mut out: Vec<(Vec3, Stretch, f32)> = vec![];
    for v in line {
        let Some(&(last, _, s)) = out.last() else { out.push((v.at, v.stretch, 0.0)); continue };
        let len = last.distance(v.at);
        if len < crate::guard::SHORT { continue; }
        // pieces of about a step between the line's own points (which the line's corners stay on)
        let n = (len / STEP).ceil().max(1.0) as usize;
        for k in 1..=n {
            let t = k as f32 / n as f32;
            out.push((last.lerp(v.at, t), v.stretch, s + len * t));
        }
    }
    out
}

/// A road's triangles along a laid line. `ground` finds what a side drapes onto: given a place above it, the surface
/// below (None: nothing, and the side stays level with the line).
pub fn build(road: &Road, line: &[Vert], ground: impl Fn(Vec3) -> Option<Vec3>, climb: f32) -> Built {
    let pts = even(line);
    let mut b = Built::default();
    if pts.len() < 2 { return b; }
    let h = road.width.max(0.1) * 0.5;
    let looped = pts[0].0.distance(pts[pts.len() - 1].0) < crate::guard::SHORT && pts.len() > 3;
    // across each place: which way is sideways (level), and the heights of the left edge, the middle and the right edge
    let across: Vec<(Vec3, [f32; 3])> = (0..pts.len()).map(|i| {
        let (prev, next) = match (i, looped) {
            (0, true) => (pts[pts.len() - 2].0, pts[1].0),
            (_, true) if i == pts.len() - 1 => (pts[i - 1].0, pts[1].0),
            _ => (pts[i.saturating_sub(1)].0, pts[(i + 1).min(pts.len() - 1)].0),
        };
        let along = (next - prev).with_y(0.0).normalize_or(Vec3::X);
        let side = Vec3::new(-along.z, 0.0, along.x);
        let (at, stretch, _) = pts[i];
        let drape = |o: f32| -> f32 {
            if matches!(stretch, Stretch::Air) { return at.y; }
            ground(at + side * o + Vec3::Y * climb).map(|g| g.y).filter(|y| (y - at.y).abs() <= climb).unwrap_or(at.y)
        };
        (side, [drape(-h), at.y, drape(h)])
    }).collect();
    // the bands across, edge to edge: (from, to, painted?, dashed?)
    let lines = road.width >= 2.0 * (INSET + LINE) + LINE;
    let edge = road.edges && lines;
    let mid = road.markings != Markings::None && lines;
    let c = LINE * 0.5;
    let bands: [(f32, f32, bool, bool); 7] = [
        (-h, -h + INSET, false, false),
        (-h + INSET, -h + INSET + LINE, edge, false),
        (-h + INSET + LINE, -c, false, false),
        (-c, c, mid, road.markings == Markings::Dashed),
        (c, h - INSET - LINE, false, false),
        (h - INSET - LINE, h - INSET, edge, false),
        (h - INSET, h, false, false),
    ];
    let asphalt = Color::srgb(road.colour[0], road.colour[1], road.colour[2]).to_linear().to_f32_array();
    let paint = Color::srgb(PAINT[0], PAINT[1], PAINT[2]).to_linear().to_f32_array();
    let corner = |i: usize, o: f32| -> Vec3 {
        let (side, [l, m, r]) = across[i];
        // the height across: straight from the left edge to the middle, and from the middle to the right edge
        let y = if o < 0.0 { m + (l - m) * (o / -h) } else { m + (r - m) * (o / h) };
        (pts[i].0 + side * o).with_y(y + LIFT)
    };
    for i in 0..pts.len() - 1 {
        let s = (pts[i].2 + pts[i + 1].2) * 0.5;
        let on = s.rem_euclid(DASH + GAP) < DASH;
        for &(lo, hi, painted, dashed) in &bands {
            let colour = if painted && (!dashed || on) { paint } else { asphalt };
            let base = b.pos.len() as u32;
            b.pos.extend([corner(i, lo), corner(i, hi), corner(i + 1, hi), corner(i + 1, lo)]);
            b.col.extend([colour; 4]);
            // facing up whichever way the line runs
            let up = (b.pos[base as usize + 1] - b.pos[base as usize]).cross(b.pos[base as usize + 3] - b.pos[base as usize]).y > 0.0;
            if up { b.idx.extend([base, base + 1, base + 2, base, base + 2, base + 3]); } else { b.idx.extend([base, base + 2, base + 1, base, base + 3, base + 2]); }
        }
    }
    b
}

impl Built {
    /// Its mesh to draw (flat shaded: each piece's own normal).
    pub fn mesh(&self) -> Mesh {
        let mut normals = vec![Vec3::Y; self.pos.len()];
        for q in self.idx.chunks_exact(6) {
            let [a, b, c] = [q[0], q[1], q[2]].map(|k| self.pos[k as usize]);
            let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
            for k in [q[0], q[1], q[2], q[5]] { normals[k as usize] = n; }
        }
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos.iter().map(|p| p.to_array()).collect::<Vec<_>>())
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals.iter().map(|n| n.to_array()).collect::<Vec<_>>())
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col.clone())
            .with_inserted_indices(Indices::U32(self.idx.clone()))
    }

    /// Its collider: the same triangles, with the corners they share joined so nothing catches on a seam.
    pub fn collider(&self) -> Option<Collider> {
        let mut index: HashMap<[u32; 3], u32> = HashMap::new();
        let mut verts: Vec<Vec3> = vec![];
        let mut id = |v: Vec3| *index.entry(v.to_array().map(f32::to_bits)).or_insert_with(|| { verts.push(v); verts.len() as u32 - 1 });
        let faces: Vec<[u32; 3]> = self.idx.chunks_exact(3).map(|t| [id(self.pos[t[0] as usize]), id(self.pos[t[1] as usize]), id(self.pos[t[2] as usize])]).filter(|f| f[0] != f[1] && f[1] != f[2] && f[0] != f[2]).collect();
        (!faces.is_empty()).then(|| Collider::trimesh(verts, faces))
    }
}

/// What a road's side drapes onto: the walkable surface under a place (not scattered items, invisible colliders, parts
/// that move while playing or parts tagged Paths ignore), as a Ground line lies.
pub fn ground_under(g: &Ground, at: Vec3, up: f32) -> Option<Vec3> {
    let parts = g.parts;
    let h = g.raycast(Ray3d::new(at, Dir3::NEG_Y), None, |q| q.visible && q.scatter.is_none() && crate::editor::pen::still(q) && !q.tags.contains(&Tag::PathsIgnore))?;
    let walkable = h.normal.y >= up || h.part.and_then(|id| parts.iter().find(|q| q.id == id)).is_some_and(|q| q.tags.iter().any(|t| matches!(t, Tag::Ground | Tag::Water)));
    walkable.then_some(h.point)
}

/// One curve's road, from its laid line.
pub fn of(level: &Level, c: &Curve, line: &[Vert], g: &Ground) -> Option<Built> {
    let road = c.road.as_ref()?;
    let climb = level.profile().climb(level.precision());
    Some(build(road, line, |at| ground_under(g, at, c.path.up()), climb))
}

/// Every road of the level, laid afresh (the game, and the play's physics): (curve, road).
pub fn all(level: &Level, geo: &Geometry) -> Vec<(u64, Built)> {
    if level.curves.iter().all(|c| c.road.is_none()) { return vec![]; }
    let g = Ground::new(&level.parts, geo);
    let climb = level.profile().climb(level.precision());
    level.curves.iter().filter(|c| c.road.is_some()).filter_map(|c| {
        let line = c.laid(|p, from, s| crate::editor::pen::surface(&g, p, from, s, c.path.up(), climb));
        Some((c.id, of(level, c, &line, &g)?))
    }).collect()
}

/// A road being drawn: which curve's, and what it was made from.
#[derive(Component)]
pub struct RoadView { pub curve: u64, pub made: u64 }

/// The look every road shares: its colours are the mesh's own.
pub fn material(mats: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
    mats.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.92, double_sided: true, cull_mode: None, ..default() })
}

/// Its bodies while playing: one still body per road.
pub fn bodies(commands: &mut Commands, level: &Level, geo: &Geometry) -> Vec<Entity> {
    all(level, geo).into_iter().filter_map(|(_, b)| Some(commands.spawn((RigidBody::Static, b.collider()?, Transform::default())).id())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curve::PenPoint;

    fn straight(len: f32) -> Vec<Vert> {
        (0..=1).map(|k| Vert { at: Vec3::new(len * k as f32, 0.0, 0.0), stretch: Stretch::Ground, seg: 0, t: k as f32 }).collect()
    }

    #[test]
    fn a_road_is_as_wide_as_it_says_lies_just_above_the_ground_and_faces_up() {
        let road = Road { width: 8.0, ..Default::default() };
        let b = build(&road, &straight(20.0), |at| Some(at.with_y(0.0)), 0.5);
        let (lo, hi) = b.pos.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        assert!((hi.z - lo.z - 8.0).abs() < 1e-4 && (hi.x - lo.x - 20.0).abs() < 1e-4, "{lo} {hi}");
        assert!(b.pos.iter().all(|p| (p.y - LIFT).abs() < 1e-5));
        let m = b.mesh();
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(n)) = m.attribute(Mesh::ATTRIBUTE_NORMAL) else { panic!() };
        assert!(n.iter().all(|n| n[1] > 0.999), "every piece faces up");
        assert!(b.collider().is_some());
    }

    #[test]
    fn the_paint_is_dashed_down_the_middle_and_solid_along_the_edges() {
        let paint = Color::srgb(PAINT[0], PAINT[1], PAINT[2]).to_linear().to_f32_array();
        let painted = |road: &Road| -> Vec<f32> {
            let b = build(road, &straight(12.0), |_| None, 0.5);
            // the middle of each painted piece, across the road
            b.pos.chunks_exact(4).zip(b.col.chunks_exact(4)).filter(|(_, c)| c[0] == paint).map(|(q, _)| (q[0].z + q[1].z) * 0.5).collect()
        };
        let dashed = painted(&Road::default());
        let centre = dashed.iter().filter(|z| z.abs() < 0.01).count();
        let edges = dashed.iter().filter(|z| (z.abs() - (3.5 - INSET - LINE * 0.5)).abs() < 0.01).count();
        // 12 m in half-metre pieces: both edges all along, the middle 3 m on and 3 m off
        assert_eq!(edges, 2 * 24);
        assert_eq!(centre, 12);
        let solid = painted(&Road { markings: Markings::Centre, edges: false, ..Default::default() });
        assert_eq!(solid.len(), 24, "a solid centre line and no edge lines");
        assert!(painted(&Road { markings: Markings::None, edges: false, ..Default::default() }).is_empty());
        // a footpath's width has no room for lines
        assert!(painted(&Road { width: 1.0, ..Default::default() }).is_empty());
    }

    #[test]
    fn its_sides_drape_onto_the_ground_but_a_stretch_in_the_air_stays_level() {
        // ground that rises to the left (+z): 0.1 m per metre
        let slope = |at: Vec3| Some(at.with_y(at.z * 0.1));
        let b = build(&Road { width: 6.0, ..Default::default() }, &straight(10.0), slope, 0.5);
        let left = b.pos.iter().filter(|p| (p.z - 3.0).abs() < 1e-4).map(|p| p.y).fold(f32::MIN, f32::max);
        assert!((left - (0.3 + LIFT)).abs() < 1e-4, "{left}");
        // the ground far below the line (more than a climb) isn't draped onto
        let b = build(&Road { width: 6.0, ..Default::default() }, &straight(10.0), |at| Some(at.with_y(-5.0)), 0.5);
        assert!(b.pos.iter().all(|p| (p.y - LIFT).abs() < 1e-5));
        let air: Vec<Vert> = straight(10.0).into_iter().map(|v| Vert { stretch: Stretch::Air, ..v }).collect();
        let b = build(&Road { width: 6.0, ..Default::default() }, &air, slope, 0.5);
        assert!(b.pos.iter().all(|p| (p.y - LIFT).abs() < 1e-5), "a bridge is level across");
    }

    #[test]
    fn a_closed_loop_meets_itself_without_a_kink() {
        let mut level = Level::default();
        let sq = [(-10.0, -10.0), (10.0, -10.0), (10.0, 10.0), (-10.0, 10.0)];
        let id = level.add_curve(sq.iter().map(|(x, z)| PenPoint::corner(Vec3::new(*x, 0.0, *z))).collect(), true);
        level.curve_mut(id).unwrap().road = Some(Road::default());
        let roads = all(&level, &Geometry::default());
        assert_eq!(roads.len(), 1);
        let b = &roads[0].1;
        // the first and last pieces share their corners where the loop closes (each piece is 7 bands of 4 corners)
        let last = b.pos.len() - 28;
        assert!(b.pos[0].distance(b.pos[last + 3]) < 1e-3 && b.pos[1].distance(b.pos[last + 2]) < 1e-3, "{:?} {:?}", &b.pos[..2], &b.pos[last + 2..last + 4]);
        // and it lies on the endless ground
        assert!(b.pos.iter().all(|p| (p.y - LIFT).abs() < 1e-3));
        // a slab under it lifts it; a loose crate (it moves while playing) doesn't
        let slab = level.add(crate::level::Part::placed(crate::level::Shape::Box, None, "Slab".into(), [0.0, 0.1, -10.0], Quat::IDENTITY.to_array(), [4.0, 0.2, 12.0]));
        let top = |level: &Level| all(level, &Geometry::default())[0].1.pos.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        assert!((top(&level) - (0.2 + LIFT)).abs() < 1e-3);
        level.get_mut(slab).unwrap().loose = Some(Default::default());
        assert!((top(&level) - LIFT).abs() < 1e-3, "nothing laid on a loose part");
    }
}
