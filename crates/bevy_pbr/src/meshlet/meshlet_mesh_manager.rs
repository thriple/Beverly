use crate::meshlet::asset::{BvhNode, MeshletAabb, MeshletCullData};

use super::{asset::Meshlet, persistent_buffer::PersistentGpuBuffer, MeshletMesh};
use alloc::sync::Arc;
use bevy_asset::{AssetId, Assets};
use bevy_ecs::{
    resource::Resource,
    system::{Commands, Res, ResMut},
};
use bevy_math::Vec2;
use bevy_platform::collections::HashMap;
use bevy_render::{
    render_resource::BufferAddress,
    renderer::{RenderDevice, RenderQueue},
};
use core::ops::Range;

/// Manages uploading [`MeshletMesh`] asset data to the GPU.
#[derive(Resource)]
pub struct MeshletMeshManager {
    pub vertex_positions: PersistentGpuBuffer<Arc<[u32]>>,
    pub vertex_normals: PersistentGpuBuffer<Arc<[u32]>>,
    pub vertex_uvs: PersistentGpuBuffer<Arc<[Vec2]>>,
    /// Tessera: RGBA8 vertex colours, allocated in step with `vertex_normals` (same size per vertex, same order), so
    /// the meshlets' `start_vertex_attribute_id` finds them too; white for meshes without colours.
    pub vertex_colors: PersistentGpuBuffer<Arc<[u32]>>,
    /// Tessera: the second UV set, allocated in step with `vertex_uvs` (same size per vertex, same order); the first
    /// set again for meshes without one.
    pub vertex_uvs_b: PersistentGpuBuffer<Arc<[Vec2]>>,
    pub indices: PersistentGpuBuffer<Arc<[u8]>>,
    pub bvh_nodes: PersistentGpuBuffer<Arc<[BvhNode]>>,
    pub meshlets: PersistentGpuBuffer<Arc<[Meshlet]>>,
    pub meshlet_cull_data: PersistentGpuBuffer<Arc<[MeshletCullData]>>,
    /// Tessera: each mesh on the GPU, by page
    meshlet_meshes: HashMap<AssetId<MeshletMesh>, ResidentMeshletMesh>,
}

/// Tessera: a [`MeshletMesh`] on the GPU. Its BVH, meshlets and cull data are always resident; its vertex data and
/// indices are loaded page by page. Its data stays on the CPU too, to load pages from.
struct ResidentMeshletMesh {
    mesh: MeshletMesh,
    bvh_nodes: Range<BufferAddress>,
    meshlets: Range<BufferAddress>,
    meshlet_cull_data: Range<BufferAddress>,
    /// Per page, where it is loaded (positions, normals, UVs, colours, second UVs, indices), or `None` while it
    /// isn't. A page's meshlets point into its slices only while it is loaded.
    pages: Vec<Option<[Range<BufferAddress>; 6]>>,
}

pub fn init_meshlet_mesh_manager(mut commands: Commands, render_device: Res<RenderDevice>) {
    commands.insert_resource(MeshletMeshManager {
        vertex_positions: PersistentGpuBuffer::new("meshlet_vertex_positions", &render_device),
        vertex_normals: PersistentGpuBuffer::new("meshlet_vertex_normals", &render_device),
        vertex_uvs: PersistentGpuBuffer::new("meshlet_vertex_uvs", &render_device),
        vertex_colors: PersistentGpuBuffer::new("meshlet_vertex_colors", &render_device),
        vertex_uvs_b: PersistentGpuBuffer::new("meshlet_vertex_uvs_b", &render_device),
        indices: PersistentGpuBuffer::new("meshlet_indices", &render_device),
        bvh_nodes: PersistentGpuBuffer::new("meshlet_bvh_nodes", &render_device),
        meshlets: PersistentGpuBuffer::new("meshlets", &render_device),
        meshlet_cull_data: PersistentGpuBuffer::new("meshlet_cull_data", &render_device),
        meshlet_meshes: HashMap::default(),
    });
}

impl MeshletMeshManager {
    // Returns the index of the root BVH node, as well as the depth of the BVH.
    pub fn queue_upload_if_needed(
        &mut self,
        asset_id: AssetId<MeshletMesh>,
        assets: &mut Assets<MeshletMesh>,
    ) -> (u32, MeshletAabb, u32) {
        // If the MeshletMesh asset has not been uploaded to the GPU yet, queue it for uploading
        // Tessera: the always-resident parts, then every page (streaming chooses pages later)
        if !self.meshlet_meshes.contains_key(&asset_id) {
            let mesh = assets.remove_untracked(asset_id).expect(
                "MeshletMesh asset was already unloaded but is not registered with MeshletMeshManager",
            );
            // the offsets are placeholders: each page's meshlets are written again when it loads
            let meshlets = self.meshlets.queue_write(Arc::clone(&mesh.meshlets), (0, 0, 0));
            let base_meshlet_index = (meshlets.start / size_of::<Meshlet>() as u64) as u32;
            let bvh_nodes = self
                .bvh_nodes
                .queue_write(Arc::clone(&mesh.bvh), base_meshlet_index);
            let meshlet_cull_data = self
                .meshlet_cull_data
                .queue_write(Arc::clone(&mesh.meshlet_cull_data), ());
            let mut resident = ResidentMeshletMesh {
                pages: vec![None; mesh.pages.len()],
                mesh,
                bvh_nodes,
                meshlets,
                meshlet_cull_data,
            };
            for page in 0..resident.pages.len() {
                self.load_page(&mut resident, page);
            }
            self.meshlet_meshes.insert(asset_id, resident);
        }

        let resident = &self.meshlet_meshes[&asset_id];
        (
            (resident.bvh_nodes.start / size_of::<BvhNode>() as u64) as u32,
            resident.mesh.aabb,
            resident.mesh.bvh_depth,
        )
    }

