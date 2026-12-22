//! Tessera: raster hooks (programmable raster) for virtual geometry: a material can move its vertices and cut its
//! edges out on meshlet meshes, as it can on ordinary ones (job 8).
//!
//! A material returns [`MeshletRasterHooks`] from [`crate::Material::meshlet_raster_hooks`]. Its instances then go
//! into a raster bin of their own (one per material asset with hooks), their culling bounds grow by the hooks' reach,
//! and their clusters are drawn by the hardware rasterizer.
//!
//! Each bin gets its own hardware raster pipeline, built from the hooks shader with [`MESHLET_RASTER_STAGE`] appended,
//! with the material's bind group at group 1; it draws the view's hardware clusters and keeps only its bin's (job 8
//! part 2: the main view, the 32-bit fallback and shadow views). A material whose hooks move vertices also gets its
//! own main-pass material pipeline that shades the moved surface (part 3; not the prepasses yet). The software
//! rasterizer doesn't run hooks (part 4).
use super::{
    instance_manager::InstanceManager, resource_manager::ResourceManager, MeshletFallback, MeshletMeshShaders,
};
use crate::{Material, PreparedMaterial};
use bevy_asset::{load_embedded_asset, AssetId, AssetServer, Assets, Handle, UntypedAssetId};
use bevy_ecs::system::{Local, Res, ResMut};
use bevy_ecs::{change_detection::DetectChanges, resource::Resource};
use bevy_material::descriptor::{MeshPipelineDescriptor, MeshState};
use bevy_platform::collections::HashMap;
use bevy_render::{
    erased_render_asset::ErasedRenderAssets,
    material_bind_groups::MaterialBindGroupAllocators,
    render_resource::{
        BindGroup, CachedComputePipelineId, CachedRenderPipelineId, ColorTargetState, ColorWrites,
        CompareFunction, ComputePipelineDescriptor,
        DepthBiasState, DepthStencilState, FragmentState, PipelineCache, RenderPipelineDescriptor,
        ShaderType, StencilState, TextureFormat, VertexState,
    },
    renderer::RenderDevice,
    Extract,
};
use bevy_shader::{Shader, ShaderDefVal};
use bevy_utils::default;
use core::any::TypeId;

/// Import statements to put at the top of a shader that defines the hooks, before its own (WESL wants imports
/// first). The material-pass part of [`MESHLET_RASTER_STAGE`] uses these modules; they are written as imports, not
/// only as paths in the stage, because Bevy finds the shader libraries a shader needs (and their constants, such
/// as `MAX_CASCADES_PER_LIGHT`) from its import statements. Only the meshlet material pass for a material whose hooks
/// move vertices (`MESHLET_RASTER_HOOKS_MATERIAL`) loads them.
pub const MESHLET_RASTER_IMPORTS: &str = "// ---- Tessera: what the meshlet material pass needs ----
@if(MESHLET_RASTER_HOOKS_MATERIAL)
import bevy_pbr::meshlet::visibility_buffer_resolve;
@if(MESHLET_RASTER_HOOKS_MATERIAL)
import bevy_pbr::render::{forward_io, pbr_fragment, pbr_functions, pbr_types};
@if(MESHLET_RASTER_HOOKS_MATERIAL && PREPASS_PIPELINE)
import bevy_pbr::{prepass::io as meshlet_prepass_io, deferred::functions as meshlet_deferred_functions};
";

/// The raster stage for virtual geometry, to append to a shader that defines the hooks (as main's `shaders` feature
/// appends its vertex and depth-pass stages). Its entry points are only compiled under `MESHLET_RASTER_HOOKS`, which
/// only the meshlet hook raster pipelines set, so the shader's other pipelines don't see them.
pub const MESHLET_RASTER_STAGE: &str = "
// ---- Tessera: the raster stage on virtual geometry ----
@if(MESHLET_RASTER_HOOKS && !MESHLET_RASTER_MESH)
@vertex
fn meshlet_raster_vertex(@builtin(instance_index) instance_index: u32, @builtin(vertex_index) vertex_index: u32) -> bevy_pbr::meshlet::raster_hooks::HookOutput {
    var v = bevy_pbr::meshlet::raster_hooks::hook_vertex(instance_index, vertex_index);
@if(MESHLET_VERTEX_OFFSET) {
    if v.drawn { v.world += vertex_offset(v.world, v.normal, v.uv); }
}
    return bevy_pbr::meshlet::raster_hooks::hook_output(v);
}

