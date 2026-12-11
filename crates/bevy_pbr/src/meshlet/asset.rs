use alloc::sync::Arc;
use bevy_asset::{
    io::{Reader, Writer},
    saver::{AssetSaver, SavedAsset},
    Asset, AssetLoader, AssetPath, AsyncWriteExt, LoadContext,
};
use bevy_math::{Vec2, Vec3};
use bevy_reflect::TypePath;
use bevy_render::render_resource::ShaderType;
use bytemuck::{Pod, Zeroable};
use lz4_flex::frame::{FrameDecoder, FrameEncoder};
use std::io::{Read, Write};
use thiserror::Error;

/// Unique identifier for the [`MeshletMesh`] asset format.
const MESHLET_MESH_ASSET_MAGIC: u64 = 1717551717668;

/// The current version of the [`MeshletMesh`] asset format.
pub const MESHLET_MESH_ASSET_VERSION: u64 = 7; // Tessera: 4 adds vertex colours, 5 a second UV set, 6 pages, 7 meshlet pages

/// A mesh that has been pre-processed into multiple small clusters of triangles called meshlets.
///
/// A [`bevy_mesh::Mesh`] can be converted to a [`MeshletMesh`] using `MeshletMesh::from_mesh` when the `meshlet_processor` cargo feature is enabled.
/// The conversion step is very slow, and is meant to be ran once ahead of time, and not during runtime. This type of mesh is not suitable for
/// dynamically generated geometry.
///
/// There are restrictions on the [`Material`](`crate::Material`) functionality that can be used with this type of mesh.
/// * Materials have no control over the vertex shader or vertex attributes.
/// * Materials must be opaque. Transparent, alpha masked, and transmissive materials are not supported.
/// * Do not use normal maps baked from higher-poly geometry. Use the high-poly geometry directly and skip the normal map.
///   * If additional detail is needed, a smaller tiling normal map not baked from a mesh is ok.
/// * Material shaders must not use builtin functions that automatically calculate derivatives <https://gpuweb.github.io/gpuweb/wgsl/#derivatives>.
///   * Performing manual arithmetic on texture coordinates (UVs) is forbidden. Use the chain-rule version of arithmetic functions instead (TODO: not yet implemented).
/// * Limited control over [`bevy_render::render_resource::RenderPipelineDescriptor`] attributes.
/// * Materials must use the [`Material::meshlet_mesh_fragment_shader`](`crate::Material::meshlet_mesh_fragment_shader`) method (and similar variants for prepass/deferred shaders)
///   which requires certain shader patterns that differ from the regular material shaders.
///
/// See also [`MeshletMesh3d`](`super::MeshletMesh3d`) and [`MeshletPlugin`](`super::MeshletPlugin`).
#[derive(Asset, TypePath, Clone)]
pub struct MeshletMesh {
    /// Quantized and bitstream-packed vertex positions for meshlet vertices.
    pub(crate) vertex_positions: Arc<[u32]>,
    /// Octahedral-encoded and 2x16snorm packed normals for meshlet vertices.
    pub(crate) vertex_normals: Arc<[u32]>,
    /// Uncompressed vertex texture coordinates for meshlet vertices.
    pub(crate) vertex_uvs: Arc<[Vec2]>,
    /// Tessera: vertex colours for meshlet vertices, RGBA8 with the colour sRGB-encoded (alpha linear), in the same
    /// order as the normals and UVs; empty when the mesh has none (they draw white).
    pub(crate) vertex_colors: Arc<[u32]>,
    /// Tessera: the second UV set (`UV_1`), uncompressed, in the same order; empty when the mesh has none (it uses the
    /// first set again).
    pub(crate) vertex_uvs_b: Arc<[Vec2]>,
    /// Triangle indices for meshlets.
    pub(crate) indices: Arc<[u8]>,
    /// The BVH8 used for culling and LOD selection of the meshlets. The root is at index 0.
    pub(crate) bvh: Arc<[BvhNode]>,
    /// The list of meshlets making up this mesh.
    pub(crate) meshlets: Arc<[Meshlet]>,
    /// Spherical bounding volumes.
    pub(crate) meshlet_cull_data: Arc<[MeshletCullData]>,
    /// The tight AABB of the meshlet mesh, used for frustum and occlusion culling at the instance
    /// level.
    pub(crate) aabb: MeshletAabb,
    /// The depth of the culling BVH, used to determine the number of dispatches at runtime.
    pub(crate) bvh_depth: u32,
    /// Tessera: the streaming pages, coarsest first. Each holds whole DAG groups, and the meshlets (with their cull
    /// data), vertices and indices of a page are contiguous ranges of the arrays above.
    pub(crate) pages: Arc<[MeshletPage]>,
    /// Tessera: the pages each page depends on (see [`MeshletPage::dependencies`]).
    pub(crate) page_dependencies: Arc<[u32]>,
    /// Tessera: the first this many pages hold the coarsest level (groups nothing simpler was made from) and must
    /// always be resident: together they draw the whole mesh.
    pub(crate) root_pages: u32,
    /// Tessera: per meshlet, its page (low 16 bits) and the page of the finer group it was simplified from (high 16
    /// bits; [`MESHLET_NO_PAGE`] for full-detail meshlets). While that page isn't resident the meshlet draws in its
    /// group's place. A BVH leaf's page is its first meshlet's.
    pub(crate) meshlet_pages: Arc<[u32]>,
}

