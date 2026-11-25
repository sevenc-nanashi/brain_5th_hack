use super::*;
use alloc::vec::Vec;
use core::{arch::asm, mem, ptr};

struct State {
    status: &'static str,
    call: &'static str,
    result: i32,
    fatal: bool,
    context: u32,
    references: i32,
    register_base: u32,
}

impl Default for State {
    fn default() -> Self {
        Self {
            status: "IDLE",
            call: "--",
            result: 0,
            fatal: false,
            context: 0,
            references: 0,
            register_base: 0,
        }
    }
}

impl State {
    fn begin(&mut self, call: &'static str) {
        if self.status == "IDLE" || self.status == "RUNNING" {
            self.status = "RUNNING";
            self.call = call;
        }
    }

    fn error(&self) -> Error {
        Error::Driver {
            status: self.status,
            call: self.call,
            code: self.result,
        }
    }
}

/// A GPU session. Images and queued commands are owned by this scope.
pub struct Context<'gpu> {
    state: &'gpu mut State,
    buffers: &'gpu mut Vec<Buffer>,
    pending: &'gpu mut bool,
    marker: core::marker::PhantomData<*mut &'gpu ()>,
}

impl<'gpu> Context<'gpu> {
    fn ready(&self) -> Result<(), Error> {
        if self.state.fatal || self.state.status == "API ERROR" {
            Err(self.state.error())
        } else {
            Ok(())
        }
    }

    fn returned(&mut self, call: &'static str, code: i32) -> Result<(), Error> {
        if self.state.returned(call, code).is_err() {
            self.state.fatal = true;
            Err(self.state.error())
        } else {
            Ok(())
        }
    }

