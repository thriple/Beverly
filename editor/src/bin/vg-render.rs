//! Tessera's render check: bakes the test mesh (`tessera::test_mesh`) into a meshlet mesh, draws it with Bevy's
//! virtual geometry and saves a screenshot. `vg-render [OUT.png] [CASE] [fallback]` (default
//! `test-output/tessera/test-mesh.png`; `fallback` draws with the 32-bit fallback).
//! Exits with 2 when the card can't run virtual geometry (`GpuCaps::virtual_geometry`), 1 when the screenshot fails.
//! CASE checks that the app keeps running, drawing no meshlet meshes, where Bevy exited: `unsupported` (the plugin is
//! told the card can't), `msaa` (the camera has MSAA), `device` (the render device is made without 64-bit texture
//! atomics). `grid` draws `tessera::test_mesh::jittered_grid` flat and unlit, all through the software rasterizer, and
//! fails (exit 1) if any background pixel shows inside it: a crack where two triangles share an edge. `tiling` draws a
//! mipmapped checker tiled 8 times on a plane seen at a grazing angle, as a meshlet mesh and as an ordinary mesh (each
//! by its own camera into its own image; the picture shows them side by side), and fails if they differ by more than
//! `TILING_MAX_DIFF`: the meshlet pass's texture gradients must follow the UV transform, or it picks the wrong mip
//! level. `colors` compares the same way a plane whose vertex colours run red to green across and blue down it, and
//! `uv1` one whose second UV set tiles the checker 4 times (the first doesn't), with the texture on that set: the
//! meshlet pass must use the second set and its own gradients. The raster hooks (Tessera job 8): each draws the
//! `grid` with a material whose shader is written as main's `shaders` feature writes one (`beverly::shader`'s header
//! and prelude) with `MESHLET_RASTER_STAGE` appended. `hooks`: its vertex offset is zero, so its clusters go to its
//! bin's hardware raster pipeline and must draw the grid without a crack. `mask`: its alpha mask cuts away everything
//! left of x = 0, so the left half of the picture must be empty and the right half whole. `reach`: the grid stands
//! out of view below the camera and its vertex offset lifts it into view, so it shows only if the offset runs and the
//! culling grew its bounds by the declared reach. `shadow`: the `mask` grid in front of an ordinary lit wall, with a
//! sun from up and to the right, so its shadow falls down and to the left: the cut-away half must cast none, so no
//! wall pixel far to the left may be in shadow (and some to the right must be). `moved` compares, as `tiling` does, a
//! lit plane under a point light: as a meshlet mesh whose vertex offset tilts it up, and as an ordinary mesh tilted
//! the same way on the CPU (its normals left as they were, as the hooks leave them): the meshlet material pass must
//! shade the moved surface. `bins`: two half-size grids at x = ±0.6, each with a material of its own that cuts away its
//! outer half, so each raster bin draws only its own clusters: only the two inner halves may show. `deferred` is `mask`
//! with a deferred camera and material: the meshlet deferred pass must draw masked materials with hooks.
//! `deferred-lit` compares, as `tiling` does, a lit plane under a point light on deferred cameras (no hooks): deferred
//! lighting must light a meshlet mesh as it lights an ordinary one (it once didn't, when Bevy's own prepass happened to
//! run after the meshlet one and cleared its G-buffer). `moved-deferred` is `moved` on deferred cameras.
//! `stand-ins` is `draw` with a page budget of 0, so only the test mesh's root page loads: its coarsest meshlets must
//! draw in place of the pages that didn't (streaming, job 9), or nothing shows this close. `streaming` is `draw` with
//! a budget the whole mesh fits in: it starts from the root page and the pages the view asks for stream in, so once
//! settled it must look like `draw`: it compares itself with `draw.png` beside its own picture, when there is one.
//! `evict` is `streaming` with a budget of `EVICT_BUDGET`, enough for one side of the test mesh at full detail but not
//! both: the mesh starts turned away and turns back at frame `EVICT_TURN`, so it can only look like `draw` if pages
//! of the far side were dropped to make room (and it fails if none were, or the budget was overrun). Its shots in the
//! frames after the turn must show the near side coarser first, while its pages stream in.
//! A last argument `mesh` draws the large clusters with mesh shaders (Tessera job 10): it fails if they weren't used,
//! and a picture whose file is named `mesh-NAME` must match `NAME` beside it, the same case drawn by the vertex
//! pipeline, pixel for pixel (`streaming` and `evict` still compare with `draw.png`).
use beverly::gpu::GpuCaps;
use bevy::pbr::experimental::meshlet::{
    MeshletMesh, MeshletMesh3d, MeshletMeshShaders, MeshletPlugin, MeshletRasterHooks, MeshletStreamingStats,
    MESHLET_DEFAULT_VERTEX_POSITION_QUANTIZATION_FACTOR,
    MESHLET_RASTER_IMPORTS, MESHLET_RASTER_STAGE,
};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::render::render_resource::AsBindGroup;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// `evict`: the page budget (bytes; the `draw` view needs 6,681,720, both sides of the mesh 7,249,688) and the frame
/// the mesh turns back to face the camera
const EVICT_BUDGET: u64 = 6_900_000;
const EVICT_TURN: u32 = 100;
/// `evict`: the frames after the turn shot to see the side now facing the camera stream in (every `EARLY_EVERY`
/// frames, `EARLY_SHOTS` of them); at least one must differ from `draw` by more than `EARLY_MIN_DIFF` per channel,
/// drawn coarser while its pages load.
const EARLY_EVERY: u32 = 2;
const EARLY_SHOTS: u32 = 15;
const EARLY_MIN_DIFF: f32 = 0.1;

