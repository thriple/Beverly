//! Tessera: sorts the hardware raster pass's clusters by raster bin (job 8 part 4), so each bin's raster pipeline draws
//! only its own clusters. `cull_clusters` counted each bin's; `bin_offsets` turns the counts into each bin's place in
//! `hook_clusters` and its indirect draw, and `bin_scatter` writes each cluster's slot (its index in
//! `meshlet_raster_clusters`) there.
import package::meshlet::bindings::{InstancedOffset, MeshletInstanceRaster};

struct DrawArgs {
    vertex_count: u32,
    instance_count: u32,
    first_vertex: u32,
    first_instance: u32,
}

struct DispatchArgs {
    x: u32,
    y: u32,
    z: u32,
}

@group(0) @binding(0) var<storage, read> hardware_args: DrawArgs;
@group(0) @binding(1) var<storage, read> previous_counts: array<u32>;
@group(0) @binding(2) var<storage, read> raster_clusters: array<InstancedOffset>;
@group(0) @binding(3) var<storage, read> instance_raster: array<MeshletInstanceRaster>;
@group(0) @binding(4) var<storage, read_write> bin_counts: array<u32>;
@group(0) @binding(5) var<storage, read_write> bin_cursors: array<atomic<u32>>;
@group(0) @binding(6) var<storage, read_write> bin_args: array<DrawArgs>;
@group(0) @binding(7) var<storage, read_write> scatter_dispatch: DispatchArgs;
@group(0) @binding(8) var<storage, read_write> hook_clusters: array<u32>;

struct Constants {
    rightmost_slot: u32,
    bins: u32,
}
var<immediate> constants: Constants;

@compute
@workgroup_size(1, 1, 1)
fn bin_offsets() {
    var offset = 0u;
    for (var bin = 1u; bin <= constants.bins; bin++) {
        let count = bin_counts[bin];
        // 128 triangles' worth of vertices per cluster, as Bevy's hardware raster draw
        bin_args[bin] = DrawArgs(128u * 3u, count, 0u, offset);
        offset += count;
        bin_counts[bin] = 0u;
        atomicStore(&bin_cursors[bin], 0u);
    }
    scatter_dispatch = DispatchArgs((hardware_args.instance_count + 63u) / 64u, 1u, 1u);
}

@compute
@workgroup_size(64, 1, 1)
fn bin_scatter(@builtin(global_invocation_id) global_id: vec3<u32>) {
    if global_id.x >= hardware_args.instance_count { return; }
    let slot = constants.rightmost_slot - (previous_counts[1] + global_id.x);
    let bin = instance_raster[raster_clusters[slot].instance_id].bin;
    if bin == 0u || bin > constants.bins { return; }
    let index = bin_args[bin].first_instance + atomicAdd(&bin_cursors[bin], 1u);
    hook_clusters[index] = slot;
}
