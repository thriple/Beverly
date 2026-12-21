//! Tessera: sizes the mesh-shader raster's grid (`visibility_buffer_mesh_raster.wesl`) from the number of large
//! clusters culling gave the hardware rasterizer: one workgroup per cluster, as wide as the card allows and as many
//! rows as that takes, with the cluster count last so the rows' overhang can be skipped.

struct DrawIndirectArgs {
    vertex_count: u32,
    instance_count: u32,
    first_vertex: u32,
    first_instance: u32,
}

@group(0) @binding(0) var<storage, read> meshlet_hardware_raster_indirect_args: DrawIndirectArgs;
@group(0) @binding(1) var<storage, read_write> meshlet_mesh_raster_args: array<u32, 4>;
var<immediate> max_mesh_workgroups_per_dimension: u32;

@compute
@workgroup_size(1, 1, 1)
fn mesh_raster_dispatch() {
    let count = meshlet_hardware_raster_indirect_args.instance_count;
    let width = min(count, max_mesh_workgroups_per_dimension);
    meshlet_mesh_raster_args[0] = width;
    meshlet_mesh_raster_args[1] = select(0u, (count + width - 1u) / max(width, 1u), width > 0u);
    meshlet_mesh_raster_args[2] = 1u;
    meshlet_mesh_raster_args[3] = count;
}
