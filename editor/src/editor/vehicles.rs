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
    let big = ed.com_hot || ed.com_drag;
    let r = (view.pos.distance(com) * if big { 0.018 } else { 0.012 }).max(0.03);
    g.sphere(Isometry3d::from_translation(com), r, if big { Color::WHITE } else { violet });
}

/// The centre of mass under the pointer, or being dragged (the prototype's Adjust): it moves in the plane facing the
/// view, and the Weight settings follow (kept within their ranges). True when it has the pointer.
#[allow(clippy::too_many_arguments)]
pub fn handles(ed: &mut Editor, view: &View, cam: &Camera, gtf: &GlobalTransform, ray: Option<Ray3d>, pointer: Option<Vec2>, pressed: bool, just_pressed: bool) -> bool {
    ed.com_hot = false;
    let Some((p, l)) = selected(ed) else { ed.com_drag = false; return false };
    let v = p.vehicle.clone().expect("a vehicle");
    let a = part_affine(&p);
    let com = a.transform_point3(l.centre_of_mass(&v));
    if ed.com_drag {
        if !pressed { ed.com_drag = false; return true; }
        let Some(r) = ray else { return true };
        let Some(t) = r.intersect_plane(com, InfinitePlane3d::new(view.forward())) else { return true };
        let local = a.inverse().transform_point3(r.get_point(t));
        // offsets from where the weight starts (all three at zero)
        let start = l.centre_of_mass(&crate::vehicle::Vehicle { weight_height: 0.0, weight_back: 0.0, weight_side: 0.0, ..v.clone() });
        let d = local - start;
        if let Some(m) = ed.level.get_mut(p.id).and_then(|m| m.vehicle.as_mut()) {
            m.weight_height = d.dot(l.up).clamp(-1.5, 1.5);
            m.weight_back = (-d.dot(l.forward)).clamp(-3.0, 3.0);
            m.weight_side = d.dot(l.right()).clamp(-1.5, 1.5);
            let t = format!("Weight · height {:.2} · back {:.2} · side {:.2} m", m.weight_height, m.weight_back, m.weight_side);
            if let Some(ptr) = pointer { ed.label = Some((ptr + vec2(18.0, 14.0), t, super::theme::highlight())); }
        }
        return true;
    }
    let (Some(ptr), Some(s)) = (pointer, view.to_screen(cam, gtf, com)) else { return false };
    if s.distance(ptr) > 12.0 { return false; }
    ed.com_hot = true;
    ed.label = Some((ptr + vec2(18.0, 14.0), "Centre of mass: drag to move the weight".into(), super::theme::highlight()));
    if just_pressed { ed.com_drag = true; }
    true
}