    /// Allocate a zeroed native-format, linear 32bpp image. The session frees it automatically.
    pub fn create_surface(&mut self, width: u32, height: u32) -> Result<Surface<'gpu>, Error> {
        self.ready()?;
        if width == 0
            || height == 0
            || width > i16::MAX as u32
            || height > i16::MAX as u32
            || u64::from(width) * u64::from(height) * 4 > i32::MAX as u64
        {
            return Err(Error::InvalidSize);
        }
        self.buffers
            .try_reserve(1)
            .map_err(|_| Error::OutOfMemory)?;
        self.state.begin("ALLOC BUFFER");
        let mut buffer = Buffer::new(width, height);
        unsafe {
            let allocate: unsafe extern "C" fn(*mut Buffer) -> i32 =
                mem::transmute(0x6000_6528usize);
            let code = allocate(&mut buffer);
            let index = self.buffers.len();
            self.buffers.push(buffer);
            self.returned("ALLOC BUFFER", code)?;
            if repair_allocations(self.state).is_err() {
                self.state.fatal = true;
                return Err(self.state.error());
            }
            let buffer = &self.buffers[index];
            if buffer.memory.is_null()
                || buffer.stride < (width * 4) as i32
                || u64::from(buffer.stride as u32) * u64::from(height) > isize::MAX as u64
            {
                self.state.status = "INVALID BUFFER LAYOUT";
                self.state.fatal = true;
                return Err(self.state.error());
            }
            let bytes = buffer.stride as usize * height as usize;
            ptr::write_bytes(buffer.memory.cast::<u8>(), 0, bytes);
            let clean: unsafe extern "C" fn(*mut u32, usize) = mem::transmute(0x600a_7060usize);
            clean(buffer.memory, bytes);
            asm!("dsb sy", options(nostack, preserves_flags));
            Ok(Surface {
                index,
                width,
                height,
                marker: core::marker::PhantomData,
            })
        }
    }

    /// Queue a solid fill. Colors are raw native-format 32-bit words; channel order is unverified.
    pub fn fill(&mut self, surface: &Surface<'gpu>, color: u32) -> Result<(), Error> {
        self.fill_rect(
            surface,
            Rect {
                x: 0,
                y: 0,
                width: surface.width,
                height: surface.height,
            },
            color,
        )
    }

    /// Queue a fill inside an image. Rectangles outside the image are rejected.
    pub fn fill_rect(
        &mut self,
        surface: &Surface<'gpu>,
        rect: Rect,
        color: u32,
    ) -> Result<(), Error> {
        self.ready()?;
        if rect.width == 0
            || rect.height == 0
            || u64::from(rect.x) + u64::from(rect.width) > u64::from(surface.width)
            || u64::from(rect.y) + u64::from(rect.height) > u64::from(surface.height)
        {
            return Err(Error::InvalidRect);
        }
        let rectangle = [
            rect.x as i32,
            rect.y as i32,
            rect.width as i32,
            rect.height as i32,
        ];
        self.state.begin("FILL");
        *self.pending = true;
        unsafe {
            let fill: unsafe extern "C" fn(*mut Buffer, *const [i32; 4], u32, i32) -> i32 =
                mem::transmute(0x6000_6540usize);
            let code = fill(&mut self.buffers[surface.index], &rectangle, color, 0);
            self.returned("FILL", code)
        }
    }

    /// Queue an equal-size, unblended copy. Scaling and overlapping subregions are not exposed.
    pub fn copy(
        &mut self,
        source: &Surface<'gpu>,
        destination: &Surface<'gpu>,
    ) -> Result<(), Error> {
        self.ready()?;
        if (source.width, source.height) != (destination.width, destination.height) {
            return Err(Error::SizeMismatch);
        }
        if source.index == destination.index {
            return Ok(());
        }
        self.state.begin("BLIT");
        *self.pending = true;
        unsafe {
            let blit: unsafe extern "C" fn(
                *mut Buffer,
                *const [i32; 4],
                *mut Buffer,
                *const [i32; 4],
                i32,
            ) -> i32 = mem::transmute(0x6000_6544usize);
            let buffers = self.buffers.as_mut_ptr();
            let code = blit(
                buffers.add(destination.index),
                ptr::null(),
                buffers.add(source.index),
                ptr::null(),
                0,
            );
            self.returned("BLIT", code)
        }
    }

    /// Submit queued work and wait for completion (500ms per GPU wait).
    pub fn flush(&mut self) -> Result<(), Error> {
        self.ready()?;
        if !*self.pending {
            return Ok(());
        }
        self.state.begin("COMMIT");
        if unsafe { commit(self.state, "COMMIT") }.is_err() {
            self.state.fatal = true;
            return Err(self.state.error());
        }
        *self.pending = false;
        Ok(())
    }

    /// Upload tightly packed row-major pixels after completing earlier GPU work.
    pub fn write_pixels(&mut self, surface: &Surface<'gpu>, pixels: &[u32]) -> Result<(), Error> {
        if pixels.len() != surface.width as usize * surface.height as usize {
            return Err(Error::PixelCount);
        }
        self.flush()?;
        self.state.begin("WRITE PIXELS");
        let buffer = &self.buffers[surface.index];
        unsafe {
            for (y, row) in pixels.chunks_exact(surface.width as usize).enumerate() {
                ptr::copy_nonoverlapping(
                    row.as_ptr(),
                    buffer.memory.byte_add(y * buffer.stride as usize),
                    row.len(),
                );
            }
            let clean: unsafe extern "C" fn(*mut u32, usize) = mem::transmute(0x600a_7060usize);
            clean(
                buffer.memory,
                buffer.stride as usize * surface.height as usize,
            );
            asm!("dsb sy", options(nostack, preserves_flags));
        }
        Ok(())
    }

    /// Finish GPU work, invalidate its CPU cache view, and read tightly packed row-major pixels.
    pub fn read_pixels(
        &mut self,
        surface: &Surface<'gpu>,
        pixels: &mut [u32],
    ) -> Result<(), Error> {
        if pixels.len() != surface.width as usize * surface.height as usize {
            return Err(Error::PixelCount);
        }
        self.flush()?;
        self.state.begin("READ PIXELS");
        let buffer = &self.buffers[surface.index];
        unsafe {
            let invalidate: unsafe extern "C" fn(*mut u32, usize) =
                mem::transmute(0x600a_7090usize);
            invalidate(
                buffer.memory,
                buffer.stride as usize * surface.height as usize,
            );
            asm!("dsb sy", options(nostack, preserves_flags));
            for (y, row) in pixels.chunks_exact_mut(surface.width as usize).enumerate() {
                ptr::copy_nonoverlapping(
                    buffer.memory.byte_add(y * buffer.stride as usize),
                    row.as_mut_ptr(),
                    row.len(),
                );
            }
        }
        Ok(())
    }
}

core::arch::global_asm!(
    ".arm",
    ".section .text.reflex_nano_stack,\"ax\"",
    ".balign 4",
    ".global reflex_nano_stack",
    ".type reflex_nano_stack,%function",
    "reflex_nano_stack:",
    "push {{r4, lr}}",
    "mov r4, sp",
    "mov sp, r2",
    "mov r3, r0",
    "mov r0, r1",
    "blx r3",
    "mov sp, r4",
    "pop {{r4, pc}}",
);

