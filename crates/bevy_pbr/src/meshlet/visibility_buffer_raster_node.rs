use super::{
    pipelines::MeshletPipelines,
    raster_hooks::{HookView, MeshletRasterHookBins},
    resource_manager::{
        FallbackTargets, MeshletViewBindGroups, MeshletViewResources, ResourceManager,
    },
};
use crate::{LightEntity, ShadowView};
use bevy_color::LinearRgba;
use bevy_core_pipeline::prepass::PreviousViewUniformOffset;
use bevy_ecs::prelude::*;
use bevy_math::UVec2;
use bevy_render::{
    camera::ExtractedCamera,
    diagnostic::RecordDiagnostics,
    render_resource::*,
    renderer::{RenderContext, RenderDevice, ViewQuery},
    view::{ViewDepthStencilTexture, ViewUniformOffset},
};

///
/// Rasterize meshlets into a depth buffer, and optional visibility buffer + material depth buffer for shading passes.
// TODO: Reuse compute/render passes between logical passes where possible, as they're expensive
pub fn meshlet_visibility_buffer_raster(
    world: &World,
    view: ViewQuery<(
        &ExtractedCamera,
        &ViewDepthStencilTexture,
        &ViewUniformOffset,
        &PreviousViewUniformOffset,
        &MeshletViewBindGroups,
        &MeshletViewResources,
    )>,
    view_light_query: Query<(
        &ShadowView,
        &LightEntity,
        &ViewUniformOffset,
        &PreviousViewUniformOffset,
        &MeshletViewBindGroups,
        &MeshletViewResources,
    )>,
    resource_manager: Res<ResourceManager>,
    page_requests: Res<super::streaming::MeshletPageRequests>,
    meshlet_mesh_manager: Res<super::meshlet_mesh_manager::MeshletMeshManager>,
    mut ctx: RenderContext,
) {
    let (
        camera,
        view_depth,
        view_offset,
        previous_view_offset,
        meshlet_view_bind_groups,
        meshlet_view_resources,
    ) = view.into_inner();

    let Some((
        clear_visibility_buffer_pipeline,
        clear_visibility_buffer_shadow_view_pipeline,
        first_instance_cull_pipeline,
        second_instance_cull_pipeline,
        first_bvh_cull_pipeline,
        second_bvh_cull_pipeline,
        first_meshlet_cull_pipeline,
        second_meshlet_cull_pipeline,
        downsample_depth_first_pipeline,
        downsample_depth_second_pipeline,
        downsample_depth_first_shadow_view_pipeline,
        downsample_depth_second_shadow_view_pipeline,
        visibility_buffer_software_raster_pipeline,
        visibility_buffer_software_raster_shadow_view_pipeline,
        visibility_buffer_hardware_raster_pipeline,
        visibility_buffer_hardware_raster_shadow_view_pipeline,
        visibility_buffer_hardware_raster_shadow_view_unclipped_pipeline,
        resolve_depth_pipeline,
        resolve_depth_shadow_view_pipeline,
        resolve_material_depth_pipeline,
        remap_1d_to_2d_dispatch_pipeline,
        fill_counts_pipeline,
    )) = MeshletPipelines::get(world)
    else {
        return;
    };
    // Tessera: with mesh shaders, the pipeline sizing their grid and the grid's widest row (job 10)
    let Some(mesh_raster_dispatch) = MeshletPipelines::mesh_raster_dispatch(world) else {
        return;
    };
    let mesh_raster = mesh_raster_dispatch.map(|pipeline| {
        let limits = world.resource::<RenderDevice>().limits();
        (pipeline, limits.max_mesh_workgroups_per_dimension)
    });

    // Tessera: the 32-bit fallback's main view rasterizes into its own targets (`fallback_targets`); its pipeline
    // slots hold 32-bit pipelines (`init_meshlet_pipelines`)
    let fallback = meshlet_view_resources.fallback_targets.as_ref();
    // Tessera: the hook bins' raster pipelines for each kind of view (job 8), drawn with the view's hardware raster;
    // a bin whose pipeline isn't ready yet is left out
    let pipeline_cache = world.resource::<PipelineCache>();
    let hook_bins_resource = world.get_resource::<MeshletRasterHookBins>();
    // the passes that sort the hardware clusters by bin, once compiled
    let sort = hook_bins_resource.and_then(|bins| {
        let [offsets, scatter] = bins.sort?;
        Some(BinSort {
            offsets: pipeline_cache.get_compute_pipeline(offsets)?,
            scatter: pipeline_cache.get_compute_pipeline(scatter)?,
            bin_count: bins.bin_count,
            draw_args: &world.resource::<ResourceManager>().raster_bin_draw_args,
            software_dispatch: &world.resource::<ResourceManager>().raster_bin_software_dispatch,
            scatter_dispatch: &world.resource::<ResourceManager>().raster_bin_scatter_dispatch,
        })
    });
    // each bin's hardware pipeline for the view, and its software one (main view or shadow) when there is one
    let hook_bins = |view: HookView| -> Vec<HookBin> {
        if sort.is_none() {
            return Vec::new();
        }
        hook_bins_resource
            .map(|bins| {
                bins.bins
                    .iter()
                    .filter_map(|(bin, ids, software, bind_group)| {
                        Some(HookBin {
                            bin: *bin,
                            hardware: pipeline_cache.get_render_pipeline(ids[view as usize])?,
                            software: software.and_then(|ids| {
                                pipeline_cache.get_compute_pipeline(ids[(view != HookView::Main) as usize])
                            }),
                            material: bind_group,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let main_hook_bins = hook_bins(HookView::Main);

    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();

    ctx.command_encoder()
        .push_debug_group("meshlet_visibility_buffer_raster");
    let time_span =
        diagnostics.time_span(ctx.command_encoder(), "meshlet_visibility_buffer_raster");

    ctx.command_encoder().clear_buffer(
        &resource_manager.visibility_buffer_raster_cluster_prev_counts,
        0,
        None,
    );

    // Tessera: in the 32-bit fallback the first raster pass clears the main view's targets
    if fallback.is_none() {
        clear_visibility_buffer_pass(
            &mut ctx,
            &meshlet_view_bind_groups.clear_visibility_buffer,
            clear_visibility_buffer_pipeline,
            meshlet_view_resources.view_size,
        );
    }

    ctx.command_encoder().push_debug_group("meshlet_first_pass");
    first_cull(
        &mut ctx,
        meshlet_view_bind_groups,
        meshlet_view_resources,
        view_offset,
        previous_view_offset,
        first_instance_cull_pipeline,
        first_bvh_cull_pipeline,
        first_meshlet_cull_pipeline,
        remap_1d_to_2d_dispatch_pipeline,
    );
    raster_pass(
        true,
        &mut ctx,
        &meshlet_view_resources.visibility_buffer_software_raster_indirect_args,
        &meshlet_view_resources.visibility_buffer_hardware_raster_indirect_args,
        &meshlet_view_resources.dummy_render_target.default_view,
        meshlet_view_bind_groups,
        view_offset,
        visibility_buffer_software_raster_pipeline,
        visibility_buffer_hardware_raster_pipeline,
        fill_counts_pipeline,
        Some(camera),
        meshlet_view_resources.rightmost_slot,
        fallback,
        &main_hook_bins,
        sort.as_ref(),
        mesh_raster.map(|(pipeline, width)| {
            (pipeline, width, &meshlet_view_resources.visibility_buffer_mesh_raster_args)
        }),
    );
    ctx.command_encoder().pop_debug_group();

    meshlet_view_resources
        .depth_pyramid
        .downsample_depth_with_ctx(
            "downsample_depth",
            &mut ctx,
            meshlet_view_resources.view_size,
            &meshlet_view_bind_groups.downsample_depth,
            downsample_depth_first_pipeline,
            downsample_depth_second_pipeline,
        );

    ctx.command_encoder()
        .push_debug_group("meshlet_second_pass");
    second_cull(
        &mut ctx,
        meshlet_view_bind_groups,
        meshlet_view_resources,
        view_offset,
        previous_view_offset,
        second_instance_cull_pipeline,
        second_bvh_cull_pipeline,
        second_meshlet_cull_pipeline,
        remap_1d_to_2d_dispatch_pipeline,
    );
    raster_pass(
        false,
        &mut ctx,
        &meshlet_view_resources.visibility_buffer_software_raster_indirect_args,
        &meshlet_view_resources.visibility_buffer_hardware_raster_indirect_args,
        &meshlet_view_resources.dummy_render_target.default_view,
        meshlet_view_bind_groups,
        view_offset,
        visibility_buffer_software_raster_pipeline,
        visibility_buffer_hardware_raster_pipeline,
        fill_counts_pipeline,
        Some(camera),
        meshlet_view_resources.rightmost_slot,
        fallback,
        &main_hook_bins,
        sort.as_ref(),
        mesh_raster.map(|(pipeline, width)| {
            (pipeline, width, &meshlet_view_resources.visibility_buffer_mesh_raster_args)
        }),
    );
    ctx.command_encoder().pop_debug_group();

    resolve_depth(
        &mut ctx,
        view_depth.get_attachment(StoreOp::Store),
        meshlet_view_bind_groups,
        resolve_depth_pipeline,
        camera,
    );
    resolve_material_depth(
        &mut ctx,
        meshlet_view_resources,
        meshlet_view_bind_groups,
        resolve_material_depth_pipeline,
        camera,
    );
    meshlet_view_resources
        .depth_pyramid
        .downsample_depth_with_ctx(
            "downsample_depth",
            &mut ctx,
            meshlet_view_resources.view_size,
            &meshlet_view_bind_groups.downsample_depth,
            downsample_depth_first_pipeline,
            downsample_depth_second_pipeline,
        );
    ctx.command_encoder().pop_debug_group();
    time_span.end(ctx.command_encoder());

    for (
        shadow_view,
        light_type,
        view_offset,
        previous_view_offset,
        meshlet_view_bind_groups,
        meshlet_view_resources,
    ) in view_light_query.iter()
    {
        let shadow_visibility_buffer_hardware_raster_pipeline =
            if let LightEntity::Directional { .. } = light_type {
                visibility_buffer_hardware_raster_shadow_view_unclipped_pipeline
            } else {
                visibility_buffer_hardware_raster_shadow_view_pipeline
            };
        let shadow_hook_bins = hook_bins(if let LightEntity::Directional { .. } = light_type {
            HookView::ShadowUnclipped
        } else {
            HookView::Shadow
        });

        ctx.command_encoder().push_debug_group(&format!(
            "meshlet_visibility_buffer_raster: {}",
            shadow_view.pass_name
        ));
        let time_span_shadow =
            diagnostics.time_span(ctx.command_encoder(), shadow_view.pass_name.clone());

        clear_visibility_buffer_pass(
            &mut ctx,
            &meshlet_view_bind_groups.clear_visibility_buffer,
            clear_visibility_buffer_shadow_view_pipeline,
            meshlet_view_resources.view_size,
        );

        ctx.command_encoder().push_debug_group("meshlet_first_pass");
        first_cull(
            &mut ctx,
            meshlet_view_bind_groups,
            meshlet_view_resources,
            view_offset,
            previous_view_offset,
            first_instance_cull_pipeline,
            first_bvh_cull_pipeline,
            first_meshlet_cull_pipeline,
            remap_1d_to_2d_dispatch_pipeline,
        );
        raster_pass(
            true,
            &mut ctx,
            &meshlet_view_resources.visibility_buffer_software_raster_indirect_args,
            &meshlet_view_resources.visibility_buffer_hardware_raster_indirect_args,
            &meshlet_view_resources.dummy_render_target.default_view,
            meshlet_view_bind_groups,
            view_offset,
            visibility_buffer_software_raster_shadow_view_pipeline,
            shadow_visibility_buffer_hardware_raster_pipeline,
            fill_counts_pipeline,
            None,
            meshlet_view_resources.rightmost_slot,
            None,
            &shadow_hook_bins,
            sort.as_ref(),
            mesh_raster.map(|(pipeline, width)| {
                (pipeline, width, &meshlet_view_resources.visibility_buffer_mesh_raster_args)
            }),
        );
        ctx.command_encoder().pop_debug_group();

        meshlet_view_resources
            .depth_pyramid
            .downsample_depth_with_ctx(
                "downsample_depth",
                &mut ctx,
                meshlet_view_resources.view_size,
                &meshlet_view_bind_groups.downsample_depth,
                downsample_depth_first_shadow_view_pipeline,
                downsample_depth_second_shadow_view_pipeline,
            );

        ctx.command_encoder()
            .push_debug_group("meshlet_second_pass");
        second_cull(
            &mut ctx,
            meshlet_view_bind_groups,
            meshlet_view_resources,
            view_offset,
            previous_view_offset,
            second_instance_cull_pipeline,
            second_bvh_cull_pipeline,
            second_meshlet_cull_pipeline,
            remap_1d_to_2d_dispatch_pipeline,
        );
        raster_pass(
            false,
            &mut ctx,
            &meshlet_view_resources.visibility_buffer_software_raster_indirect_args,
            &meshlet_view_resources.visibility_buffer_hardware_raster_indirect_args,
            &meshlet_view_resources.dummy_render_target.default_view,
            meshlet_view_bind_groups,
            view_offset,
            visibility_buffer_software_raster_shadow_view_pipeline,
            shadow_visibility_buffer_hardware_raster_pipeline,
            fill_counts_pipeline,
            None,
            meshlet_view_resources.rightmost_slot,
            None,
            &shadow_hook_bins,
            sort.as_ref(),
            mesh_raster.map(|(pipeline, width)| {
                (pipeline, width, &meshlet_view_resources.visibility_buffer_mesh_raster_args)
            }),
        );
        ctx.command_encoder().pop_debug_group();

        resolve_depth(
            &mut ctx,
            shadow_view.depth_attachment.get_attachment(StoreOp::Store),
            meshlet_view_bind_groups,
            resolve_depth_shadow_view_pipeline,
            camera,
        );
        meshlet_view_resources
            .depth_pyramid
            .downsample_depth_with_ctx(
                "downsample_depth",
                &mut ctx,
                meshlet_view_resources.view_size,
                &meshlet_view_bind_groups.downsample_depth,
                downsample_depth_first_shadow_view_pipeline,
                downsample_depth_second_shadow_view_pipeline,
            );
        ctx.command_encoder().pop_debug_group();
        time_span_shadow.end(ctx.command_encoder());
    }

    // Tessera: the pages culling asked for so far this frame, to read back (`streaming.rs`)
    if let Some(readback) = page_requests.this_frame_buffer() {
        ctx.command_encoder().copy_buffer_to_buffer(
            &page_requests.requests,
            0,
            readback,
            0,
            readback.size(),
        );
    }
    if let Some(readback) = page_requests.usage_buffer() {
        let usage = meshlet_mesh_manager.meshlet_usage.buffer();
        ctx.command_encoder().copy_buffer_to_buffer(
            usage,
            0,
            readback,
            0,
            usage.size().min(readback.size()),
        );
    }
}

// TODO: Replace this with vkCmdClearColorImage once wgpu supports it
fn clear_visibility_buffer_pass(
    ctx: &mut RenderContext,
    clear_visibility_buffer_bind_group: &BindGroup,
    clear_visibility_buffer_pipeline: &ComputePipeline,
    view_size: UVec2,
) {
    let command_encoder = ctx.command_encoder();
    let mut clear_visibility_buffer_pass =
        command_encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("clear_visibility_buffer"),
            timestamp_writes: None,
        });
    clear_visibility_buffer_pass.set_pipeline(clear_visibility_buffer_pipeline);
    clear_visibility_buffer_pass.set_immediates(0, bytemuck::bytes_of(&view_size));
    clear_visibility_buffer_pass.set_bind_group(0, clear_visibility_buffer_bind_group, &[]);
    clear_visibility_buffer_pass.dispatch_workgroups(
        view_size.x.div_ceil(16),
        view_size.y.div_ceil(16),
        1,
    );
}

fn first_cull(
    ctx: &mut RenderContext,
    meshlet_view_bind_groups: &MeshletViewBindGroups,
    meshlet_view_resources: &MeshletViewResources,
    view_offset: &ViewUniformOffset,
    previous_view_offset: &PreviousViewUniformOffset,
    first_instance_cull_pipeline: &ComputePipeline,
    first_bvh_cull_pipeline: &ComputePipeline,
    first_meshlet_cull_pipeline: &ComputePipeline,
    remap_1d_to_2d_pipeline: Option<&ComputePipeline>,
) {
    let workgroups = meshlet_view_resources.scene_instance_count.div_ceil(128);
    cull_pass(
        "meshlet_first_instance_cull",
        ctx,
        &meshlet_view_bind_groups.first_instance_cull,
        view_offset,
        previous_view_offset,
        first_instance_cull_pipeline,
        &[meshlet_view_resources.scene_instance_count],
    )
    .dispatch_workgroups(workgroups, 1, 1);

    ctx.command_encoder()
        .push_debug_group("meshlet_first_bvh_cull");
    let mut ping = true;
    for _ in 0..meshlet_view_resources.max_bvh_depth {
        cull_pass(
            "meshlet_first_bvh_cull_dispatch",
            ctx,
            if ping {
                &meshlet_view_bind_groups.first_bvh_cull_ping
            } else {
                &meshlet_view_bind_groups.first_bvh_cull_pong
            },
            view_offset,
            previous_view_offset,
            first_bvh_cull_pipeline,
            &[ping as u32, meshlet_view_resources.rightmost_slot],
        )
        .dispatch_workgroups_indirect(
            if ping {
                &meshlet_view_resources.first_bvh_cull_dispatch_front
            } else {
                &meshlet_view_resources.first_bvh_cull_dispatch_back
            },
            0,
        );
        ctx.command_encoder().clear_buffer(
            if ping {
                &meshlet_view_resources.first_bvh_cull_count_front
            } else {
                &meshlet_view_resources.first_bvh_cull_count_back
            },
            0,
            Some(4),
        );
        ctx.command_encoder().clear_buffer(
            if ping {
                &meshlet_view_resources.first_bvh_cull_dispatch_front
            } else {
                &meshlet_view_resources.first_bvh_cull_dispatch_back
            },
            0,
            Some(4),
        );
        ping = !ping;
    }
    ctx.command_encoder().pop_debug_group();

    let mut pass = cull_pass(
        "meshlet_first_meshlet_cull",
        ctx,
        &meshlet_view_bind_groups.first_meshlet_cull,
        view_offset,
        previous_view_offset,
        first_meshlet_cull_pipeline,
        &[meshlet_view_resources.rightmost_slot],
    );
    pass.dispatch_workgroups_indirect(&meshlet_view_resources.front_meshlet_cull_dispatch, 0);
    remap_1d_to_2d(
        pass,
        remap_1d_to_2d_pipeline,
        meshlet_view_bind_groups.remap_1d_to_2d_dispatch.as_ref(),
    );
}

fn second_cull(
    ctx: &mut RenderContext,
    meshlet_view_bind_groups: &MeshletViewBindGroups,
    meshlet_view_resources: &MeshletViewResources,
    view_offset: &ViewUniformOffset,
    previous_view_offset: &PreviousViewUniformOffset,
    second_instance_cull_pipeline: &ComputePipeline,
    second_bvh_cull_pipeline: &ComputePipeline,
    second_meshlet_cull_pipeline: &ComputePipeline,
    remap_1d_to_2d_pipeline: Option<&ComputePipeline>,
) {
    cull_pass(
        "meshlet_second_instance_cull",
        ctx,
        &meshlet_view_bind_groups.second_instance_cull,
        view_offset,
        previous_view_offset,
        second_instance_cull_pipeline,
        &[meshlet_view_resources.scene_instance_count],
    )
    .dispatch_workgroups_indirect(&meshlet_view_resources.second_pass_dispatch, 0);

    ctx.command_encoder()
        .push_debug_group("meshlet_second_bvh_cull");
    let mut ping = true;
    for _ in 0..meshlet_view_resources.max_bvh_depth {
        cull_pass(
            "meshlet_second_bvh_cull_dispatch",
            ctx,
            if ping {
                &meshlet_view_bind_groups.second_bvh_cull_ping
            } else {
                &meshlet_view_bind_groups.second_bvh_cull_pong
            },
            view_offset,
            previous_view_offset,
            second_bvh_cull_pipeline,
            &[ping as u32, meshlet_view_resources.rightmost_slot],
        )
        .dispatch_workgroups_indirect(
            if ping {
                &meshlet_view_resources.second_bvh_cull_dispatch_front
            } else {
                &meshlet_view_resources.second_bvh_cull_dispatch_back
            },
            0,
        );
        ping = !ping;
    }
    ctx.command_encoder().pop_debug_group();

    let mut pass = cull_pass(
        "meshlet_second_meshlet_cull",
        ctx,
        &meshlet_view_bind_groups.second_meshlet_cull,
        view_offset,
        previous_view_offset,
        second_meshlet_cull_pipeline,
        &[meshlet_view_resources.rightmost_slot],
    );
    pass.dispatch_workgroups_indirect(&meshlet_view_resources.back_meshlet_cull_dispatch, 0);
    remap_1d_to_2d(
        pass,
        remap_1d_to_2d_pipeline,
        meshlet_view_bind_groups.remap_1d_to_2d_dispatch.as_ref(),
    );
}

fn cull_pass<'a>(
    label: &'static str,
    ctx: &'a mut RenderContext,
    bind_group: &'a BindGroup,
    view_offset: &'a ViewUniformOffset,
    previous_view_offset: &'a PreviousViewUniformOffset,
    pipeline: &'a ComputePipeline,
    immediates: &[u32],
) -> ComputePass<'a> {
    let command_encoder = ctx.command_encoder();
    let mut pass = command_encoder.begin_compute_pass(&ComputePassDescriptor {
        label: Some(label),
        timestamp_writes: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(
        0,
        bind_group,
        &[view_offset.offset, previous_view_offset.offset],
    );
    pass.set_immediates(0, bytemuck::cast_slice(immediates));
    pass
}

fn remap_1d_to_2d(
    mut pass: ComputePass,
    pipeline: Option<&ComputePipeline>,
    bind_group: Option<&BindGroup>,
) {
    if let (Some(pipeline), Some(bind_group)) = (pipeline, bind_group) {
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bind_group, &[]);
        pass.dispatch_workgroups(1, 1, 1);
    }
}

fn raster_pass(
    first_pass: bool,
    ctx: &mut RenderContext,
    visibility_buffer_software_raster_indirect_args: &Buffer,
    visibility_buffer_hardware_raster_indirect_args: &Buffer,
    dummy_render_target: &TextureView,
    meshlet_view_bind_groups: &MeshletViewBindGroups,
    view_offset: &ViewUniformOffset,
    visibility_buffer_software_raster_pipeline: Option<&ComputePipeline>,
    visibility_buffer_hardware_raster_pipeline: &RenderPipeline,
    fill_counts_pipeline: &ComputePipeline,
    camera: Option<&ExtractedCamera>,
    raster_cluster_rightmost_slot: u32,
    fallback: Option<&FallbackTargets>,
    hook_bins: &[HookBin],
    sort: Option<&BinSort>,
    mesh_raster: Option<(&ComputePipeline, u32, &Buffer)>,
) {
    // Tessera: sort this pass's hardware clusters by raster bin, for the bins' draws (`raster_bins.wesl`); whenever
    // there are bins, as this also resets the counts `cull_clusters` keeps
    if let Some(sort) = sort.filter(|sort| sort.bin_count > 0) {
        let mut pass = ctx
            .command_encoder()
            .begin_compute_pass(&ComputePassDescriptor {
                label: Some("raster_bins"),
                timestamp_writes: None,
            });
        let mesh_row = mesh_raster.map_or(0, |(_, width, _)| width);
        let immediates = [raster_cluster_rightmost_slot, sort.bin_count, mesh_row];
        for (pipeline, indirect) in [(sort.offsets, false), (sort.scatter, true)] {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &meshlet_view_bind_groups.raster_bins[indirect as usize], &[]);
            pass.set_immediates(0, bytemuck::cast_slice(&immediates));
            if indirect {
                pass.dispatch_workgroups_indirect(sort.scatter_dispatch, 0);
            } else {
                pass.dispatch_workgroups(1, 1, 1);
            }
        }
    }

    // Tessera: no software rasterizer in the 32-bit fallback (every cluster goes to the hardware one)
    if let Some(visibility_buffer_software_raster_pipeline) =
        visibility_buffer_software_raster_pipeline
    {
        let mut software_pass =
            ctx.command_encoder()
                .begin_compute_pass(&ComputePassDescriptor {
                    label: Some(if first_pass {
                        "raster_software_first"
                    } else {
                        "raster_software_second"
                    }),
                    timestamp_writes: None,
                });
        software_pass.set_pipeline(visibility_buffer_software_raster_pipeline);
        software_pass.set_bind_group(
            0,
            &meshlet_view_bind_groups.visibility_buffer_raster,
            &[view_offset.offset],
        );
        software_pass
            .dispatch_workgroups_indirect(visibility_buffer_software_raster_indirect_args, 0);
        drop(software_pass);
    }

    // Tessera: each hook bin's software rasterizer, over its own small clusters (`raster_hooks.wesl`)
    if let (Some(sort), false) = (sort, hook_bins.is_empty()) {
        let mut pass = ctx
            .command_encoder()
            .begin_compute_pass(&ComputePassDescriptor {
                label: Some("raster_software_hooks"),
                timestamp_writes: None,
            });
        for hook_bin in hook_bins {
            let Some(pipeline) = hook_bin.software else { continue };
            pass.set_pipeline(pipeline);
            pass.set_bind_group(
                0,
                &meshlet_view_bind_groups.visibility_buffer_raster,
                &[view_offset.offset],
            );
            pass.set_bind_group(1, hook_bin.material, &[]);
            pass.dispatch_workgroups_indirect(sort.software_dispatch, hook_bin.bin as u64 * 12);
        }
    }

    // Tessera: with mesh shaders, their grid for this pass's large clusters (`mesh_raster_dispatch.wesl`)
    if let (Some((pipeline, width, _)), Some(bind_group)) =
        (mesh_raster, &meshlet_view_bind_groups.mesh_raster_dispatch)
    {
        let mut pass = ctx
            .command_encoder()
            .begin_compute_pass(&ComputePassDescriptor {
                label: Some("mesh_raster_dispatch"),
                timestamp_writes: None,
            });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bind_group, &[]);
        pass.set_immediates(0, &width.to_le_bytes());
        pass.dispatch_workgroups(1, 1, 1);
    }

    // Tessera: in the 32-bit fallback the main view writes ids (`u32::MAX` where nothing is drawn), depth bits and
    // depth (cleared by the first pass, kept for the second) instead of atomics into the visibility buffer
    let target = |view, clear: f64| {
        Some(RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: Operations {
                load: if first_pass {
                    LoadOp::Clear(wgpu_types::Color { r: clear, g: 0.0, b: 0.0, a: 0.0 })
                } else {
                    LoadOp::Load
                },
                store: StoreOp::Store,
            },
        })
    };
    let fallback_attachments = fallback.map(|fallback| {
        [
            target(&fallback.ids.default_view, u32::MAX as f64),
            target(&fallback.depth_bits.default_view, 0.0),
        ]
    });
    let dummy_attachment = [Some(RenderPassColorAttachment {
        view: dummy_render_target,
        depth_slice: None,
        resolve_target: None,
        ops: Operations {
            load: LoadOp::Clear(LinearRgba::BLACK.into()),
            store: StoreOp::Discard,
        },
    })];
    let mut hardware_pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some(if first_pass {
            "raster_hardware_first"
        } else {
            "raster_hardware_second"
        }),
        color_attachments: match &fallback_attachments {
            Some(attachments) => attachments,
            None => &dummy_attachment,
        },
        depth_stencil_attachment: fallback.map(|fallback| RenderPassDepthStencilAttachment {
            view: &fallback.depth.default_view,
            depth_ops: Some(Operations {
                load: if first_pass { LoadOp::Clear(0.0) } else { LoadOp::Load },
                store: StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    if let Some(viewport) = camera.and_then(|camera| camera.viewport.as_ref()) {
        hardware_pass.set_camera_viewport(viewport);
    }
    hardware_pass.set_render_pipeline(visibility_buffer_hardware_raster_pipeline);
    hardware_pass.set_immediates(0, &raster_cluster_rightmost_slot.to_le_bytes());
    hardware_pass.set_bind_group(
        0,
        &meshlet_view_bind_groups.visibility_buffer_raster,
        &[view_offset.offset],
    );
    // Tessera: one mesh workgroup per large cluster with mesh shaders, otherwise 384 vertices each
    match mesh_raster {
        Some((_, _, args)) => hardware_pass.draw_mesh_tasks_indirect(args, 0),
        None => hardware_pass.draw_indirect(visibility_buffer_hardware_raster_indirect_args, 0),
    }
    // Tessera: each hook bin draws its own clusters (`raster_hooks.wesl`)
    for HookBin { bin, hardware: pipeline, material: material_bind_group, .. } in hook_bins {
        hardware_pass.set_render_pipeline(pipeline);
        hardware_pass.set_immediates(0, &raster_cluster_rightmost_slot.to_le_bytes());
        hardware_pass.set_bind_group(
            0,
            &meshlet_view_bind_groups.visibility_buffer_raster,
            &[view_offset.offset],
        );
        hardware_pass.set_bind_group(1, material_bind_group, &[]);
        if let Some(sort) = sort {
            let args = *bin as u64 * 16;
            if mesh_raster.is_some() {
                hardware_pass.draw_mesh_tasks_indirect(sort.draw_args, args);
            } else {
                hardware_pass.draw_indirect(sort.draw_args, args);
            }
        }
    }
    drop(hardware_pass);

    let mut fill_counts_pass = ctx
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor {
            label: Some("fill_counts"),
            timestamp_writes: None,
        });
    fill_counts_pass.set_pipeline(fill_counts_pipeline);
    fill_counts_pass.set_bind_group(0, &meshlet_view_bind_groups.fill_counts, &[]);
    fill_counts_pass.dispatch_workgroups(1, 1, 1);
}

fn resolve_depth(
    ctx: &mut RenderContext,
    depth_stencil_attachment: RenderPassDepthStencilAttachment,
    meshlet_view_bind_groups: &MeshletViewBindGroups,
    resolve_depth_pipeline: &RenderPipeline,
    camera: &ExtractedCamera,
) {
    let mut resolve_pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("resolve_depth"),
        color_attachments: &[],
        depth_stencil_attachment: Some(depth_stencil_attachment),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    if let Some(viewport) = &camera.viewport {
        resolve_pass.set_camera_viewport(viewport);
    }
    resolve_pass.set_render_pipeline(resolve_depth_pipeline);
    resolve_pass.set_bind_group(0, &meshlet_view_bind_groups.resolve_depth, &[]);
    resolve_pass.draw(0..3, 0..1);
}

fn resolve_material_depth(
    ctx: &mut RenderContext,
    meshlet_view_resources: &MeshletViewResources,
    meshlet_view_bind_groups: &MeshletViewBindGroups,
    resolve_material_depth_pipeline: &RenderPipeline,
    camera: &ExtractedCamera,
) {
    if let (Some(material_depth), Some(resolve_material_depth_bind_group)) = (
        meshlet_view_resources.material_depth.as_ref(),
        meshlet_view_bind_groups.resolve_material_depth.as_ref(),
    ) {
        let mut resolve_pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some("resolve_material_depth"),
            color_attachments: &[],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &material_depth.default_view,
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(0.0),
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if let Some(viewport) = &camera.viewport {
            resolve_pass.set_camera_viewport(viewport);
        }
        resolve_pass.set_render_pipeline(resolve_material_depth_pipeline);
        resolve_pass.set_bind_group(0, resolve_material_depth_bind_group, &[]);
        resolve_pass.draw(0..3, 0..1);
    }
}

/// Tessera: the passes that sort the clusters by raster bin, and the buffers the bins' draws and dispatches read.
struct BinSort<'a> {
    offsets: &'a ComputePipeline,
    scatter: &'a ComputePipeline,
    bin_count: u32,
    draw_args: &'a Buffer,
    software_dispatch: &'a Buffer,
    scatter_dispatch: &'a Buffer,
}

/// Tessera: a hook bin's raster pipelines for a view, and its material's bind group.
struct HookBin<'a> {
    bin: u32,
    hardware: &'a RenderPipeline,
    software: Option<&'a ComputePipeline>,
    material: &'a BindGroup,
}