/// Tessera: "no page" in [`MeshletMesh::meshlet_pages`]; also one more than the most pages a mesh can have.
pub const MESHLET_NO_PAGE: u32 = 0xFFFF;

/// Tessera: a streaming page of a [`MeshletMesh`]: whole DAG groups, whose data are these ranges of the mesh's
/// arrays. A page starts on a 32-bit word in every array (the position bitstream and the indices are padded).
#[derive(Copy, Clone, Default, Pod, Zeroable, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct MeshletPage {
    /// Its meshlets (and their cull data): `first_meshlet..first_meshlet + meshlet_count`.
    pub first_meshlet: u32,
    pub meshlet_count: u32,
    /// Its words of the vertex position bitstream.
    pub first_position_word: u32,
    pub position_words: u32,
    /// Its vertices' attributes (normals, UVs, colours, second UVs: all indexed alike).
    pub first_vertex_attribute: u32,
    pub vertex_attribute_count: u32,
    /// Its bytes of the index buffer (a multiple of 4).
    pub first_index_byte: u32,
    pub index_bytes: u32,
    /// `page_dependencies[first_dependency..first_dependency + dependency_count]`: the earlier pages holding the
    /// simpler meshlets made from this page's groups, which must be resident before it is (they draw in its place
    /// until it is).
    pub first_dependency: u32,
    pub dependency_count: u32,
}

impl MeshletMesh {
    /// Tessera: the streaming pages, coarsest first.
    pub fn pages(&self) -> &[MeshletPage] {
        &self.pages
    }

    /// Tessera: the pages that must be resident before `page` is.
    pub fn page_dependencies(&self, page: &MeshletPage) -> &[u32] {
        &self.page_dependencies
            [page.first_dependency as usize..(page.first_dependency + page.dependency_count) as usize]
    }

    /// Tessera: a meshlet's page and the page of the finer group it was made from (`None` at full detail).
    pub fn meshlet_page(&self, meshlet: usize) -> (u32, Option<u32>) {
        let packed = self.meshlet_pages[meshlet];
        let source = packed >> 16;
        (packed & 0xFFFF, (source != MESHLET_NO_PAGE).then_some(source))
    }

    /// Tessera: how many of the first pages are always resident (the coarsest level).
    pub fn root_pages(&self) -> u32 {
        self.root_pages
    }