#[repr(C, align(16))]
struct Stack([u8; 64 * 1024]);
static mut STACK: Stack = Stack([0; 64 * 1024]);
static ACTIVE: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// Run GPU work with automatic flush and cleanup, on a dedicated stack.
///
/// # Panics
/// Panics after cleanup if the GPU or driver cannot recover. Restart the device afterward.
///
/// # Safety
/// Requires privileged V690_H1 execution on the PEG task and exclusive use of Nano2D.
/// The closure must return normally: do not panic, exit the app, or yield to another GPU user.
pub unsafe fn with_context<R, F>(operation: F) -> Result<R, Error>
where
    F: for<'gpu> FnOnce(&mut Context<'gpu>) -> Result<R, Error>,
{
    use core::sync::atomic::Ordering;
    if ACTIVE.swap(true, Ordering::AcqRel) {
        return Err(Error::Busy);
    }
    struct Frame<F, R> {
        operation: Option<F>,
        result: Option<Result<R, Error>>,
        fatal: bool,
    }
    unsafe extern "C" fn invoke<F, R>(pointer: *mut core::ffi::c_void)
    where
        F: for<'gpu> FnOnce(&mut Context<'gpu>) -> Result<R, Error>,
    {
        let frame = unsafe { &mut *pointer.cast::<Frame<F, R>>() };
        let mut state = State::default();
        frame.result =
            Some(unsafe { run(&mut state, frame.operation.take().expect("invoked once")) });
        frame.fatal = state.fatal;
    }
    let mut frame = Frame {
        operation: Some(operation),
        result: None,
        fatal: false,
    };
    unsafe {
        unsafe extern "C" {
            fn reflex_nano_stack(
                call: unsafe extern "C" fn(*mut core::ffi::c_void),
                data: *mut core::ffi::c_void,
                top: *mut u8,
            );
        }
        reflex_nano_stack(
            invoke::<F, R>,
            (&mut frame as *mut Frame<F, R>).cast(),
            ptr::addr_of_mut!(STACK)
                .cast::<u8>()
                .add(mem::size_of::<Stack>()),
        );
    }
    ACTIVE.store(false, Ordering::Release);
    let result = frame.result.expect("GPU stack callback returned");
    assert!(
        !frame.fatal,
        "Nano2D cannot recover: {}",
        result
            .as_ref()
            .err()
            .expect("fatal GPU failure returns an error")
    );
    result
}

unsafe fn set_free_branch(instruction: u32) -> bool {
    unsafe {
        let saved: u32;
        asm!("mrs {saved}, cpsr", "cpsid if", saved = out(reg) saved, options(nostack, preserves_flags));
        let result = (|| {
            let format: u32;
            asm!("mrc p15, 0, {v}, c2, c0, 2", v = out(reg) format, options(nostack, preserves_flags));
            if format & (1 << 31) != 0 {
                return false;
            }
            let code: u32;
            let writable: u32;
            asm!(
                "mcr p15, 0, {address}, c7, c8, 0", "isb",
                "mrc p15, 0, {code}, c7, c4, 0",
                "mcr p15, 0, {alias}, c7, c8, 1", "isb",
                "mrc p15, 0, {writable}, c7, c4, 0",
                address = in(reg) 0x6009_3130u32, alias = in(reg) 0x3009_3130u32,
                code = out(reg) code, writable = out(reg) writable,
                options(nostack, preserves_flags),
            );
            if (code | writable) & 1 != 0
                || code & 0xffff_f000 != 0x6009_3000
                || (code ^ writable) & 0xffff_f000 != 0
            {
                return false;
            }
            // Use the writable RAM alias and cache synchronization used by Resident's log hook.
            (0x3009_3130 as *mut u32).write_volatile(instruction);
            asm!(
                "mcr p15, 0, {alias}, c7, c10, 1", "dsb sy",
                "mcr p15, 0, {address}, c7, c6, 1", "dsb sy",
                "mcr p15, 0, {zero}, c7, c5, 0",
                "mcr p15, 0, {zero}, c7, c5, 6",
                "dsb sy", "isb",
                address = in(reg) 0x6009_3130u32, alias = in(reg) 0x3009_3130u32,
                zero = in(reg) 0u32, options(nostack, preserves_flags),
            );
            (0x6009_3130 as *const u32).read_volatile() == instruction
        })();
        asm!("msr cpsr_c, {saved}", saved = in(reg) saved, options(nostack, preserves_flags));
        result
    }
}

// The firmware uses 16-bit format and 8-bit orientation enums, not C int enums.
#[repr(C)]
struct Buffer {
    width: i32,
    height: i32,
    aligned_width: i32,
    aligned_height: i32,
    stride: i32,
    format: i16,
    orientation: i8,
    padding: u8,
    tiling: i32,
    handle: u32,
    memory: *mut u32,
    gpu: u32,
    unknown: [u32; 18],
}
impl Buffer {
    fn new(width: u32, height: u32) -> Self {
        Self {
            width: width as i32,
            height: height as i32,
            aligned_width: 0,
            aligned_height: 0,
            stride: 0,
            format: 0,
            orientation: 0,
            padding: 0,
            tiling: 1,
            handle: 0,
            memory: ptr::null_mut(),
            gpu: 0,
            unknown: [0; 18],
        }
    }
}
const _: () = {
    assert!(mem::size_of::<Buffer>() == 0x70);
    assert!(mem::offset_of!(Buffer, format) == 0x14);
    assert!(mem::offset_of!(Buffer, memory) == 0x20);
    assert!(mem::offset_of!(Buffer, gpu) == 0x24);
};