// The bin's mesh stage (`MESHLET_RASTER_MESH`), in place of the vertex stage above: one workgroup per large cluster.
@if(MESHLET_RASTER_HOOKS && MESHLET_RASTER_MESH)
var<workgroup> meshlet_raster_mesh_output: bevy_pbr::meshlet::raster_hooks::HookMeshOutput;

@if(MESHLET_RASTER_HOOKS && MESHLET_RASTER_MESH)
@mesh(meshlet_raster_mesh_output)
@workgroup_size(128)
fn meshlet_raster_mesh(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) thread: u32) {
    let c = bevy_pbr::meshlet::raster_hooks::hook_mesh_cluster(group);
    if thread == 0u {
        meshlet_raster_mesh_output.vertex_count = c.vertex_count;
        meshlet_raster_mesh_output.primitive_count = c.triangle_count;
    }
    for (var i = thread; i < c.vertex_count; i += 128u) {
        var v = bevy_pbr::meshlet::raster_hooks::hook_sw_vertex(c.cluster, i);
@if(MESHLET_VERTEX_OFFSET) {
        v.world += vertex_offset(v.world, v.normal, v.uv);
}
        meshlet_raster_mesh_output.vertices[i] = bevy_pbr::meshlet::raster_hooks::hook_mesh_vertex(v);
    }
    if thread < c.triangle_count {
        meshlet_raster_mesh_output.primitives[thread] = bevy_pbr::meshlet::raster_hooks::hook_mesh_primitive(c.cluster, thread);
    }
}

@if(MESHLET_RASTER_HOOKS && !MESHLET_FALLBACK)
@fragment
fn meshlet_raster_fragment(in: bevy_pbr::meshlet::raster_hooks::HookOutput) {
@if(MESHLET_ALPHA_MASK) {
    if alpha_mask(in.world_position, in.uv) < 0.5 { discard; }
}
    bevy_pbr::meshlet::raster_hooks::hook_write(in);
}

@if(MESHLET_RASTER_HOOKS && MESHLET_FALLBACK)
@fragment
fn meshlet_raster_fragment(in: bevy_pbr::meshlet::raster_hooks::HookOutput) -> bevy_pbr::meshlet::raster_hooks::HookFallbackOutput {
@if(MESHLET_ALPHA_MASK) {
    if alpha_mask(in.world_position, in.uv) < 0.5 { discard; }
}
    return bevy_pbr::meshlet::raster_hooks::hook_fallback_output(in);
}

// The bin's software rasterizer (`MESHLET_RASTER_SOFTWARE`): one workgroup per small cluster, the vertex offset per
// vertex, the alpha mask per pixel.
@if(MESHLET_RASTER_HOOKS && MESHLET_RASTER_SOFTWARE)
@compute
@workgroup_size(128, 1, 1)
fn meshlet_raster_software(
    @builtin(workgroup_id) workgroup_id: vec3<u32>,
    @builtin(num_workgroups) num_workgroups: vec3<u32>,
    @builtin(local_invocation_index) local_index: u32,
) {
    let cluster = bevy_pbr::meshlet::raster_hooks::hook_sw_cluster(workgroup_id.x + workgroup_id.y * num_workgroups.x);
    if !cluster.found { return; }
    for (var i = 0u; i <= 128u; i += 128u) {
        var v = bevy_pbr::meshlet::raster_hooks::hook_sw_vertex(cluster, local_index + i);
        if v.drawn {
@if(MESHLET_VERTEX_OFFSET) {
            v.world += vertex_offset(v.world, v.normal, v.uv);
}
            bevy_pbr::meshlet::raster_hooks::hook_sw_store_vertex(local_index + i, v);
        }
    }
    workgroupBarrier();
    var t = bevy_pbr::meshlet::raster_hooks::hook_sw_triangle(cluster, local_index);
    if !t.drawn { return; }
    for (var y = t.min.y; y <= t.max.y; y += 1.0) {
        for (var x = t.min.x; x <= t.max.x; x += 1.0) {
            let p = bevy_pbr::meshlet::raster_hooks::hook_sw_pixel(&t, vec2(x, y));
            if !p.inside { continue; }
@if(MESHLET_ALPHA_MASK) {
            if alpha_mask(p.world, p.uv) < 0.5 { continue; }
}
            bevy_pbr::meshlet::raster_hooks::hook_sw_write(vec2(x, y), p.depth, t.packed_ids);
        }
    }
}

