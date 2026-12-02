//! The selected part's sockets in the view (`level/socket.rs`): its pins; a socket put where the part is clicked
//! (Add a socket in its panel); and a pin dragged onto another part's pin that fits, which snaps the part there and
//! attaches it. A drag is a question: dropped on no pin, the part goes back to where it was and the island says why.
use super::theme::{self, Tone};
use super::view::View;
use super::Editor;
use crate::level::{Part, Socket};
use bevy::prelude::*;

/// A pin being dragged: which socket, the part as it was, and the pin it would snap onto.
#[derive(Clone, Debug)]
pub struct SocketDrag {
    socket: String,
    orig: Part,
    target: Option<(u64, String)>,
}

/// How near (pixels) the pointer must come to a pin to take it, and to a pin to drop onto it.
const GRAB: f32 = 10.0;
const DROP: f32 = 24.0;

fn selected(ed: &Editor) -> Option<Part> { ed.selected.and_then(|id| ed.level.get(id)).cloned() }

/// The sockets of other parts that `p`'s socket `s` could snap onto now: they fit, aren't taken by another part, and
/// aren't on a part attached to `p` (it would carry itself). (part, socket, where)
fn targets(ed: &Editor, p: &Part, s: &Socket) -> Vec<(u64, String, (Vec3, Quat))> {
    let below = ed.level.descendants(p.id);
    ed.level.parts.iter().filter(|q| q.id != p.id && !below.contains(&q.id)).flat_map(|q| {
        q.sockets.iter().filter(|t| t.fits(s) && ed.level.joined(q.id, &t.name).is_none_or(|(o, _)| o == p.id)).map(|t| (q.id, t.name.clone(), q.socket_frame(t))).collect::<Vec<_>>()
    }).collect()
}

/// Adding a socket, dragging a pin, or a pin under the pointer: true when the sockets have the pointer.
#[allow(clippy::too_many_arguments)]
pub fn handles(ed: &mut Editor, view: &View, cam: &Camera, gtf: &GlobalTransform, ray: Option<Ray3d>, pointer: Option<Vec2>, pressed: bool, just_pressed: bool, cancel: bool) -> bool {
    ed.socket_hot = None;
    let label = |ed: &mut Editor, text: String| if let Some(ptr) = pointer { ed.label = Some((ptr + vec2(18.0, 14.0), text, theme::highlight())); };
    // ---- Add a socket: the next click on the part puts one there, facing out of the surface clicked
    if ed.socket_adding {
        let Some(p) = selected(ed) else { ed.socket_adding = false; return false };
        if cancel {
            ed.socket_adding = false;
            ed.island.show("✕", "No socket added", "", Tone::Plain);
            return true;
        }
        let hit = ray.and_then(|r| ed.hit(r)).filter(|h| h.part == Some(p.id));
        label(ed, if hit.is_some() { "Click to put a socket here".into() } else { format!("Click on {} to put a socket there · Esc: none", p.name) });
        if just_pressed {
            ed.socket_adding = false;
            let preset = ed.socket_preset.take();
            let Some(h) = hit else { return true };
            let turn = Quat::from_array(p.rot).normalize();
            let at = turn.inverse() * (h.point - Vec3::from(p.pos)) / Vec3::from(p.size).max(Vec3::splat(crate::guard::SHORT));
            // a vehicle fitting is named for what it is, and an interior light faces down
            let name = match preset { Some(f) => (1..).map(|n| format!("{} {n}", f.label())).find(|n| p.socket(n).is_none()).expect("one is free"), None => p.next_socket_name() };
            let out = if preset == Some(crate::vehicle::Fitting::InteriorLight) { Vec3::NEG_Y } else { turn.inverse() * h.normal };
            let socket = Socket { kind: preset.map_or(String::new(), |f| f.label().to_string()), ..Socket::new(name.clone(), at, out) };
            if let Some(m) = ed.level.get_mut(p.id) { m.sockets.push(socket); }
            let sub = if preset.is_some() { "Drag its pin to slide it over the vehicle" } else { "Give it a type in the panel; drag its pin onto another pin to snap" };
            ed.island.show("⊕", format!("Added: {name}"), sub, Tone::Accent);
        }
        return true;
    }
    // ---- a pin being dragged: the part snaps onto the pin under the pointer, or waits where it was
    if let Some(mut d) = ed.socket_drag.clone() {
        let Some(p) = ed.level.get(d.orig.id).cloned() else { ed.socket_drag = None; return false };
        if !pressed && p.vehicle.is_some() && p.socket(&d.socket).is_some_and(|s| crate::vehicle::Fitting::of(&s.kind).is_some()) {
            ed.socket_drag = None;
            ed.island.show("⊕", format!("Moved: {}", d.socket), "", Tone::Plain);
            return true;
        }
        if !pressed {
            ed.socket_drag = None;
            let back = |ed: &mut Editor| if let Some(m) = ed.level.get_mut(d.orig.id) { (m.pos, m.rot) = (d.orig.pos, d.orig.rot); };
            match d.target {
                Some((to, t)) => match ed.level.snap(p.id, &d.socket, to, &t) {
                    Ok(()) => { let q = ed.level.get(to).map_or(String::new(), |q| q.name.clone()); ed.island.show("⊕", format!("Snapped onto {q}"), format!("{} on {t} · attached to {q}", d.socket), Tone::Accent); }
                    Err(e) => { back(ed); ed.island.show("!", "Couldn't snap it", e, Tone::Danger); }
                },
                None => { back(ed); ed.island.show("↩", "Not snapped", "Drop the pin on one that fits (the same type, or no type)", Tone::Plain); }
            }
            return true;
        }
        let Some(s) = p.socket(&d.socket).cloned() else { ed.socket_drag = None; return true };
        // a vehicle's fitting slides over the vehicle (where the pointer meets it, facing out of the surface) rather than snapping
        if let Some(f) = crate::vehicle::Fitting::of(&s.kind).filter(|_| p.vehicle.is_some()) {
            if let Some(h) = ray.and_then(|r| crate::world::raycast(std::slice::from_ref(&p), &ed.geo, r, None, |_| true)) {
                let turn = Quat::from_array(p.rot).normalize();
                let at = turn.inverse() * (h.point - Vec3::from(p.pos)) / Vec3::from(p.size).max(Vec3::splat(crate::guard::SHORT));
                let out = if f == crate::vehicle::Fitting::InteriorLight { Vec3::NEG_Y } else { turn.inverse() * h.normal };
                let moved = Socket::new(s.name.clone(), at, out);
                if let Some(m) = ed.level.get_mut(p.id).and_then(|m| m.sockets.iter_mut().find(|x| x.name == s.name)) { (m.at, m.rot) = (moved.at, moved.rot); }
            }
            d.target = None;
            label(ed, format!("{}: over the vehicle", s.name));
            ed.socket_drag = Some(d);
            return true;
        }
        let near = pointer.and_then(|ptr| targets(ed, &d.orig, &s).into_iter().filter_map(|(q, t, f)| Some((view.to_screen(cam, gtf, knob(view, f))?.distance(ptr), q, t))).filter(|(px, _, _)| *px < DROP).min_by(|a, b| a.0.total_cmp(&b.0)));
        d.target = near.map(|(_, q, t)| (q, t));
        let frame = d.target.as_ref().and_then(|(q, t)| ed.level.snap_frame(p.id, &d.socket, *q, t).ok()).unwrap_or((Vec3::from(d.orig.pos), Quat::from_array(d.orig.rot)));
        if let Some(m) = ed.level.get_mut(p.id) { (m.pos, m.rot) = (frame.0.to_array(), frame.1.to_array()); }
        let text = match &d.target { Some((q, t)) => format!("Snap onto {} · {t}", ed.level.get(*q).map_or("", |q| q.name.as_str())), None => format!("{}: onto a pin that fits", d.socket) };
        label(ed, text);
        ed.socket_drag = Some(d);
        return true;
    }
    // ---- a pin of the selected part under the pointer
    let (Some(p), Some(ptr)) = (selected(ed), pointer) else { return false };
    let hot = p.sockets.iter().filter_map(|s| Some((view.to_screen(cam, gtf, knob(view, p.socket_frame(s)))?.distance(ptr), s.name.clone()))).filter(|(px, _)| *px < GRAB).min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, name)) = hot else { return false };
    label(ed, format!("{name}: drag onto a pin to snap {} there", p.name));
    if just_pressed { ed.socket_drag = Some(SocketDrag { socket: name.clone(), orig: p, target: None }); }
    ed.socket_hot = Some(name);
    true
}

