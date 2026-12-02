//! A selected vehicle in the view (`vehicle/`): what was found in its model, drawn over it: each wheel's circle with
//! its axle, the axles across, an arrow for its front and a ball for its centre of mass. The prototype's Adjust;
//! the overhaul's selection shows the same.
use super::view::View;
use super::Editor;
use crate::vehicle::Layout;
use crate::world::part_affine;
use bevy::prelude::*;

/// The selected part's vehicle layout, if it is a vehicle whose model has loaded.
pub fn selected(ed: &Editor) -> Option<(crate::level::Part, Layout)> {
    let p = ed.selected.and_then(|id| ed.level.get(id))?;
    let v = p.vehicle.as_ref()?;
    let pieces = ed.geo.pieces.get(p.model.as_deref()?)?;
    Some((p.clone(), Layout::find(pieces, v.turn_around)))
}

pub fn draw(ed: &Editor, view: &View, g: &mut Gizmos<super::edit::WidgetGizmos>) {
    if ed.placing.is_some() || ed.testing.is_some() { return; }
    let Some((p, l)) = selected(ed) else { return };
    let a = part_affine(&p);
    let turn = Quat::from_array(p.rot).normalize();
    let (lime, violet) = (Color::srgba(0.66, 0.9, 0.25, 0.95), Color::srgba(0.66, 0.5, 1.0, 0.95));
    for w in &l.wheels {
        let c = a.transform_point3(w.centre);
        let r = w.radius * Vec3::from(p.size).max_element();
        let axle = turn * l.right();
        g.circle(Isometry3d::new(c, Quat::from_rotation_arc(Vec3::Z, axle)), r, lime).resolution(32);
        g.line(c - axle * w.width * 0.6, c + axle * w.width * 0.6, lime);
    }
    for axle in &l.axles {
        if axle.len() < 2 { continue; }
        let ends: Vec<Vec3> = axle.iter().map(|i| a.transform_point3(l.wheels[*i].centre)).collect();
        g.line(ends[0], ends[ends.len() - 1], lime);
    }
    // its front, from the middle of its body
    let mid = a.transform_point3((l.body.0 + l.body.1) * 0.5);
    let len = (a.transform_vector3(l.body.1 - l.body.0)).length() * 0.35;
    g.arrow(mid, mid + turn * l.forward * len, violet);
    let com = a.transform_point3(l.centre_of_mass(p.vehicle.as_ref().expect("a vehicle")));
    let r = (view.pos.distance(com) * 0.012).max(0.03);
    g.sphere(Isometry3d::from_translation(com), r, violet);
}