/// The render world's streaming numbers, copied out each frame for the checks.
#[derive(Resource, Clone, Default)]
struct StreamStats(Arc<Mutex<MeshletStreamingStats>>);

/// Whether the render world drew the large clusters with mesh shaders (`mesh`).
#[derive(Resource, Clone, Default)]
struct MeshUsed(Arc<std::sync::atomic::AtomicBool>);

/// Frames drawn before the screenshot: the pipelines compile in the background first (on lavapipe 30 frames
/// were still black), and the culling needs last frame's depth.
const SETTLE_FRAMES: u32 = 300;

/// The raster hook cases: a material with a hooks shader and its settings, as main's `shaders` feature makes one.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct HookTest {
    #[uniform(100)]
    values: beverly::shader::Values,
    hooks: MeshletRasterHooks,
}

impl MaterialExtension for HookTest {
    fn meshlet_raster_hooks(&self) -> Option<MeshletRasterHooks> {
        Some(self.hooks.clone())
    }
}

/// The hooks shader of a raster hook case, in main's form: the fork's imports, its header and hooks, main's prelude and
/// the fork's stage.
fn hook_shader(case: &str) -> String {
    let (header, hooks) = match case {
        "bins-left" => ("// @raster alpha_mask\n", "fn alpha_mask(world: vec3<f32>, uv: vec2<f32>) -> f32 {\n    return select(1.0, 0.0, world.x < -0.6);\n}\n"),
        "bins-right" => ("// @raster alpha_mask\n", "fn alpha_mask(world: vec3<f32>, uv: vec2<f32>) -> f32 {\n    return select(1.0, 0.0, world.x > 0.6);\n}\n"),
        "mask" | "shadow" | "deferred" => ("// @raster alpha_mask\n", "fn alpha_mask(world: vec3<f32>, uv: vec2<f32>) -> f32 {\n    return select(1.0, 0.0, world.x < 0.0);\n}\n"),
        "reach" => (
            "// @setting lift \"Lift\" 0..5 = 2.6\n// @raster vertex_offset 2.6\n",
            "fn vertex_offset(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {\n    return vec3<f32>(0.0, setting_lift(), 0.0);\n}\n",
        ),
        "moved" => ("// @raster vertex_offset 0.4\n", MOVED_SHADER),
        _ => ("// @raster vertex_offset 0.5\n", "fn vertex_offset(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {\n    return vec3<f32>(0.0);\n}\n"),
    };
    let src = format!("{header}{hooks}");
    let parsed = beverly::shader::parse(&src).expect("hook test header");
    // Stands in for a change main's `shaders` must make (Tessera job 8 part 3, see JOBS.md): the meshlet material pass
    // compiles the hooks shader to call its `vertex_offset`, so main's vertex stages stay out of it
    let prelude = beverly::shader::prelude(&parsed)
        .replace("@if(!PREPASS_PIPELINE)\n@vertex", "@if(!PREPASS_PIPELINE && !MESHLET_MESH_MATERIAL_PASS)\n@vertex")
        .replace("@if(PREPASS_PIPELINE)\n@vertex", "@if(PREPASS_PIPELINE && !MESHLET_MESH_MATERIAL_PASS)\n@vertex");
    format!("{MESHLET_RASTER_IMPORTS}{src}{prelude}{MESHLET_RASTER_STAGE}")
}

/// `moved`: tilts the plane up to the right (by at most 0.4, so the camera still looks down on all of it).
const MOVED_SHADER: &str = "fn vertex_offset(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    return vec3<f32>(0.0, 0.4 * uv.x, 0.0);
}
";

#[derive(Resource)]
struct Shot {
    path: PathBuf,
    frame: u32,
    saved: Option<bool>,
    /// `grid`: count background pixels inside the drawn square
    check_holes: bool,
    /// `draw`: fail when nothing was drawn (a meshlet pipeline that failed to build only logs an error)
    check_drawn: bool,
    /// `mask`: nothing drawn left of the middle, and the right half drawn whole
    check_half: bool,
    /// `shadow`: no wall in shadow on the left, some on the right
    check_shadow: bool,
    /// `bins`: only the two inner halves drawn, each whole
    check_bins: bool,
    /// `streaming`: the picture to look like (`draw.png` beside this one), when it exists
    like: Option<PathBuf>,
    /// Frames before the screenshot: `SETTLE_FRAMES`, more for a lit comparison (`moved`: lit pipelines compile slowly
    /// on lavapipe)
    settle: u32,
    /// `tiling`: the two cameras' images (meshlet, ordinary mesh), captured and compared instead of the window
    targets: Vec<Handle<Image>>,
    captured: Vec<Option<image::RgbImage>>,
    /// `evict`: per shot after the turn, its frame and how far it differs from `draw`
    early: Vec<(u32, f32)>,
}