/// How big a pin is drawn at this distance (its dot's radius), and where its dot is: out along the socket's up, so
/// it shows (and is taken) clear of the part.
fn pin_size(view: &View, at: Vec3, big: bool) -> f32 { (view.pos.distance(at) * if big { 0.016 } else { 0.011 }).max(0.005) }
fn knob(view: &View, (at, turn): (Vec3, Quat)) -> Vec3 { at + turn * Vec3::Y * pin_size(view, at, false) * 3.5 }

/// A pin: a ring on the surface and a stalk out along the socket's up with a dot at its end, facing the viewer.
fn pin(g: &mut Gizmos<super::edit::WidgetGizmos>, view: &View, (at, turn): (Vec3, Quat), colour: Color, big: bool) {
    let r = pin_size(view, at, big);
    let up = turn * Vec3::Y;
    let tip = knob(view, (at, turn));
    g.circle(Isometry3d::new(at, Quat::from_rotation_arc(Vec3::Z, up)), r * 1.4, colour).resolution(20);
    g.line(at, tip, colour);
    g.circle(Isometry3d::new(tip, Quat::from_rotation_arc(Vec3::Z, -view.forward())), r, colour).resolution(16);
}

/// The selected part's pins (joined ones in green), and while one is dragged the pins it could snap onto.
pub fn draw(ed: &Editor, view: &View, g: &mut Gizmos<super::edit::WidgetGizmos>) {
    if ed.placing.is_some() || ed.testing.is_some() { return; }
    let Some(p) = selected(ed) else { return };
    let (free, joined, hot) = (Color::srgba(0.96, 0.86, 0.29, 0.9), Color::srgba(0.35, 0.85, 0.5, 0.95), Color::WHITE);
    let lit = ed.socket_drag.as_ref().map(|d| d.socket.clone()).or_else(|| ed.socket_hot.clone());
    for s in &p.sockets {
        let on = lit.as_deref() == Some(s.name.as_str());
        let colour = if on { hot } else if ed.level.joined(p.id, &s.name).is_some() { joined } else { free };
        pin(g, view, p.socket_frame(s), colour, on);
    }
    if let Some(d) = &ed.socket_drag {
        let Some(s) = d.orig.socket(&d.socket) else { return };
        for (q, t, _) in targets(ed, &d.orig, s) {
            let Some(qp) = ed.level.get(q) else { continue };
            let Some(ts) = qp.socket(&t) else { continue };
            let on = d.target.as_ref() == Some(&(q, t.clone()));
            pin(g, view, qp.socket_frame(ts), if on { hot } else { Color::srgba(0.96, 0.86, 0.29, 0.5) }, on);
        }
    }
}