    /// Tessera: checks the page table: the pages cover every array in order with no gaps (each starting on a 32-bit
    /// word), depend only on earlier pages, and every BVH leaf's group of meshlets lies inside one page.
    pub fn check_pages(&self) -> Result<(), String> {
        let (mut meshlet, mut word, mut attribute, mut index) = (0, 0, 0, 0);
        for (i, page) in self.pages.iter().enumerate() {
            let starts = (page.first_meshlet, page.first_position_word, page.first_vertex_attribute, page.first_index_byte);
            if starts != (meshlet, word, attribute, index) {
                return Err(format!("page {i} starts at {starts:?}, not right after the page before it"));
            }
            if page.meshlet_count == 0 || page.index_bytes % 4 != 0 {
                return Err(format!("page {i} is empty or its indices don't end on a word"));
            }
            if let Some(&later) = self.page_dependencies(page).iter().find(|&&d| d as usize >= i) {
                return Err(format!("page {i} depends on page {later}, which isn't before it"));
            }
            meshlet += page.meshlet_count;
            word += page.position_words;
            attribute += page.vertex_attribute_count;
            index += page.index_bytes;
        }
        let ends = (meshlet as usize, word as usize, attribute as usize, index as usize);
        let lens = (self.meshlets.len(), self.vertex_positions.len(), self.vertex_normals.len(), self.indices.len());
        if ends != lens {
            return Err(format!("the pages cover {ends:?} of {lens:?} (meshlets, position words, vertices, index bytes)"));
        }
        if self.root_pages == 0 || self.root_pages as usize > self.pages.len() {
            return Err(format!("{} root pages of {}", self.root_pages, self.pages.len()));
        }
        let page_of = |m: u32| self.pages.partition_point(|page| page.first_meshlet + page.meshlet_count <= m);
        if self.meshlet_pages.len() != self.meshlets.len() {
            return Err(format!("{} meshlet pages for {} meshlets", self.meshlet_pages.len(), self.meshlets.len()));
        }
        for m in 0..self.meshlets.len() {
            let (page, source) = self.meshlet_page(m);
            if page as usize != page_of(m as u32) {
                return Err(format!("meshlet {m} is in page {}, not {page}", page_of(m as u32)));
            }
            // the finer page comes later and depends on this one (or is this one)
            let stands_in = |source: u32| {
                source == page
                    || self.pages.get(source as usize).is_some_and(|finer| {
                        self.page_dependencies(finer).contains(&page)
                    })
            };
            if let Some(source) = source
                && !stands_in(source)
            {
                return Err(format!("meshlet {m} in page {page} stands in for page {source}, which doesn't depend on it"));
            }
        }
        for node in self.bvh.iter() {
            for i in 0..8 {
                let count = node.child_counts[i] as u32;
                if count == 0 || count == u8::MAX as u32 {
                    continue;
                }
                let first = node.aabbs[i].child_offset;
                if page_of(first) != page_of(first + count - 1) {
                    return Err(format!("the group at meshlets {first}..{} spans two pages", first + count));
                }
            }
        }
        Ok(())
    }

    /// Tessera: a page's size on the GPU in bytes (its meshlets, cull data, vertex data and indices), with the
    /// vertex colours and second UV set counted only when the mesh has them.
    pub fn page_bytes(&self, page: &MeshletPage) -> u64 {
        let per_vertex = 4 + 8
            + if self.vertex_colors.is_empty() { 0 } else { 4 }
            + if self.vertex_uvs_b.is_empty() { 0 } else { 8 };
        page.meshlet_count as u64 * (size_of::<Meshlet>() + size_of::<MeshletCullData>()) as u64
            + page.position_words as u64 * 4
            + page.vertex_attribute_count as u64 * per_vertex
            + page.index_bytes as u64
    }
}

/// A single BVH8 node in the BVH used for culling and LOD selection of a [`MeshletMesh`].
#[derive(Copy, Clone, Default, Pod, Zeroable)]
#[repr(C)]
pub struct BvhNode {
    /// The tight AABBs of this node's children, used for frustum and occlusion during BVH
    /// traversal.
    pub aabbs: [MeshletAabbErrorOffset; 8],
    /// The LOD bounding spheres of this node's children, used for LOD selection during BVH
    /// traversal.
    pub lod_bounds: [MeshletBoundingSphere; 8],
    /// If `u8::MAX`, it indicates that the child of each children is a BVH node, otherwise it is the number of meshlets in the group.
    pub child_counts: [u8; 8],
    pub _padding: [u32; 2],
}

