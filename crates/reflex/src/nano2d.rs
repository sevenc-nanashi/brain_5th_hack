//! Scoped, synchronous access to V690_H1 Nano2D. See the crate README for an example.

extern crate alloc;

/// A rectangle in pixels, with an exclusive right/bottom edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Busy,
    InvalidSize,
    InvalidRect,
    PixelCount,
    SizeMismatch,
    OutOfMemory,
    Driver {
        status: &'static str,
        call: &'static str,
        code: i32,
    },
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Driver { status, call, code } => write!(f, "{status} at {call} (code {code})"),
            other => write!(f, "{other:?}"),
        }
    }
}

impl core::error::Error for Error {}

/// Session-owned native-format 32bpp image. Handles cannot escape their context.
#[derive(Clone, Copy, Debug)]
pub struct Surface<'gpu> {
    #[cfg(all(target_arch = "arm", target_os = "none"))]
    index: usize,
    width: u32,
    height: u32,
    marker: core::marker::PhantomData<*mut &'gpu ()>,
}

impl Surface<'_> {
    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }
}

#[cfg(all(target_arch = "arm", target_os = "none"))]
mod device;
#[cfg(all(target_arch = "arm", target_os = "none"))]
pub use device::{Context, with_context};

const ORIGINAL_FREE_BRANCH: u32 = 0xea00_42d2;
const VARIABLE_FREE_BRANCH: u32 = 0xea00_424e;
const _: () = {
    assert!(0x6009_3138u32 + (ORIGINAL_FREE_BRANCH & 0x00ff_ffff) * 4 == 0x600a_3c80);
    assert!(0x6009_3138u32 + (VARIABLE_FREE_BRANCH & 0x00ff_ffff) * 4 == 0x600a_3a70);
};

#[cfg(any(test, all(target_arch = "arm", target_os = "none")))]
#[repr(C)]
struct AllocationLink {
    previous: *mut AllocationLink,
    next: *mut AllocationLink,
}

// V690_H1's allocator appends a node but omits updating the sentinel's previous link.
#[cfg(any(test, all(target_arch = "arm", target_os = "none")))]
unsafe fn repair_allocation_tail(head: *mut AllocationLink, count: u32) -> bool {
    unsafe {
        if head.is_null() || count > 1024 {
            return false;
        }
        let mut previous = head;
        let mut node = (*head).next;
        for _ in 0..count {
            if node.is_null() || node == head || (*node).previous != previous {
                return false;
            }
            previous = node;
            node = (*node).next;
        }
        if node != head {
            return false;
        }
        (*head).previous = previous;
        true
    }
}

#[cfg(any(test, all(target_arch = "arm", target_os = "none")))]
// V690_H1's command ring at 0x60800000; see system 0x91fd8.
#[repr(C)]
struct Queue {
    memory: *mut u32,
    reserved: u32,
    physical: u64,
    gpu: u32,
    capacity: u32,
    used: u32,
    mutex: i32,
}

#[cfg(any(test, all(target_arch = "arm", target_os = "none")))]
impl Queue {
    // Requires a fresh queue allocation; preserve the physical key used by native free.
    unsafe fn align_start(&mut self) {
        let skip = self.gpu.wrapping_neg() & 15;
        self.memory = unsafe { self.memory.byte_add(skip as usize) };
        self.gpu += skip;
        self.capacity -= skip / 4;
    }
}

#[cfg(any(test, all(target_arch = "arm", target_os = "none")))]
fn poll_result(irq: u32, done: bool, elapsed_us: u64) -> Result<bool, &'static str> {
    if irq & 0xc000_0000 != 0 {
        Err("GPU BUS/MMU ERROR")
    } else if done {
        Ok(true)
    } else if elapsed_us >= 500_000 {
        Err("GPU TIMEOUT")
    } else {
        Ok(false)
    }
}

#[cfg(any(test, all(target_arch = "arm", target_os = "none")))]
fn returned_to_ring(dma: u32, address: u32) -> bool {
    dma.wrapping_sub(address) <= 16
}

