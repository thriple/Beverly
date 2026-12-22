//! Tessera: what a material's raster hooks run inside on virtual geometry (job 8). [`MESHLET_RASTER_STAGE`]
//! (`raster_hooks.rs`), appended to a shader that defines the hooks, calls these from its raster entry points.
//! Each hook bin's hardware raster pipeline draws its own clusters: their slots, sorted by bin
//! (`raster_bins.wesl`), from its indirect draw's first instance on.
import package::meshlet::bindings::{
    Meshlet,
    meshlets,
    meshlet_instance_uniforms,
    meshlet_raster_clusters,
    meshlet_hook_raster_clusters,
    meshlet_hook_software_clusters,
    meshlet_hook_ranges,
    meshlet_raster_vertex_normals,
    meshlet_raster_vertex_uvs,
    meshlet_raster_instance_raster,
    meshlet_visibility_buffer,
    view,
    get_meshlet_vertex_count,
    get_meshlet_triangle_count,
    get_meshlet_vertex_id,
    get_meshlet_vertex_position,
};
import bevy_render::maths::{affine3_to_square, mat2x4_f32_to_mat3x3_unpack};
import bevy_render::utils::octahedral_decode_signed;
import package::render::view_transformations::ndc_to_uv;

// carried into the shader the stage is appended to
@if(MESHLET_RASTER_MESH)
enable wgpu_mesh_shader;

/// One vertex of this bin's clusters, before the vertex offset; `drawn` is false for another bin's cluster or a
/// triangle past the cluster's end.
struct HookVertex {
    world: vec3<f32>,
    normal: vec3<f32>,
    uv: vec2<f32>,
    packed_ids: u32,
    drawn: bool,
}

struct HookOutput {
    @builtin(position) position: vec4<f32>,
    @if(!MESHLET_RASTER_MESH)
    @location(0) @interpolate(flat) packed_ids: u32,
    @if(MESHLET_RASTER_MESH)
    @per_primitive @location(0) @interpolate(flat) packed_ids: u32,
    @location(1) world_position: vec3<f32>,
    @location(2) uv: vec2<f32>,
}

fn hook_vertex(instance_index: u32, vertex_index: u32) -> HookVertex {
    var out: HookVertex;
    out.drawn = false;
    // the draw's instances are this bin's clusters (its first instance is where they start)
    let cluster_id = meshlet_hook_raster_clusters[instance_index];
    let instanced_offset = meshlet_raster_clusters[cluster_id];
    if meshlet_raster_instance_raster[instanced_offset.instance_id].bin != constants::MESHLET_RASTER_BIN { return out; }
    var meshlet = meshlets[instanced_offset.offset];
    let triangle_id = vertex_index / 3u;
    if triangle_id >= get_meshlet_triangle_count(&meshlet) { return out; }
    let vertex_id = get_meshlet_vertex_id(meshlet.start_index_id + vertex_index);
    out = cluster_vertex(instanced_offset.instance_id, &meshlet, vertex_id);
    out.packed_ids = (cluster_id << 7u) | triangle_id;
    return out;
}

/// A cluster vertex in world space, with its normal and UV.
fn cluster_vertex(instance_id: u32, meshlet: ptr<function, Meshlet>, vertex_id: u32) -> HookVertex {
    var out: HookVertex;
    let instance = meshlet_instance_uniforms[instance_id];
    let world_from_local = affine3_to_square(instance.world_from_local);
    out.world = (world_from_local * vec4(get_meshlet_vertex_position(meshlet, vertex_id), 1.0)).xyz;
    let local_from_world_transpose = mat2x4_f32_to_mat3x3_unpack(
        instance.local_from_world_transpose_a,
        instance.local_from_world_transpose_b,
    );
    let packed_normal = meshlet_raster_vertex_normals[(*meshlet).start_vertex_attribute_id + vertex_id];
    out.normal = normalize(local_from_world_transpose * octahedral_decode_signed(unpack2x16snorm(packed_normal)));
    out.uv = meshlet_raster_vertex_uvs[(*meshlet).start_vertex_attribute_id + vertex_id];
    out.drawn = true;
    return out;
}

fn hook_output(v: HookVertex) -> HookOutput {
    var out: HookOutput;
    if !v.drawn {
        out.position = vec4(divide(0.0, 0.0)); // NaN: nothing drawn
        return out;
    }
    out.position = view.clip_from_world * vec4(v.world, 1.0);
    out.packed_ids = v.packed_ids;
    out.world_position = v.world;
    out.uv = v.uv;
    return out;
}

// ---- The mesh stage of a hook bin (job 10 part 3), in place of its vertex stage: one workgroup per cluster, as
// `visibility_buffer_mesh_raster.wesl`; the stage moves each vertex between the steps.

@if(MESHLET_RASTER_MESH)
struct HookMeshVertex {
    @builtin(position) position: vec4<f32>,
    @location(1) world_position: vec3<f32>,
    @location(2) uv: vec2<f32>,
}

@if(MESHLET_RASTER_MESH)
struct HookMeshPrimitive {
    @builtin(triangle_indices) indices: vec3<u32>,
    @per_primitive @location(0) @interpolate(flat) packed_ids: u32,
}

