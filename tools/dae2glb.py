#!/usr/bin/env python3
# Usage: python3 tools/dae2glb.py IN.dae OUT.glb [NAME]   (needs: pip install pycollada pygltflib numpy)
"""DAE (SketchUp Collada) to GLB, keeping the node tree, node names and material names. Metres, Y up."""
import sys, collada, numpy as np, pygltflib as G
src, out = sys.argv[1], sys.argv[2]
d = collada.Collada(src, ignore=[collada.common.DaeUnsupportedError, collada.common.DaeBrokenRefError])
gl = G.GLTF2(asset=G.Asset(generator="dae2glb"), scenes=[G.Scene(nodes=[0])], scene=0)
blob = bytearray()
mat_index = {}

def material(m):
    if m is None: return None
    if m.id in mat_index: return mat_index[m.id]
    e = m.effect
    c = e.diffuse if isinstance(e.diffuse, tuple) else (0.8, 0.8, 0.8, 1.0)
    alpha = c[3] if len(c) > 3 else 1.0
    gl.materials.append(G.Material(name=m.name, doubleSided=True, alphaMode="BLEND" if alpha < 0.99 else "OPAQUE",
        pbrMetallicRoughness=G.PbrMetallicRoughness(baseColorFactor=[float(c[0]), float(c[1]), float(c[2]), float(alpha)], metallicFactor=0.0, roughnessFactor=0.8)))
    mat_index[m.id] = len(gl.materials) - 1
    return mat_index[m.id]

def accessor(arr, kind, target):
    global blob
    arr = np.ascontiguousarray(arr)
    while len(blob) % 4: blob.append(0)
    off = len(blob); blob += arr.tobytes()
    gl.bufferViews.append(G.BufferView(buffer=0, byteOffset=off, byteLength=arr.nbytes, target=target))
    a = G.Accessor(bufferView=len(gl.bufferViews) - 1, componentType=G.FLOAT if arr.dtype == np.float32 else G.UNSIGNED_INT, count=len(arr), type=kind)
    if kind == "VEC3": a.min = arr.min(axis=0).tolist(); a.max = arr.max(axis=0).tolist()
    gl.accessors.append(a)
    return len(gl.accessors) - 1

# SketchUp's default colour for the back of a face: a face exported with both sides comes as two stacked
# triangles, the back one in this colour
BACK = (0.6431373, 0.6980392, 0.7333333)

def is_back(m):
    c = m.effect.diffuse if m is not None and isinstance(m.effect.diffuse, tuple) else None
    return c is not None and all(abs(a - b) < 0.01 for a, b in zip(c[:3], BACK))

def triangles(gnode):
    """A geometry node's triangle sets: (material, positions, normals), in its own space."""
    binds = {mn.symbol: mn.target for mn in gnode.materials}
    for p in gnode.geometry.primitives:
        if isinstance(p, collada.polylist.Polylist) or isinstance(p, collada.polygons.Polygons): p = p.triangleset()
        if not isinstance(p, collada.triangleset.TriangleSet) or len(p) == 0: continue
        pos = p.vertex[p.vertex_index].reshape(-1, 3).astype(np.float32)
        nrm = p.normal[p.normal_index].reshape(-1, 3).astype(np.float32) if p.normal is not None and p.normal_index is not None else None
        yield binds.get(p.material), pos, nrm

# every geometry node's triangles, with its place in the world, gathered first so stacked copies can be found
pending = []   # (glTF node index to hang the mesh on, geometry node, [(material, pos, nrm, keep mask)])
def keys(pos, world):
    w = (np.c_[pos, np.ones(len(pos))] @ world.T)[:, :3].reshape(-1, 3, 3)
    return [tuple(sorted(map(tuple, np.round(t, 4)))) for t in w]