impl State {
    fn returned(&mut self, call: &'static str, result: i32) -> Result<(), ()> {
        if result == 0 {
            Ok(())
        } else {
            self.call = call;
            self.result = result;
            self.status = "API ERROR";
            Err(())
        }
    }
}

const _: () = {
    assert!(mem::offset_of!(Queue, gpu) == 0x10);
    assert!(mem::offset_of!(Queue, mutex) == 0x1c);
    assert!(mem::size_of::<Queue>() == 0x20);
};

// Split native kernel open so WAIT/LINK is aligned and visible before FE starts fetching.
unsafe fn prepare_kernel(m: &mut State) -> Result<bool, ()> {
    unsafe {
        let references = 0x608b_5a08 as *mut u32;
        if references.read_volatile() != 0 {
            return Ok(false);
        }
        let initialize: unsafe extern "C" fn() -> i32 = mem::transmute(0x6009_3b30usize);
        let allocate_queue: unsafe extern "C" fn() -> i32 = mem::transmute(0x6009_3f58usize);
        let start: unsafe extern "C" fn() -> i32 = mem::transmute(0x6009_40ccusize);
        let wait_link: unsafe extern "C" fn(*mut u32, u32, *mut u32) -> i32 =
            mem::transmute(0x6009_42e4usize);
        let clean: unsafe extern "C" fn(*mut u32, usize) = mem::transmute(0x600a_7060usize);
        m.begin("INIT KERNEL");
        m.returned("INIT KERNEL", initialize())?;
        probe(m);
        m.begin("ALLOC QUEUE");
        m.returned("ALLOC QUEUE", allocate_queue())?;
        repair_allocations(m)?;
        let queue = &mut *(0x6080_0000 as *mut Queue);
        queue.align_start();
        m.begin("PREPARE INITIAL WAIT");
        m.returned(
            "PREPARE INITIAL WAIT",
            wait_link(queue.memory, queue.gpu, &mut queue.used),
        )?;
        clean(queue.memory, queue.used as usize * 4);
        asm!("dsb sy", options(nostack, preserves_flags));
        m.begin("START GPU");
        m.returned("START GPU", start())?;
        // Borrow one kernel reference so public open skips the unsynchronized native startup.
        references.write_volatile(1);
        Ok(true)
    }
}

// The running WAIT must remain visible until its replacement's argument reaches the GPU.
unsafe fn publish_wait(memory: *mut u32, command: u32, argument: u32) {
    unsafe {
        let clean: unsafe extern "C" fn(*mut u32, usize) = mem::transmute(0x600a_7060usize);
        memory.add(1).write_volatile(argument);
        clean(memory, 8);
        asm!("dsb sy", options(nostack, preserves_flags));
        memory.write_volatile(command);
        clean(memory, 8);
        asm!("dsb sy", options(nostack, preserves_flags));
    }
}

