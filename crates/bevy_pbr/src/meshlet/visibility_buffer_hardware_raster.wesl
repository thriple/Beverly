//! Vertex/fragment shader for rasterizing large clusters into a visibility buffer.

import package::{
    meshlet::bindings::{
        meshlets,
        meshlet_instance_uniforms,
        meshlet_raster_clusters,
        meshlet_previous_raster_counts,
        meshlet_visibility_buffer,
        meshlet_raster_instance_raster,
        view,
        get_meshlet_triangle_count,
        get_meshlet_vertex_id,
        get_meshlet_vertex_position,
    },
    render::mesh_functions::mesh_position_local_to_world,
};
import bevy_render::maths::affine3_to_square;
var<immediate> meshlet_raster_cluster_rightmost_slot: u32;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @if(MESHLET_VISIBILITY_BUFFER_RASTER_PASS_OUTPUT)
    @location(0) @interpolate(flat) packed_ids: u32,
}

@vertex
fn vertex(@builtin(instance_index) instance_index: u32, @builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    let cluster_in_draw = meshlet_previous_raster_counts[1] + instance_index;
    let cluster_id = meshlet_raster_cluster_rightmost_slot - cluster_in_draw;
    let instanced_offset = meshlet_raster_clusters[cluster_id];
    // Tessera: clusters of instances with raster hooks are drawn by their bin's own pipeline
    if meshlet_raster_instance_raster[instanced_offset.instance_id].bin != 0u { return dummy_vertex(); }
    var meshlet = meshlets[instanced_offset.offset];

    let triangle_id = vertex_index / 3u;
    if triangle_id >= get_meshlet_triangle_count(&meshlet) { return dummy_vertex(); }
    let index_id = vertex_index;
    let vertex_id = get_meshlet_vertex_id(meshlet.start_index_id + index_id);

    let instance_uniform = meshlet_instance_uniforms[instanced_offset.instance_id];

    let vertex_position = get_meshlet_vertex_position(&meshlet, vertex_id);
    let world_from_local = affine3_to_square(instance_uniform.world_from_local);
    let world_position = mesh_position_local_to_world(world_from_local, vec4(vertex_position, 1.0));
    let clip_position = view.clip_from_world * vec4(world_position.xyz, 1.0);

    @if(MESHLET_VISIBILITY_BUFFER_RASTER_PASS_OUTPUT)
    return VertexOutput(
        clip_position,
        (cluster_id << 7u) | triangle_id,
    );
    @else
    return VertexOutput(
        clip_position,
    );
}

@if(!MESHLET_FALLBACK) // Tessera: the 32-bit fallback uses `fragment_fallback`
@fragment
fn fragment(vertex_output: VertexOutput) {
    let depth = bitcast<u32>(vertex_output.position.z);
    @if(MESHLET_VISIBILITY_BUFFER_RASTER_PASS_OUTPUT)
    let visibility = (u64(depth) << 32u) | u64(vertex_output.packed_ids);
    @else
    let visibility = depth;
    textureAtomicMax(meshlet_visibility_buffer, vec2<u32>(vertex_output.position.xy), visibility);
}

// Tessera: the 32-bit fallback's main view: the ids and the depth's bits go to R32Uint targets, kept by a real depth
// test (Greater, as reverse Z), so no 64-bit atomics are needed
@if(MESHLET_FALLBACK)
struct FallbackOutput {
    @location(0) packed_ids: u32,
    @location(1) depth: u32,
}

@if(MESHLET_FALLBACK)
@fragment
fn fragment_fallback(vertex_output: VertexOutput) -> FallbackOutput {
    return FallbackOutput(vertex_output.packed_ids, bitcast<u32>(vertex_output.position.z));
}

fn dummy_vertex() -> VertexOutput {
    @if(MESHLET_VISIBILITY_BUFFER_RASTER_PASS_OUTPUT)
    return VertexOutput(
        vec4(divide(0.0, 0.0)), // NaN vertex position
        0u,
    );
    @else
    return VertexOutput(
        vec4(divide(0.0, 0.0)),
    );
}

/// Naga doesn't allow divide by zero literals, but this lets us work around it
fn divide(a: f32, b: f32) -> f32 {
    return a / b;
}
