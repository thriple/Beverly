//! Tessera: sorts the raster pass's clusters by raster bin (job 8 parts 4 and 5), so each bin's raster pipelines draw
//! only its own clusters. `cull_clusters` counted each bin's hardware and software clusters; `bin_offsets` turns the
//! counts into each bin's place in `hook_clusters` (and `hook_software_clusters`) and its indirect draw (and dispatch),
//! and `bin_scatter` writes each cluster's slot (its index in `meshlet_raster_clusters`) there.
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
@group(0) @binding(9) var<storage, read> software_args: DispatchArgs;
@group(0) @binding(10) var<storage, read> software_cluster_count: u32;
@group(0) @binding(11) var<storage, read_write> bin_software_dispatch: array<DispatchArgs>;
@group(0) @binding(12) var<storage, read_write> bin_ranges: array<vec2<u32>>;
@group(0) @binding(13) var<storage, read_write> hook_software_clusters: array<u32>;

/// Where the software counts and cursors start, and the hardware ranges (`MAX_RASTER_BINS` + 1, `raster_hooks.rs`).
const BIN_SLOTS: u32 = 256u;
/// A bin's software dispatch is two-dimensional past this many clusters.
const DISPATCH_ROW: u32 = 32768u;

/// This pass's software cluster count: Bevy's dispatch, unless `remap_1d_to_2d_dispatch.wesl` made it 2D.
fn software_count() -> u32 {
    if software_args.y > 1u { return software_cluster_count; }
    return software_args.x;
}

struct Constants {
    rightmost_slot: u32,
    bins: u32,
    /// With mesh shaders, the most mesh workgroups in a row of a draw's grid; otherwise 0
    mesh_row: u32,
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
        if constants.mesh_row > 0u {
            // a mesh draw reads the first three as its grid: a workgroup per cluster (as `mesh_raster_dispatch.wesl`)
            bin_args[bin] = DrawArgs(min(count, constants.mesh_row), (count + constants.mesh_row - 1u) / constants.mesh_row, 1u, offset);
        }
        bin_ranges[BIN_SLOTS + bin] = vec2(offset, count);
        offset += count;
        bin_counts[bin] = 0u;
        atomicStore(&bin_cursors[bin], 0u);
    }
    var software_offset = 0u;
    for (var bin = 1u; bin <= constants.bins; bin++) {
        let count = bin_counts[BIN_SLOTS + bin];
        bin_ranges[bin] = vec2(software_offset, count);
        bin_software_dispatch[bin] = DispatchArgs(min(count, DISPATCH_ROW), (count + DISPATCH_ROW - 1u) / DISPATCH_ROW, 1u);
        software_offset += count;
        bin_counts[BIN_SLOTS + bin] = 0u;
        atomicStore(&bin_cursors[BIN_SLOTS + bin], 0u);
    }
    let most = max(hardware_args.instance_count, software_count());
    scatter_dispatch = DispatchArgs((most + 63u) / 64u, 1u, 1u);
}

@compute
@workgroup_size(64, 1, 1)
fn bin_scatter(@builtin(global_invocation_id) global_id: vec3<u32>) {
    // the hardware clusters, from the right
    if global_id.x < hardware_args.instance_count {
        let slot = constants.rightmost_slot - (previous_counts[1] + global_id.x);
        let bin = instance_raster[raster_clusters[slot].instance_id].bin;
        if bin != 0u && bin <= constants.bins {
            let index = bin_args[bin].first_instance + atomicAdd(&bin_cursors[bin], 1u);
            hook_clusters[index] = slot;
        }
    }
    // the software ones, from the left
    if global_id.x < software_count() {
        let slot = previous_counts[0] + global_id.x;
        let bin = instance_raster[raster_clusters[slot].instance_id].bin;
        if bin != 0u && bin <= constants.bins {
            let index = bin_ranges[bin].x + atomicAdd(&bin_cursors[BIN_SLOTS + bin], 1u);
            hook_software_clusters[index] = slot;
        }
    }
}