/// A single meshlet within a [`MeshletMesh`].
#[derive(Copy, Clone, Pod, Zeroable)]
#[repr(C)]
pub struct Meshlet {
    /// The bit offset within the parent mesh's [`MeshletMesh::vertex_positions`] buffer where the vertex positions for this meshlet begin.
    pub start_vertex_position_bit: u32,
    /// The offset within the parent mesh's [`MeshletMesh::vertex_normals`] and [`MeshletMesh::vertex_uvs`] buffers
    /// where non-position vertex attributes for this meshlet begin.
    pub start_vertex_attribute_id: u32,
    /// The offset within the parent mesh's [`MeshletMesh::indices`] buffer where the indices for this meshlet begin.
    pub start_index_id: u32,
    /// The amount of vertices in this meshlet (minus one to fit 256 in a `u8`).
    pub vertex_count_minus_one: u8,
    /// The amount of triangles in this meshlet.
    pub triangle_count: u8,
    /// Unused.
    pub padding: u16,
    /// Number of bits used to store the X channel of vertex positions within this meshlet.
    pub bits_per_vertex_position_channel_x: u8,
    /// Number of bits used to store the Y channel of vertex positions within this meshlet.
    pub bits_per_vertex_position_channel_y: u8,
    /// Number of bits used to store the Z channel of vertex positions within this meshlet.
    pub bits_per_vertex_position_channel_z: u8,
    /// Power of 2 factor used to quantize vertex positions within this meshlet.
    pub vertex_position_quantization_factor: u8,
    /// Minimum quantized X channel value of vertex positions within this meshlet.
    pub min_vertex_position_channel_x: f32,
    /// Minimum quantized Y channel value of vertex positions within this meshlet.
    pub min_vertex_position_channel_y: f32,
    /// Minimum quantized Z channel value of vertex positions within this meshlet.
    pub min_vertex_position_channel_z: f32,
}

/// Bounding spheres used for culling and choosing level of detail for a [`Meshlet`].
#[derive(Copy, Clone, Pod, Zeroable)]
#[repr(C)]
pub struct MeshletCullData {
    /// Tight bounding box, used for frustum and occlusion culling for this meshlet.
    pub aabb: MeshletAabbErrorOffset,
    /// Bounding sphere used for determining if this meshlet's group is at the correct level of detail for a given view.
    pub lod_group_sphere: MeshletBoundingSphere,
}

/// An axis-aligned bounding box used for a [`Meshlet`].
#[derive(Copy, Clone, Default, Pod, Zeroable, ShaderType)]
#[repr(C)]
pub struct MeshletAabb {
    pub center: Vec3,
    pub half_extent: Vec3,
}

// An axis-aligned bounding box used for a [`Meshlet`].
#[derive(Copy, Clone, Default, Pod, Zeroable, ShaderType)]
#[repr(C)]
pub struct MeshletAabbErrorOffset {
    pub center: Vec3,
    pub error: f32,
    pub half_extent: Vec3,
    pub child_offset: u32,
}

/// A spherical bounding volume used for a [`Meshlet`].
#[derive(Copy, Clone, Default, Pod, Zeroable)]
#[repr(C)]
pub struct MeshletBoundingSphere {
    pub center: Vec3,
    pub radius: f32,
}

/// An [`AssetSaver`] for `.meshlet_mesh` [`MeshletMesh`] assets.
#[derive(TypePath)]
pub struct MeshletMeshSaver;

impl AssetSaver for MeshletMeshSaver {
    type Asset = MeshletMesh;
    type Settings = ();
    type OutputLoader = MeshletMeshLoader;
    type Error = MeshletMeshSaveOrLoadError;

    async fn save(
        &self,
        writer: &mut Writer,
        asset: SavedAsset<'_, '_, MeshletMesh>,
        _settings: &(),
        _asset_path: AssetPath<'_>,
    ) -> Result<(), MeshletMeshSaveOrLoadError> {
        // Tessera: the format is written by `MeshletMesh::write`, shared with the bake library
        let mut bytes = Vec::new();
        asset.write(&mut bytes)?;
        writer.write_all(&bytes).await?;

        Ok(())
    }
}

/// An [`AssetLoader`] for `.meshlet_mesh` [`MeshletMesh`] assets.
#[derive(TypePath)]
pub struct MeshletMeshLoader;

impl AssetLoader for MeshletMeshLoader {
    type Asset = MeshletMesh;
    type Settings = ();
    type Error = MeshletMeshSaveOrLoadError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        _load_context: &mut LoadContext<'_>,
    ) -> Result<MeshletMesh, MeshletMeshSaveOrLoadError> {
        // Tessera: the format is read by `MeshletMesh::read`, shared with the bake library
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        MeshletMesh::read(&mut bytes.as_slice())
    }

    fn extensions(&self) -> &[&str] {
        &["meshlet_mesh"]
    }
}