#[cfg(any(test, all(target_arch = "arm", target_os = "none")))]
fn gpu_clock(value: u32) -> Result<u32, &'static str> {
    if value & (1 << 31) == 0 {
        return Err("GPU CLOCK NOT PRESENT");
    }
    if value & (1 << 30) != 0 {
        return if value & (7 << 24) != 0 {
            Ok(value)
        } else {
            Err("GPU CLOCK HAS NO SOURCE")
        };
    }
    if value & (1 << 29) != 0 {
        return Err("GPU CLOCK IN USE");
    }
    // PCC3 GPU2D: select the already-running NIC1 bus, then enable the gate.
    Ok((value & !(7 << 24)) | (1 << 24) | (1 << 30))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aligns_queue_without_changing_its_allocation_key_or_end() {
        let mut memory = [0u32; 32];
        for offset in [0, 4, 8, 12] {
            let gpu = 0x60e8_8ed0 + offset;
            let mut queue = Queue {
                memory: memory.as_mut_ptr(),
                reserved: 0,
                physical: u64::from(gpu),
                gpu,
                capacity: 32,
                used: 0,
                mutex: 9,
            };
            let end = queue.gpu + queue.capacity * 4;
            unsafe {
                queue.align_start();
            }
            let skipped = queue.gpu - gpu;
            assert_eq!(queue.gpu & 15, 0);
            assert_eq!(queue.gpu + queue.capacity * 4, end);
            assert_eq!(queue.physical, u64::from(gpu));
            assert_eq!(queue.memory, unsafe {
                memory.as_mut_ptr().byte_add(skipped as usize)
            });
            assert_eq!(queue.mutex, 9);
        }
    }

    #[test]
    fn return_fetch_may_point_just_past_the_wait_link() {
        let ring = 0x60e6_e1d0;
        assert!(returned_to_ring(ring, ring));
        assert!(returned_to_ring(ring + 8, ring));
        assert!(returned_to_ring(ring + 16, ring));
        assert!(!returned_to_ring(ring - 8, ring));
        assert!(!returned_to_ring(ring + 24, ring));
    }

    #[test]
    fn preserves_all_allocations_across_native_insertions_and_reverse_frees() {
        let mut nodes: [AllocationLink; 4] = core::array::from_fn(|_| AllocationLink {
            previous: core::ptr::null_mut(),
            next: core::ptr::null_mut(),
        });
        unsafe {
            let head = nodes.as_mut_ptr();
            (*head).previous = head;
            (*head).next = head;
            assert!(repair_allocation_tail(head, 0));
            // Mirror 0x91498..0x914b4: ring, source, then destination allocations.
            for count in 1..=3 {
                let node = head.add(count);
                let previous = (*head).previous;
                (*previous).next = node;
                (*node).previous = previous;
                (*node).next = head;
                assert!(repair_allocation_tail(head, count as u32));
                assert_eq!((*head).previous, node);
                assert_eq!((*head).next, head.add(1));
            }
            for count in (1..=3).rev() {
                let node = head.add(count);
                let previous = (*node).previous;
                let next = (*node).next;
                (*previous).next = next;
                (*next).previous = previous;
                assert!(repair_allocation_tail(head, count as u32 - 1));
            }
            assert!(!repair_allocation_tail(head, 1));
            assert_eq!((*head).previous, head);
            (*head).next = head.add(1);
            (*head.add(1)).next = head.add(1);
            assert!(!repair_allocation_tail(head, 1));
            assert_eq!((*head).previous, head);
        }
    }

    #[test]
    fn bounds_gpu_waits_and_prioritizes_hardware_errors() {
        assert_eq!(poll_result(1, false, 499_999), Ok(false));
        assert_eq!(poll_result(0, false, 500_000), Err("GPU TIMEOUT"));
        assert_eq!(poll_result(1 << 13, true, 500_000), Ok(true));
        for error in [1 << 30, 1 << 31] {
            assert_eq!(poll_result(error, true, 0), Err("GPU BUS/MMU ERROR"));
        }
    }

    #[test]
    fn prepares_only_an_available_stopped_gpu_clock() {
        assert_eq!(gpu_clock(0x8000_0000), Ok(0xc100_0000));
        assert_eq!(gpu_clock(0x8700_0123), Ok(0xc100_0123));
        assert_eq!(gpu_clock(0xc700_0123), Ok(0xc700_0123));
        assert_eq!(gpu_clock(0), Err("GPU CLOCK NOT PRESENT"));
        assert_eq!(gpu_clock(0xc000_0000), Err("GPU CLOCK HAS NO SOURCE"));
        assert_eq!(gpu_clock(0xa100_0000), Err("GPU CLOCK IN USE"));
    }
}
