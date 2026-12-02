//! Sockets: named attachment frames on a part, drawn as small pins. A socket has a type that says what fits it, and
//! another part snaps onto it by one of its own sockets: the two meet face to face and the snapped part is attached
//! (`Part::parent`), so it goes where the socket goes. Wheels, lights and exhausts on a vehicle, cargo on a rack,
//! building pieces and seats all use them.
//!
//! Orderliness (`docs/orderliness.md`): sockets and snapping are the user's own edit (step 0 of C3). A snap writes
//! only the snapped part's position, turn and parent, never a size or a collider; attached parts then follow
//! (step 1), which keeps the sockets together. Two sockets are joined while they sit within the project's touching
//! distance ([`Precision::touching`]); that is worked out, never stored.
use super::*;
use bevy::math::Quat;

/// A named attachment frame on a part.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default, Reflect)]
pub struct Socket {
    pub name: String,
    /// What fits: another socket fits this one when the two say the same (in any case), or either says nothing.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
    /// Where it is, in the part's own frame as its shape or model is made (a box's top middle is (0, 0.5, 0)), so it
    /// stays on its face when the part is resized.
    pub at: [f32; 3],
    /// Its turn within the part: its up (+Y) points out of the part, the way the socket that snaps to it comes in.
    pub rot: [f32; 4],
}

impl Socket {
    /// A socket at `at` (in the part's frame) facing out along `out` (in the part's frame).
    pub fn new(name: String, at: Vec3, out: Vec3) -> Socket {
        let rot = Quat::from_rotation_arc(Vec3::Y, out.normalize_or(Vec3::Y));
        Socket { name, kind: String::new(), at: at.to_array(), rot: rot.to_array() }
    }
    pub fn fits(&self, o: &Socket) -> bool { self.kind.is_empty() || o.kind.is_empty() || self.kind.eq_ignore_ascii_case(&o.kind) }
}

impl Part {
    pub fn socket(&self, name: &str) -> Option<&Socket> { self.sockets.iter().find(|s| s.name == name) }
    /// A socket's place in the world: where it is and its turn (its up points out of the part).
    pub fn socket_frame(&self, s: &Socket) -> (Vec3, Quat) {
        let turn = Quat::from_array(self.rot).normalize();
        (Vec3::from(self.pos) + turn * (Vec3::from(self.size) * Vec3::from(s.at)), turn * Quat::from_array(s.rot).normalize())
    }
    /// A name for a new socket: "Socket 1", "Socket 2"... (the first not taken).
    pub fn next_socket_name(&self) -> String {
        (1..).map(|n| format!("Socket {n}")).find(|n| self.socket(n).is_none()).expect("one is free")
    }
}

impl Level {
    /// The socket of another part that part `id`'s socket `name` is joined to: one that fits and sits within the
    /// project's touching distance.
    pub fn joined(&self, id: u64, name: &str) -> Option<(u64, String)> {
        let p = self.get(id)?;
        let s = p.socket(name)?;
        let at = p.socket_frame(s).0;
        let touching = self.precision().touching();
        self.parts.iter().filter(|q| q.id != id).find_map(|q| {
            q.sockets.iter().find(|t| t.fits(s) && q.socket_frame(t).0.distance(at) <= touching).map(|t| (q.id, t.name.clone()))
        })
    }

    /// Where part `id` goes so that its socket `name` meets part `to`'s socket `to_socket`, face to face: its new
    /// position and turn. Refused (with why) when they don't fit, the socket is taken by another part, or `to` is
    /// attached to `id` (it would carry itself).
    pub fn snap_frame(&self, id: u64, name: &str, to: u64, to_socket: &str) -> Result<(Vec3, Quat), String> {
        let p = self.get(id).ok_or("No such part")?;
        let q = self.get(to).ok_or("No part to snap to")?;
        let s = p.socket(name).ok_or_else(|| format!("{} has no socket {name}", p.name))?;
        let t = q.socket(to_socket).ok_or_else(|| format!("{} has no socket {to_socket}", q.name))?;
        if id == to || self.descendants(id).contains(&to) { return Err(format!("{} is attached to {}: it can't carry it", q.name, p.name)); }
        if !s.fits(t) { return Err(format!("{name} ({}) doesn't fit {to_socket} ({})", s.kind, t.kind)); }
        if let Some((other, _)) = self.joined(to, to_socket).filter(|(o, _)| *o != id) {
            return Err(format!("{to_socket} is taken by {}", self.get(other).map_or("another part", |o| o.name.as_str())));
        }
        // its socket faces the other way: up against up
        let (tp, tr) = q.socket_frame(t);
        let meet = tr * Quat::from_rotation_x(std::f32::consts::PI);
        let turn = (meet * Quat::from_array(s.rot).normalize().inverse()).normalize();
        Ok((tp - turn * (Vec3::from(p.size) * Vec3::from(s.at)), turn))
    }

