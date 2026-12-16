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
    /// Tessera: per meshlet, in step with `meshlets`: bit 0, its page is loaded; bit 1, it stands in for a finer page
    /// that isn't loaded (so it draws even if its error shows)
    pub meshlet_residency: PersistentGpuBuffer<Arc<[u32]>>,
    /// Tessera: per meshlet, in step with `meshlets`: the last frame the BVH culling passes needed the group it is the
    /// first meshlet of (0: never), read back now and then to choose which pages to drop
    pub meshlet_usage: PersistentGpuBuffer<Arc<[u32]>>,
    /// Tessera: each mesh on the GPU, by page
    meshlet_meshes: HashMap<AssetId<MeshletMesh>, ResidentMeshletMesh>,
    /// Tessera: [`super::MeshletPlugin::page_budget`]
    page_budget: Option<u64>,
    /// Tessera: the bytes of page data loaded now, over all meshes
    loaded_page_bytes: u64,
    /// Tessera: the frame the streaming feedback is on (`streaming.rs`), for when pages were last used
    frame: u32,
    /// Tessera: pages dropped so far, over all meshes
    dropped_pages: u64,
}

/// Tessera: a page used within this many frames is never dropped, so the pages a view needs don't push each other
/// out (or come back the frame after they go).
const RECENT_FRAMES: u32 = 30;

/// Tessera: a [`MeshletMesh`] on the GPU. Its BVH, meshlets and cull data are always resident; its vertex data and
/// indices are loaded page by page. Its data stays on the CPU too, to load pages from.
struct ResidentMeshletMesh {
    mesh: MeshletMesh,
    bvh_nodes: Range<BufferAddress>,
    meshlets: Range<BufferAddress>,
    meshlet_cull_data: Range<BufferAddress>,
    meshlet_residency: Range<BufferAddress>,
    meshlet_usage: Range<BufferAddress>,
    /// Per page, the last frame culling needed one of its groups (or it was loaded)
    last_used: Vec<u32>,
    /// Per page, where it is loaded (positions, normals, UVs, colours, second UVs, indices), or `None` while it
    /// isn't. A page's meshlets point into its slices only while it is loaded.
    pages: Vec<Option<[Range<BufferAddress>; 6]>>,
}