@if(MESHLET_RASTER_MESH)
struct HookMeshOutput {
    @builtin(vertices) vertices: array<HookMeshVertex, 256>,
    @builtin(primitives) primitives: array<HookMeshPrimitive, 128>,
    @builtin(vertex_count) vertex_count: u32,
    @builtin(primitive_count) primitive_count: u32,
}

/// The bin's cluster for a mesh workgroup (not found past its last: the grid's last row can run over), and how much of
/// it there is to draw.
@if(MESHLET_RASTER_MESH)
struct HookMeshCluster {
    cluster: HookSwCluster,
    vertex_count: u32,
    triangle_count: u32,
}

@if(MESHLET_RASTER_MESH)
fn hook_mesh_cluster(group: vec3<u32>) -> HookMeshCluster {
    // the hardware ranges come after the software ones (`BIN_SLOTS`, `raster_bins.wesl`)
    let range = meshlet_hook_ranges[256u + constants::MESHLET_RASTER_BIN];
    let index = group.y * constants::MESHLET_MESH_ROW + group.x;
    if index >= range.y { return HookMeshCluster(HookSwCluster(0u, false), 0u, 0u); }
    let slot = meshlet_hook_raster_clusters[range.x + index];
    var meshlet = meshlets[meshlet_raster_clusters[slot].offset];
    return HookMeshCluster(HookSwCluster(slot, true), get_meshlet_vertex_count(&meshlet), get_meshlet_triangle_count(&meshlet));
}

@if(MESHLET_RASTER_MESH)
fn hook_mesh_vertex(v: HookVertex) -> HookMeshVertex {
    return HookMeshVertex(view.clip_from_world * vec4(v.world, 1.0), v.world, v.uv);
}

@if(MESHLET_RASTER_MESH)
fn hook_mesh_primitive(cluster: HookSwCluster, triangle_id: u32) -> HookMeshPrimitive {
    let index_id = meshlets[meshlet_raster_clusters[cluster.slot].offset].start_index_id + triangle_id * 3u;
    return HookMeshPrimitive(
        vec3(get_meshlet_vertex_id(index_id), get_meshlet_vertex_id(index_id + 1u), get_meshlet_vertex_id(index_id + 2u)),
        (cluster.slot << 7u) | triangle_id,
    );
}

// ---- The software rasterizer of a hook bin (job 8 part 5): one workgroup per cluster, as Bevy's
// (`visibility_buffer_software_raster.wesl`), with the same fixed-point edge test and top-left rule, over each
// triangle's bounding box (its clusters are at most 64 pixels across); the stage runs the hooks between the steps.

const SUBPIXELS: f32 = 256.0;
const MAX_TRIANGLE_PIXELS: f32 = 120.0;

var<workgroup> hook_sw_screen: array<vec3<f32>, 256>; // viewport xy, NDC depth
var<workgroup> hook_sw_world: array<vec3<f32>, 256>;
var<workgroup> hook_sw_uv: array<vec2<f32>, 256>;

/// The cluster of this bin's `index`th software workgroup.
struct HookSwCluster {
    slot: u32,
    found: bool,
}

fn hook_sw_cluster(index: u32) -> HookSwCluster {
    let range = meshlet_hook_ranges[constants::MESHLET_RASTER_BIN];
    if index >= range.y { return HookSwCluster(0u, false); }
    return HookSwCluster(meshlet_hook_software_clusters[range.x + index], true);
}

/// The cluster's `vertex_id`th vertex (not drawn past its last).
fn hook_sw_vertex(cluster: HookSwCluster, vertex_id: u32) -> HookVertex {
    var out: HookVertex;
    out.drawn = false;
    let instanced_offset = meshlet_raster_clusters[cluster.slot];
    var meshlet = meshlets[instanced_offset.offset];
    if vertex_id >= get_meshlet_vertex_count(&meshlet) { return out; }
    return cluster_vertex(instanced_offset.instance_id, &meshlet, vertex_id);
}

/// Keeps a (moved) vertex for the triangles: where it lands on screen, and its world position and UV.
fn hook_sw_store_vertex(vertex_id: u32, v: HookVertex) {
    let clip = view.clip_from_world * vec4(v.world, 1.0);
    let ndc = clip.xyz / clip.w;
    hook_sw_screen[vertex_id] = vec3(ndc_to_uv(ndc.xy) * view.viewport.zw, ndc.z);
    hook_sw_world[vertex_id] = v.world;
    hook_sw_uv[vertex_id] = v.uv;
}

/// A triangle set up for the edge test (Bevy's vertex order: its third index first).
struct HookSwTriangle {
    drawn: bool,
    min: vec2<f32>,
    max: vec2<f32>,
    origin: vec2<f32>,
    p0: vec2<i32>,
    p1: vec2<i32>,
    p2: vec2<i32>,
    bias: vec3<i32>,
    area: i32,
    vertices: vec3<u32>,
    packed_ids: u32,
}