    /// Tessera: loads a page's vertex data and indices, and points its meshlets at them.
    fn load_page(&mut self, resident: &mut ResidentMeshletMesh, page: usize) {
        let mesh = &resident.mesh;
        let p = mesh.pages[page];
        let range = |first: u32, count: u32| first as usize..(first + count) as usize;
        let attributes = range(p.first_vertex_attribute, p.vertex_attribute_count);

        let positions = self.vertex_positions.queue_write(
            Arc::from(&mesh.vertex_positions[range(p.first_position_word, p.position_words)]),
            (),
        );
        let normals = self
            .vertex_normals
            .queue_write(Arc::from(&mesh.vertex_normals[attributes.clone()]), ());
        let uvs = self
            .vertex_uvs
            .queue_write(Arc::from(&mesh.vertex_uvs[attributes.clone()]), ());
        let colors: Arc<[u32]> = if mesh.vertex_colors.is_empty() {
            core::iter::repeat_n(u32::MAX, attributes.len()).collect()
        } else {
            Arc::from(&mesh.vertex_colors[attributes.clone()])
        };
        let colors = self.vertex_colors.queue_write(colors, ());
        let uvs_b = if mesh.vertex_uvs_b.is_empty() {
            &mesh.vertex_uvs[attributes.clone()]
        } else {
            &mesh.vertex_uvs_b[attributes.clone()]
        };
        let uvs_b = self.vertex_uvs_b.queue_write(Arc::from(uvs_b), ());
        let indices = self.indices.queue_write(
            Arc::from(&mesh.indices[range(p.first_index_byte, p.index_bytes)]),
            (),
        );

        // its meshlets, made relative to the page's own data, then placed where that was loaded
        let meshlets: Arc<[Meshlet]> = mesh.meshlets[range(p.first_meshlet, p.meshlet_count)]
            .iter()
            .map(|meshlet| Meshlet {
                start_vertex_position_bit: meshlet.start_vertex_position_bit
                    - p.first_position_word * 32,
                start_vertex_attribute_id: meshlet.start_vertex_attribute_id
                    - p.first_vertex_attribute,
                start_index_id: meshlet.start_index_id - p.first_index_byte,
                ..*meshlet
            })
            .collect();
        let at = resident.meshlets.start + (p.first_meshlet as usize * size_of::<Meshlet>()) as u64;
        let end = at + (p.meshlet_count as usize * size_of::<Meshlet>()) as u64;
        self.meshlets.queue_write_at(
            meshlets,
            (positions.start, normals.start, indices.start),
            at..end,
        );

        resident.pages[page] = Some([positions, normals, uvs, colors, uvs_b, indices]);
    }

    pub fn remove(&mut self, asset_id: &AssetId<MeshletMesh>) {
        if let Some(resident) = self.meshlet_meshes.remove(asset_id) {
            for [positions, normals, uvs, colors, uvs_b, indices] in
                resident.pages.into_iter().flatten()
            {
                self.vertex_positions.mark_slice_unused(positions);
                self.vertex_normals.mark_slice_unused(normals);
                self.vertex_uvs.mark_slice_unused(uvs);
                self.vertex_colors.mark_slice_unused(colors);
                self.vertex_uvs_b.mark_slice_unused(uvs_b);
                self.indices.mark_slice_unused(indices);
            }
            self.bvh_nodes.mark_slice_unused(resident.bvh_nodes);
            self.meshlets.mark_slice_unused(resident.meshlets);
            self.meshlet_cull_data
                .mark_slice_unused(resident.meshlet_cull_data);
        }
    }
}

/// Upload all newly queued [`MeshletMesh`] asset data to the GPU.
pub fn perform_pending_meshlet_mesh_writes(
    mut meshlet_mesh_manager: ResMut<MeshletMeshManager>,
    render_queue: Res<RenderQueue>,
    render_device: Res<RenderDevice>,
) {
    meshlet_mesh_manager
        .vertex_positions
        .perform_writes(&render_queue, &render_device);
    meshlet_mesh_manager
        .vertex_normals
        .perform_writes(&render_queue, &render_device);
    meshlet_mesh_manager
        .vertex_uvs
        .perform_writes(&render_queue, &render_device);
    meshlet_mesh_manager
        .vertex_colors
        .perform_writes(&render_queue, &render_device);
    meshlet_mesh_manager
        .vertex_uvs_b
        .perform_writes(&render_queue, &render_device);
    meshlet_mesh_manager
        .indices
        .perform_writes(&render_queue, &render_device);
    meshlet_mesh_manager
        .bvh_nodes
        .perform_writes(&render_queue, &render_device);
    meshlet_mesh_manager
        .meshlets
        .perform_writes(&render_queue, &render_device);
    meshlet_mesh_manager
        .meshlet_cull_data
        .perform_writes(&render_queue, &render_device);
}
