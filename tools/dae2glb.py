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

def mesh(gnode):
    prims = []
    binds = {mn.symbol: mn.target for mn in gnode.materials}
    for p in gnode.geometry.primitives:
        if isinstance(p, collada.polylist.Polylist) or isinstance(p, collada.polygons.Polygons): p = p.triangleset()
        if not isinstance(p, collada.triangleset.TriangleSet) or len(p) == 0: continue
        pos = p.vertex[p.vertex_index].reshape(-1, 3).astype(np.float32)
        attrs = G.Attributes(POSITION=accessor(pos, "VEC3", G.ARRAY_BUFFER))
        # each triangle's own facing, from its winding
        tri = pos.reshape(-1, 3, 3)
        face = np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0])
        face /= np.maximum(np.linalg.norm(face, axis=1, keepdims=True), 1e-12)
        face = np.repeat(face, 3, axis=0).astype(np.float32)
        if p.normal is not None and p.normal_index is not None:
            nrm = p.normal[p.normal_index].reshape(-1, 3).astype(np.float32)
            # SketchUp's reversed faces keep normals pointing the other way from their winding, so one side lights
            # white and the other black: turn every normal to the side its triangle faces (smoothing is kept)
            flip = np.einsum('ij,ij->i', nrm, face) < 0
            nrm[flip] *= -1
        else:
            nrm = face
        attrs.NORMAL = accessor(nrm, "VEC3", G.ARRAY_BUFFER)
        prims.append(G.Primitive(attributes=attrs, material=material(binds.get(p.material))))
    if not prims: return None
    gl.meshes.append(G.Mesh(name=gnode.geometry.name or gnode.geometry.id, primitives=prims))
    return len(gl.meshes) - 1

def node(n, name=None):
    """A glTF node for a Collada node (its children and geometry under it); its index."""
    i = len(gl.nodes)
    gl.nodes.append(G.Node(name=name or n.name or n.id))
    m = np.asarray(n.matrix, dtype=float)
    if not np.allclose(m, np.eye(4)): gl.nodes[i].matrix = m.T.flatten().tolist()
    kids = []
    for c in n.children:
        if isinstance(c, collada.scene.Node): kids.append(node(c))
        elif isinstance(c, collada.scene.NodeNode): kids.append(node(c.node, c.node.name or c.node.id))
        elif isinstance(c, collada.scene.GeometryNode):
            k = mesh(c)
            if k is not None:
                gl.nodes.append(G.Node(name=c.geometry.name or c.geometry.id, mesh=k)); kids.append(len(gl.nodes) - 1)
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
    root.children.append(node(n))
gl.buffers = [G.Buffer(byteLength=len(blob))]
gl.set_binary_blob(bytes(blob))
gl.save_binary(out)
print("nodes", len(gl.nodes), "meshes", len(gl.meshes), "materials", [m.name for m in gl.materials], "bytes", len(blob))