fn hook_sw_triangle(cluster: HookSwCluster, triangle_id: u32) -> HookSwTriangle {
    var t: HookSwTriangle;
    t.drawn = false;
    var meshlet = meshlets[meshlet_raster_clusters[cluster.slot].offset];
    if triangle_id >= get_meshlet_triangle_count(&meshlet) { return t; }
    let index_ids = meshlet.start_index_id + (triangle_id * 3u) + vec3(0u, 1u, 2u);
    t.vertices = vec3(
        get_meshlet_vertex_id(index_ids[2]),
        get_meshlet_vertex_id(index_ids[1]),
        get_meshlet_vertex_id(index_ids[0]),
    );
    let v0 = hook_sw_screen[t.vertices.x];
    let v1 = hook_sw_screen[t.vertices.y];
    let v2 = hook_sw_screen[t.vertices.z];
    t.origin = floor(min(v0.xy, min(v1.xy, v2.xy)));
    let extent = max(v0.xy, max(v1.xy, v2.xy)) - t.origin;
    if any(extent > vec2(MAX_TRIANGLE_PIXELS)) { return t; }
    t.p0 = vec2<i32>(round((v0.xy - t.origin) * SUBPIXELS));
    t.p1 = vec2<i32>(round((v1.xy - t.origin) * SUBPIXELS));
    t.p2 = vec2<i32>(round((v2.xy - t.origin) * SUBPIXELS));
    // backfaces, and triangles that snapping made degenerate
    t.area = edge_function_fixed(t.p0, t.p1, t.p2);
    if t.area <= 0 { return t; }
    let w_x = vec3(t.p1.y - t.p2.y, t.p2.y - t.p0.y, t.p0.y - t.p1.y);
    let w_y = vec3(t.p2.x - t.p1.x, t.p0.x - t.p2.x, t.p1.x - t.p0.x);
    let top_left = (w_x > vec3(0)) | ((w_x == vec3(0)) & (w_y > vec3(0)));
    t.bias = select(vec3(-1), vec3(0), top_left);
    t.min = max(t.origin, vec2(0.0));
    t.max = min(floor(t.origin + extent), view.viewport.zw - 1.0);
    t.packed_ids = (cluster.slot << 7u) | triangle_id;
    t.drawn = true;
    return t;
}

/// What the triangle covers at a pixel: whether it does, and there its depth, world position and UV.
struct HookSwPixel {
    inside: bool,
    depth: f32,
    world: vec3<f32>,
    uv: vec2<f32>,
}

fn hook_sw_pixel(t: ptr<function, HookSwTriangle>, pixel: vec2<f32>) -> HookSwPixel {
    var out: HookSwPixel;
    let centre = vec2<i32>((pixel - (*t).origin) * SUBPIXELS) + vec2(i32(SUBPIXELS) / 2);
    let w = vec3(
        edge_function_fixed((*t).p1, (*t).p2, centre),
        edge_function_fixed((*t).p2, (*t).p0, centre),
        edge_function_fixed((*t).p0, (*t).p1, centre),
    ) + (*t).bias;
    out.inside = all(w >= vec3(0));
    if !out.inside { return out; }
    let b = vec3<f32>(w - (*t).bias) / f32((*t).area);
    let v = (*t).vertices;
    out.depth = dot(vec3(hook_sw_screen[v.x].z, hook_sw_screen[v.y].z, hook_sw_screen[v.z].z), b);
    out.world = b.x * hook_sw_world[v.x] + b.y * hook_sw_world[v.y] + b.z * hook_sw_world[v.z];
    out.uv = b.x * hook_sw_uv[v.x] + b.y * hook_sw_uv[v.y] + b.z * hook_sw_uv[v.z];
    return out;
}

fn hook_sw_write(pixel: vec2<f32>, depth: f32, packed_ids: u32) {
    let depth_bits = bitcast<u32>(depth);
    @if(MESHLET_VISIBILITY_BUFFER_RASTER_PASS_OUTPUT)
    let visibility = (u64(depth_bits) << 32u) | u64(packed_ids);
    @else
    let visibility = depth_bits;
    textureAtomicMax(meshlet_visibility_buffer, vec2<u32>(pixel), visibility);
}

fn edge_function_fixed(a: vec2<i32>, b: vec2<i32>, c: vec2<i32>) -> i32 {
    return (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
}

fn divide(a: f32, b: f32) -> f32 {
    return a / b;
}

@if(!MESHLET_FALLBACK)
fn hook_write(in: HookOutput) {
    let depth = bitcast<u32>(in.position.z);
    @if(MESHLET_VISIBILITY_BUFFER_RASTER_PASS_OUTPUT)
    let visibility = (u64(depth) << 32u) | u64(in.packed_ids);
    @else
    let visibility = depth;
    textureAtomicMax(meshlet_visibility_buffer, vec2<u32>(in.position.xy), visibility);
}

@if(MESHLET_FALLBACK)
struct HookFallbackOutput {
    @location(0) packed_ids: u32,
    @location(1) depth: u32,
}

@if(MESHLET_FALLBACK)
fn hook_fallback_output(in: HookOutput) -> HookFallbackOutput {
    return HookFallbackOutput(in.packed_ids, bitcast<u32>(in.position.z));
}