pub fn init_meshlet_mesh_manager(
    mut commands: Commands,
    render_device: Res<RenderDevice>,
    page_budget: Option<u64>,
) {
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
        meshlet_residency: PersistentGpuBuffer::new("meshlet_meshlet_residency", &render_device),
        meshlet_usage: PersistentGpuBuffer::new("meshlet_meshlet_usage", &render_device),
        meshlet_meshes: HashMap::default(),
        page_budget,
        loaded_page_bytes: 0,
        frame: 0,
        dropped_pages: 0,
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
        // Tessera: the always-resident parts, then its pages: all of them without a budget, else only the root pages
        // (the rest load when culling asks for them, `request_meshlet_pages`)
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
                last_used: vec![0; mesh.pages.len()],
                meshlet_usage: 0..0,
                mesh,
                bvh_nodes,
                meshlets,
                meshlet_cull_data,
                meshlet_residency: 0..0,
            };
            let first_pages = match self.page_budget {
                None => resident.pages.len(),
                Some(_) => resident.mesh.root_pages as usize,
            };
            for page in 0..first_pages {
                self.load_page(&mut resident, page);
            }
            resident.meshlet_residency = self
                .meshlet_residency
                .queue_write(residency_flags(&resident), ());
            resident.meshlet_usage = self.meshlet_usage.queue_write(
                core::iter::repeat_n(0, resident.mesh.meshlets.len()).collect(),
                (),
            );
            // read with the meshlets' indices, so allocated in step with them (as the vertex attributes are)
            let first_meshlet = resident.meshlets.start / size_of::<Meshlet>() as u64;
            assert!(
                resident.meshlet_residency.start / 4 == first_meshlet
                    && resident.meshlet_usage.start / 4 == first_meshlet,
                "meshlet residency or usage out of step with the meshlets"
            );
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
        resident.last_used[page] = self.frame;
        self.loaded_page_bytes += streamed_bytes(&p);
    }

    /// Tessera: loads the pages of the groups culling asked for (each named by its first meshlet's global index),
    /// with the pages they depend on first, while they fit in the budget, and updates the meshlets' flags.
    pub fn request_meshlet_pages(&mut self, meshlets: &[u32]) {
        let mut wanted: HashMap<AssetId<MeshletMesh>, alloc::collections::BTreeSet<u32>> =
            HashMap::default();
        for &meshlet in meshlets {
            let meshlet = meshlet as u64 * size_of::<Meshlet>() as u64;
            if let Some((asset_id, resident)) = self
                .meshlet_meshes
                .iter()
                .find(|(_, resident)| resident.meshlets.contains(&meshlet))
            {
                let local = (meshlet - resident.meshlets.start) / size_of::<Meshlet>() as u64;
                let (page, _) = resident.mesh.meshlet_page(local as usize);
                wanted.entry(*asset_id).or_default().insert(page);
            }
        }
        // meshes whose pages changed (loaded or dropped), to write their flags again
        let mut changed = alloc::collections::BTreeSet::new();
        for (asset_id, pages) in wanted {
            let mut resident = self.meshlet_meshes.remove(&asset_id).unwrap();
            for page in pages {
                if resident.pages[page as usize].is_none() {
                    changed.insert(asset_id);
                    self.load_with_dependencies(&mut resident, page as usize, &mut changed);
                }
            }
            self.meshlet_meshes.insert(asset_id, resident);
        }
        for asset_id in changed {
            let resident = &self.meshlet_meshes[&asset_id];
            self.meshlet_residency.queue_write_at(
                residency_flags(resident),
                (),
                resident.meshlet_residency.clone(),
            );
        }
    }

    /// Tessera: whether pages stream (there is a page budget).
    pub(crate) fn streams(&self) -> bool {
        self.page_budget.is_some()
    }

    /// Tessera: the frame the feedback is on; the shaders get it with the page requests.
    pub(crate) fn next_frame(&mut self) -> u32 {
        self.frame += 1;
        self.frame
    }

    /// Tessera: takes the usage read back from the GPU (per meshlet, global index: the last frame its group was
    /// needed) as each page's last use.
    pub(crate) fn note_meshlet_usage(&mut self, usage: &[u32]) {
        for resident in self.meshlet_meshes.values_mut() {
            let first = (resident.meshlets.start / size_of::<Meshlet>() as u64) as usize;
            for (page, last_used) in resident.mesh.pages.iter().zip(&mut resident.last_used) {
                let meshlets = first + page.first_meshlet as usize
                    ..first + (page.first_meshlet + page.meshlet_count) as usize;
                if let Some(used) = usage.get(meshlets).and_then(|u| u.iter().max()) {
                    *last_used = (*last_used).max(*used);
                }
            }
        }
    }

    /// Tessera: what streaming holds now (`MeshletStreamingStats`): the bytes of page data loaded, the pages loaded,
    /// the pages dropped so far, and the bytes always resident (BVH, meshlets, cull data, residency and use).
    pub(crate) fn streaming_stats(&self) -> (u64, usize, u64, u64) {
        let pages = self
            .meshlet_meshes
            .values()
            .map(|resident| resident.pages.iter().flatten().count())
            .sum();
        let resident_bytes = self
            .meshlet_meshes
            .values()
            .map(|resident| {
                [
                    &resident.bvh_nodes,
                    &resident.meshlets,
                    &resident.meshlet_cull_data,
                    &resident.meshlet_residency,
                    &resident.meshlet_usage,
                ]
                .into_iter()
                .map(|range| range.end - range.start)
                .sum::<u64>()
            })
            .sum();
        (self.loaded_page_bytes, pages, self.dropped_pages, resident_bytes)
    }

    /// Tessera: loads a page after the pages it depends on, dropping pages unused for longest to make room; whether
    /// it is loaded. `changed` collects the other meshes it dropped pages of.
    fn load_with_dependencies(
        &mut self,
        resident: &mut ResidentMeshletMesh,
        page: usize,
        changed: &mut alloc::collections::BTreeSet<AssetId<MeshletMesh>>,
    ) -> bool {
        if resident.pages[page].is_some() {
            return true;
        }
        let dependencies = resident.mesh.page_dependencies(&resident.mesh.pages[page]).to_vec();
        for &dependency in &dependencies {
            if !self.load_with_dependencies(resident, dependency as usize, changed) {
                return false;
            }
        }
        let budget = self.page_budget.unwrap_or(u64::MAX);
        let bytes = streamed_bytes(&resident.mesh.pages[page]);
        while self.loaded_page_bytes + bytes > budget {
            if !self.drop_least_used(resident, &dependencies, changed) {
                return false;
            }
        }
        self.load_page(resident, page);
        true
    }

    /// Tessera: drops the loaded page unused for longest, of `resident` (the mesh being loaded into, out of the map)
    /// or any other mesh, that may go: not a root page, not used within [`RECENT_FRAMES`], no loaded page depending
    /// on it, and not one of `keep` (the pages of `resident` the page being loaded depends on). Whether one went.
    fn drop_least_used(
        &mut self,
        resident: &mut ResidentMeshletMesh,
        keep: &[u32],
        changed: &mut alloc::collections::BTreeSet<AssetId<MeshletMesh>>,
    ) -> bool {
        let frame = self.frame;
        // (last used, mesh: None for `resident`, page)
        let mut oldest: Option<(u32, Option<AssetId<MeshletMesh>>, usize)> = None;
        let mut consider = |mesh: &ResidentMeshletMesh, id: Option<AssetId<MeshletMesh>>, keep: &[u32]| {
            for page in mesh.mesh.root_pages as usize..mesh.pages.len() {
                let used = mesh.last_used[page];
                if mesh.pages[page].is_none()
                    || used + RECENT_FRAMES > frame
                    || keep.contains(&(page as u32))
                    || oldest.is_some_and(|(o, ..)| o <= used)
                {
                    continue;
                }
                let needed = mesh.mesh.pages.iter().enumerate().any(|(other, p)| {
                    mesh.pages[other].is_some()
                        && mesh.mesh.page_dependencies(p).contains(&(page as u32))
                });
                if !needed {
                    oldest = Some((used, id, page));
                }
            }
        };
        consider(resident, None, keep);
        for (id, mesh) in &self.meshlet_meshes {
            consider(mesh, Some(*id), &[]);
        }
        let Some((_, id, page)) = oldest else {
            return false;
        };
        match id {
            None => self.unload_page(resident, page),
            Some(id) => {
                let mut other = self.meshlet_meshes.remove(&id).unwrap();
                self.unload_page(&mut other, page);
                self.meshlet_meshes.insert(id, other);
                changed.insert(id);
            }
        }
        self.dropped_pages += 1;
        true
    }

    /// Tessera: frees a loaded page's slices (its meshlets keep pointing at them, but its flags say it isn't loaded,
    /// so culling skips it).
    fn unload_page(&mut self, resident: &mut ResidentMeshletMesh, page: usize) {
        let Some([positions, normals, uvs, colors, uvs_b, indices]) = resident.pages[page].take()
        else {
            return;
        };
        self.loaded_page_bytes -= streamed_bytes(&resident.mesh.pages[page]);
        self.vertex_positions.mark_slice_unused(positions);
        self.vertex_normals.mark_slice_unused(normals);
        self.vertex_uvs.mark_slice_unused(uvs);
        self.vertex_colors.mark_slice_unused(colors);
        self.vertex_uvs_b.mark_slice_unused(uvs_b);
        self.indices.mark_slice_unused(indices);
    }

    pub fn remove(&mut self, asset_id: &AssetId<MeshletMesh>) {
        if let Some(mut resident) = self.meshlet_meshes.remove(asset_id) {
            for page in 0..resident.pages.len() {
                self.unload_page(&mut resident, page);
            }
            self.bvh_nodes.mark_slice_unused(resident.bvh_nodes);
            self.meshlets.mark_slice_unused(resident.meshlets);
            self.meshlet_cull_data
                .mark_slice_unused(resident.meshlet_cull_data);
            self.meshlet_residency
                .mark_slice_unused(resident.meshlet_residency);
            self.meshlet_usage.mark_slice_unused(resident.meshlet_usage);
        }
    }
}

/// Tessera: the meshlets' residency flags (see [`MeshletMeshManager::meshlet_residency`]) for a mesh's pages as they
/// are loaded now.
fn residency_flags(resident: &ResidentMeshletMesh) -> Arc<[u32]> {
    (0..resident.mesh.meshlets.len())
        .map(|m| {
            let (page, source) = resident.mesh.meshlet_page(m);
            let loaded = resident.pages[page as usize].is_some();
            let stands_in = source.is_some_and(|s| resident.pages[s as usize].is_none());
            loaded as u32 | (stands_in as u32) << 1
        })
        .collect()
}

/// Tessera: a page's bytes in the GPU buffers it loads into (positions, the four vertex attributes as uploaded, with
/// white colours and copied UVs where the mesh has none, and indices).
fn streamed_bytes(page: &super::asset::MeshletPage) -> u64 {
    page.position_words as u64 * 4
        + page.vertex_attribute_count as u64 * (4 + 8 + 4 + 8)
        + page.index_bytes as u64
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
    meshlet_mesh_manager
        .meshlet_residency
        .perform_writes(&render_queue, &render_device);
    meshlet_mesh_manager
        .meshlet_usage
        .perform_writes(&render_queue, &render_device);
}