    /// Snap part `id` by its socket `name` onto part `to`'s socket `to_socket` and attach it there: only its position,
    /// turn and parent change.
    pub fn snap(&mut self, id: u64, name: &str, to: u64, to_socket: &str) -> Result<(), String> {
        let (pos, turn) = self.snap_frame(id, name, to, to_socket)?;
        let p = self.get_mut(id).expect("checked");
        p.pos = pos.to_array();
        p.rot = turn.to_array();
        self.set_parent(id, Some(to))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level() -> (Level, u64, u64) {
        let mut l = Level::default();
        let mut body = Part::placed(Shape::Box, None, "Body".into(), [0.0, 1.0, 0.0], Quat::from_rotation_y(0.7).to_array(), [4.0, 1.0, 2.0]);
        // a wheel socket on the right side, pointing out along +x
        body.sockets = vec![Socket { kind: "wheel".into(), ..Socket::new("Wheel FR".into(), Vec3::new(0.3, -0.2, 0.5), Vec3::Z) }];
        let mut wheel = Part::placed(Shape::Cylinder, None, "Wheel".into(), [10.0, 0.5, 3.0], Quat::IDENTITY.to_array(), [1.0, 0.4, 1.0]);
        wheel.sockets = vec![Socket { kind: "Wheel".into(), ..Socket::new("Hub".into(), Vec3::new(0.0, 0.5, 0.0), Vec3::Y) }];
        let (b, w) = (l.add(body), l.add(wheel));
        (l, b, w)
    }

    #[test]
    fn a_snapped_part_meets_the_socket_face_to_face_and_only_its_place_and_parent_change() {
        let (mut l, b, w) = level();
        let before = l.clone();
        l.snap(w, "Hub", b, "Wheel FR").unwrap();
        let (body, wheel) = (l.get(b).unwrap(), l.get(w).unwrap());
        let (a, ar) = body.socket_frame(body.socket("Wheel FR").unwrap());
        let (h, hr) = wheel.socket_frame(wheel.socket("Hub").unwrap());
        assert!(a.distance(h) < 1e-4, "{a} {h}");
        assert!((ar * Vec3::Y).dot(hr * Vec3::Y) < -0.9999, "face to face");
        assert_eq!(l.joined(w, "Hub"), Some((b, "Wheel FR".into())));
        assert_eq!(l.joined(b, "Wheel FR"), Some((w, "Hub".into())));
        assert_eq!(wheel.parent, Some(b));
        // nothing else changed: not its size, collision or anything of the body (orderliness: snapping never changes
        // a size or a collider)
        let mut w0 = before.get(w).unwrap().clone();
        (w0.pos, w0.rot, w0.parent) = (wheel.pos, wheel.rot, wheel.parent);
        assert_eq!(&w0, wheel);
        assert_eq!(before.get(b), l.get(b));
    }

    #[test]
    fn the_body_moving_keeps_them_joined_and_a_resized_body_keeps_its_socket_on_its_face() {
        let (mut l, b, w) = level();
        l.snap(w, "Hub", b, "Wheel FR").unwrap();
        let before = l.clone();
        // the follow step carries the wheel with the body: it never undoes the snap
        l.get_mut(b).unwrap().pos = [5.0, 2.0, -3.0];
        l.get_mut(b).unwrap().rot = Quat::from_rotation_z(0.4).to_array();
        l.follow(&before);
        assert_eq!(l.joined(w, "Hub"), Some((b, "Wheel FR".into())));
        // a socket keeps its place on the face: half the depth out, however deep the box
        let mut body = l.get(b).unwrap().clone();
        body.rot = Quat::IDENTITY.to_array();
        body.size = [4.0, 1.0, 6.0];
        assert!((body.socket_frame(body.socket("Wheel FR").unwrap()).0.z - (-3.0 + 3.0)).abs() < 1e-4);
    }

    #[test]
    fn a_snap_is_refused_when_the_types_differ_the_socket_is_taken_or_it_would_carry_itself() {
        let (mut l, b, w) = level();
        let mut other = l.get(w).unwrap().clone();
        other.name = "Spare".into();
        let s = l.add(other);
        l.snap(w, "Hub", b, "Wheel FR").unwrap();
        assert!(l.snap(s, "Hub", b, "Wheel FR").unwrap_err().contains("taken by Wheel"));
        // the body onto its own wheel: it would carry itself
        l.get_mut(b).unwrap().sockets.push(Socket::new("Top".into(), Vec3::Y * 0.5, Vec3::Y));
        assert!(l.snap(b, "Top", w, "Hub").unwrap_err().contains("can't carry"));
        // a crate socket doesn't take a wheel
        l.get_mut(s).unwrap().sockets[0].kind = "crate".into();
        l.get_mut(b).unwrap().sockets.push(Socket { kind: "wheel".into(), ..Socket::new("Wheel FL".into(), Vec3::new(0.3, -0.2, -0.5), Vec3::NEG_Z) });
        assert!(l.snap(s, "Hub", b, "Wheel FL").unwrap_err().contains("doesn't fit"));
        // no type fits anything
        l.get_mut(s).unwrap().sockets[0].kind.clear();
        assert!(l.snap(s, "Hub", b, "Wheel FL").is_ok());
    }

    #[test]
    fn sockets_are_part_of_what_copies_share_and_are_kept_in_the_file() {
        let (l, b, _) = level();
        let body = l.get(b).unwrap();
        let mut copy = body.clone();
        assert!(copy.same_contents(body));
        copy.sockets[0].kind = "crate".into();
        assert!(!copy.same_contents(body), "a socket is inside the box: copies share it");
        let text = ron::to_string(&l.to_file()).unwrap();
        let back: Level = ron::from_str(&text).unwrap();
        assert_eq!(back.get(b).unwrap().sockets, body.sockets);
    }
}