// The material pass (`MESHLET_RASTER_HOOKS_MATERIAL`, set for a material whose hooks move vertices): the surface as
// moved. A material's own meshlet fragment code can call `meshlet_vertex_output` too.
@if(MESHLET_RASTER_HOOKS_MATERIAL)
fn meshlet_vertex_output(frag_coord: vec4<f32>) -> visibility_buffer_resolve::VertexOutput {
@if(MESHLET_VERTEX_OFFSET) {
    let t = visibility_buffer_resolve::resolve_triangle_vertices(frag_coord);
    return visibility_buffer_resolve::resolve_vertex_output_offset(frag_coord, array(
        vertex_offset(t.world[0], t.normal[0], t.uv[0]),
        vertex_offset(t.world[1], t.normal[1], t.uv[1]),
        vertex_offset(t.world[2], t.normal[2], t.uv[2]),
    ));
}
@if(!MESHLET_VERTEX_OFFSET) {
    return visibility_buffer_resolve::resolve_vertex_output(frag_coord);
}
}

// The standard material's lit look on the moved surface (as Bevy's `pbr.wesl` draws a meshlet mesh).
@if(MESHLET_RASTER_HOOKS_MATERIAL && !PREPASS_PIPELINE)
@fragment
fn meshlet_material_fragment(@builtin(position) frag_coord: vec4<f32>) -> forward_io::FragmentOutput {
    let in = meshlet_vertex_output(frag_coord);
    var pbr_input = pbr_fragment::pbr_input_from_standard_material(in, true);
    pbr_input.material.base_color = pbr_functions::alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );
    var out: forward_io::FragmentOutput;
    if (pbr_input.material.flags & pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = pbr_functions::apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }
    out.color = pbr_functions::main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}

// The prepasses on the moved surface: the deferred G-buffer for a deferred material (as Bevy's `pbr.wesl`), else the
// normal and motion vector (as Bevy's `meshlet_mesh_material.wesl`).
@if(MESHLET_RASTER_HOOKS_MATERIAL && PREPASS_PIPELINE && PREPASS_FRAGMENT)
@fragment
fn meshlet_prepass_fragment(@builtin(position) frag_coord: vec4<f32>) -> meshlet_prepass_io::FragmentOutput {
    let in = meshlet_vertex_output(frag_coord);
@if(DEFERRED_PREPASS) {
    var pbr_input = pbr_fragment::pbr_input_from_standard_material(in, true);
    pbr_input.material.base_color = pbr_functions::alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );
    return meshlet_deferred_functions::deferred_output(in, pbr_input);
}
@if(!DEFERRED_PREPASS) {
    var out: meshlet_prepass_io::FragmentOutput;
@if(NORMAL_PREPASS)
    out.normal = vec4(in.world_normal * 0.5 + vec3(0.5), 1.0);
@if(MOTION_VECTOR_PREPASS)
    out.motion_vector = in.motion_vector;
    return out;
}
}
";