/// `tiling`: the largest mean difference, per colour channel in 0..255, between the meshlet half and the ordinary
/// half. Measured on lavapipe: 0.77 with the gradients following the UV transform, 5.51 without (the meshlet half's
/// distant checker sharp and aliased where the ordinary one blurs).
const TILING_MAX_DIFF: f32 = 2.0;

/// `tiling` and `colors`: which of the two side-by-side scenes.
#[derive(Resource)]
struct Comparing {
    colors: bool,
    uv1: bool,
    moved: bool,
    /// `deferred-lit`: deferred cameras and a lit deferred material
    deferred: bool,
}

/// `tiling`: each camera's image size.
const TILING_SIZE: UVec2 = UVec2::new(400, 600);

/// `tiling`: the same tiled, mipmapped checker plane twice, 100 m apart: a meshlet mesh seen by one camera and an
/// ordinary mesh seen by the other, each camera at the same place relative to its plane and drawing into its own
/// image. (Not one window split by viewports: the meshlet pass doesn't support a viewport smaller than its target.)
fn tiling_scene(
    comparing: Res<Comparing>,
    mut shot: ResMut<Shot>,
    mut commands: Commands,
    mut meshlets: ResMut<Assets<MeshletMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut hooked: ResMut<Assets<ExtendedMaterial<StandardMaterial, HookTest>>>,
    mut shaders: ResMut<Assets<Shader>>,
) {
    let mut plane = Plane3d::default().mesh().size(2.0, 2.0).subdivisions(32).build();
    // moved: the meshlet plane is moved by its hooks; the ordinary one is the same plane already moved
    let moved = comparing.moved.then(|| {
        let src = hook_shader("moved");
        let header = beverly::shader::parse(&src).expect("moved header");
        let shader = shaders.add(Shader::from_wesl(src, "vg-render/moved.wesl"));
        let lit = StandardMaterial {
            base_color: Color::srgb(0.8, 0.8, 0.8),
            perceptual_roughness: 0.6,
            opaque_render_method: if comparing.deferred { bevy::material::OpaqueRendererMethod::Deferred } else { default() },
            ..default()
        };
        let values = beverly::shader::Values { v: beverly::shader::values(&header, &Default::default()) };
        let meshlet = hooked.add(ExtendedMaterial {
            base: lit.clone(),
            extension: HookTest {
                values,
                hooks: MeshletRasterHooks { shader, vertex_offset: header.vertex_offset, alpha_mask: false },
            },
        });
        let mut sloped = plane.clone();
        let uvs = match sloped.attribute(Mesh::ATTRIBUTE_UV_0) {
            Some(bevy::mesh::VertexAttributeValues::Float32x2(uvs)) => uvs.clone(),
            _ => vec![],
        };
        if let Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) = sloped.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
            for (p, [u, _]) in positions.iter_mut().zip(uvs) {
                p[1] += 0.4 * u;
            }
        }
        (meshlet, materials.add(lit), meshes.add(sloped))
    });
    let material = if comparing.deferred {
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.8, 0.8, 0.8),
            perceptual_roughness: 0.6,
            opaque_render_method: bevy::material::OpaqueRendererMethod::Deferred,
            ..default()
        })
    } else if comparing.colors {
        // colours from the UVs: red to green across, blue down
        let uvs = match plane.attribute(Mesh::ATTRIBUTE_UV_0) {
            Some(bevy::mesh::VertexAttributeValues::Float32x2(uvs)) => uvs.clone(),
            _ => vec![],
        };
        let colors: Vec<[f32; 4]> = uvs.iter().map(|[u, v]| [1.0 - u, *u, *v, 1.0]).collect();
        plane.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        materials.add(StandardMaterial { base_color: Color::WHITE, unlit: true, ..default() })
    } else if comparing.uv1 {
        // the second set tiles the checker 4 times; the first, left as it is, would show it once
        let uvs = match plane.attribute(Mesh::ATTRIBUTE_UV_0) {
            Some(bevy::mesh::VertexAttributeValues::Float32x2(uvs)) => uvs.clone(),
            _ => vec![],
        };
        plane.insert_attribute(Mesh::ATTRIBUTE_UV_1, uvs.iter().map(|[u, v]| [u * 4.0, v * 4.0]).collect::<Vec<[f32; 2]>>());
        materials.add(StandardMaterial {
            base_color_texture: Some(images.add(checker_with_mips(256, 32))),
            base_color_channel: bevy::mesh::UvChannel::Uv1,
            unlit: true,
            ..default()
        })
    } else {
        materials.add(StandardMaterial {
            base_color_texture: Some(images.add(checker_with_mips(256, 32))),
            unlit: true,
            uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(8.0)),
            ..default()
        })
    };
    let (meshlet, _) = tessera::bake::bake_mesh(&plane, &tessera::bake::BakeSettings::default()).expect("bake");
    for (i, x) in [-50.0f32, 50.0].into_iter().enumerate() {
        let target = images.add(Image::new_target_texture(
            TILING_SIZE.x,
            TILING_SIZE.y,
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            None,
        ));
        shot.targets.push(target.clone());
        shot.captured.push(None);
        let mut camera = commands.spawn((
            Camera3d::default(),
            Camera { order: i as isize, ..default() },
            bevy::camera::RenderTarget::Image(target.into()),
            Msaa::Off,
            Transform::from_xyz(x, 0.5, 1.9).looking_at(Vec3::new(x, 0.0, -0.5), Vec3::Y),
        ));
        if comparing.deferred {
            camera.insert((bevy::core_pipeline::prepass::DepthPrepass, bevy::core_pipeline::prepass::DeferredPrepass));
            commands.spawn((PointLight { intensity: 40_000.0, range: 6.0, ..default() }, Transform::from_xyz(x + 0.3, 0.7, 0.3)));
        }
        let at = Transform::from_xyz(x, 0.0, 0.0);
        if let Some((meshlet_material, ordinary_material, sloped)) = &moved {
            // a point light low over the plane, so the shading depends on where the moved surface is (deferred: one
            // already is)
            if !comparing.deferred {
                commands.spawn((PointLight { intensity: 40_000.0, range: 6.0, ..default() }, Transform::from_xyz(x + 0.3, 0.7, 0.3)));
            }
            if i == 0 {
                commands.spawn((MeshletMesh3d(meshlets.add(meshlet.clone())), MeshMaterial3d(meshlet_material.clone()), at));
            } else {
                commands.spawn((Mesh3d(sloped.clone()), MeshMaterial3d(ordinary_material.clone()), at));
            }
        } else if i == 0 {
            commands.spawn((MeshletMesh3d(meshlets.add(meshlet.clone())), MeshMaterial3d(material.clone()), at));
        } else {
            commands.spawn((Mesh3d(meshes.add(plane.clone())), MeshMaterial3d(material.clone()), at));
        }
    }
}

