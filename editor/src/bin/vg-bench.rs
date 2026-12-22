//! Tessera's instance benchmark: `vg-bench COUNT` places COUNT copies of a small baked test mesh on a grid, with a
//! camera and a shadowed sun (so five views: the camera and four cascades), runs headless and prints the CPU time the
//! meshlet systems take per frame (`MeshletCpuTimes`): with nothing moving, with 1% of the copies moving, with
//! 1% replaced each frame (despawned, and spawned anew with another material), and with nothing moving and the camera
//! close up among the copies (many large clusters). Beside it, the graphics card's own time for culling and rasterizing
//! the camera's view and the sun's four, where the card can time them. `vg-bench COUNT BUDGET` streams with
//! a page budget of BUDGET bytes (Tessera job 9; without it, every page is loaded). Add `fallback` for the 32-bit
//! fallback and `mesh` for mesh shaders (job 10). Ends with what is on the GPU (`MeshletStreamingStats`).
use bevy::camera::RenderTarget;
use bevy::diagnostic::DiagnosticsStore;
use bevy::pbr::experimental::meshlet::{
    MeshletCpuTimes, MeshletMesh, MeshletMesh3d, MeshletMeshShaders, MeshletPlugin, MeshletStreamingStats,
    MESHLET_DEFAULT_VERTEX_POSITION_QUANTIZATION_FACTOR,
};
use bevy::light::DirectionalLightShadowMap;
use bevy::prelude::*;
use bevy::render::diagnostic::RenderDiagnosticsPlugin;
use bevy::render::pipelined_rendering::PipelinedRenderingPlugin;
use bevy::render::render_resource::TextureFormat;
use bevy::render::RenderApp;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use std::time::{Duration, Instant};

const WARMUP: u32 = 20;

/// The copies that move in the second half (every 100th).
#[derive(Component)]
struct Mover(Vec3);

/// What the copies do: 0 nothing, 1 the movers move, 2 the movers are replaced each frame, 3 nothing
/// with the camera close up.
#[derive(Resource)]
struct Phase(u8);

/// The mesh and the two materials, for respawning.
#[derive(Resource)]
struct Parts(Handle<MeshletMesh>, [Handle<StandardMaterial>; 2]);