/// What a material's raster hooks need on virtual geometry.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshletRasterHooks {
    /// The shader that defines the hooks: `fn vertex_offset(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>) ->
    /// vec3<f32>` (how far to move this vertex, in world space) and/or `fn alpha_mask(world: vec3<f32>, uv: vec2<f32>)
    /// -> f32` (below 0.5 the pixel is cut away), as main's `shaders` feature defines them.
    pub shader: Handle<Shader>,
    /// It moves vertices, by at most this far (world units); culling bounds grow by it.
    pub vertex_offset: Option<f32>,
    /// It cuts its edges out.
    pub alpha_mask: bool,
}

impl MeshletRasterHooks {
    /// How far the instance's culling bounds grow.
    pub fn reach(&self) -> f32 {
        self.vertex_offset.unwrap_or(0.0).max(0.0)
    }
}

/// Each material's raster hooks, by material asset, in the render world.
#[derive(Resource, Default)]
pub struct MeshletRasterHooksByMaterial(pub HashMap<UntypedAssetId, MeshletRasterHooks>);

/// Copies the raster hooks of `M`'s materials into the render world whenever they changed.
pub(crate) fn extract_meshlet_raster_hooks<M: Material>(
    materials: Extract<Res<Assets<M>>>,
    hooks: Option<ResMut<MeshletRasterHooksByMaterial>>,
) {
    // none without the meshlet render side (a card that can't draw virtual geometry)
    let Some(mut hooks) = hooks else { return };
    if !materials.is_changed() {
        return;
    }
    hooks.0.retain(|id, _| id.type_id() != TypeId::of::<M>());
    for (id, material) in materials.iter() {
        if let Some(material_hooks) = material.meshlet_raster_hooks() {
            hooks.0.insert(id.untyped(), material_hooks);
        }
    }
}

/// Per instance on the GPU: its raster bin (0 without hooks) and how far its culling bounds grow (world units).
#[derive(ShaderType, Clone, Copy, Default, PartialEq, Debug)]
pub struct MeshletInstanceRaster {
    pub bin: u32,
    pub reach: f32,
}

/// The instance raster data for a material: its bin and reach when it has hooks (taking a bin), else none (freeing
/// its bin).
pub(crate) fn instance_raster(
    bins: &mut RasterBins,
    hooks: Option<&MeshletRasterHooksByMaterial>,
    material: UntypedAssetId,
) -> MeshletInstanceRaster {
    match hooks.and_then(|hooks| hooks.0.get(&material)) {
        Some(hooks) => MeshletInstanceRaster { bin: bins.bin(material), reach: hooks.reach() },
        None => {
            bins.release(material);
            MeshletInstanceRaster::default()
        }
    }
}

/// How many materials with raster hooks can have a bin of their own; past this, a material's hooks are ignored (it
/// draws as without them) and a warning is logged.
pub const MAX_RASTER_BINS: u32 = 255;

/// Which raster bin each material with hooks is in: bin 0 is everything without hooks; a bin is freed when its
/// material has no instances left, and the lowest free one is used next.
#[derive(Default)]
pub(crate) struct RasterBins {
    bins: Vec<Option<UntypedAssetId>>,
    lookup: HashMap<UntypedAssetId, u32>,
}

impl RasterBins {
    /// The material's bin, taking a free one if it has none (0, no bin, when all [`MAX_RASTER_BINS`] are taken).
    pub(crate) fn bin(&mut self, material: UntypedAssetId) -> u32 {
        if let Some(&bin) = self.lookup.get(&material) {
            return bin;
        }
        let index = match self.bins.iter().position(Option::is_none) {
            Some(free) => free,
            None if self.bins.len() < MAX_RASTER_BINS as usize => {
                self.bins.push(None);
                self.bins.len() - 1
            }
            None => {
                bevy_log::warn_once!(
                    "Tessera: more than {MAX_RASTER_BINS} materials with raster hooks on meshlet meshes; the rest draw without their hooks"
                );
                return 0;
            }
        };
        self.bins[index] = Some(material);
        let bin = index as u32 + 1;
        self.lookup.insert(material, bin);
        bin
    }