unsafe fn commit(m: &mut State, call: &'static str) -> Result<(), ()> {
    unsafe {
        let lock: unsafe extern "C" fn(i32, i32) -> i32 = mem::transmute(0x600a_5074usize);
        let unlock: unsafe extern "C" fn(i32) -> i32 = mem::transmute(0x600a_5470usize);
        let event: unsafe extern "C" fn(*mut Queue) -> i32 = mem::transmute(0x6009_4244usize);
        let wait_link: unsafe extern "C" fn(*mut u32, u32, *mut u32) -> i32 =
            mem::transmute(0x6009_42e4usize);
        let clean: unsafe extern "C" fn(*mut u32, usize) = mem::transmute(0x600a_7060usize);
        let queue = 0x6080_0000 as *mut Queue;
        // GPU2D is GIC SPI 52 (ID 84). Keep GPU events enabled; mask only CPU delivery.
        // Reuse the native OS distributor (system 0xb2c10), not a Linux physical constant.
        let gic_base = (0x6082_0288 as *const u32).read_volatile();
        let cbar: u32;
        asm!("mrc p15, 4, {value}, c15, c0, 0", value = out(reg) cbar, options(nostack, preserves_flags));
        if gic_base != (cbar & 0xffff_8000) + 0x1000 {
            m.status = "GIC BASE MISMATCH";
            return Err(());
        }
        let gic_enable = (gic_base + 0x108) as *mut u32;
        let gic_disable = (gic_base + 0x188) as *mut u32;
        m.begin("CHECK GIC MAPPING");
        // ATS1CPW checks the native OS mapping without touching an unmapped peripheral.
        let translation: u32;
        asm!(
            "mcr p15, 0, {address}, c7, c8, 1",
            "isb",
            "mrc p15, 0, {result}, c7, c4, 0",
            address = in(reg) gic_disable,
            result = out(reg) translation,
            options(nostack, preserves_flags),
        );
        if translation & 1 != 0 || translation & 0xffff_f000 != gic_base {
            m.status = "GIC MAPPING ERROR";
            return Err(());
        }
        m.begin("QUEUE LOCK");
        m.returned("QUEUE LOCK", lock((*queue).mutex, 0))?;
        m.begin("READ GPU IRQ MASK");
        let gpu_irq = 1 << 20;
        let saved_gic = gic_enable.read_volatile() & gpu_irq;
        m.begin("READ GPU EVENTS");
        let registers = m.register_base as *mut u32;
        let irq_enable = registers.add(0x14 / 4);
        let saved_interrupts = irq_enable.read_volatile();
        let result = (|| {
            m.begin("COPY COMMANDS");
            let hardware = (m.context as *const u8).add(0x960).cast::<*mut u8>().read();
            let commands = hardware.add(0xe8).cast::<*const u32>().read();
            let words = hardware.add(0xf0).cast::<u32>().read();
            // Flush + semaphore + stall (6), largest event (8), trailing WAIT/LINK (4).
            if u64::from((*queue).used) + u64::from(words) + 18 > u64::from((*queue).capacity) {
                return m.returned(call, 5);
            }
            let acknowledge = registers.add(0x10 / 4);
            let dma = registers.add(0x664 / 4);
            let mut irq = acknowledge.read_volatile();
            if irq & 0xc000_0000 != 0 {
                m.status = "GPU BUS/MMU ERROR";
                m.call = call;
                return Err(());
            }
            irq = 0;
            let start = (*queue).used;
            ptr::copy_nonoverlapping(
                commands,
                (*queue).memory.add(start as usize),
                words as usize,
            );
            hardware.add(0xf0).cast::<u32>().write(0);
            hardware.add(0xf4).cast::<u32>().write(0);
            (*queue).used += words;
            // GL_FLUSH_CACHE.PE2D, SEMAPHORE FE->PE, STALL FE->PE (etnaviv_buffer_queue).
            let fence = [0x0801_0e03, 8, 0x0801_0e02, 0x701, 0x4800_0000, 0x701];
            ptr::copy_nonoverlapping(
                fence.as_ptr(),
                (*queue).memory.add((*queue).used as usize),
                fence.len(),
            );
            (*queue).used += fence.len() as u32;
            m.begin("APPEND EVENT");
            m.returned(call, event(queue))?;
            let tail = (*queue).used;
            let mut wait_words = 0;
            m.begin("APPEND WAIT");
            m.returned(
                call,
                wait_link(
                    (*queue).memory.add(tail as usize),
                    (*queue).gpu + tail * 4,
                    &mut wait_words,
                ),
            )?;
            (*queue).used += wait_words;

            clean(
                (*queue).memory.add(start as usize),
                ((*queue).used - start) as usize * 4,
            );
            asm!("dsb sy", options(nostack, preserves_flags));
            m.begin(call);
            // Poll the GPU event ourselves while its CPU interrupt is masked.
            gic_disable.write_volatile(gpu_irq);
            asm!("dsb sy", options(nostack, preserves_flags));
            irq_enable.write_volatile(0xc000_2000);
            asm!("dsb sy", options(nostack, preserves_flags));
            publish_wait(
                (*queue).memory,
                0x4000_0000 | (((*queue).used - start) / 2),
                (*queue).gpu + start * 4,
            );
            let began = crate::runtime::micros();
            loop {
                irq |= acknowledge.read_volatile();
                // The pixel-engine event follows the explicit cache flush and stall.
                match poll_result(
                    irq,
                    irq & (1 << 13) != 0,
                    crate::runtime::micros().wrapping_sub(began),
                ) {
                    Ok(true) => break,
                    Ok(false) => core::hint::spin_loop(),
                    Err(status) => {
                        m.status = status;
                        m.call = call;
                        return Err(());
                    }
                }
            }
            // Return the command processor to the initial WAIT/LINK before reusing the ring.
            m.returned(
                call,
                wait_link((*queue).memory, (*queue).gpu, ptr::null_mut()),
            )?;
            clean((*queue).memory, wait_words as usize * 4);
            asm!("dsb sy", options(nostack, preserves_flags));
            publish_wait(
                (*queue).memory.add(tail as usize),
                0x4000_0000 | (wait_words / 2),
                (*queue).gpu,
            );
            let began = crate::runtime::micros();
            loop {
                irq |= acknowledge.read_volatile();
                let position = dma.read_volatile();
                // PE completion is already established; now wait for the return LINK fetch.
                let idle = returned_to_ring(position, (*queue).gpu);
                match poll_result(irq, idle, crate::runtime::micros().wrapping_sub(began)) {
                    Ok(true) => break,
                    Ok(false) => core::hint::spin_loop(),
                    Err(status) => {
                        m.status = status;
                        m.call = "QUEUE RETURN";
                        return Err(());
                    }
                }
            }
            (*queue).used = wait_words;
            Ok(())
        })();
        irq_enable.write_volatile(if result.is_ok() { saved_interrupts } else { 0 });
        asm!("dsb sy", options(nostack, preserves_flags));
        if saved_gic != 0 {
            gic_enable.write_volatile(saved_gic);
            asm!("dsb sy", options(nostack, preserves_flags));
        }
        let unlocked = m.returned("QUEUE UNLOCK", unlock((*queue).mutex));
        result.and(unlocked)
    }
}

