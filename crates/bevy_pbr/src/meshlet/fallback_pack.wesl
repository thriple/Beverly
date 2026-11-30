//! Tessera: a temporary bridge for the 32-bit fallback (job 7 part 2). The fallback's hardware raster writes ids and a
//! real depth buffer; this packs them into the 64-bit visibility buffer so the clear, resolve and material passes can
//! still read it until part 3 moves them onto the fallback's targets, when this pass goes.

@group(0) @binding(0) var fallback_ids: texture_2d<u32>;
@group(0) @binding(1) var fallback_depth: texture_depth_2d;
@group(0) @binding(2) var meshlet_visibility_buffer: texture_storage_2d<r64uint, atomic>;
var<immediate> view_size: vec2<u32>;

@compute
@workgroup_size(16, 16, 1)
fn fallback_pack(@builtin(global_invocation_id) global_id: vec3<u32>) {
    if any(global_id.xy >= view_size) { return; }
    let depth = textureLoad(fallback_depth, global_id.xy, 0);
    if depth <= 0.0 { return; }
    let ids = textureLoad(fallback_ids, global_id.xy, 0).r;
    textureAtomicMax(meshlet_visibility_buffer, global_id.xy, (u64(bitcast<u32>(depth)) << 32u) | u64(ids));
}