    /// Frees the material's bin.
    pub(crate) fn release(&mut self, material: UntypedAssetId) {
        if let Some(bin) = self.lookup.remove(&material) {
            self.bins[bin as usize - 1] = None;
        }
    }

    /// The material in each bin, from bin 1 (`None` for a free one).
    pub fn materials(&self) -> &[Option<UntypedAssetId>] {
        &self.bins
    }
}

/// The views a hook bin draws in: the main view, a shadow view, and a directional light's (unclipped depth).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum HookView {
    Main,
    Shadow,
    ShadowUnclipped,
}

/// Each hook bin's number, hardware raster pipelines (by [`HookView`]: main, shadow, unclipped shadow), software
/// raster pipelines (main, shadow; none in the 32-bit fallback) and its material's bind group, for the raster node;
/// and the pipelines that sort the clusters by bin (`raster_bins.wesl`: `bin_offsets`, `bin_scatter`) with the number
/// of bins they go up to.
#[derive(Resource, Default)]
pub struct MeshletRasterHookBins {
    pub bins: Vec<(u32, [CachedRenderPipelineId; 3], Option<[CachedComputePipelineId; 2]>, BindGroup)>,
    pub sort: Option<[CachedComputePipelineId; 2]>,
    pub bin_count: u32,
}

/// Builds (once per shader, hooks, bin and material type) each hook bin's hardware raster pipeline, and finds its
/// material's bind group. A bin whose material isn't ready yet is left out this frame.
pub(crate) fn prepare_meshlet_raster_hook_pipelines(
    instance_manager: Res<InstanceManager>,
    hooks: Res<MeshletRasterHooksByMaterial>,
    render_materials: Res<ErasedRenderAssets<PreparedMaterial>>,
    allocators: Res<MaterialBindGroupAllocators>,
    resource_manager: Res<ResourceManager>,
    fallback: Res<MeshletFallback>,
    (mesh_shaders, render_device): (Res<MeshletMeshShaders>, Res<RenderDevice>),
    pipeline_cache: Res<PipelineCache>,
    mut cache: Local<
        HashMap<
            (AssetId<Shader>, bool, bool, u32, TypeId),
            ([CachedRenderPipelineId; 3], Option<[CachedComputePipelineId; 2]>),
        >,
    >,
    asset_server: Res<AssetServer>,
    mut bins: ResMut<MeshletRasterHookBins>,
) {
    // with mesh shaders, the most mesh workgroups in a row of a draw's grid
    let mesh_row = mesh_shaders
        .0
        .then(|| render_device.limits().max_mesh_workgroups_per_dimension);
    bins.bins.clear();
    bins.bin_count = instance_manager.raster_bins.materials().len() as u32;
    if bins.sort.is_none() {
        let shader = load_embedded_asset!(asset_server.as_ref(), "raster_bins.wesl");
        let sort = |entry: &'static str| {
            pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
                label: Some(format!("meshlet_raster_{entry}_pipeline").into()),
                layout: vec![resource_manager.raster_bins_bind_group_layout.clone()],
                immediate_size: 12,
                shader: shader.clone(),
                entry_point: Some(entry.into()),
                ..default()
            })
        };
        bins.sort = Some([sort("bin_offsets"), sort("bin_scatter")]);
    }
    for (index, material) in instance_manager.raster_bins.materials().iter().enumerate() {
        let Some(material) = material else { continue };
        let bin = index as u32 + 1;
        let (Some(material_hooks), Some(prepared)) =
            (hooks.0.get(material), render_materials.get(*material))
        else {
            continue;
        };
        let Some(bind_group) = allocators
            .get(&material.type_id())
            .and_then(|allocator| allocator.get(prepared.binding.group))
            .and_then(|group| group.bind_group().cloned())
        else {
            continue;
        };
        let Some(material_layout) = prepared.properties.material_layout.clone() else {
            continue;
        };
        let key = (
            material_hooks.shader.id(),
            material_hooks.vertex_offset.is_some(),
            material_hooks.alpha_mask,
            bin,
            material.type_id(),
        );
        let (pipelines, software) = *cache.entry(key).or_insert_with(|| {
            let hardware = [HookView::Main, HookView::Shadow, HookView::ShadowUnclipped].map(|view| {
                let pipeline = hook_raster_pipeline(
                    material_hooks,
                    bin,
                    view,
                    fallback.0,
                    mesh_row,
                    &resource_manager,
                    material_layout.clone(),
                );
                if mesh_row.is_some() {
                    pipeline_cache.queue_mesh_pipeline(hook_mesh_pipeline(pipeline))
                } else {
                    pipeline_cache.queue_render_pipeline(pipeline)
                }
            });
            // the 32-bit fallback has no software rasterizer
            let software = (!fallback.0).then(|| {
                [true, false].map(|main| {
                    pipeline_cache.queue_compute_pipeline(hook_software_raster_pipeline(
                        material_hooks,
                        bin,
                        main,
                        &resource_manager,
                        material_layout.clone(),
                    ))
                })
            });
            (hardware, software)
        });
        bins.bins.push((bin, pipelines, software, bind_group));
    }
}