unsafe fn exercise<R>(
    m: &mut State,
    operation: impl for<'gpu> FnOnce(&mut Context<'gpu>) -> Result<R, Error>,
    output: &mut Option<Result<R, Error>>,
) {
    unsafe {
        let create_mutex: unsafe extern "C" fn(i32, *const [u32; 3]) -> i32 =
            mem::transmute(0x600a_58d4usize);
        let lock: unsafe extern "C" fn(i32, i32) -> i32 = mem::transmute(0x600a_5074usize);
        let unlock: unsafe extern "C" fn() -> i32 = mem::transmute(0x600a_566cusize);
        let open: unsafe extern "C" fn() -> i32 = mem::transmute(0x6000_6520usize);
        let close: unsafe extern "C" fn() -> i32 = mem::transmute(0x6000_6524usize);
        let free: unsafe extern "C" fn(*mut Buffer) -> i32 = mem::transmute(0x6000_652cusize);
        m.begin("CREATE MUTEX");
        let result = create_mutex(8, &[2, 0, 0]);
        if result != -41 && m.returned("CREATE MUTEX", result).is_err() {
            return;
        }
        m.begin("LOCK");
        if m.returned("LOCK", lock(8, 0)).is_err() {
            return;
        }
        probe(m);
        let state_before = [
            m.context,
            m.references as u32,
            (0x608b_5a08 as *const u32).read_volatile(),
        ];
        m.begin("CLOCK");
        let clock = 0x40b3_0144 as *mut u32;
        let clock_before = clock.read_volatile();
        let configured = match gpu_clock(clock_before) {
            Ok(value) => value,
            Err(status) => {
                m.status = status;
                m.call = "CLOCK";
                let _ = m.returned("UNLOCK", unlock());
                return;
            }
        };
        if configured != clock_before {
            // Parent selection is writable only while CGC is clear.
            clock.write_volatile(configured & !(1 << 30));
            clock.write_volatile(configured);
            asm!("dsb sy", options(nostack, preserves_flags));
        }
        let clock_after = clock.read_volatile();
        if clock_after & 0x4700_0000 != configured & 0x4700_0000 {
            m.status = "GPU CLOCK SETUP FAILED";
            m.call = "CLOCK";
            clock.write_volatile(clock_before);
            asm!("dsb sy", options(nostack, preserves_flags));
            let _ = m.returned("UNLOCK", unlock());
            return;
        }
        let prepared = match prepare_kernel(m) {
            Ok(prepared) => prepared,
            Err(()) => {
                m.fatal = true;
                let _ = m.returned("UNLOCK", unlock());
                return;
            }
        };
        m.begin("OPEN");
        if m.returned("OPEN", open()).is_err() {
            // Native open does not unwind every failed initialization step.
            m.fatal = true;
            let _ = m.returned("UNLOCK", unlock());
            return;
        }
        if prepared {
            let references = 0x608b_5a08 as *mut u32;
            references.write_volatile(references.read_volatile() - 1);
        }
        probe(m);
        let control = m.register_base as *mut u32;
        const DISABLE_DEBUG_REGISTERS: u32 = 1 << 11;
        let control_before = control.read_volatile();
        let mut buffers = alloc::vec::Vec::new();
        let mut pending = false;
        let result = (|| {
            m.begin("ENABLE GPU DEBUG");
            // HI_CLOCK_CONTROL gates the FE state/command registers used by our waits.
            control.write_volatile(control_before & !DISABLE_DEBUG_REGISTERS);
            asm!("dsb sy", options(nostack, preserves_flags));
            let control_after = control.read_volatile();
            if control_after & DISABLE_DEBUG_REGISTERS != 0 {
                m.status = "GPU DEBUG DISABLED";
                m.fatal = true;
                return Err(());
            }
            repair_allocations(m)?;
            let draw_state: unsafe extern "C" fn(i32, u32, u32, u32) -> i32 =
                mem::transmute(0x6000_6538usize);
            m.begin("DRAW STATE");
            m.returned("DRAW STATE", draw_state(0, 0, 12, 12))?;
            let mut context = Context {
                state: m,
                buffers: &mut buffers,
                pending: &mut pending,
                marker: core::marker::PhantomData,
            };
            *output = Some(operation(&mut context));
            context.flush().map_err(|_| ())?;
            Ok::<(), ()>(())
        })();
        if pending || m.fatal {
            // Failed submissions may still reference these allocations. Never free them early.
            m.fatal = true;
        } else {
            for buffer in buffers.iter_mut().rev() {
                let name = "FREE BUFFER";
                if buffer.handle != 0 {
                    m.begin(name);
                    if m.returned(name, free(buffer)).is_err() {
                        m.fatal = true;
                        break;
                    }
                }
            }
            if !m.fatal && m.references == 1 {
                m.begin("STOP GPU");
                if stop(m).is_err() {
                    m.fatal = true;
                }
            }
            if !m.fatal {
                let cleanup = if m.references == 1 {
                    let hardware = (m.context as *const u8).add(0x960).cast::<*mut u8>().read();
                    Some((
                        (0x6080_001c as *const i32).read(),
                        hardware.add(0xe8).cast::<*mut u8>().read(),
                    ))
                } else {
                    None
                };
                m.begin("CLOSE");
                if m.returned("CLOSE", close()).is_err() {
                    m.fatal = true;
                } else if let Some((mutex, commands)) = cleanup {
                    // Native close frees the hardware object but omits its 32 KiB command storage.
                    let free_memory: unsafe extern "C" fn(*mut u8) =
                        mem::transmute(0x6009_3114usize);
                    m.begin("FREE COMMANDS");
                    free_memory(commands);
                    // Native close clears Queue before reading its mutex, then tries deleting ID 0.
                    let destroy: unsafe extern "C" fn(i32) -> i32 =
                        mem::transmute(0x600a_5a9cusize);
                    m.begin("DESTROY QUEUE MUTEX");
                    if m.returned("DESTROY QUEUE MUTEX", destroy(mutex)).is_err() {
                        m.fatal = true;
                    }
                    if (0x608b_5a08 as *const u32).read_volatile() == 0 {
                        m.begin("FREE KERNEL OS");
                        let slot = 0x608b_5964 as *mut *mut AllocationLink;
                        let head = slot.read();
                        let remaining = head.cast::<u8>().add(0x1c).cast::<u32>().read();
                        if remaining != 0 || (*head).next != head || (*head).previous != head {
                            m.status = "ALLOCATION LEAK";
                            m.call = "FREE KERNEL OS";
                            m.fatal = true;
                        } else {
                            // Kernel close also omits the OS allocation created by 0x91730.
                            slot.write(ptr::null_mut());
                            free_memory(head.cast());
                        }
                    }
                }
            }
        }
        if !m.fatal {
            control.write_volatile(
                (control.read_volatile() & !DISABLE_DEBUG_REGISTERS)
                    | (control_before & DISABLE_DEBUG_REGISTERS),
            );
            asm!("dsb sy", options(nostack, preserves_flags));
        }
        if !m.fatal && (0x608b_5914 as *const i32).read_volatile() == 0 {
            m.begin("RESTORE CLOCK");
            clock.write_volatile(clock_before);
            asm!("dsb sy", options(nostack, preserves_flags));
        }
        let state_after = [
            (0x608b_5910 as *const u32).read_volatile(),
            (0x608b_5914 as *const u32).read_volatile(),
            (0x608b_5a08 as *const u32).read_volatile(),
        ];
        m.begin("UNLOCK");
        if m.returned("UNLOCK", unlock()).is_err() {
            m.fatal = true;
        }
        if result.is_ok() && !m.fatal && m.status != "API ERROR" {
            m.status = if state_after != state_before {
                m.fatal = true;
                "CLOSE STATE ERROR"
            } else if matches!(output, Some(Ok(_))) {
                "COMPLETE"
            } else {
                "FAIL"
            };
            m.call = "FINISH";
        }
    }
}