def mesh_from(gname, sets):
    prims = []
    for mat, pos, nrm, keep in sets:
        keep3 = np.repeat(keep, 3)
        pos, nrm = pos[keep3], (nrm[keep3] if nrm is not None else None)
        if len(pos) == 0: continue
        attrs = G.Attributes(POSITION=accessor(pos, "VEC3", G.ARRAY_BUFFER))
        # each triangle's own facing, from its winding
        tri = pos.reshape(-1, 3, 3)
        face = np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0])
        face /= np.maximum(np.linalg.norm(face, axis=1, keepdims=True), 1e-12)
        face = np.repeat(face, 3, axis=0).astype(np.float32)
        if nrm is not None:
            # SketchUp's reversed faces keep normals pointing the other way from their winding, so one side lights
            # white and the other black: turn every normal to the side its triangle faces (smoothing is kept)
            nrm = nrm.copy()
            nrm[np.einsum('ij,ij->i', nrm, face) < 0] *= -1
        else:
            nrm = face
        attrs.NORMAL = accessor(nrm, "VEC3", G.ARRAY_BUFFER)
        prims.append(G.Primitive(attributes=attrs, material=material(mat)))
    if not prims: return None
    gl.meshes.append(G.Mesh(name=gname, primitives=prims))
    return len(gl.meshes) - 1

def node(n, world, name=None):
    """A glTF node for a Collada node (its children and geometry under it); its index."""
    i = len(gl.nodes)
    gl.nodes.append(G.Node(name=name or n.name or n.id))
    m = np.asarray(n.matrix, dtype=float)
    if not np.allclose(m, np.eye(4)): gl.nodes[i].matrix = m.T.flatten().tolist()
    w = world @ m
    kids = []
    for c in n.children:
        if isinstance(c, collada.scene.Node): kids.append(node(c, w))
        elif isinstance(c, collada.scene.NodeNode): kids.append(node(c.node, w, c.node.name or c.node.id))
        elif isinstance(c, collada.scene.GeometryNode):
            gl.nodes.append(G.Node(name=c.geometry.name or c.geometry.id)); kids.append(len(gl.nodes) - 1)
            pending.append((len(gl.nodes) - 1, c.geometry.name or c.geometry.id, [(mat, pos, nrm, keys(pos, w)) for mat, pos, nrm in triangles(c)]))
    if kids: gl.nodes[i].children = kids
    return i

# the root: inches (or whatever the file says) to metres, Z up to Y up
unit = d.assetInfo.unitmeter or 1.0
root = G.Node(name=sys.argv[3] if len(sys.argv) > 3 else "model", children=[])
gl.nodes.append(root)
z_up = d.assetInfo.upaxis == "Z_UP"
conv = np.diag([unit, unit, unit, 1.0])
if z_up: conv = conv @ np.array([[1, 0, 0, 0], [0, 0, 1, 0], [0, -1, 0, 0], [0, 0, 0, 1]], dtype=float)
root.matrix = conv.T.flatten().tolist()
for n in d.scene.nodes:
    if "camera" in (n.name or n.id or "").lower(): continue
    root.children.append(node(n, np.eye(4)))
# stacked copies (both sides of one face): keep one, the front (not SketchUp's back colour) when there is a choice
best = {}
for gi, (_, _, sets) in enumerate(pending):
    for si, (mat, _, _, ks) in enumerate(sets):
        for ti, k in enumerate(ks):
            have = best.get(k)
            if have is None or (is_back(pending[have[0]][2][have[1]][0]) and not is_back(mat)): best[k] = (gi, si, ti)
dropped = 0
for gi, (index, gname, sets) in enumerate(pending):
    kept = []
    for si, (mat, pos, nrm, ks) in enumerate(sets):
        keep = np.array([best[k] == (gi, si, ti) for ti, k in enumerate(ks)], dtype=bool)
        dropped += int((~keep).sum())
        kept.append((mat, pos, nrm, keep))
    k = mesh_from(gname, kept)
    if k is not None: gl.nodes[index].mesh = k
gl.buffers = [G.Buffer(byteLength=len(blob))]
gl.set_binary_blob(bytes(blob))
gl.save_binary(out)
print("nodes", len(gl.nodes), "meshes", len(gl.meshes), "materials", [m.name for m in gl.materials], "stacked copies dropped", dropped, "bytes", len(blob))