/// A hook bin's software raster pipeline, for the main view or a shadow view.
fn hook_software_raster_pipeline(
    hooks: &MeshletRasterHooks,
    bin: u32,
    main: bool,
    resource_manager: &ResourceManager,
    material_layout: bevy_render::render_resource::BindGroupLayoutDescriptor,
) -> ComputePipelineDescriptor {
    let mut defs: Vec<ShaderDefVal> = vec![
        "MESHLET_RASTER_HOOKS".into(),
        "MESHLET_RASTER_SOFTWARE".into(),
        "MESHLET_VISIBILITY_BUFFER_RASTER_PASS".into(),
        "PREPASS_PIPELINE".into(),
        ShaderDefVal::UInt("MESHLET_RASTER_BIN".into(), bin),
        ShaderDefVal::UInt("MATERIAL_BIND_GROUP".into(), 1),
    ];
    if main {
        defs.push("MESHLET_VISIBILITY_BUFFER_RASTER_PASS_OUTPUT".into());
    }
    if hooks.vertex_offset.is_some() {
        defs.push("MESHLET_VERTEX_OFFSET".into());
    }
    if hooks.alpha_mask {
        defs.push("MESHLET_ALPHA_MASK".into());
    }
    let raster_layout = if main {
        resource_manager
            .visibility_buffer_raster_bind_group_layout
            .clone()
    } else {
        resource_manager
            .visibility_buffer_raster_shadow_view_bind_group_layout
            .clone()
    };
    ComputePipelineDescriptor {
        label: Some("meshlet_visibility_buffer_software_raster_hooks_pipeline".into()),
        layout: vec![raster_layout, material_layout],
        shader: hooks.shader.clone(),
        shader_defs: defs,
        entry_point: Some("meshlet_raster_software".into()),
        ..default()
    }
}

/// The hook bin's pipeline with its mesh stage in place of the vertex stage (its shader defs already say so).
fn hook_mesh_pipeline(pipeline: RenderPipelineDescriptor) -> MeshPipelineDescriptor {
    MeshPipelineDescriptor {
        label: Some("meshlet_visibility_buffer_mesh_raster_hooks_pipeline".into()),
        layout: pipeline.layout,
        immediate_size: pipeline.immediate_size,
        mesh: MeshState {
            shader: pipeline.vertex.shader,
            shader_defs: pipeline.vertex.shader_defs,
            entry_point: Some("meshlet_raster_mesh".into()),
            constants: vec![],
        },
        primitive: pipeline.primitive,
        depth_stencil: pipeline.depth_stencil,
        fragment: pipeline.fragment,
        ..default()
    }
}

