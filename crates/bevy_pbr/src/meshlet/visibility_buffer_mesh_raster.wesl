//! Tessera: the mesh-shader path of the hardware rasterizer (job 10), used in place of
//! `visibility_buffer_hardware_raster.wesl` when `MeshletPlugin::mesh_shaders` is on and the card has them. One mesh
//! workgroup draws one large cluster: each of its vertices is transformed once (the vertex path transforms one per
//! triangle corner), and the same ids and depths go into the same visibility buffer.

import package::{
    meshlet::bindings::{
        meshlets,
        meshlet_instance_uniforms,
        meshlet_raster_clusters,
        meshlet_previous_raster_counts,
        meshlet_visibility_buffer,
        meshlet_raster_instance_raster,
        view,
        get_meshlet_vertex_count,
        get_meshlet_triangle_count,
        get_meshlet_vertex_id,
        get_meshlet_vertex_position,
    },
    render::mesh_functions::mesh_position_local_to_world,
};
import bevy_render::maths::affine3_to_square;

// WESL takes its imports before the directives
enable wgpu_mesh_shader;

var<immediate> meshlet_raster_cluster_rightmost_slot: u32;

/// The grid `mesh_raster_dispatch.wesl` sized: its width, height and depth, then the number of clusters to draw
@group(0) @binding(15) var<storage, read> meshlet_mesh_raster_args: array<u32, 4>;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
}

struct PrimitiveOutput {
    @builtin(triangle_indices) indices: vec3<u32>,
    @if(MESHLET_VISIBILITY_BUFFER_RASTER_PASS_OUTPUT)
    @per_primitive @location(0) @interpolate(flat) packed_ids: u32,
}

/// A meshlet has at most 256 vertices and 128 triangles
struct MeshOutput {
    @builtin(vertices) vertices: array<VertexOutput, 256>,
    @builtin(primitives) primitives: array<PrimitiveOutput, 128>,
    @builtin(vertex_count) vertex_count: u32,
    @builtin(primitive_count) primitive_count: u32,
}

var<workgroup> mesh_output: MeshOutput;

@mesh(mesh_output)
@workgroup_size(128)
fn mesh(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) thread: u32) {
    let cluster_in_draw = group.y * meshlet_mesh_raster_args[0] + group.x;
    // the grid is a rectangle, so its last row can run past the clusters
    if cluster_in_draw >= meshlet_mesh_raster_args[3] {
        if thread == 0u {
            mesh_output.vertex_count = 0u;
            mesh_output.primitive_count = 0u;
        }
        return;
    }
    let cluster_id = meshlet_raster_cluster_rightmost_slot - (meshlet_previous_raster_counts[1] + cluster_in_draw);
    let instanced_offset = meshlet_raster_clusters[cluster_id];
    var meshlet = meshlets[instanced_offset.offset];
    // clusters of instances with raster hooks are drawn by their bin's own pipeline
    let hooked = meshlet_raster_instance_raster[instanced_offset.instance_id].bin != 0u;
    let vertex_count = select(get_meshlet_vertex_count(&meshlet), 0u, hooked);
    let triangle_count = select(get_meshlet_triangle_count(&meshlet), 0u, hooked);
    if thread == 0u {
        mesh_output.vertex_count = vertex_count;
        mesh_output.primitive_count = triangle_count;
    }

    let world_from_local = affine3_to_square(meshlet_instance_uniforms[instanced_offset.instance_id].world_from_local);
    for (var vertex_id = thread; vertex_id < vertex_count; vertex_id += 128u) {
        let vertex_position = get_meshlet_vertex_position(&meshlet, vertex_id);
        let world_position = mesh_position_local_to_world(world_from_local, vec4(vertex_position, 1.0));
        mesh_output.vertices[vertex_id].position = view.clip_from_world * vec4(world_position.xyz, 1.0);
    }
    if thread < triangle_count {
        let index_id = meshlet.start_index_id + thread * 3u;
        mesh_output.primitives[thread].indices = vec3(
            get_meshlet_vertex_id(index_id),
            get_meshlet_vertex_id(index_id + 1u),
            get_meshlet_vertex_id(index_id + 2u),
        );
        @if(MESHLET_VISIBILITY_BUFFER_RASTER_PASS_OUTPUT)
        {
            mesh_output.primitives[thread].packed_ids = (cluster_id << 7u) | thread;
        }
    }
}

@if(MESHLET_VISIBILITY_BUFFER_RASTER_PASS_OUTPUT)
struct PrimitiveInput {
    @per_primitive @location(0) @interpolate(flat) packed_ids: u32,
}

@if(MESHLET_VISIBILITY_BUFFER_RASTER_PASS_OUTPUT && !MESHLET_FALLBACK)
@fragment
fn fragment(@builtin(position) position: vec4<f32>, primitive: PrimitiveInput) {
    let depth = bitcast<u32>(position.z);
    let visibility = (u64(depth) << 32u) | u64(primitive.packed_ids);
    textureAtomicMax(meshlet_visibility_buffer, vec2<u32>(position.xy), visibility);
}

// the 32-bit fallback's main view, as `visibility_buffer_hardware_raster.wesl`'s
@if(MESHLET_FALLBACK)
struct FallbackOutput {
    @location(0) packed_ids: u32,
    @location(1) depth: u32,
}

@if(MESHLET_FALLBACK)
@fragment
fn fragment_fallback(@builtin(position) position: vec4<f32>, primitive: PrimitiveInput) -> FallbackOutput {
    return FallbackOutput(primitive.packed_ids, bitcast<u32>(position.z));
}

@if(!MESHLET_VISIBILITY_BUFFER_RASTER_PASS_OUTPUT)
@fragment
fn fragment(@builtin(position) position: vec4<f32>) {
    let depth = bitcast<u32>(position.z);
    textureAtomicMax(meshlet_visibility_buffer, vec2<u32>(position.xy), depth);
}
