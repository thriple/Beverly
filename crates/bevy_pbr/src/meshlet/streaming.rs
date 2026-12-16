//! Tessera: streaming feedback. The BVH culling passes record each group they needed whose page isn't loaded (as
//! the group's first meshlet, global index) in `requests`: a count, the frame number, then up to
//! [`MAX_PAGE_REQUESTS`] meshlet indices. They also stamp the frame number on the first meshlet of each loaded group
//! they needed, in the mesh manager's `meshlet_usage`. Each camera's raster node copies the requests (and, every
//! [`USAGE_EVERY`] frames while there is a page budget, the usage) into free readback buffers, which are mapped
//! after the frame is submitted; a later frame's prepare hands them to the [`MeshletMeshManager`], which loads the
//! pages asked for and drops the ones unused for longest.

use super::{meshlet_mesh_manager::MeshletMeshManager, resource_manager::ResourceManager};
use alloc::sync::Arc;
use bevy_ecs::{
    resource::Resource,
    system::{Commands, Res, ResMut},
};
use bevy_platform::sync::{
    atomic::{AtomicU8, Ordering},
    Mutex,
};
use bevy_render::{
    render_resource::{Buffer, BufferDescriptor, BufferUsages, MapMode},
    renderer::{RenderDevice, RenderQueue},
};

/// The most page requests recorded in a frame; more are dropped (they come again next frame).
pub const MAX_PAGE_REQUESTS: u64 = 4094;

/// While there is a page budget, how often (in frames) the pages' use is read back.
pub const USAGE_EVERY: u32 = 8;

const FREE: u8 = 0;
const COPIED: u8 = 1;
const MAPPING: u8 = 2;
const MAPPED: u8 = 3;

/// The page request list on the GPU and the buffers it and the pages' use are read back through.
#[derive(Resource)]
pub struct MeshletPageRequests {
    /// `[count, frame, meshlet indices...]`, written by the BVH culling passes; the count is cleared and the frame
    /// set every frame
    pub(crate) requests: Buffer,
    readbacks: [Readback; 3],
    /// The readback buffer this frame's requests are copied into, if one is free
    this_frame: Option<usize>,
    /// The readback buffer for the meshlets' use, and whether it is copied into this frame
    usage: Readback,
    usage_this_frame: bool,
    frame: u32,
}

/// Tessera: what virtual geometry holds on the GPU now. Streaming: the bytes of page data loaded (against
/// [`super::MeshletPlugin::page_budget`]), how many pages are loaded, and how many have been dropped to make room so
/// far. Always resident: the meshes' BVHs, meshlets, cull data and residency (`resident_bytes`, which grows with the
/// meshes, not the budget), and the cull queues sized by [`super::MeshletPlugin::cluster_buffer_slots`]
/// (`cluster_slot_bytes`, fixed at start).
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct MeshletStreamingStats {
    pub loaded_page_bytes: u64,
    pub loaded_pages: usize,
    pub dropped_pages: u64,
    pub resident_bytes: u64,
    pub cluster_slot_bytes: u64,
}

struct Readback {
    buffer: Buffer,
    state: Arc<AtomicU8>,
    /// The words read back, once mapped (the map callback copies them out and unmaps)
    data: Arc<Mutex<Vec<u32>>>,
}

