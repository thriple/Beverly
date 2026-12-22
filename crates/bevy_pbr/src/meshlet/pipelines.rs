use super::resource_manager::ResourceManager;
use crate::render::CORE_3D_SHADOW_MAP_FORMAT;
use bevy_asset::{load_embedded_asset, AssetServer, Handle};
use bevy_core_pipeline::{
    core_3d::CORE_3D_DEPTH_FORMAT, mip_generation::DownsampleShaders, FullscreenShader,
};
use bevy_ecs::{
    resource::Resource,
    system::{Commands, Res},
    world::World,
};
use bevy_render::render_resource::*;
use bevy_material::descriptor::{MeshPipelineDescriptor, MeshState};
use bevy_shader::{Shader, ShaderDefVal};
use bevy_utils::default;

#[derive(Resource)]
pub struct MeshletPipelines {
    clear_visibility_buffer: CachedComputePipelineId,
    clear_visibility_buffer_shadow_view: CachedComputePipelineId,
    first_instance_cull: CachedComputePipelineId,
    second_instance_cull: CachedComputePipelineId,
    first_bvh_cull: CachedComputePipelineId,
    second_bvh_cull: CachedComputePipelineId,
    first_meshlet_cull: CachedComputePipelineId,
    second_meshlet_cull: CachedComputePipelineId,
    downsample_depth_first: CachedComputePipelineId,
    downsample_depth_second: CachedComputePipelineId,
    downsample_depth_first_shadow_view: CachedComputePipelineId,
    downsample_depth_second_shadow_view: CachedComputePipelineId,
    /// Tessera: `None` in the 32-bit fallback (it needs 64-bit atomics and subgroups)
    visibility_buffer_software_raster: Option<CachedComputePipelineId>,
    visibility_buffer_software_raster_shadow_view: Option<CachedComputePipelineId>,
    visibility_buffer_hardware_raster: CachedRenderPipelineId,
    visibility_buffer_hardware_raster_shadow_view: CachedRenderPipelineId,
    visibility_buffer_hardware_raster_shadow_view_unclipped: CachedRenderPipelineId,
    resolve_depth: CachedRenderPipelineId,
    resolve_depth_shadow_view: CachedRenderPipelineId,
    resolve_material_depth: CachedRenderPipelineId,
    remap_1d_to_2d_dispatch: Option<CachedComputePipelineId>,
    fill_counts: CachedComputePipelineId,
    /// Tessera: sizes the mesh-shader raster's grid, when the large clusters are drawn with mesh shaders (then the
    /// three hardware raster pipelines above are mesh pipelines)
    mesh_raster_dispatch: Option<CachedComputePipelineId>,
    pub(crate) meshlet_mesh_material: Handle<Shader>,
}