unsafe fn stop(m: &mut State) -> Result<(), ()> {
    unsafe {
        let queue = 0x6080_0000 as *const Queue;
        publish_wait((*queue).memory, 0x1000_0000, 0);
        let began = crate::runtime::micros();
        loop {
            let command = (m.register_base as *const u8)
                .add(0x668)
                .cast::<u32>()
                .read_volatile();
            match poll_result(
                0,
                command == 0x1000_0000,
                crate::runtime::micros().wrapping_sub(began),
            ) {
                Ok(true) => return Ok(()),
                Ok(false) => core::hint::spin_loop(),
                Err(status) => {
                    m.status = status;
                    m.call = "STOP GPU";
                    return Err(());
                }
            }
        }
    }
}

unsafe fn repair_allocations(m: &mut State) -> Result<(), ()> {
    unsafe {
        let head = (0x608b_5964 as *const *mut AllocationLink).read();
        if !head.is_null()
            && repair_allocation_tail(head, head.cast::<u8>().add(0x1c).cast::<u32>().read())
        {
            Ok(())
        } else {
            m.status = "ALLOCATION LIST ERROR";
            m.call = "ALLOC LIST";
            m.fatal = true;
            Err(())
        }
    }
}

unsafe fn probe(m: &mut State) {
    unsafe {
        m.context = (0x608b_5910 as *const u32).read_volatile();
        m.references = (0x608b_5914 as *const i32).read_volatile();
        m.register_base = (0x608b_5950 as *const u32).read_volatile();
    }
}