/// A `size`² checker of `cell`-pixel white and blue squares with its whole mip chain, each level the 2×2 average of
/// the one above.
fn checker_with_mips(size: u32, cell: u32) -> Image {
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let mut level: Vec<[u8; 4]> = (0..size * size)
        .map(|i| if ((i % size) / cell + (i / size) / cell) % 2 == 0 { [255, 255, 255, 255] } else { [40, 60, 160, 255] })
        .collect();
    let mut data: Vec<u8> = level.iter().flatten().copied().collect();
    let (mut side, mut levels) = (size, 1);
    while side > 1 {
        let half = side / 2;
        level = (0..half * half)
            .map(|i| {
                let (x, y) = ((i % half) * 2, (i / half) * 2);
                let texel = |dx: u32, dy: u32| level[((y + dy) * side + x + dx) as usize];
                std::array::from_fn(|c| ((texel(0, 0)[c] as u32 + texel(1, 0)[c] as u32 + texel(0, 1)[c] as u32 + texel(1, 1)[c] as u32) / 4) as u8)
            })
            .collect();
        data.extend(level.iter().flatten());
        (side, levels) = (half, levels + 1);
    }
    let mut image = Image::new_fill(
        Extent3d { width: size, height: size, depth_or_array_layers: 1 },
        TextureDimension::D2,
        &[0, 0, 0, 255],
        TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = levels;
    image.data = Some(data);
    // repeating, for the tiling
    image.sampler = bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
        address_mode_u: bevy::image::ImageAddressMode::Repeat,
        address_mode_v: bevy::image::ImageAddressMode::Repeat,
        ..bevy::image::ImageSamplerDescriptor::linear()
    });
    image
}

