//! Tessera: streaming feedback. The BVH culling passes record each group they needed whose page isn't loaded (as
//! the group's first meshlet, global index) in `requests`: a count, then up to [`MAX_PAGE_REQUESTS`] meshlet indices.
//! Each camera's raster node copies the list into a free readback buffer, which is mapped after the frame is
//! submitted; a later frame's prepare hands the requests to the [`MeshletMeshManager`], which loads their pages.

use super::meshlet_mesh_manager::MeshletMeshManager;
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
pub const MAX_PAGE_REQUESTS: u64 = 4095;

const FREE: u8 = 0;
const COPIED: u8 = 1;
const MAPPING: u8 = 2;
const MAPPED: u8 = 3;

/// The page request list on the GPU and the buffers it is read back through.
#[derive(Resource)]
pub struct MeshletPageRequests {
    /// `[count, meshlet indices...]`, written by the BVH culling passes, its count cleared every frame
    pub(crate) requests: Buffer,
    readbacks: [Readback; 3],
    /// The readback buffer this frame's requests are copied into, if one is free
    pub(crate) this_frame: Option<usize>,
}

struct Readback {
    buffer: Buffer,
    state: Arc<AtomicU8>,
    /// The requests, once mapped (the map callback copies them out and unmaps)
    data: Arc<Mutex<Vec<u32>>>,
}

pub fn init_meshlet_page_requests(mut commands: Commands, render_device: Res<RenderDevice>) {
    let size = (MAX_PAGE_REQUESTS + 1) * 4;
    let buffer = |label, usage| {
        render_device.create_buffer(&BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false })
    };
    let readback = || Readback {
        buffer: buffer("meshlet_page_request_readback", BufferUsages::MAP_READ | BufferUsages::COPY_DST),
        state: Arc::new(AtomicU8::new(FREE)),
        data: Arc::new(Mutex::new(Vec::new())),
    };
    commands.insert_resource(MeshletPageRequests {
        requests: buffer(
            "meshlet_page_requests",
            BufferUsages::STORAGE | BufferUsages::COPY_SRC | BufferUsages::COPY_DST,
        ),
        readbacks: [readback(), readback(), readback()],
        this_frame: None,
    });
}

impl MeshletPageRequests {
    /// The buffer this frame's requests are copied into (by every camera's raster node: each copy holds all the
    /// requests so far, so the last is complete).
    pub(crate) fn this_frame_buffer(&self) -> Option<&Buffer> {
        self.this_frame.map(|i| &self.readbacks[i].buffer)
    }
}

/// Hands the requests read back so far to the mesh manager, clears the count for this frame and picks a free
/// readback buffer for it. Before the mesh manager's writes, so the pages load this frame.
pub fn prepare_meshlet_page_requests(
    mut page_requests: ResMut<MeshletPageRequests>,
    mut meshlet_mesh_manager: ResMut<MeshletMeshManager>,
    render_queue: Res<RenderQueue>,
) {
    for readback in &page_requests.readbacks {
        if readback.state.load(Ordering::Acquire) == MAPPED {
            let data = core::mem::take(&mut *readback.data.lock().unwrap());
            readback.state.store(FREE, Ordering::Release);
            if let Some((&count, meshlets)) = data.split_first() {
                let count = (count as usize).min(meshlets.len());
                meshlet_mesh_manager.request_meshlet_pages(&meshlets[..count]);
            }
        }
    }
    render_queue.write_buffer(&page_requests.requests, 0, bytemuck::bytes_of(&0u32));
    page_requests.this_frame = page_requests
        .readbacks
        .iter()
        .position(|readback| readback.state.load(Ordering::Acquire) == FREE);
    if let Some(i) = page_requests.this_frame {
        page_requests.readbacks[i].state.store(COPIED, Ordering::Release);
    }
}

/// Maps this frame's readback buffer, after the frame's commands are submitted.
pub fn map_meshlet_page_requests(page_requests: Res<MeshletPageRequests>) {
    let Some(i) = page_requests.this_frame else {
        return;
    };
    let readback = &page_requests.readbacks[i];
    readback.state.store(MAPPING, Ordering::Release);
    let (buffer, state, data) = (readback.buffer.clone(), readback.state.clone(), readback.data.clone());
    readback.buffer.slice(..).map_async(MapMode::Read, move |result| {
        if result.is_ok() {
            let mapped = buffer.slice(..).get_mapped_range().unwrap();
            *data.lock().unwrap() = bytemuck::cast_slice(&mapped).to_vec();
            drop(mapped);
            buffer.unmap();
        }
        state.store(if result.is_ok() { MAPPED } else { FREE }, Ordering::Release);
    });
}