pub fn init_meshlet_pipelines(
    mut commands: Commands,
    resource_manager: Res<ResourceManager>,
    fullscreen_shader: Res<FullscreenShader>,
    downsample_shaders: Res<DownsampleShaders>,
    pipeline_cache: Res<PipelineCache>,
    asset_server: Res<AssetServer>,
    fallback: Res<super::MeshletFallback>,
    mesh_shaders: Res<super::MeshletMeshShaders>,
) {
    // Tessera: in the 32-bit fallback every cluster goes to the hardware rasterizer (the software one needs 64-bit
    // atomics and subgroups)
    let hardware_only = || fallback.0.then(|| "MESHLET_HARDWARE_RASTER_ONLY".into());
    let clear_visibility_buffer_bind_group_layout = resource_manager
        .clear_visibility_buffer_bind_group_layout
        .clone();
    let clear_visibility_buffer_shadow_view_bind_group_layout = resource_manager
        .clear_visibility_buffer_shadow_view_bind_group_layout
        .clone();
    let first_instance_cull_bind_group_layout = resource_manager
        .first_instance_cull_bind_group_layout
        .clone();
    let second_instance_cull_bind_group_layout = resource_manager
        .second_instance_cull_bind_group_layout
        .clone();
    let first_bvh_cull_bind_group_layout =
        resource_manager.first_bvh_cull_bind_group_layout.clone();
    let second_bvh_cull_bind_group_layout =
        resource_manager.second_bvh_cull_bind_group_layout.clone();
    let first_meshlet_cull_bind_group_layout = resource_manager
        .first_meshlet_cull_bind_group_layout
        .clone();
    let second_meshlet_cull_bind_group_layout = resource_manager
        .second_meshlet_cull_bind_group_layout
        .clone();
    let downsample_depth_layout = resource_manager.downsample_depth_bind_group_layout.clone();
    let downsample_depth_shadow_view_layout = resource_manager
        .downsample_depth_shadow_view_bind_group_layout
        .clone();
    let visibility_buffer_raster_layout = resource_manager
        .visibility_buffer_raster_bind_group_layout
        .clone();
    let visibility_buffer_raster_shadow_view_layout = resource_manager
        .visibility_buffer_raster_shadow_view_bind_group_layout
        .clone();
    let resolve_depth_layout = resource_manager.resolve_depth_bind_group_layout.clone();
    let resolve_depth_shadow_view_layout = resource_manager
        .resolve_depth_shadow_view_bind_group_layout
        .clone();
    let resolve_material_depth_layout = resource_manager
        .resolve_material_depth_bind_group_layout
        .clone();
    let remap_1d_to_2d_dispatch_layout = resource_manager
        .remap_1d_to_2d_dispatch_bind_group_layout
        .clone();

    // Tessera: in the 32-bit fallback the main view's visibility buffer, depth pyramid and depth resolve are 32-bit,
    // as a shadow view's: its slots below get the shadow views' layouts and no
    // `MESHLET_VISIBILITY_BUFFER_RASTER_PASS_OUTPUT` (the hardware raster is `fragment_fallback`, the software
    // rasterizer isn't made), so nothing needs 64-bit atomics, `SHADER_INT64` or `SUBGROUP`
    let (
        clear_visibility_buffer_bind_group_layout,
        downsample_depth_layout,
        visibility_buffer_raster_layout,
        resolve_depth_layout,
    ) = if fallback.0 {
        (
            clear_visibility_buffer_shadow_view_bind_group_layout.clone(),
            downsample_depth_shadow_view_layout.clone(),
            visibility_buffer_raster_shadow_view_layout.clone(),
            resolve_depth_shadow_view_layout.clone(),
        )
    } else {
        (
            clear_visibility_buffer_bind_group_layout,
            downsample_depth_layout,
            visibility_buffer_raster_layout,
            resolve_depth_layout,
        )
    };
    let output = || {
        (!fallback.0).then(|| ShaderDefVal::from("MESHLET_VISIBILITY_BUFFER_RASTER_PASS_OUTPUT"))
    };

    let downsample_depth_shader = downsample_shaders.depth.clone();
    let vertex_state = fullscreen_shader.to_vertex_state();
    let fill_counts_layout = resource_manager.fill_counts_bind_group_layout.clone();

    let clear_visibility_buffer =
        load_embedded_asset!(asset_server.as_ref(), "clear_visibility_buffer.wesl");
    let cull_instances = load_embedded_asset!(asset_server.as_ref(), "cull_instances.wesl");
    let cull_bvh = load_embedded_asset!(asset_server.as_ref(), "cull_bvh.wesl");
    let cull_clusters = load_embedded_asset!(asset_server.as_ref(), "cull_clusters.wesl");
    let visibility_buffer_software_raster = load_embedded_asset!(
        asset_server.as_ref(),
        "visibility_buffer_software_raster.wesl"
    );
    let visibility_buffer_hardware_raster = load_embedded_asset!(
        asset_server.as_ref(),
        "visibility_buffer_hardware_raster.wesl"
    );
    let resolve_render_targets =
        load_embedded_asset!(asset_server.as_ref(), "resolve_render_targets.wesl");
    let remap_1d_to_2d_dispatch =
        load_embedded_asset!(asset_server.as_ref(), "remap_1d_to_2d_dispatch.wesl");
    let fill_counts = load_embedded_asset!(asset_server.as_ref(), "fill_counts.wesl");
    // Tessera: the large clusters drawn with mesh shaders (job 10): a mesh pipeline in place of each of the hardware
    // raster's vertex pipelines, with the same layout, output and fragment work
    let mesh_raster = mesh_shaders.0.then(|| {
        (
            load_embedded_asset!(asset_server.as_ref(), "visibility_buffer_mesh_raster.wesl"),
            load_embedded_asset!(asset_server.as_ref(), "mesh_raster_dispatch.wesl"),
        )
    });
    let fallback_depth_stencil = || DepthStencilState {
        format: TextureFormat::Depth32Float,
        depth_write_enabled: Some(true),
        depth_compare: Some(CompareFunction::Greater),
        stencil: StencilState::default(),
        bias: DepthBiasState::default(),
    };
    let fallback_targets = || {
        vec![
            Some(ColorTargetState {
                format: TextureFormat::R32Uint,
                blend: None,
                write_mask: ColorWrites::ALL,
            });
            2
        ]
    };
    let mesh_pipeline = |label: &'static str,
                         layout: &BindGroupLayoutDescriptor,
                         output: bool,
                         unclipped_depth: bool|
     -> Option<CachedRenderPipelineId> {
        let (shader, _) = mesh_raster.as_ref()?;
        let mut shader_defs: Vec<ShaderDefVal> = vec!["MESHLET_VISIBILITY_BUFFER_RASTER_PASS".into()];
        if output {
            shader_defs.push("MESHLET_VISIBILITY_BUFFER_RASTER_PASS_OUTPUT".into());
        }
        // the 32-bit fallback's main view has its own targets and depth test
        let fallback = fallback.0 && output;
        if fallback {
            shader_defs.push("MESHLET_FALLBACK".into());
        }
        Some(pipeline_cache.queue_mesh_pipeline(MeshPipelineDescriptor {
            label: Some(label.into()),
            layout: vec![layout.clone()],
            immediate_size: 4,
            mesh: MeshState {
                shader: shader.clone(),
                shader_defs: shader_defs.clone(),
                entry_point: Some("mesh".into()),
                constants: vec![],
            },
            primitive: PrimitiveState {
                unclipped_depth,
                ..default()
            },
            fragment: Some(FragmentState {
                shader: shader.clone(),
                shader_defs,
                entry_point: Some(if fallback { "fragment_fallback" } else { "fragment" }.into()),
                targets: if fallback { fallback_targets() } else {
                    vec![Some(ColorTargetState {
                        format: TextureFormat::R8Uint,
                        blend: None,
                        write_mask: ColorWrites::empty(),
                    })]
                },
                constants: vec![],
            }),
            depth_stencil: fallback.then(fallback_depth_stencil),
            ..default()
        }))
    };
    let mesh_raster_main = mesh_pipeline(
        "meshlet_visibility_buffer_mesh_raster_pipeline",
        &visibility_buffer_raster_layout,
        true,
        false,
    );
    let mesh_raster_shadow_view = mesh_pipeline(
        "meshlet_visibility_buffer_mesh_raster_shadow_view_pipeline",
        &visibility_buffer_raster_shadow_view_layout,
        false,
        false,
    );
    let mesh_raster_shadow_view_unclipped = mesh_pipeline(
        "meshlet_visibility_buffer_mesh_raster_shadow_view_unclipped_pipeline",
        &visibility_buffer_raster_shadow_view_layout,
        false,
        true,
    );
    let mesh_raster_dispatch = mesh_raster.as_ref().map(|(_, dispatch)| {
        pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some("meshlet_mesh_raster_dispatch_pipeline".into()),
            layout: vec![resource_manager
                .mesh_raster_dispatch_bind_group_layout
                .clone()
                .expect("made with the mesh shaders")],
            immediate_size: 4,
            shader: dispatch.clone(),
            ..default()
        })
    });
    let fallback_raster = (fallback.0 && mesh_raster_main.is_none()).then(|| {
        let defs = || {
            vec![
                "MESHLET_VISIBILITY_BUFFER_RASTER_PASS".into(),
                "MESHLET_VISIBILITY_BUFFER_RASTER_PASS_OUTPUT".into(),
                "MESHLET_FALLBACK".into(),
            ]
        };
        pipeline_cache.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some("meshlet_visibility_buffer_hardware_raster_fallback_pipeline".into()),
            layout: vec![visibility_buffer_raster_layout.clone()],
            immediate_size: 4,
            vertex: VertexState {
                shader: visibility_buffer_hardware_raster.clone(),
                shader_defs: defs(),
                ..default()
            },
            depth_stencil: Some(fallback_depth_stencil()),
            fragment: Some(FragmentState {
                shader: visibility_buffer_hardware_raster.clone(),
                shader_defs: defs(),
                entry_point: Some("fragment_fallback".into()),
                targets: fallback_targets(),
                constants: vec![],
            }),
            ..default()
        })
    });
    let meshlet_mesh_material =
        load_embedded_asset!(asset_server.as_ref(), "meshlet_mesh_material.wesl");

    commands.insert_resource(MeshletPipelines {
        clear_visibility_buffer: pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some("meshlet_clear_visibility_buffer_pipeline".into()),
            layout: vec![clear_visibility_buffer_bind_group_layout],
            immediate_size: 8,
            shader: clear_visibility_buffer.clone(),
            shader_defs: output().into_iter().collect(),
            ..default()
        }),

        clear_visibility_buffer_shadow_view: pipeline_cache.queue_compute_pipeline(
            ComputePipelineDescriptor {
                label: Some("meshlet_clear_visibility_buffer_shadow_view_pipeline".into()),
                layout: vec![clear_visibility_buffer_shadow_view_bind_group_layout],
                immediate_size: 8,
                shader: clear_visibility_buffer,
                ..default()
            },
        ),

        first_instance_cull: pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some("meshlet_first_instance_cull_pipeline".into()),
            layout: vec![first_instance_cull_bind_group_layout.clone()],
            immediate_size: 4,
            shader: cull_instances.clone(),
            shader_defs: vec![
                "MESHLET_INSTANCE_CULLING_PASS".into(),
                "MESHLET_FIRST_CULLING_PASS".into(),
            ],
            ..default()
        }),

        second_instance_cull: pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some("meshlet_second_instance_cull_pipeline".into()),
            layout: vec![second_instance_cull_bind_group_layout.clone()],
            immediate_size: 4,
            shader: cull_instances,
            shader_defs: vec![
                "MESHLET_INSTANCE_CULLING_PASS".into(),
                "MESHLET_SECOND_CULLING_PASS".into(),
            ],
            ..default()
        }),

        first_bvh_cull: pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some("meshlet_first_bvh_cull_pipeline".into()),
            layout: vec![first_bvh_cull_bind_group_layout.clone()],
            immediate_size: 8,
            shader: cull_bvh.clone(),
            shader_defs: vec![
                "MESHLET_BVH_CULLING_PASS".into(),
                "MESHLET_FIRST_CULLING_PASS".into(),
            ],
            ..default()
        }),

        second_bvh_cull: pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some("meshlet_second_bvh_cull_pipeline".into()),
            layout: vec![second_bvh_cull_bind_group_layout.clone()],
            immediate_size: 8,
            shader: cull_bvh,
            shader_defs: vec![
                "MESHLET_BVH_CULLING_PASS".into(),
                "MESHLET_SECOND_CULLING_PASS".into(),
            ],
            ..default()
        }),

        first_meshlet_cull: pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some("meshlet_first_meshlet_cull_pipeline".into()),
            layout: vec![first_meshlet_cull_bind_group_layout.clone()],
            immediate_size: 4,
            shader: cull_clusters.clone(),
            shader_defs: [
                "MESHLET_CLUSTER_CULLING_PASS".into(),
                "MESHLET_FIRST_CULLING_PASS".into(),
            ]
            .into_iter()
            .chain(hardware_only())
            .collect(),
            ..default()
        }),

        second_meshlet_cull: pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some("meshlet_second_meshlet_cull_pipeline".into()),
            layout: vec![second_meshlet_cull_bind_group_layout.clone()],
            immediate_size: 4,
            shader: cull_clusters,
            shader_defs: [
                "MESHLET_CLUSTER_CULLING_PASS".into(),
                "MESHLET_SECOND_CULLING_PASS".into(),
            ]
            .into_iter()
            .chain(hardware_only())
            .collect(),
            ..default()
        }),

        downsample_depth_first: pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some("meshlet_downsample_depth_first_pipeline".into()),
            layout: vec![downsample_depth_layout.clone()],
            immediate_size: 4,
            shader: downsample_depth_shader.clone(),
            shader_defs: output().into_iter().chain(["MESHLET".into()]).collect(),
            entry_point: Some("downsample_depth_first".into()),
            ..default()
        }),

        downsample_depth_second: pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some("meshlet_downsample_depth_second_pipeline".into()),
            layout: vec![downsample_depth_layout.clone()],
            immediate_size: 4,
            shader: downsample_depth_shader.clone(),
            shader_defs: output().into_iter().chain(["MESHLET".into()]).collect(),
            entry_point: Some("downsample_depth_second".into()),
            ..default()
        }),

        downsample_depth_first_shadow_view: pipeline_cache.queue_compute_pipeline(
            ComputePipelineDescriptor {
                label: Some("meshlet_downsample_depth_first_pipeline".into()),
                layout: vec![downsample_depth_shadow_view_layout.clone()],
                immediate_size: 4,
                shader: downsample_depth_shader.clone(),
                shader_defs: vec!["MESHLET".into()],
                entry_point: Some("downsample_depth_first".into()),
                ..default()
            },
        ),

        downsample_depth_second_shadow_view: pipeline_cache.queue_compute_pipeline(
            ComputePipelineDescriptor {
                label: Some("meshlet_downsample_depth_second_pipeline".into()),
                layout: vec![downsample_depth_shadow_view_layout],
                immediate_size: 4,
                shader: downsample_depth_shader,
                shader_defs: vec!["MESHLET".into()],
                entry_point: Some("downsample_depth_second".into()),
                zero_initialize_workgroup_memory: false,
                constants: vec![],
            },
        ),

        visibility_buffer_software_raster: (!fallback.0).then(|| {
            pipeline_cache.queue_compute_pipeline(
                ComputePipelineDescriptor {
                    label: Some("meshlet_visibility_buffer_software_raster_pipeline".into()),
                    layout: vec![visibility_buffer_raster_layout.clone()],
                    immediate_size: 0,
                    shader: visibility_buffer_software_raster.clone(),
                    shader_defs: vec![
                        "MESHLET_VISIBILITY_BUFFER_RASTER_PASS".into(),
                        "MESHLET_VISIBILITY_BUFFER_RASTER_PASS_OUTPUT".into(),
                        if remap_1d_to_2d_dispatch_layout.is_some() {
                            "MESHLET_2D_DISPATCH"
                        } else {
                            ""
                        }
                        .into(),
                    ],
                    ..default()
                },
            )
        }),

        visibility_buffer_software_raster_shadow_view: (!fallback.0).then(|| {
            pipeline_cache.queue_compute_pipeline(
                ComputePipelineDescriptor {
                    label: Some(
                        "meshlet_visibility_buffer_software_raster_shadow_view_pipeline".into(),
                    ),
                    layout: vec![visibility_buffer_raster_shadow_view_layout.clone()],
                    immediate_size: 0,
                    shader: visibility_buffer_software_raster,
                    shader_defs: vec![
                        "MESHLET_VISIBILITY_BUFFER_RASTER_PASS".into(),
                        if remap_1d_to_2d_dispatch_layout.is_some() {
                            "MESHLET_2D_DISPATCH"
                        } else {
                            ""
                        }
                        .into(),
                    ],
                    ..default()
                },
            )
        }),

        visibility_buffer_hardware_raster: fallback_raster.or(mesh_raster_main).unwrap_or_else(|| {
            pipeline_cache.queue_render_pipeline(
                RenderPipelineDescriptor {
                    label: Some("meshlet_visibility_buffer_hardware_raster_pipeline".into()),
                    layout: vec![visibility_buffer_raster_layout.clone()],
                    immediate_size: 4,
                    vertex: VertexState {
                        shader: visibility_buffer_hardware_raster.clone(),
                        shader_defs: vec![
                            "MESHLET_VISIBILITY_BUFFER_RASTER_PASS".into(),
                            "MESHLET_VISIBILITY_BUFFER_RASTER_PASS_OUTPUT".into(),
                        ],
                        ..default()
                    },
                    fragment: Some(FragmentState {
                        shader: visibility_buffer_hardware_raster.clone(),
                        shader_defs: vec![
                            "MESHLET_VISIBILITY_BUFFER_RASTER_PASS".into(),
                            "MESHLET_VISIBILITY_BUFFER_RASTER_PASS_OUTPUT".into(),
                        ],
                        targets: vec![Some(ColorTargetState {
                            format: TextureFormat::R8Uint,
                            blend: None,
                            write_mask: ColorWrites::empty(),
                        })],
                        ..default()
                    }),
                    ..default()
                },
            )
        }),

        visibility_buffer_hardware_raster_shadow_view: mesh_raster_shadow_view.unwrap_or_else(|| pipeline_cache.queue_render_pipeline(
            RenderPipelineDescriptor {
                label: Some(
                    "meshlet_visibility_buffer_hardware_raster_shadow_view_pipeline".into(),
                ),
                layout: vec![visibility_buffer_raster_shadow_view_layout.clone()],
                immediate_size: 4,
                vertex: VertexState {
                    shader: visibility_buffer_hardware_raster.clone(),
                    shader_defs: vec!["MESHLET_VISIBILITY_BUFFER_RASTER_PASS".into()],
                    ..default()
                },
                fragment: Some(FragmentState {
                    shader: visibility_buffer_hardware_raster.clone(),
                    shader_defs: vec!["MESHLET_VISIBILITY_BUFFER_RASTER_PASS".into()],
                    targets: vec![Some(ColorTargetState {
                        format: TextureFormat::R8Uint,
                        blend: None,
                        write_mask: ColorWrites::empty(),
                    })],
                    ..default()
                }),
                ..default()
            },
        )),

        visibility_buffer_hardware_raster_shadow_view_unclipped: mesh_raster_shadow_view_unclipped.unwrap_or_else(|| pipeline_cache
            .queue_render_pipeline(RenderPipelineDescriptor {
                label: Some(
                    "meshlet_visibility_buffer_hardware_raster_shadow_view_unclipped_pipeline"
                        .into(),
                ),
                layout: vec![visibility_buffer_raster_shadow_view_layout],
                immediate_size: 4,
                // Tessera: Bevy left this out, making it the same as the clipped pipeline
                primitive: PrimitiveState {
                    unclipped_depth: true,
                    ..default()
                },
                vertex: VertexState {
                    shader: visibility_buffer_hardware_raster.clone(),
                    shader_defs: vec!["MESHLET_VISIBILITY_BUFFER_RASTER_PASS".into()],
                    ..default()
                },
                fragment: Some(FragmentState {
                    shader: visibility_buffer_hardware_raster,
                    shader_defs: vec!["MESHLET_VISIBILITY_BUFFER_RASTER_PASS".into()],
                    targets: vec![Some(ColorTargetState {
                        format: TextureFormat::R8Uint,
                        blend: None,
                        write_mask: ColorWrites::empty(),
                    })],
                    ..default()
                }),
                ..default()
            })),

        resolve_depth: pipeline_cache.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some("meshlet_resolve_depth_pipeline".into()),
            layout: vec![resolve_depth_layout],
            vertex: vertex_state.clone(),
            depth_stencil: Some(DepthStencilState {
                format: CORE_3D_DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(CompareFunction::Always),
                stencil: StencilState::default(),
                bias: DepthBiasState::default(),
            }),
            fragment: Some(FragmentState {
                shader: resolve_render_targets.clone(),
                shader_defs: output().into_iter().collect(),
                entry_point: Some("resolve_depth".into()),
                ..default()
            }),
            ..default()
        }),

        resolve_depth_shadow_view: pipeline_cache.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some("meshlet_resolve_depth_pipeline".into()),
            layout: vec![resolve_depth_shadow_view_layout],
            vertex: vertex_state.clone(),
            depth_stencil: Some(DepthStencilState {
                format: CORE_3D_SHADOW_MAP_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(CompareFunction::Always),
                stencil: StencilState::default(),
                bias: DepthBiasState::default(),
            }),
            fragment: Some(FragmentState {
                shader: resolve_render_targets.clone(),
                entry_point: Some("resolve_depth".into()),
                ..default()
            }),
            ..default()
        }),

        resolve_material_depth: pipeline_cache.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some("meshlet_resolve_material_depth_pipeline".into()),
            layout: vec![resolve_material_depth_layout],
            vertex: vertex_state,
            primitive: PrimitiveState::default(),
            depth_stencil: Some(DepthStencilState {
                format: TextureFormat::Depth16Unorm,
                depth_write_enabled: Some(true),
                depth_compare: Some(CompareFunction::Always),
                stencil: StencilState::default(),
                bias: DepthBiasState::default(),
            }),
            // Tessera: in the 32-bit fallback the material depth comes from the R32Uint ids
            fragment: Some(FragmentState {
                shader: resolve_render_targets,
                shader_defs: vec![if fallback.0 {
                    "MESHLET_FALLBACK"
                } else {
                    "MESHLET_VISIBILITY_BUFFER_RASTER_PASS_OUTPUT"
                }
                .into()],
                entry_point: Some(if fallback.0 {
                    "resolve_material_depth_fallback".into()
                } else {
                    "resolve_material_depth".into()
                }),
                targets: vec![],
                constants: vec![],
            }),
            ..default()
        }),

        fill_counts: pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some("meshlet_fill_counts_pipeline".into()),
            layout: vec![fill_counts_layout],
            shader: fill_counts,
            shader_defs: vec![if remap_1d_to_2d_dispatch_layout.is_some() {
                "MESHLET_2D_DISPATCH"
            } else {
                ""
            }
            .into()],
            ..default()
        }),

        remap_1d_to_2d_dispatch: remap_1d_to_2d_dispatch_layout.map(|layout| {
            pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
                label: Some("meshlet_remap_1d_to_2d_dispatch_pipeline".into()),
                layout: vec![layout],
                immediate_size: 4,
                shader: remap_1d_to_2d_dispatch,
                ..default()
            })
        }),

        mesh_raster_dispatch,
        meshlet_mesh_material,
    });
}