fn main() -> AppExit {
    let count: u32 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(10_000);
    let page_budget: Option<u64> = std::env::args().nth(2).and_then(|a| a.parse().ok());
    let fallback = std::env::args().any(|a| a == "fallback");
    let mesh_shaders = std::env::args().any(|a| a == "mesh");
    let mut app = App::new();
    let mut render = beverly::gpu::render_plugin(&mut app);
    // no measured frame draws without a pipeline that is still compiling
    render.synchronous_pipeline_compilation = true;
    let caps = app.world().resource::<beverly::gpu::GpuCaps>().clone();
    let supported = if fallback { caps.virtual_geometry_fallback() } else { caps.virtual_geometry() };
    if !supported {
        println!("{}: no virtual geometry", caps.name);
        return AppExit::from_code(2);
    }
    // a software renderer takes most of a second for a full HD frame with full shadow maps
    let (width, height, shadow_map, measured) = if caps.kind == "Cpu" { (640, 360, 512, 20) } else { (1920, 1080, 2048, 60) };
    app.add_plugins((
        DefaultPlugins
            .set(render)
            .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
            .disable::<WinitPlugin>()
            // the render world's resources are read straight after each update
            .disable::<PipelinedRenderingPlugin>(),
        // one mesh-shader row (up to 65,535) short of 2^22: a mesh draw takes at most 2^22 workgroups
        MeshletPlugin { cluster_buffer_slots: (1 << 22) - (1 << 16), supported, fallback, page_budget, mesh_shaders },
        RenderDiagnosticsPlugin,
    ))
    .insert_resource(Phase(0))
    .insert_resource(DirectionalLightShadowMap { size: shadow_map })
    .add_systems(Startup, move |mut commands: Commands, mut meshlets: ResMut<Assets<MeshletMesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>| {
        let mesh = tessera::test_mesh::test_mesh(3, 1);
        let mesh = meshlets.add(MeshletMesh::from_mesh(&mesh, MESHLET_DEFAULT_VERTEX_POSITION_QUANTIZATION_FACTOR).expect("bake"));
        let material = materials.add(StandardMaterial::default());
        commands.insert_resource(Parts(mesh.clone(), [material.clone(), materials.add(StandardMaterial { base_color: Color::srgb(0.2, 0.4, 0.9), ..default() })]));
        let target = images.add(Image::new_target_texture(width, height, TextureFormat::Rgba8UnormSrgb, None));
        let side = (count as f32).sqrt().ceil() as u32;
        let half = side as f32 * 1.5;
        commands.spawn((Camera3d::default(), RenderTarget::Image(target.into()), Msaa::Off, Transform::from_xyz(-half, 20.0, -half).looking_at(Vec3::ZERO, Vec3::Y)));
        commands.spawn((DirectionalLight { shadow_maps_enabled: true, ..default() }, Transform::from_xyz(1.0, 2.0, 1.5).looking_at(Vec3::ZERO, Vec3::Y)));
        for i in 0..count {
            let at = Vec3::new((i % side) as f32 * 3.0 - half, 0.0, (i / side) as f32 * 3.0 - half);
            let mut e = commands.spawn((MeshletMesh3d(mesh.clone()), MeshMaterial3d(material.clone()), Transform::from_translation(at)));
            if i % 100 == 0 {
                e.insert(Mover(at));
            }
        }
    })
    .add_systems(Update, move |phase: Res<Phase>, time: Res<Time>, parts: Res<Parts>, mut flip: Local<usize>, mut commands: Commands, mut movers: Query<(Entity, &Mover, &mut Transform)>, mut camera: Single<&mut Transform, (With<Camera3d>, Without<Mover>)>| {
        if phase.0 == 3 {
            // between four copies in the middle of the grid, at their height, looking along the diagonal
            let side = (count as f32).sqrt().ceil();
            let middle = (side / 2.0).floor() * 3.0 - side * 1.5 + 1.5;
            **camera = Transform::from_xyz(middle, 0.5, middle).looking_to(Vec3::new(1.0, -0.1, 0.7), Vec3::Y);
        }
        *flip += 1;
        for (e, m, mut t) in &mut movers {
            match phase.0 {
                1 => t.translation = m.0 + Vec3::Y * time.elapsed_secs().sin(),
                2 => {
                    commands.entity(e).despawn();
                    commands.spawn((MeshletMesh3d(parts.0.clone()), MeshMaterial3d(parts.1[*flip % 2].clone()), Transform::from_translation(m.0), Mover(m.0)));
                }
                _ => {}
            }
        }
    });
    app.finish();
    app.cleanup();

    println!(
        "{} copies, {} ({}), {}, {}, page budget {page_budget:?}; ms per frame, {width}x{height}, shadow maps {shadow_map}, average of {measured} frames:",
        count, caps.name, caps.backend, if fallback { "32-bit fallback" } else { "full path" }, if mesh_shaders { "mesh shaders" } else { "vertex shaders" }
    );
    println!("{:<11} {:>8} {:>8} {:>10} {:>11} {:>8} {:>8} {:>10} {:>11}", "", "extract", "queue", "resources", "bind groups", "total", "frame", "GPU camera", "GPU shadows");
    for (label, phase) in [("static", 0), ("1% moving", 1), ("1% replaced", 2), ("close up", 3)] {
        app.world_mut().resource_mut::<Phase>().0 = phase;
        for _ in 0..WARMUP {
            app.update();
        }
        for d in app.world_mut().resource_mut::<DiagnosticsStore>().iter_mut() {
            d.clear_history();
        }
        let mut sum = MeshletCpuTimes::default();
        let mut frame = Duration::ZERO;
        for _ in 0..measured {
            let start = Instant::now();
            app.update();
            frame += start.elapsed();
            let t = app.sub_app(RenderApp).world().resource::<MeshletCpuTimes>();
            sum.extract += t.extract;
            sum.queue += t.queue;
            sum.prepare_resources += t.prepare_resources;
            sum.prepare_bind_groups += t.prepare_bind_groups;
        }
        let ms = |d: Duration| d.as_secs_f64() * 1000.0 / measured as f64;
        let total = sum.extract + sum.queue + sum.prepare_resources + sum.prepare_bind_groups;
        // the card's times arrive some frames late, so they average over the frames that did
        let store = app.world().resource::<DiagnosticsStore>();
        let gpu = |pass: &str| -> Option<f64> {
            let spans = store.iter().filter(|d| d.path().as_str().starts_with(&format!("render/{pass}")) && d.path().as_str().ends_with("/elapsed_gpu"));
            spans.filter_map(|d| d.average()).reduce(|a, b| a + b)
        };
        let shown = |ms: Option<f64>| ms.map_or("-".into(), |ms| format!("{ms:.3}"));
        println!(
            "{label:<11} {:>8.3} {:>8.3} {:>10.3} {:>11.3} {:>8.3} {:>8.1} {:>10} {:>11}",
            ms(sum.extract), ms(sum.queue), ms(sum.prepare_resources), ms(sum.prepare_bind_groups), ms(total), ms(frame),
            shown(gpu("meshlet_visibility_buffer_raster")), shown(gpu("shadow_directional_light"))
        );
    }
    if mesh_shaders && !app.sub_app(RenderApp).world().get_resource::<MeshletMeshShaders>().is_some_and(|m| m.0) {
        println!("the mesh shaders weren't used");
        return AppExit::from_code(1);
    }
    let stats = *app.sub_app(RenderApp).world().resource::<MeshletStreamingStats>();
    println!(
        "on the GPU: {} bytes of page data in {} pages ({} dropped), {} always resident for the meshes, {} for the cluster slots",
        stats.loaded_page_bytes, stats.loaded_pages, stats.dropped_pages, stats.resident_bytes, stats.cluster_slot_bytes
    );
    AppExit::Success
}