/// # Safety
/// Requires PW-H1 privileged execution, V690_H1 mappings and the PEG task.
unsafe fn run<R>(
    m: &mut State,
    operation: impl for<'gpu> FnOnce(&mut Context<'gpu>) -> Result<R, Error>,
) -> Result<R, Error> {
    let mut output = None;
    unsafe {
        // Reject other firmware before jumping to version-specific code.
        for (address, instruction) in [
            (0x6000_6520usize, 0xea02_0213),
            (0x6000_6528, 0xea02_02e1),
            (0x6000_653c, 0xea02_03af),
            (0x6000_6544, 0xea02_042b),
            (0x600a_5074, 0xe92d_40f8),
            (0x600a_58d4, 0xe59f_2074),
            (0x6009_4244, 0xe92d_4038),
            (0x6009_42e4, 0xe92d_4070),
            (0x6009_4360, 0xe350_0000),
            (0x6009_389c, 0xe581_5004),
            (0x6009_38a8, 0xe590_1004),
            (0x6009_43a8, 0xe350_0000),
            (0x600b_5010, 0xe92d_4010),
            (0x600b_501c, 0xe584_1004),
            (0x6009_3b30, 0xe92d_4010),
            (0x6009_3f58, 0xe92d_407f),
            (0x6009_40cc, 0xe92d_4070),
            (0x600a_5a9c, 0xe92d_4070),
            (0x6009_3114, 0xe350_0000),
            (0x6009_18c0, 0xe92d_5000),
            (0x6009_18a4, 0xe584_00e8),
            (0x600a_2790, 0xe595_0074),
            (0x600a_3a70, 0xe92d_4010),
            (0x600a_3a8c, 0xe592_3074),
        ] {
            if (address as *const u32).read_volatile() != instruction {
                m.status = "FIRMWARE MISMATCH";
                return Err(m.error());
            }
        }
        m.begin("PREFLIGHT");
        probe(m);
        let free_branch_before = (0x6009_3130 as *const u32).read_volatile();
        if !matches!(
            free_branch_before,
            ORIGINAL_FREE_BRANCH | VARIABLE_FREE_BRANCH
        ) {
            m.status = "FIRMWARE MISMATCH";
            return Err(m.error());
        }
        m.begin("FPU");
        let cpacr: u32;
        asm!("mrc p15, 0, {v}, c1, c0, 2", v = out(reg) cpacr, options(nostack, preserves_flags));
        if cpacr & 0x0050_0000 != 0x0050_0000 || cpacr & (1 << 30) != 0 {
            m.status = "NO FPU ACCESS";
            return Err(m.error());
        }
        let fpexc: u32;
        let fpscr: u32;
        asm!("vmrs {v}, fpexc", v = out(reg) fpexc, options(nostack, preserves_flags));
        asm!("vmsr fpexc, {v}", "isb", v = in(reg) (fpexc | (1 << 30)), options(nostack, preserves_flags));
        asm!("vmrs {v}, fpscr", v = out(reg) fpscr, options(nostack, preserves_flags));
        asm!("vmsr fpscr, {v}", v = in(reg) 0u32, options(nostack, preserves_flags));
        // Pool 3 allocations use the variable pool table (+0x74), not fixed pools (+0x70).
        m.begin("FIX POOL FREE");
        if set_free_branch(VARIABLE_FREE_BRANCH) {
            exercise(m, operation, &mut output);
            if !set_free_branch(free_branch_before) {
                m.status = "ALLOCATOR RESTORE ERROR";
                m.fatal = true;
            }
        } else {
            m.status = "ALLOCATOR PATCH ERROR";
            m.fatal = true;
        }
        asm!("vmsr fpscr, {v}", v = in(reg) fpscr, options(nostack, preserves_flags));
        asm!("vmsr fpexc, {v}", "isb", v = in(reg) fpexc, options(nostack, preserves_flags));
    }
    if matches!(m.status, "COMPLETE" | "FAIL") && !m.fatal {
        output.expect("successful session invokes the operation")
    } else {
        Err(m.error())
    }
}
