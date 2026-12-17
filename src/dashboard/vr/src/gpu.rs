//! Vulkan renderer: copies each painted page into a device image and hands it to the
//! compositor bridge (`submit`). The bridge C library supplies the required device
//! extensions, picks the output device and presents the image.
use super::{H, Result, TEX_W as W, memory::Frame};
use ash::{
    Device, Entry, Instance,
    vk::{self, Handle},
};
use std::ffi::{CString, c_char};

/// Pixel format of the shared image: 8-bit BGRA, matching the Cairo surface.
pub const FORMAT: vk::Format = vk::Format::B8G8R8A8_UNORM;
const FAIL: vk::Result = vk::Result::ERROR_INITIALIZATION_FAILED;
/// Bridge C API (provided by the compositor bridge linked into the panel binary).
unsafe extern "C" {
    /// Writes the required device extension names for `gpu` (or the instance when 0) into
    /// `out`; returns the length.
    fn extensions(gpu: u64, out: *mut c_char, size: u32) -> u32;
    /// The compositor's Vulkan physical device handle, or 0.
    fn output_device(instance: u64) -> u64;
    /// Hands a finished image to the compositor's bridge.
    fn submit(
        instance: u64,
        gpu: u64,
        device: u64,
        queue: u64,
        family: u32,
        image: u64,
        format: i32,
        w: u32,
        h: u32,
    ) -> bool;
    /// Tells the bridge the panel is gone and the image must not be presented.
    fn detach_panel();
}
/// Lists the extension names the bridge requires for `gpu` (0 for instance extensions).
fn required_extensions(gpu: u64) -> Result<Vec<CString>> {
    let mut buf = [0u8; 4096];
    let len = unsafe { extensions(gpu, buf.as_mut_ptr().cast(), 4096) };
    if len > 4096 {
        return Err(FAIL);
    }
    std::str::from_utf8(buf.split(|&b| b == 0).next().unwrap_or_default())
        .map_err(|_| FAIL)?
        .split_ascii_whitespace()
        .map(|s| CString::new(s).map_err(|_| FAIL))
        .collect()
}
/// Owns the Vulkan instance (dropped after the device).
struct Vulkan {
    _entry: Entry,
    instance: Instance,
}
impl Drop for Vulkan {
    fn drop(&mut self) {
        unsafe { self.instance.destroy_instance(None) }
    }
}
/// Holds the Vulkan objects and the CPU-side page buffer.
pub struct Renderer {
    vk: Vulkan,
    d: Device,
    gpu: vk::PhysicalDevice,
    queue: vk::Queue,
    /// Graphics queue family index.
    family: u32,
    pool: vk::CommandPool,
    cmd: vk::CommandBuffer,
    fence: vk::Fence,
    /// True until the first frame is submitted (the image starts in the UNDEFINED layout).
    first: bool,
    frame: Frame,
    /// CPU-side RGBX page that `draw` paints into before copying to the frame.
    pub(super) page: Vec<u8>,
}
impl Renderer {
    /// Creates the instance, device, command pool and frame image using the bridge's
    /// required extensions.
    pub fn new() -> Result<Self> {
        unsafe {
            let entry = Entry::load().map_err(|_| FAIL)?;
            let names = required_extensions(0)?;
            let ptrs: Vec<_> = names.iter().map(|s| s.as_ptr()).collect();
            let app = vk::ApplicationInfo::default()
                .application_name(c"q1-panel")
                .api_version(vk::API_VERSION_1_1);
            let instance = entry.create_instance(
                &vk::InstanceCreateInfo::default()
                    .application_info(&app)
                    .enabled_extension_names(&ptrs),
                None,
            )?;
            let vk = Vulkan {
                _entry: entry,
                instance,
            };
            let i = &vk.instance;
            let mut gpu = vk::PhysicalDevice::from_raw(output_device(i.handle().as_raw()));
            if gpu.is_null() {
                gpu = *i.enumerate_physical_devices()?.first().ok_or(FAIL)?
            }
            let family = i
                .get_physical_device_queue_family_properties(gpu)
                .iter()
                .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                .ok_or(FAIL)? as u32;
            let names = required_extensions(gpu.as_raw())?;
            let ptrs: Vec<_> = names.iter().map(|s| s.as_ptr()).collect();
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[0.5])];
            let d = i.create_device(
                gpu,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&queues)
                    .enabled_extension_names(&ptrs),
                None,
            )?;
            let queue = d.get_device_queue(family, 0);
            let mut r = Self {
                vk,
                d,
                gpu,
                queue,
                family,
                pool: Default::default(),
                cmd: Default::default(),
                fence: Default::default(),
                first: true,
                frame: Frame::default(),
                page: vec![0; super::memory::BYTES],
            };
            let d = &r.d;
            r.pool = d.create_command_pool(
                &vk::CommandPoolCreateInfo::default()
                    .queue_family_index(family)
                    .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                None,
            )?;
            r.cmd = d.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(r.pool)
                    .command_buffer_count(1),
            )?[0];
            r.fence = d.create_fence(&vk::FenceCreateInfo::default(), None)?;
            r.frame
                .init(d, r.vk.instance.get_physical_device_memory_properties(gpu))?;
            Ok(r)
        }
    }
    /// `paint` draws in ordinary memory and the finished page is copied: cairo reads back what it blends over, and
    /// the mapped buffer is not cached.
    pub fn draw(&mut self, paint: impl FnOnce(&mut [u8]) -> bool) -> Result<()> {
        use vk::{AccessFlags as A, ImageLayout as L, PipelineStageFlags as S};
        if !paint(&mut self.page) {
            return Err(FAIL);
        }
        self.frame.pixels().copy_from_slice(&self.page);
        unsafe {
            let d = &self.d;
            let c = self.cmd;
            d.reset_command_buffer(c, vk::CommandBufferResetFlags::empty())?;
            d.begin_command_buffer(
                c,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            let barrier = |old, new, src, dst| {
                let b = vk::ImageMemoryBarrier::default()
                    .image(self.frame.image)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .subresource_range(
                        vk::ImageSubresourceRange::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR)
                            .level_count(1)
                            .layer_count(1),
                    )
                    .old_layout(old)
                    .new_layout(new)
                    .src_access_mask(src)
                    .dst_access_mask(dst);
                d.cmd_pipeline_barrier(
                    c,
                    S::TRANSFER,
                    S::TRANSFER,
                    vk::DependencyFlags::empty(),
                    &[],
                    &[],
                    &[b],
                );
            };
            barrier(
                if self.first {
                    L::UNDEFINED
                } else {
                    L::TRANSFER_SRC_OPTIMAL
                },
                L::TRANSFER_DST_OPTIMAL,
                if self.first {
                    A::empty()
                } else {
                    A::TRANSFER_READ
                },
                A::TRANSFER_WRITE,
            );
            let region = vk::BufferImageCopy::default()
                .image_subresource(
                    vk::ImageSubresourceLayers::default()
                        .aspect_mask(vk::ImageAspectFlags::COLOR)
                        .layer_count(1),
                )
                .image_extent(vk::Extent3D {
                    width: W,
                    height: H,
                    depth: 1,
                });
            d.cmd_copy_buffer_to_image(
                c,
                self.frame.buffer,
                self.frame.image,
                L::TRANSFER_DST_OPTIMAL,
                &[region],
            );
            barrier(
                L::TRANSFER_DST_OPTIMAL,
                L::TRANSFER_SRC_OPTIMAL,
                A::TRANSFER_WRITE,
                A::TRANSFER_READ,
            );
            d.end_command_buffer(c)?;
            d.reset_fences(&[self.fence])?;
            let cmds = [c];
            d.queue_submit(
                self.queue,
                &[vk::SubmitInfo::default().command_buffers(&cmds)],
                self.fence,
            )?;
            d.wait_for_fences(&[self.fence], true, 1_000_000_000)?;
            if !submit(
                self.vk.instance.handle().as_raw(),
                self.gpu.as_raw(),
                d.handle().as_raw(),
                self.queue.as_raw(),
                self.family,
                self.frame.image.as_raw(),
                FORMAT.as_raw(),
                W,
                H,
            ) {
                return Err(FAIL);
            }
            self.first = false;
            Ok(())
        }
    }
}
impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            if !self.first {
                detach_panel()
            }
            let d = &self.d;
            let _ = d.device_wait_idle();
            d.destroy_fence(self.fence, None);
            d.destroy_command_pool(self.pool, None);
            self.frame.release(d);
            d.destroy_device(None);
        }
    }
}
