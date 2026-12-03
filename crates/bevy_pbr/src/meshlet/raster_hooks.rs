//! Tessera: raster hooks (programmable raster) for virtual geometry: a material can move its vertices and cut its
//! edges out on meshlet meshes, as it can on ordinary ones (job 8).
//!
//! A material returns [`MeshletRasterHooks`] from [`crate::Material::meshlet_raster_hooks`]. Its instances then go
//! into a raster bin of their own (one per material asset with hooks), their culling bounds grow by the hooks' reach,
//! and their clusters are drawn by the hardware rasterizer.
//!
//! So far (part 1 of 4) only the bins, the reach and the routing exist: the hooks themselves don't run yet.
use crate::Material;
use bevy_asset::{Assets, Handle, UntypedAssetId};
use bevy_ecs::{change_detection::DetectChanges, resource::Resource};
use bevy_ecs::system::{Res, ResMut};
use bevy_platform::collections::HashMap;
use bevy_render::{render_resource::ShaderType, Extract};
use bevy_shader::Shader;
use core::any::TypeId;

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

/// Which raster bin each material with hooks is in: bin 0 is everything without hooks; a bin is freed when its
/// material has no instances left, and the lowest free one is used next.
#[derive(Default)]
pub(crate) struct RasterBins {
    bins: Vec<Option<UntypedAssetId>>,
    lookup: HashMap<UntypedAssetId, u32>,
}

impl RasterBins {
    /// The material's bin, taking a free one if it has none.
    pub(crate) fn bin(&mut self, material: UntypedAssetId) -> u32 {
        if let Some(&bin) = self.lookup.get(&material) {
            return bin;
        }
        let index = match self.bins.iter().position(Option::is_none) {
            Some(free) => free,
            None => {
                self.bins.push(None);
                self.bins.len() - 1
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

    /// The material in each bin, from bin 1 (`None` for a free one). (Used by the raster passes from part 2.)
    #[cfg(test)]
    pub fn materials(&self) -> &[Option<UntypedAssetId>] {
        &self.bins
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