/// A hook bin's hardware raster pipeline for one kind of view: as Bevy's (in the 32-bit fallback's main view, as the
/// fallback's), with the hooks shader's raster stage and the material at group 1.
fn hook_raster_pipeline(
    hooks: &MeshletRasterHooks,
    bin: u32,
    view: HookView,
    fallback: bool,
    mesh_row: Option<u32>,
    resource_manager: &ResourceManager,
    material_layout: bevy_render::render_resource::BindGroupLayoutDescriptor,
) -> RenderPipelineDescriptor {
    let main = view == HookView::Main;
    // shadow views rasterize depth only, as Bevy's, in the fallback too
    let fallback = fallback && main;
    let mut defs: Vec<ShaderDefVal> = vec![
        "MESHLET_RASTER_HOOKS".into(),
        "MESHLET_VISIBILITY_BUFFER_RASTER_PASS".into(),
        // the hooks shader's own main-pass code stays out, as in the depth passes (main's `shaders` convention)
        "PREPASS_PIPELINE".into(),
        ShaderDefVal::UInt("MESHLET_RASTER_BIN".into(), bin),
        ShaderDefVal::UInt("MATERIAL_BIND_GROUP".into(), 1),
    ];
    if main {
        defs.push("MESHLET_VISIBILITY_BUFFER_RASTER_PASS_OUTPUT".into());
    }
    if fallback {
        defs.push("MESHLET_FALLBACK".into());
    }
    if let Some(mesh_row) = mesh_row {
        defs.push("MESHLET_RASTER_MESH".into());
        defs.push(ShaderDefVal::UInt("MESHLET_MESH_ROW".into(), mesh_row));
    }
    if hooks.vertex_offset.is_some() {
        defs.push("MESHLET_VERTEX_OFFSET".into());
    }
    if hooks.alpha_mask {
        defs.push("MESHLET_ALPHA_MASK".into());
    }
    let raster_layout = if fallback || !main {
        resource_manager
            .visibility_buffer_raster_shadow_view_bind_group_layout
            .clone()
    } else {
        resource_manager
            .visibility_buffer_raster_bind_group_layout
            .clone()
    };
    let target = |format, write_mask| Some(ColorTargetState { format, blend: None, write_mask });
    RenderPipelineDescriptor {
        label: Some("meshlet_visibility_buffer_hardware_raster_hooks_pipeline".into()),
        layout: vec![raster_layout, material_layout],
        immediate_size: 4,
        primitive: bevy_render::render_resource::PrimitiveState {
            unclipped_depth: view == HookView::ShadowUnclipped,
            ..default()
        },
        vertex: VertexState {
            shader: hooks.shader.clone(),
            shader_defs: defs.clone(),
            entry_point: Some("meshlet_raster_vertex".into()),
            ..default()
        },
        depth_stencil: fallback.then(|| DepthStencilState {
            format: TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(CompareFunction::Greater),
            stencil: StencilState::default(),
            bias: DepthBiasState::default(),
        }),
        fragment: Some(FragmentState {
            shader: hooks.shader.clone(),
            shader_defs: defs,
            entry_point: Some("meshlet_raster_fragment".into()),
            targets: if fallback {
                vec![target(TextureFormat::R32Uint, ColorWrites::ALL); 2]
            } else {
                vec![target(TextureFormat::R8Uint, ColorWrites::empty())]
            },
            constants: vec![],
        }),
        ..default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_asset::AssetId;
    use bevy_image::Image;

    fn material(n: u128) -> UntypedAssetId {
        AssetId::<Image>::Uuid { uuid: bevy_asset::uuid::Uuid::from_u128(n) }.untyped()
    }

    #[test]
    fn bins_are_kept_freed_and_reused() {
        let mut bins = RasterBins::default();
        let (a, b, c) = (material(1), material(2), material(3));
        assert_eq!((bins.bin(a), bins.bin(b), bins.bin(a)), (1, 2, 1));
        bins.release(a);
        assert_eq!(bins.materials(), &[None, Some(b)]);
        // the lowest free bin is taken again
        assert_eq!(bins.bin(c), 1);
        assert_eq!(bins.bin(a), 3);
        bins.release(material(9));
        assert_eq!(bins.materials(), &[Some(c), Some(b), Some(a)]);
    }
}