#[derive(Error, Debug)]
pub enum MeshletMeshSaveOrLoadError {
    #[error("file was not a MeshletMesh asset")]
    WrongFileType,
    #[error("expected asset version {MESHLET_MESH_ASSET_VERSION} but found version {found}")]
    WrongVersion { found: u64 },
    #[error("failed to compress or decompress asset data")]
    CompressionOrDecompression(#[from] lz4_flex::frame::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl MeshletMesh {
    /// Tessera: writes the `.meshlet_mesh` format (magic, version, AABB, BVH depth, then the lz4-compressed data),
    /// as the asset saver does, for Beverly's bake cache.
    pub fn write(&self, writer: &mut dyn Write) -> Result<(), MeshletMeshSaveOrLoadError> {
        writer.write_all(&MESHLET_MESH_ASSET_MAGIC.to_le_bytes())?;
        writer.write_all(&MESHLET_MESH_ASSET_VERSION.to_le_bytes())?;
        writer.write_all(bytemuck::bytes_of(&self.aabb))?;
        writer.write_all(bytemuck::bytes_of(&self.bvh_depth))?;
        writer.write_all(bytemuck::bytes_of(&self.root_pages))?;

        let mut writer = FrameEncoder::new(writer);
        write_slice(&self.vertex_positions, &mut writer)?;
        write_slice(&self.vertex_normals, &mut writer)?;
        write_slice(&self.vertex_uvs, &mut writer)?;
        write_slice(&self.vertex_colors, &mut writer)?;
        write_slice(&self.vertex_uvs_b, &mut writer)?;
        write_slice(&self.indices, &mut writer)?;
        write_slice(&self.bvh, &mut writer)?;
        write_slice(&self.meshlets, &mut writer)?;
        write_slice(&self.meshlet_cull_data, &mut writer)?;
        write_slice(&self.pages, &mut writer)?;
        write_slice(&self.page_dependencies, &mut writer)?;
        write_slice(&self.meshlet_pages, &mut writer)?;
        writer.finish()?;
        Ok(())
    }

    /// Tessera: reads the `.meshlet_mesh` format; a different magic number or version is an error.
    pub fn read(reader: &mut dyn Read) -> Result<Self, MeshletMeshSaveOrLoadError> {
        if read_u64(reader)? != MESHLET_MESH_ASSET_MAGIC {
            return Err(MeshletMeshSaveOrLoadError::WrongFileType);
        }
        let version = read_u64(reader)?;
        if version != MESHLET_MESH_ASSET_VERSION {
            return Err(MeshletMeshSaveOrLoadError::WrongVersion { found: version });
        }

        let mut bytes = [0u8; size_of::<MeshletAabb>()];
        reader.read_exact(&mut bytes)?;
        let aabb = bytemuck::cast(bytes);
        let mut bytes = [0u8; size_of::<u32>()];
        reader.read_exact(&mut bytes)?;
        let bvh_depth = u32::from_le_bytes(bytes);
        reader.read_exact(&mut bytes)?;
        let root_pages = u32::from_le_bytes(bytes);

        let reader = &mut FrameDecoder::new(reader);
        Ok(MeshletMesh {
            vertex_positions: read_slice(reader)?,
            vertex_normals: read_slice(reader)?,
            vertex_uvs: read_slice(reader)?,
            vertex_colors: read_slice(reader)?,
            vertex_uvs_b: read_slice(reader)?,
            indices: read_slice(reader)?,
            bvh: read_slice(reader)?,
            meshlets: read_slice(reader)?,
            meshlet_cull_data: read_slice(reader)?,
            pages: read_slice(reader)?,
            page_dependencies: read_slice(reader)?,
            meshlet_pages: read_slice(reader)?,
            aabb,
            bvh_depth,
            root_pages,
        })
    }
}

fn read_u64(reader: &mut dyn Read) -> Result<u64, std::io::Error> {
    let mut bytes = [0u8; 8];
    reader.read_exact(&mut bytes)?;
    Ok(u64::from_le_bytes(bytes))
}

fn write_slice<T: Pod>(
    field: &[T],
    writer: &mut dyn Write,
) -> Result<(), MeshletMeshSaveOrLoadError> {
    writer.write_all(&(field.len() as u64).to_le_bytes())?;
    writer.write_all(bytemuck::cast_slice(field))?;
    Ok(())
}

fn read_slice<T: Pod>(reader: &mut dyn Read) -> Result<Arc<[T]>, std::io::Error> {
    let len = read_u64(reader)? as usize;

    let mut data: Arc<[T]> = core::iter::repeat_with(T::zeroed).take(len).collect();
    let slice = Arc::get_mut(&mut data).unwrap();
    reader.read_exact(bytemuck::cast_slice_mut(slice))?;

    Ok(data)
}