fn main() -> AppExit {
    let path = PathBuf::from(std::env::args().nth(1).unwrap_or("test-output/tessera/test-mesh.png".into()));
    let case = std::env::args().nth(2).unwrap_or_default();
    let mesh = std::env::args().skip(3).any(|a| a == "mesh");
    // the picture to match: `draw.png` for the streaming cases, the vertex pipeline's picture of the case with `mesh`
    let vertex_picture = path.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_prefix("mesh-")).map(|n| path.with_file_name(n));
    let like = if matches!(case.as_str(), "streaming" | "evict") { Some(path.with_file_name("draw.png")) } else if mesh { vertex_picture } else { None }.filter(|p| p.exists());
    let exact = mesh && !matches!(case.as_str(), "streaming" | "evict");
    let evict = case == "evict";
    // a third argument `fallback` draws with Tessera's 32-bit fallback, on a device without 64-bit atomics,
    // `SHADER_INT64` or subgroups
    let fallback = std::env::args().nth(3).as_deref() == Some("fallback");
    let mut app = App::new();
    let mut render = beverly::gpu::render_plugin(&mut app);
    if case == "device" || fallback {
        if let bevy::render::settings::RenderCreation::Automatic(settings) = &mut render.render_creation {
            use bevy::render::settings::WgpuFeatures;
            // in fallback, a device without what only the full path needs: anything that still uses it fails validation
            settings.disabled_features = Some(if fallback {
                WgpuFeatures::TEXTURE_INT64_ATOMIC | WgpuFeatures::SHADER_INT64 | WgpuFeatures::SUBGROUP
            } else {
                WgpuFeatures::TEXTURE_INT64_ATOMIC
            });
        }
    }
    let caps = app.world().resource::<GpuCaps>().clone();
    println!("Graphics card: {} ({}, {}), virtual geometry: {}", caps.name, caps.backend, caps.kind, caps.virtual_geometry());
    if !caps.virtual_geometry() {
        println!("missing: {:?}", beverly::gpu::VIRTUAL_GEOMETRY.difference(caps.features));
        return AppExit::from_code(2);
    }

    app.add_plugins((
        DefaultPlugins.set(render).set(WindowPlugin {
            primary_window: Some(Window { title: "vg-render".into(), resolution: (800, 600).into(), ..default() }),
            ..default()
        }),
        MeshletPlugin {
            cluster_buffer_slots: 1 << 16,
            supported: caps.virtual_geometry() && case != "unsupported",
            fallback,
            page_budget: match case.as_str() {
                "stand-ins" => Some(0),
                "streaming" => Some(64 << 20),
                "evict" => Some(EVICT_BUDGET),
                _ => None,
            },
            mesh_shaders: mesh,
        },
    ))
    .insert_resource(Shot { path, frame: 0, saved: None, check_holes: case == "grid" || case == "hooks" || case == "reach", check_drawn: matches!(case.as_str(), "draw" | "stand-ins" | "streaming" | "evict"), check_half: case == "mask" || case == "deferred", check_shadow: case == "shadow", check_bins: case == "bins", like, settle: if case.starts_with("moved") || case == "deferred-lit" { 3 * SETTLE_FRAMES } else if case == "evict" { 2 * SETTLE_FRAMES } else { SETTLE_FRAMES }, targets: vec![], captured: vec![], early: vec![] });
    app.add_plugins(MaterialPlugin::<ExtendedMaterial<StandardMaterial, HookTest>>::default());
    if matches!(case.as_str(), "tiling" | "colors" | "uv1" | "moved" | "deferred-lit" | "moved-deferred") {
        app.insert_resource(Comparing {
            colors: case == "colors",
            uv1: case == "uv1",
            moved: case.starts_with("moved"),
            deferred: case.contains("deferred"),
        })
        .add_systems(Startup, tiling_scene);
    } else {
        app.add_systems(Startup, move |mut commands: Commands, mut meshlets: ResMut<Assets<MeshletMesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut hooked: ResMut<Assets<ExtendedMaterial<StandardMaterial, HookTest>>>, mut shaders: ResMut<Assets<Shader>>, mut meshes: ResMut<Assets<Mesh>>| {
            // baked here, not before the app: the bake runs on Bevy's task pools
            let start = Instant::now();
            let hooks = matches!(case.as_str(), "hooks" | "mask" | "reach" | "shadow" | "bins" | "deferred");
            let grid = case == "grid" || hooks;
            let mesh = if grid { tessera::test_mesh::jittered_grid(160, 1) } else { tessera::test_mesh::test_mesh(8, 1) };
            let triangles = mesh.indices().map_or(0, |i| i.len() / 3);
            let made = start.elapsed();
            let meshlet = MeshletMesh::from_mesh(&mesh, MESHLET_DEFAULT_VERTEX_POSITION_QUANTIZATION_FACTOR).expect("bake");
            println!("test mesh: {triangles} triangles, made in {made:.2?}, baked in {:.2?}", start.elapsed() - made);
            let msaa = if case == "msaa" { Msaa::Sample4 } else { Msaa::Off };
            if grid {
                let mut camera = commands.spawn((Camera3d::default(), Msaa::Off, Transform::from_xyz(0.0, 0.0, 3.2).looking_at(Vec3::ZERO, Vec3::Y)));
                if case == "deferred" {
                    camera.insert((bevy::core_pipeline::prepass::DepthPrepass, bevy::core_pipeline::prepass::DeferredPrepass));
                }
                let flat = StandardMaterial {
                    base_color: Color::WHITE,
                    unlit: true,
                    opaque_render_method: if case == "deferred" { bevy::material::OpaqueRendererMethod::Deferred } else { default() },
                    ..default()
                };
                if case == "bins" {
                    let mesh = meshlets.add(meshlet);
                    for (side, x) in [("bins-left", -0.6), ("bins-right", 0.6)] {
                        let src = hook_shader(side);
                        let header = beverly::shader::parse(&src).expect("bins header");
                        let shader = shaders.add(Shader::from_wesl(src, format!("vg-render/{side}.wesl")));
                        let hooks = MeshletRasterHooks { shader, vertex_offset: None, alpha_mask: true };
                        let values = beverly::shader::Values { v: beverly::shader::values(&header, &Default::default()) };
                        let base = StandardMaterial { alpha_mode: AlphaMode::Mask(0.5), ..flat.clone() };
                        commands.spawn((
                            MeshletMesh3d(mesh.clone()),
                            MeshMaterial3d(hooked.add(ExtendedMaterial { base, extension: HookTest { values, hooks } })),
                            Transform::from_xyz(x, 0.0, 0.0).with_scale(Vec3::splat(0.5)),
                        ));
                    }
                    return;
                }
                let mut part = commands.spawn(MeshletMesh3d(meshlets.add(meshlet)));
                if hooks {
                    let src = hook_shader(case.as_str());
                    let header = beverly::shader::parse(&src).expect("hook test header");
                    let shader = shaders.add(Shader::from_wesl(src, format!("vg-render/{case}.wesl")));
                    let hooks = MeshletRasterHooks { shader, vertex_offset: header.vertex_offset, alpha_mask: header.alpha_mask };
                    let values = beverly::shader::Values { v: beverly::shader::values(&header, &Default::default()) };
                    // a cut-out shader's material is masked, as main's `shaders` makes it
                    let base = if header.alpha_mask { StandardMaterial { alpha_mode: AlphaMode::Mask(0.5), ..flat } } else { flat };
                    part.insert(MeshMaterial3d(hooked.add(ExtendedMaterial { base, extension: HookTest { values, hooks } })));
                    // reach: out of view below until the vertex offset lifts it
                    if case == "reach" {
                        part.insert(Transform::from_xyz(0.0, -2.6, 0.0));
                    }
                    if case == "shadow" {
                        commands.spawn((
                            Mesh3d(meshes.add(Plane3d::new(Vec3::Z, Vec2::splat(4.0)))),
                            MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::srgb(0.2, 0.4, 0.9), ..default() })),
                            Transform::from_xyz(0.0, 0.0, -1.0),
                        ));
                        commands.spawn((
                            DirectionalLight { illuminance: 8000.0, shadow_maps_enabled: true, ..default() },
                            Transform::from_xyz(0.3, 0.3, 1.0).looking_at(Vec3::ZERO, Vec3::Y),
                        ));
                    }
                } else {
                    part.insert(MeshMaterial3d(materials.add(flat)));
                }
                return;
            }
            commands.spawn((Camera3d::default(), msaa, Transform::from_xyz(0.0, 0.6, 2.8).looking_at(Vec3::ZERO, Vec3::Y)));
            commands.spawn((DirectionalLight { illuminance: 8000.0, shadow_maps_enabled: true, ..default() }, Transform::from_xyz(1.0, 2.0, 1.5).looking_at(Vec3::ZERO, Vec3::Y)));
            commands.spawn((
                MeshletMesh3d(meshlets.add(meshlet)),
                MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::srgb(0.8, 0.55, 0.35), perceptual_roughness: 0.7, ..default() })),
            ));
        });
    }
    // streaming's numbers, from the render world
    let stats = StreamStats::default();
    app.insert_resource(stats.clone());
    let mesh_used = MeshUsed::default();
    app.insert_resource(mesh_used.clone());
    app.sub_app_mut(bevy::render::RenderApp).insert_resource(stats).insert_resource(mesh_used).add_systems(
        bevy::render::Render,
        (|from: Option<Res<MeshletStreamingStats>>, to: Res<StreamStats>, mesh: Option<Res<MeshletMeshShaders>>, used: Res<MeshUsed>| {
            if let Some(from) = from {
                *to.0.lock().unwrap() = *from;
            }
            used.0.store(mesh.is_some_and(|mesh| mesh.0), std::sync::atomic::Ordering::Relaxed);
        })
        .in_set(bevy::render::RenderSystems::Cleanup),
    );
    if evict {
        // turned away until EVICT_TURN, then facing the camera as in `draw`
        app.add_systems(Update, |shot: Res<Shot>, mut meshes: Query<&mut Transform, With<MeshletMesh3d>>| {
            let rotation = if shot.frame < EVICT_TURN { Quat::from_rotation_y(std::f32::consts::PI) } else { Quat::IDENTITY };
            for mut transform in &mut meshes {
                transform.rotation = rotation;
            }
        });
    }
    app.add_systems(Update, move |shot: ResMut<Shot>, commands: Commands, exit: MessageWriter<AppExit>, stats: Res<StreamStats>, used: Res<MeshUsed>| {
        shoot(shot, commands, exit, stats, evict, mesh.then(|| (used.0.load(std::sync::atomic::Ordering::Relaxed), exact)))
    })
    .run()
}

