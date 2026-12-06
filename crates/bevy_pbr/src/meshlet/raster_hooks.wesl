//! Tessera: what a material's raster hooks run inside on virtual geometry (job 8). [`MESHLET_RASTER_STAGE`]
//! (`raster_hooks.rs`), appended to a shader that defines the hooks, calls these from its raster entry points.
//! Each hook bin's hardware raster pipeline draws its own clusters: their slots, sorted by bin
//! (`raster_bins.wesl`), from its indirect draw's first instance on.
import package::meshlet::bindings::{
    meshlets,
    meshlet_instance_uniforms,
    meshlet_raster_clusters,
    meshlet_hook_raster_clusters,
    meshlet_raster_vertex_normals,
    meshlet_raster_vertex_uvs,
    meshlet_raster_instance_raster,
    meshlet_visibility_buffer,
    view,
    get_meshlet_triangle_count,
    get_meshlet_vertex_id,
    get_meshlet_vertex_position,
};
import bevy_render::maths::{affine3_to_square, mat2x4_f32_to_mat3x3_unpack};
import bevy_render::utils::octahedral_decode_signed;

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
    @location(0) @interpolate(flat) packed_ids: u32,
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

    let instance = meshlet_instance_uniforms[instanced_offset.instance_id];
    let world_from_local = affine3_to_square(instance.world_from_local);
    out.world = (world_from_local * vec4(get_meshlet_vertex_position(&meshlet, vertex_id), 1.0)).xyz;
    let local_from_world_transpose = mat2x4_f32_to_mat3x3_unpack(
        instance.local_from_world_transpose_a,
        instance.local_from_world_transpose_b,
    );
    let packed_normal = meshlet_raster_vertex_normals[meshlet.start_vertex_attribute_id + vertex_id];
    out.normal = normalize(local_from_world_transpose * octahedral_decode_signed(unpack2x16snorm(packed_normal)));
    out.uv = meshlet_raster_vertex_uvs[meshlet.start_vertex_attribute_id + vertex_id];
    out.packed_ids = (cluster_id << 7u) | triangle_id;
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