impl MeshletPipelines {
    /// Tessera: the pipeline sizing the mesh-shader raster's grid: `Some(None)` without mesh shaders, `None` while
    /// it is compiling.
    pub fn mesh_raster_dispatch(world: &World) -> Option<Option<&ComputePipeline>> {
        let pipeline_cache = world.get_resource::<PipelineCache>()?;
        let pipeline = world.get_resource::<Self>()?;
        match pipeline.mesh_raster_dispatch {
            Some(id) => Some(Some(pipeline_cache.get_compute_pipeline(id)?)),
            None => Some(None),
        }
    }

    pub fn get(
        world: &World,
    ) -> Option<(
        &ComputePipeline,
        &ComputePipeline,
        &ComputePipeline,
        &ComputePipeline,
        &ComputePipeline,
        &ComputePipeline,
        &ComputePipeline,
        &ComputePipeline,
        &ComputePipeline,
        &ComputePipeline,
        &ComputePipeline,
        &ComputePipeline,
        Option<&ComputePipeline>,
        Option<&ComputePipeline>,
        &RenderPipeline,
        &RenderPipeline,
        &RenderPipeline,
        &RenderPipeline,
        &RenderPipeline,
        &RenderPipeline,
        Option<&ComputePipeline>,
        &ComputePipeline,
    )> {
        let pipeline_cache = world.get_resource::<PipelineCache>()?;
        let pipeline = world.get_resource::<Self>()?;
        Some((
            pipeline_cache.get_compute_pipeline(pipeline.clear_visibility_buffer)?,
            pipeline_cache.get_compute_pipeline(pipeline.clear_visibility_buffer_shadow_view)?,
            pipeline_cache.get_compute_pipeline(pipeline.first_instance_cull)?,
            pipeline_cache.get_compute_pipeline(pipeline.second_instance_cull)?,
            pipeline_cache.get_compute_pipeline(pipeline.first_bvh_cull)?,
            pipeline_cache.get_compute_pipeline(pipeline.second_bvh_cull)?,
            pipeline_cache.get_compute_pipeline(pipeline.first_meshlet_cull)?,
            pipeline_cache.get_compute_pipeline(pipeline.second_meshlet_cull)?,
            pipeline_cache.get_compute_pipeline(pipeline.downsample_depth_first)?,
            pipeline_cache.get_compute_pipeline(pipeline.downsample_depth_second)?,
            pipeline_cache.get_compute_pipeline(pipeline.downsample_depth_first_shadow_view)?,
            pipeline_cache.get_compute_pipeline(pipeline.downsample_depth_second_shadow_view)?,
            // Tessera: none in the 32-bit fallback
            match pipeline.visibility_buffer_software_raster {
                Some(id) => Some(pipeline_cache.get_compute_pipeline(id)?),
                None => None,
            },
            match pipeline.visibility_buffer_software_raster_shadow_view {
                Some(id) => Some(pipeline_cache.get_compute_pipeline(id)?),
                None => None,
            },
            pipeline_cache.get_render_pipeline(pipeline.visibility_buffer_hardware_raster)?,
            pipeline_cache
                .get_render_pipeline(pipeline.visibility_buffer_hardware_raster_shadow_view)?,
            pipeline_cache.get_render_pipeline(
                pipeline.visibility_buffer_hardware_raster_shadow_view_unclipped,
            )?,
            pipeline_cache.get_render_pipeline(pipeline.resolve_depth)?,
            pipeline_cache.get_render_pipeline(pipeline.resolve_depth_shadow_view)?,
            pipeline_cache.get_render_pipeline(pipeline.resolve_material_depth)?,
            match pipeline.remap_1d_to_2d_dispatch {
                Some(id) => Some(pipeline_cache.get_compute_pipeline(id)?),
                None => None,
            },
            pipeline_cache.get_compute_pipeline(pipeline.fill_counts)?,
        ))
    }
}