/// Takes the screenshot once the view has settled, then exits once it's saved.
/// `mesh`: whether mesh shaders drew, and whether the picture must match `like` exactly.
fn shoot(mut shot: ResMut<Shot>, mut commands: Commands, mut exit: MessageWriter<AppExit>, stats: Res<StreamStats>, evict: bool, mesh: Option<(bool, bool)>) {
    shot.frame += 1;
    if shot.frame == shot.settle && !shot.targets.is_empty() {
        for (i, target) in shot.targets.clone().into_iter().enumerate() {
            commands.spawn(Screenshot::image(target)).observe(move |ev: On<ScreenshotCaptured>, mut shot: ResMut<Shot>| {
                shot.captured[i] = ev.image.clone().try_into_dynamic().ok().map(|i| i.to_rgb8());
            });
        }
    }
    // tiling: once both images are in, side by side into one picture and compared
    if shot.saved.is_none() && !shot.captured.is_empty() && shot.captured.iter().all(Option::is_some) {
        let mut both = image::RgbImage::new(TILING_SIZE.x * 2, TILING_SIZE.y);
        for (i, half) in shot.captured.iter().flatten().enumerate() {
            image::imageops::replace(&mut both, half, (i as u32 * TILING_SIZE.x) as i64, 0);
        }
        let path = shot.path.clone();
        let mut ok = std::fs::create_dir_all(path.parent().unwrap_or(std::path::Path::new("."))).is_ok() && both.save(&path).is_ok();
        println!("screenshot {}: {}", path.display(), if ok { "saved" } else { "failed" });
        let difference = halves_difference(&both);
        println!("meshlet and ordinary mesh differ by {difference:.2} per channel (at most {TILING_MAX_DIFF})");
        ok &= difference <= TILING_MAX_DIFF;
        shot.saved = Some(ok);
    }
    // evict: the side now facing the camera streaming in, against `draw`
    if evict && shot.frame > EVICT_TURN && (shot.frame - EVICT_TURN).is_multiple_of(EARLY_EVERY) && shot.frame <= EVICT_TURN + EARLY_EVERY * EARLY_SHOTS {
        if let Some(like) = shot.like.clone() {
            let frame = shot.frame;
            commands.spawn(Screenshot::primary_window()).observe(move |ev: On<ScreenshotCaptured>, mut shot: ResMut<Shot>| {
                if let Some(difference) = ev.image.clone().try_into_dynamic().ok().and_then(|i| difference(&like, &i.to_rgb8())) {
                    shot.early.push((frame, difference));
                }
            });
        }
    }
    if shot.frame == shot.settle && shot.targets.is_empty() {
        let path = shot.path.clone();
        let (check_holes, check_drawn, check_half, check_shadow, check_bins) = (shot.check_holes, shot.check_drawn, shot.check_half, shot.check_shadow, shot.check_bins);
        let like = shot.like.clone();
        let stats = stats.0.clone();
        commands.spawn(Screenshot::primary_window()).observe(move |ev: On<ScreenshotCaptured>, mut shot: ResMut<Shot>| {
            let Some(rgb) = ev.image.clone().try_into_dynamic().ok().map(|i| i.to_rgb8()) else {
                println!("screenshot {}: failed", path.display());
                shot.saved = Some(false);
                return;
            };
            let mut ok = std::fs::create_dir_all(path.parent().unwrap_or(std::path::Path::new("."))).is_ok() && rgb.save(&path).is_ok();
            println!("screenshot {}: {}", path.display(), if ok { "saved" } else { "failed" });
            if let Some((used, _)) = mesh {
                println!("mesh shaders drew the large clusters: {used}");
                ok &= used;
            }
            if check_holes {
                let holes = holes_inside(&rgb);
                println!("grid holes: {holes:?}");
                ok &= holes == Some(0);
            }
            if let Some(like) = &like {
                let difference = difference(like, &rgb);
                let most = if mesh.is_some_and(|(_, exact)| exact) { 0.0 } else { TILING_MAX_DIFF };
                println!("differs from {} by {difference:?} per channel (at most {most})", like.display());
                ok &= difference.is_some_and(|d| d <= most);
                if evict {
                    let early: Vec<String> = shot.early.iter().map(|(frame, d)| format!("{frame}: {d:.2}")).collect();
                    let coarser = shot.early.iter().map(|e| e.1).fold(0.0, f32::max);
                    println!("after the turn, frame: difference from draw: {} (one above {EARLY_MIN_DIFF} expected)", early.join(", "));
                    ok &= coarser > EARLY_MIN_DIFF;
                }
            }
            if check_drawn {
                let drawn = holes_inside(&rgb).is_some();
                let background = *rgb.get_pixel(0, 0);
                println!("drawn: {drawn} ({} pixels)", rgb.pixels().filter(|p| **p != background).count());
                ok &= drawn;
                let stats = *stats.lock().unwrap();
                println!(
                    "streaming: {} bytes ({:.2} MiB) in {} pages, {} dropped; always resident: {} bytes of meshes, {} of cluster slots",
                    stats.loaded_page_bytes,
                    stats.loaded_page_bytes as f64 / 1048576.0,
                    stats.loaded_pages,
                    stats.dropped_pages,
                    stats.resident_bytes,
                    stats.cluster_slot_bytes
                );
                if evict {
                    ok &= stats.dropped_pages > 0 && stats.loaded_page_bytes <= EVICT_BUDGET;
                }
            }
            if check_bins {
                let (outside, left, right) = bins_cut(&rgb);
                println!("bins: {outside} pixels drawn outside the inner halves, holes in the left one {left:?}, in the right one {right:?}");
                ok &= outside == 0 && left == Some(0) && right == Some(0);
            }
            if check_shadow {
                let (left, right) = wall_in_shadow(&rgb);
                println!("shadow: {left} wall pixels in shadow on the left (none expected), {right} on the right");
                ok &= left == 0 && right > 100;
            }
            if check_half {
                let (left, holes) = half_cut(&rgb);
                println!("mask: {left} pixels drawn left of the middle, holes in the right half: {holes:?}");
                ok &= left == 0 && holes == Some(0);
            }
            shot.saved = Some(ok);
        });
    }
    match shot.saved {
        Some(true) => _ = exit.write(AppExit::Success),
        Some(false) => _ = exit.write(AppExit::from_code(1)),
        None if shot.frame > shot.settle + 120 => _ = exit.write(AppExit::from_code(1)),
        None => {}
    }
}

