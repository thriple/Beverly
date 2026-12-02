//! The tools for sockets (`level/socket.rs`): add, change and remove a part's sockets, and snap a part onto another
//! part's socket by one of its own.
use super::*;
use crate::level::Socket;

/// A socket of a part as the tools describe it: in the world, with what is on it.
pub(super) fn describe_socket(ed: &Editor, p: &Part, s: &Socket) -> Value {
    let (at, turn) = p.socket_frame(s);
    let round = |v: Vec3| settings::nums(&v.to_array().map(|x| (x * 1e4).round() / 1e4 + 0.0));
    let on = ed.level.joined(p.id, &s.name).map(|(q, t)| json!({"id": q, "name": ed.level.get(q).map_or("", |q| q.name.as_str()), "socket": t}));
    json!({"name": s.name, "type": s.kind, "position": round(at), "out": round(turn * Vec3::Y), "on": on})
}

/// The socket named `key` in the arguments, on part `p`.
fn socket_name(p: &Part, args: &Value, key: &str) -> Result<String, String> {
    let n = args.get(key).and_then(Value::as_str).ok_or_else(|| format!("Give {key}: the socket's name"))?;
    p.socket(n).map(|s| s.name.clone()).ok_or_else(|| format!("{} has no socket {n} (it has: {})", p.name, p.sockets.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", ")))
}

/// A world position and facing for a socket on `p`, as the socket stores them (in the part's own frame).
fn local(p: &Part, at: Vec3, out: Vec3) -> (Vec3, Vec3) {
    let turn = Quat::from_array(p.rot).normalize();
    (turn.inverse() * (at - Vec3::from(p.pos)) / Vec3::from(p.size).max(Vec3::splat(crate::guard::SHORT)), turn.inverse() * out)
}

pub(super) fn sockets_tools(ed: &mut Editor, name: &str, args: &Value) -> Result<Value, String> {
    editable(ed)?;
    let id = part_ref(ed, args.get("part"))?;
    let p = ed.level.get(id).expect("found").clone();
    match name {
        "add_socket" => {
            let at = args.get("position").and_then(vec3_of).ok_or("Give position: [x, y, z] in the world, on the part")?;
            let out = args.get("out").and_then(vec3_of).unwrap_or(Vec3::Y);
            if out.length_squared() < crate::guard::ZERO { return Err("out has no length".into()); }
            let name = args.get("socket").and_then(Value::as_str).map_or_else(|| p.next_socket_name(), str::to_string);
            if p.socket(&name).is_some() { return Err(format!("{} already has a socket {name}", p.name)); }
            let (at, out) = local(&p, at, out);
            let s = Socket { kind: args.get("type").and_then(Value::as_str).unwrap_or("").to_string(), ..Socket::new(name.clone(), at, out) };
            ed.level.get_mut(id).expect("found").sockets.push(s);
            ed.commit();
            let p = ed.level.get(id).expect("found");
            Ok(json!({"added": describe_socket(ed, p, p.socket(&name).expect("added"))}))
        }
        "change_socket" => {
            let n = socket_name(&p, args, "socket")?;
            let mut s = p.socket(&n).expect("found").clone();
            if let Some(t) = args.get("type").and_then(Value::as_str) { s.kind = t.to_string(); }
            if let Some(r) = args.get("rename").and_then(Value::as_str) {
                if r != n && p.socket(r).is_some() { return Err(format!("{} already has a socket {r}", p.name)); }
                s.name = r.to_string();
            }
            let (at0, turn0) = p.socket_frame(&s);
            let at = args.get("position").and_then(vec3_of).unwrap_or(at0);
            let out = args.get("out").and_then(vec3_of).unwrap_or(turn0 * Vec3::Y);
            if out.length_squared() < crate::guard::ZERO { return Err("out has no length".into()); }
            let (la, lo) = local(&p, at, out);
            s.at = la.to_array();
            if args.get("out").is_some() { s.rot = Quat::from_rotation_arc(Vec3::Y, lo.normalize()).to_array(); }
            let name = s.name.clone();
            let m = ed.level.get_mut(id).expect("found");
            *m.sockets.iter_mut().find(|x| x.name == n).expect("found") = s;
            ed.commit();
            let p = ed.level.get(id).expect("found");
            Ok(json!({"socket": describe_socket(ed, p, p.socket(&name).expect("kept"))}))
        }
        "remove_socket" => {
            let n = socket_name(&p, args, "socket")?;
            ed.level.get_mut(id).expect("found").sockets.retain(|s| s.name != n);
            ed.commit();
            Ok(json!({"removed": n, "sockets": ed.level.get(id).expect("found").sockets.iter().map(|s| s.name.clone()).collect::<Vec<_>>()}))
        }
        "snap_socket" => {
            let n = socket_name(&p, args, "socket")?;
            let to = part_ref(ed, args.get("to"))?;
            let q = ed.level.get(to).expect("found").clone();
            let t = socket_name(&q, args, "to_socket")?;
            ed.level.snap(id, &n, to, &t)?;
            ed.commit();
            let p = ed.level.get(id).expect("found");
            Ok(json!({"snapped": summary(p), "socket": describe_socket(ed, p, p.socket(&n).expect("kept")), "attached_to": {"id": to, "name": q.name}}))
        }
        _ => Err(format!("No tool called {name}")),
    }
}
