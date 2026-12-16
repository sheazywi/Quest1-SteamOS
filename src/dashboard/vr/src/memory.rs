use super::{H, Result, TEX_W as W};
use ash::{Device, vk};

const LIMIT: u64 = 8 << 20;
pub const BYTES: usize = (W * H * 4) as usize;

fn reserve(used: u64, size: u64) -> Result<u64> {
    used.checked_add(size)
        .filter(|&v| size > 0 && v <= LIMIT)
        .ok_or(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY)
}

#[derive(Default)]
pub struct Frame {
    pub buffer: vk::Buffer,
    pub image: vk::Image,
    host: vk::DeviceMemory,
    local: vk::DeviceMemory,
    ptr: *mut u8,
    used: u64,
}

impl Frame {
    pub unsafe fn init(
        &mut self,
        d: &Device,
        props: vk::PhysicalDeviceMemoryProperties,
    ) -> Result<()> {
        use vk::MemoryPropertyFlags as M;
        let mut alloc = |req: vk::MemoryRequirements, want: M| {
            self.used = reserve(self.used, req.size)?;
            let index = (0..props.memory_type_count)
                .find(|&i| {
                    req.memory_type_bits & (1 << i) != 0
                        && props.memory_types[i as usize].property_flags.contains(want)
                })
                .ok_or(vk::Result::ERROR_FEATURE_NOT_PRESENT)?;
            unsafe {
                d.allocate_memory(
                    &vk::MemoryAllocateInfo::default()
                        .allocation_size(req.size)
                        .memory_type_index(index),
                    None,
                )
            }
        };
        unsafe {
            self.buffer = d.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(BYTES as u64)
                    .usage(vk::BufferUsageFlags::TRANSFER_SRC),
                None,
            )?;
            self.host = alloc(
                d.get_buffer_memory_requirements(self.buffer),
                M::HOST_VISIBLE | M::HOST_COHERENT,
            )?;
            d.bind_buffer_memory(self.buffer, self.host, 0)?;
            self.ptr = d
                .map_memory(self.host, 0, BYTES as u64, vk::MemoryMapFlags::empty())?
                .cast();
            self.image = d.create_image(
                &vk::ImageCreateInfo::default()
                    .flags(vk::ImageCreateFlags::MUTABLE_FORMAT)
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(super::gpu::FORMAT)
                    .extent(vk::Extent3D {
                        width: W,
                        height: H,
                        depth: 1,
                    })
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(
                        vk::ImageUsageFlags::TRANSFER_SRC
                            | vk::ImageUsageFlags::TRANSFER_DST
                            | vk::ImageUsageFlags::SAMPLED,
                    ),
                None,
            )?;
            self.local = alloc(d.get_image_memory_requirements(self.image), M::DEVICE_LOCAL)?;
            d.bind_image_memory(self.image, self.local, 0)?;
        }
        eprintln!("Quest panel frame allocations {} KiB", self.used / 1024);
        Ok(())
    }
    pub fn pixels(&mut self) -> &mut [u8] {
        assert!(!self.ptr.is_null());
        unsafe { std::slice::from_raw_parts_mut(self.ptr, BYTES) }
    }
    pub unsafe fn release(&mut self, d: &Device) {
        unsafe {
            if !self.ptr.is_null() {
                d.unmap_memory(self.host)
            }
            d.destroy_image(self.image, None);
            d.destroy_buffer(self.buffer, None);
            d.free_memory(self.local, None);
            d.free_memory(self.host, None);
        }
        *self = Self::default();
    }
}
#[test]
fn budget() {
    assert!(reserve(BYTES as u64, BYTES as u64).is_ok());
    assert!(reserve(LIMIT, 1).is_err());
    assert!(reserve(1, u64::MAX).is_err());
    assert!(reserve(0, 0).is_err());
}