/// The mean absolute difference, per colour channel, from the picture at `like` (None if it can't be read or isn't
/// the same size).
fn difference(like: &std::path::Path, rgb: &image::RgbImage) -> Option<f32> {
    let reference = image::open(like).ok()?.to_rgb8();
    (reference.dimensions() == rgb.dimensions()).then(|| {
        let total: u64 = reference.as_raw().iter().zip(rgb.as_raw()).map(|(a, b)| a.abs_diff(*b) as u64).sum();
        total as f32 / rgb.as_raw().len() as f32
    })
}

/// Background-coloured pixels inside the bounding box of everything else, 2 pixels in from its border; None when
/// nothing was drawn.
fn holes_inside(rgb: &image::RgbImage) -> Option<usize> {
    let background = *rgb.get_pixel(0, 0);
    let drawn: Vec<(u32, u32)> = rgb.enumerate_pixels().filter(|(_, _, p)| **p != background).map(|(x, y, _)| (x, y)).collect();
    let (x0, x1) = (drawn.iter().map(|d| d.0).min()? + 2, drawn.iter().map(|d| d.0).max()?.checked_sub(2)?);
    let (y0, y1) = (drawn.iter().map(|d| d.1).min()? + 2, drawn.iter().map(|d| d.1).max()?.checked_sub(2)?);
    Some((y0..=y1).flat_map(|y| (x0..=x1).map(move |x| (x, y))).filter(|&(x, y)| *rgb.get_pixel(x, y) == background).count())
}

