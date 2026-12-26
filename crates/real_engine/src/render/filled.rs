//! Buffers that start with something in them.

use wgpu::util::BufferInitDescriptor;

pub(super) trait Filled {
    /// Like `create_buffer_init` of wgpu, which ends the program when the graphics
    /// card is gone. This one gives a buffer that is as useless as the card.
    fn create_filled_buffer(&self, about: &BufferInitDescriptor) -> wgpu::Buffer;
}

impl Filled for wgpu::Device {
    fn create_filled_buffer(&self, about: &BufferInitDescriptor) -> wgpu::Buffer {
        let length = about.contents.len();
        let buffer = self.create_buffer(&wgpu::BufferDescriptor {
            label: about.label,
            size: (length as u64).next_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT),
            usage: about.usage,
            mapped_at_creation: length > 0,
        });
        if length > 0 {
            if let Ok(mut place) = buffer.get_mapped_range_mut(..) {
                place.slice(..length).copy_from_slice(about.contents);
            }
            buffer.unmap();
        }
        buffer
    }
}