impl Readback {
    fn new(render_device: &RenderDevice, size: u64) -> Self {
        Readback {
            buffer: render_device.create_buffer(&BufferDescriptor {
                label: Some("meshlet_streaming_readback"),
                size,
                usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            state: Arc::new(AtomicU8::new(FREE)),
            data: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// The words read back, if they have arrived; the buffer is free again after.
    fn take(&self) -> Option<Vec<u32>> {
        (self.state.load(Ordering::Acquire) == MAPPED).then(|| {
            let data = core::mem::take(&mut *self.data.lock().unwrap());
            self.state.store(FREE, Ordering::Release);
            data
        })
    }

    fn map(&self) {
        self.state.store(MAPPING, Ordering::Release);
        let (buffer, state, data) = (self.buffer.clone(), self.state.clone(), self.data.clone());
        self.buffer.slice(..).map_async(MapMode::Read, move |result| {
            if result.is_ok() {
                let mapped = buffer.slice(..).get_mapped_range().unwrap();
                *data.lock().unwrap() = bytemuck::cast_slice(&mapped).to_vec();
                drop(mapped);
                buffer.unmap();
            }
            state.store(if result.is_ok() { MAPPED } else { FREE }, Ordering::Release);
        });
    }
}

pub fn init_meshlet_page_requests(mut commands: Commands, render_device: Res<RenderDevice>) {
    let size = (MAX_PAGE_REQUESTS + 2) * 4;
    commands.insert_resource(MeshletPageRequests {
        requests: render_device.create_buffer(&BufferDescriptor {
            label: Some("meshlet_page_requests"),
            size,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }),
        readbacks: core::array::from_fn(|_| Readback::new(&render_device, size)),
        this_frame: None,
        usage: Readback::new(&render_device, 4),
        usage_this_frame: false,
        frame: 0,
    });
    commands.init_resource::<MeshletStreamingStats>();
}

impl MeshletPageRequests {
    /// The buffer this frame's requests are copied into (by every camera's raster node: each copy holds all the
    /// requests so far, so the last is complete).
    pub(crate) fn this_frame_buffer(&self) -> Option<&Buffer> {
        self.this_frame.map(|i| &self.readbacks[i].buffer)
    }

    /// The buffer the meshlets' use is copied into this frame, if it is.
    pub(crate) fn usage_buffer(&self) -> Option<&Buffer> {
        self.usage_this_frame.then_some(&self.usage.buffer)
    }
}

/// Hands what was read back so far to the mesh manager (the use first, then the requests, so it drops the right
/// pages), starts this frame (its number and an empty request list) and picks the readback buffers for it. Before
/// the mesh manager's writes, so the pages load this frame.
pub fn prepare_meshlet_page_requests(
    mut page_requests: ResMut<MeshletPageRequests>,
    mut meshlet_mesh_manager: ResMut<MeshletMeshManager>,
    mut stats: ResMut<MeshletStreamingStats>,
    resource_manager: Res<ResourceManager>,
    render_device: Res<RenderDevice>,
    render_queue: Res<RenderQueue>,
) {
    if let Some(usage) = page_requests.usage.take() {
        meshlet_mesh_manager.note_meshlet_usage(&usage);
    }
    for readback in &page_requests.readbacks {
        if let Some(data) = readback.take()
            && let [count, _frame, meshlets @ ..] = data.as_slice()
        {
            let count = (*count as usize).min(meshlets.len());
            meshlet_mesh_manager.request_meshlet_pages(&meshlets[..count]);
        }
    }
    let (loaded_page_bytes, loaded_pages, dropped_pages, resident_bytes) =
        meshlet_mesh_manager.streaming_stats();
    *stats = MeshletStreamingStats {
        loaded_page_bytes,
        loaded_pages,
        dropped_pages,
        resident_bytes,
        cluster_slot_bytes: resource_manager.cluster_slot_bytes(),
    };

    let frame = meshlet_mesh_manager.next_frame();
    page_requests.frame = frame;
    render_queue.write_buffer(&page_requests.requests, 0, bytemuck::cast_slice(&[0u32, frame]));
    page_requests.this_frame = page_requests
        .readbacks
        .iter()
        .position(|readback| readback.state.load(Ordering::Acquire) == FREE);
    if let Some(i) = page_requests.this_frame {
        page_requests.readbacks[i].state.store(COPIED, Ordering::Release);
    }

    // the use, now and then while there is a budget, into a buffer as big as the usage buffer is now
    page_requests.usage_this_frame = false;
    if meshlet_mesh_manager.streams()
        && frame.is_multiple_of(USAGE_EVERY)
        && page_requests.usage.state.load(Ordering::Acquire) == FREE
    {
        let size = meshlet_mesh_manager.meshlet_usage.buffer().size();
        if size > 0 {
            if page_requests.usage.buffer.size() != size {
                page_requests.usage = Readback::new(&render_device, size);
            }
            page_requests.usage.state.store(COPIED, Ordering::Release);
            page_requests.usage_this_frame = true;
        }
    }
}

/// Maps this frame's readback buffers, after the frame's commands are submitted.
pub fn map_meshlet_page_requests(page_requests: Res<MeshletPageRequests>) {
    if let Some(i) = page_requests.this_frame {
        page_requests.readbacks[i].map();
    }
    if page_requests.usage_this_frame {
        page_requests.usage.map();
    }
}
