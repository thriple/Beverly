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
//! meshlet pass must use the second set and its own gradients. `hooks` draws the `grid` with a material that declares
//! raster hooks (`MeshletRasterHooks`): its clusters go to the hardware rasterizer instead, and there must still be no
//! crack.
use beverly::gpu::GpuCaps;
use bevy::pbr::experimental::meshlet::{
    MeshletMesh, MeshletMesh3d, MeshletPlugin, MeshletRasterHooks, MESHLET_DEFAULT_VERTEX_POSITION_QUANTIZATION_FACTOR,
};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::render::render_resource::AsBindGroup;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use std::path::PathBuf;
use std::time::Instant;

/// Frames drawn before the screenshot: the pipelines compile in the background first (on lavapipe 30 frames
/// were still black), and the culling needs last frame's depth.
const SETTLE_FRAMES: u32 = 300;

/// `hooks`: a material that declares raster hooks (the hooks don't run yet: Tessera job 8, part 1), with a reach.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct DeclaresHooks {}

impl MaterialExtension for DeclaresHooks {
    fn meshlet_raster_hooks(&self) -> Option<MeshletRasterHooks> {
        Some(MeshletRasterHooks { shader: Handle::default(), vertex_offset: Some(0.5), alpha_mask: false })
    }
}

#[derive(Resource)]
struct Shot {
    path: PathBuf,
    frame: u32,
    saved: Option<bool>,
    /// `grid`: count background pixels inside the drawn square
    check_holes: bool,
    /// `draw`: fail when nothing was drawn (a meshlet pipeline that failed to build only logs an error)
    check_drawn: bool,
    /// `tiling`: the two cameras' images (meshlet, ordinary mesh), captured and compared instead of the window
    targets: Vec<Handle<Image>>,
    captured: Vec<Option<image::RgbImage>>,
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
) {
    let mut plane = Plane3d::default().mesh().size(2.0, 2.0).subdivisions(32).build();
    let material = if comparing.colors {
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
        commands.spawn((
            Camera3d::default(),
            Camera { order: i as isize, ..default() },
            bevy::camera::RenderTarget::Image(target.into()),
            Msaa::Off,
            Transform::from_xyz(x, 0.5, 1.9).looking_at(Vec3::new(x, 0.0, -0.5), Vec3::Y),
        ));
        let at = Transform::from_xyz(x, 0.0, 0.0);
        if i == 0 {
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
        MeshletPlugin { cluster_buffer_slots: 1 << 16, supported: caps.virtual_geometry() && case != "unsupported", fallback },
    ))
    .insert_resource(Shot { path, frame: 0, saved: None, check_holes: case == "grid" || case == "hooks", check_drawn: case == "draw", targets: vec![], captured: vec![] });
    if case == "tiling" || case == "colors" || case == "uv1" {
        app.insert_resource(Comparing { colors: case == "colors", uv1: case == "uv1" }).add_systems(Startup, tiling_scene);
    } else {
        app.add_plugins(MaterialPlugin::<ExtendedMaterial<StandardMaterial, DeclaresHooks>>::default());
        app.add_systems(Startup, move |mut commands: Commands, mut meshlets: ResMut<Assets<MeshletMesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut hooked: ResMut<Assets<ExtendedMaterial<StandardMaterial, DeclaresHooks>>>| {
            // baked here, not before the app: the bake runs on Bevy's task pools
            let start = Instant::now();
            let grid = case == "grid" || case == "hooks";
            let mesh = if grid { tessera::test_mesh::jittered_grid(160, 1) } else { tessera::test_mesh::test_mesh(8, 1) };
            let triangles = mesh.indices().map_or(0, |i| i.len() / 3);
            let made = start.elapsed();
            let meshlet = MeshletMesh::from_mesh(&mesh, MESHLET_DEFAULT_VERTEX_POSITION_QUANTIZATION_FACTOR).expect("bake");
            println!("test mesh: {triangles} triangles, made in {made:.2?}, baked in {:.2?}", start.elapsed() - made);
            let msaa = if case == "msaa" { Msaa::Sample4 } else { Msaa::Off };
            if grid {
                commands.spawn((Camera3d::default(), Msaa::Off, Transform::from_xyz(0.0, 0.0, 3.2).looking_at(Vec3::ZERO, Vec3::Y)));
                let flat = StandardMaterial { base_color: Color::WHITE, unlit: true, ..default() };
                let mut part = commands.spawn(MeshletMesh3d(meshlets.add(meshlet)));
                if case == "hooks" {
                    part.insert(MeshMaterial3d(hooked.add(ExtendedMaterial { base: flat, extension: DeclaresHooks {} })));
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
    app.add_systems(Update, shoot)
    .run()
}

/// Takes the screenshot once the view has settled, then exits once it's saved.
fn shoot(mut shot: ResMut<Shot>, mut commands: Commands, mut exit: MessageWriter<AppExit>) {
    shot.frame += 1;
    if shot.frame == SETTLE_FRAMES && !shot.targets.is_empty() {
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
    if shot.frame == SETTLE_FRAMES && shot.targets.is_empty() {
        let path = shot.path.clone();
        let (check_holes, check_drawn) = (shot.check_holes, shot.check_drawn);
        commands.spawn(Screenshot::primary_window()).observe(move |ev: On<ScreenshotCaptured>, mut shot: ResMut<Shot>| {
            let Some(rgb) = ev.image.clone().try_into_dynamic().ok().map(|i| i.to_rgb8()) else {
                println!("screenshot {}: failed", path.display());
                shot.saved = Some(false);
                return;
            };
            let mut ok = std::fs::create_dir_all(path.parent().unwrap_or(std::path::Path::new("."))).is_ok() && rgb.save(&path).is_ok();
            println!("screenshot {}: {}", path.display(), if ok { "saved" } else { "failed" });
            if check_holes {
                let holes = holes_inside(&rgb);
                println!("grid holes: {holes:?}");
                ok &= holes == Some(0);
            }
            if check_drawn {
                let drawn = holes_inside(&rgb).is_some();
                println!("drawn: {drawn}");
                ok &= drawn;
            }
            shot.saved = Some(ok);
        });
    }
    match shot.saved {
        Some(true) => _ = exit.write(AppExit::Success),
        Some(false) => _ = exit.write(AppExit::from_code(1)),
        None if shot.frame > SETTLE_FRAMES + 120 => _ = exit.write(AppExit::from_code(1)),
        None => {}
    }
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