/// `bins`: pixels drawn outside the two inner halves (x from -0.6 to 0.6 in the world, at 225 pixels a metre from the
/// middle column, with 3 pixels' slack), and the holes inside each of the two drawn halves.
fn bins_cut(rgb: &image::RgbImage) -> (usize, Option<usize>, Option<usize>) {
    let background = *rgb.get_pixel(0, 0);
    let middle = rgb.width() / 2;
    let (lo, hi) = (middle - 135 - 3, middle + 135 + 3);
    let outside = rgb.enumerate_pixels().filter(|(x, _, p)| **p != background && (*x < lo || *x > hi)).count();
    let half = |left: bool| {
        let mut part = rgb.clone();
        for (x, _, p) in part.enumerate_pixels_mut() {
            if (x < middle) != left {
                *p = background;
            }
        }
        holes_inside(&part)
    };
    (outside, half(true), half(false))
}

/// `shadow`: wall pixels in shadow (darker than 70% of the lit wall at the left edge) left of x = 300, and right of
/// it. The grid is drawn flat and unlit, brighter than the wall, so it doesn't count.
fn wall_in_shadow(rgb: &image::RgbImage) -> (usize, usize) {
    let luma = |p: &image::Rgb<u8>| 0.3 * p[0] as f32 + 0.59 * p[1] as f32 + 0.11 * p[2] as f32;
    let lit = luma(rgb.get_pixel(20, rgb.height() / 2));
    let dark = rgb.enumerate_pixels().filter(|(_, _, p)| luma(p) < 0.7 * lit);
    dark.fold((0, 0), |(l, r), (x, _, _)| if x < 300 { (l + 1, r) } else { (l, r + 1) })
}

/// `mask`: pixels drawn left of the middle column, and the holes inside what is drawn (None when nothing is).
fn half_cut(rgb: &image::RgbImage) -> (usize, Option<usize>) {
    let background = *rgb.get_pixel(0, 0);
    // a column of slack for the edge at x = 0
    let left = rgb.enumerate_pixels().filter(|(x, _, p)| *x + 1 < rgb.width() / 2 && **p != background).count();
    (left, holes_inside(rgb))
}

/// The mean absolute difference, per colour channel, between the left and right halves of the picture.
fn halves_difference(rgb: &image::RgbImage) -> f32 {
    let half = rgb.width() / 2;
    let mut sum = 0u64;
    for y in 0..rgb.height() {
        for x in 0..half {
            let (a, b) = (rgb.get_pixel(x, y), rgb.get_pixel(x + half, y));
            sum += (0..3).map(|c| a[c].abs_diff(b[c]) as u64).sum::<u64>();
        }
    }
    sum as f32 / (half * rgb.height() * 3) as f32
}
