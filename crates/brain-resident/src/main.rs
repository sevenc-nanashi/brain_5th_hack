#![no_std]
#![no_main]
use core::{
    ffi::{CStr, c_void},
    ptr,
};
use reflex::{
    app::{self, AppContext},
    display::{HEIGHT, WIDTH},
    peg::{self, raw},
    runtime,
};

core::arch::global_asm!(include_str!("startup.S"), options(raw));

mod log_hook;
const TIMER: u32 = 0x5253;
#[global_allocator]
static ALLOCATOR: reflex::allocator::SystemAllocator = reflex::allocator::SystemAllocator::new();
static mut CONTEXT: *const AppContext = ptr::null();
static mut WINDOW: *mut c_void = ptr::null_mut();
static mut ORIGINAL: *const usize = ptr::null();
static mut TABLE: [usize; 80] = [0; 80];
static mut FRAME: [u16; WIDTH * HEIGHT] = [0; WIDTH * HEIGHT];
static mut TICKS: u32 = 0;
static mut BUSY: bool = false;
static mut CLOSE_PENDING: bool = false;
static mut LOG_MODE: bool = false;
static mut LOG_STATUS: &str = "LIVE";
static mut LOG_BYTES: u32 = u32::MAX;
static mut ATTACHED: bool = false;
static mut POPUP: bool = false;
static mut DRAG: Option<(i32, i32)> = None;
static mut CLOSE_ARMED: bool = false;
static mut SNAPSHOT: brain_log::Snapshot = brain_log::Snapshot {
    buffer: brain_log::Buffer::new(),
    status: [b' '; 48],
    popup: false,
};

#[used]
#[unsafe(link_section = ".log_api")]
static LOG_API: brain_log::Api = brain_log::Api {
    magic: brain_log::API_MAGIC,
    snapshot,
    command,
};

unsafe extern "C" fn snapshot(output: *mut brain_log::Snapshot) {
    unsafe {
        log_hook::snapshot(ptr::addr_of_mut!((*output).buffer));
        (*output).status.fill(b' ');
        let status = LOG_STATUS;
        (&mut (*output).status)[..status.len()].copy_from_slice(status.as_bytes());
        (*output).popup = POPUP;
    }
}

unsafe extern "C" fn command(action: u32) -> bool {
    unsafe {
        if !LOG_MODE || WINDOW.is_null() || BUSY {
            return false;
        }
        match action {
            brain_log::ATTACH => {
                ATTACHED = true;
            }
            brain_log::SHOW => {
                POPUP = true;
                LOG_BYTES = u32::MAX;
                raw::set_visible((*CONTEXT).presentation, WINDOW, true);
            }
            brain_log::HIDE => {
                POPUP = false;
                DRAG = None;
                raw::set_visible((*CONTEXT).presentation, WINDOW, false);
                if !ATTACHED {
                    close();
                    if !WINDOW.is_null() {
                        POPUP = true;
                        raw::set_visible((*CONTEXT).presentation, WINDOW, true);
                        return false;
                    }
                }
            }
            brain_log::DETACH => {
                if !POPUP {
                    close();
                    if !WINDOW.is_null() {
                        return false;
                    }
                }
                ATTACHED = false;
            }
            _ => return false,
        }
        true
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn resident_main(context: *const AppContext) {
    unsafe {
        CONTEXT = context;
        let path = CStr::from_ptr((*context).exec_path.cast()).to_bytes();
        LOG_MODE = path
            .rsplit(|&c| matches!(c, b'\\' | b'/'))
            .next()
            .unwrap()
            .eq_ignore_ascii_case(b"Log.bin");
        BUSY = true;
        let window = runtime::alloc(0x190);
        if window.is_null() {
            app::exit(context);
            return;
        }
        ptr::write_bytes(window.cast::<u8>(), 0, 0x190);
        raw::floating_window_ctor(window, 0x0800_0001);
        // CDTimer 0xa5708 / 0xa7d3c: host messages address this window by ID.
        window.cast::<u8>().add(0x54).cast::<u16>().write(0x2a1);
        if LOG_MODE {
            raw::rect_set(window.cast::<u8>().add(0x0c).cast(), 392, 64, 791, 275);
        } else {
            raw::rect_set(window.cast::<u8>().add(0x0c).cast(), 460, 64, 747, 191);
        }
        raw::adjust_client(window);
        raw::remove_status(window, 0x48);
        raw::add_status(window, 0x4010);
        WINDOW = window;
        ORIGINAL = *window.cast::<*const usize>();
        ptr::copy_nonoverlapping(ORIGINAL, ptr::addr_of_mut!(TABLE).cast(), 80);
        TABLE[peg::VFUNC_DRAW] = draw as *const () as usize;
        TABLE[peg::VFUNC_MESSAGE] = message as *const () as usize;
        *window.cast::<*const usize>() = ptr::addr_of!(TABLE).cast();
        let presentation = (*context).presentation;
        let table = *presentation.cast::<*const usize>();
        let add: unsafe extern "C" fn(*mut c_void, *mut c_void, i32) =
            core::mem::transmute(*table.add(3));
        add(presentation, window, 1);
        if LOG_MODE && let Err(error) = log_hook::install() {
            LOG_STATUS = error;
        }
        if LOG_MODE {
            raw::set_visible(presentation, window, false);
        }
        raw::set_timer(window, TIMER, 10, 10);
        BUSY = false;
        if CLOSE_PENDING {
            close();
        }
    }
}

unsafe fn close() {
    unsafe {
        if WINDOW.is_null() {
            return;
        }
        if BUSY {
            CLOSE_PENDING = true;
            return;
        }
        BUSY = true;
        if LOG_MODE && !log_hook::uninstall() {
            LOG_STATUS = "HOOK CHANGED - REBOOT REQUIRED";
            LOG_BYTES = u32::MAX;
            CLOSE_PENDING = false;
            BUSY = false;
            return;
        }
        let window = WINDOW;
        WINDOW = ptr::null_mut();
        raw::kill_timer(window, TIMER);
        *window.cast::<*const usize>() = ORIGINAL;
        raw::destroy(window, window);
        ALLOCATOR.release_all();
        // Leave the host's return-action field intact when another app is running.
        app::exit(CONTEXT);
    }
}

unsafe extern "C" fn message(window: *mut c_void, msg: *const peg::Message) -> i32 {
    unsafe {
        let msg_ref = &*msg;
        if matches!(msg_ref.kind, peg::PM_DESTROY | 0x8024)
            || (!LOG_MODE && msg_ref.kind == peg::PM_LBUTTONUP)
            || (msg_ref.kind == 0x10e && msg_ref.param == 3)
        {
            close();
            return 0;
        }
        if BUSY || WINDOW.is_null() {
            return 0;
        }
        if LOG_MODE && touch(window, msg_ref) {
            return 0;
        }
        if msg_ref.kind == peg::PM_TIMER && msg_ref.param == TIMER as u16 {
            if LOG_MODE {
                if !POPUP {
                    return 0;
                }
                let state = ptr::addr_of_mut!(SNAPSHOT);
                snapshot(state);
                let buffer = &(*state).buffer;
                if LOG_BYTES == buffer.bytes {
                    return 0;
                }
                LOG_BYTES = buffer.bytes;
            }
            TICKS = TICKS.wrapping_add(1);
            draw(window, window.cast::<u8>().add(0x0c).cast());
            return 0;
        }
        if msg_ref.kind == 0x10e && matches!(msg_ref.param, 1 | 2) {
            LOG_BYTES = u32::MAX;
            raw::set_visible(
                (*CONTEXT).presentation,
                window,
                msg_ref.param == 2 && (!LOG_MODE || POPUP),
            );
            return 0;
        }
        let base: peg::MessageFn = core::mem::transmute(*ORIGINAL.add(peg::VFUNC_MESSAGE));
        base(window, msg)
    }
}

unsafe extern "C" fn draw(window: *mut c_void, invalid: *const peg::Rect) {
    unsafe {
        if BUSY || WINDOW.is_null() {
            return;
        }
        // The host's hide operation adds this status bit; keep collecting silently.
        if window.cast::<u8>().add(0x4c).cast::<u32>().read() & 0x10000 != 0 {
            return;
        }
        BUSY = true;
        let frame = ptr::addr_of_mut!(FRAME).cast::<u16>();
        let background = if LOG_MODE { 0x0841 } else { 0x0320 };
        core::slice::from_raw_parts_mut(frame, WIDTH * HEIGHT).fill(background);
        let rect = window.cast::<u8>().add(0x0c).cast::<peg::Rect>().read();
        if LOG_MODE {
            let state = ptr::addr_of_mut!(SNAPSHOT);
            snapshot(state);
            let pixels = core::slice::from_raw_parts_mut(frame, WIDTH * HEIGHT);
            let x = usize::from(rect.left);
            let y = usize::from(rect.top);
            brain_log::render_popup(pixels, &*state, x, y);
        } else {
            let mut digits = *b"0000000000";
            let mut value = TICKS;
            for digit in digits.iter_mut().rev() {
                *digit = b'0' + (value % 10) as u8;
                value /= 10;
            }
            for (line, text) in [
                "RESIDENT / SLOT 3",
                core::str::from_utf8(&digits).unwrap(),
                "TAP TO CLOSE",
            ]
            .iter()
            .enumerate()
            {
                reflex::text::draw(
                    |x, y, color| frame.add(y * WIDTH + x).write(color),
                    usize::from(rect.left) + 12,
                    usize::from(rect.top) + 12 + line * 30,
                    text,
                    0xffff,
                    0x0320,
                    1,
                );
            }
        }
        let mut bitmap = peg::Bitmap {
            bpp: 16,
            flags: 0,
            width: WIDTH as u16,
            height: HEIGHT as u16,
            reserved: 0,
            refcount: 1,
            data: frame.cast(),
        };
        raw::blit(window, invalid, &mut bitmap);
        BUSY = false;
        if CLOSE_PENDING {
            close();
        }
    }
}

unsafe fn touch(window: *mut c_void, msg: &peg::Message) -> bool {
    unsafe {
        if !matches!(msg.kind, peg::PM_LBUTTONDOWN | peg::PM_LBUTTONUP)
            && !(msg.kind == peg::PM_KEY && msg.param == peg::TOUCH_MOVE_PARAM)
        {
            return false;
        }
        let point = msg.data.point;
        let rect = window.cast::<u8>().add(0x0c).cast::<peg::Rect>().read();
        let x = i32::from(point.x);
        let y = i32::from(point.y);
        let left = i32::from(rect.left);
        let top = i32::from(rect.top);
        let in_title = (top..top + 28).contains(&y) && (left..left + 400).contains(&x);
        if msg.kind == peg::PM_LBUTTONDOWN {
            CLOSE_ARMED = in_title && x >= left + 368;
            DRAG = if in_title && !CLOSE_ARMED {
                Some((x - left, y - top))
            } else {
                None
            };
        } else if msg.kind == peg::PM_LBUTTONUP {
            let hide = CLOSE_ARMED && in_title && x >= left + 368;
            DRAG = None;
            CLOSE_ARMED = false;
            if hide {
                command(brain_log::HIDE);
            }
        } else if let Some((dx, dy)) = DRAG {
            let left = (x - dx).clamp(0, 800 - 400) as i16;
            let top = (y - dy).clamp(0, HEIGHT as i32 - 212) as i16;
            if left as u16 != rect.left || top as u16 != rect.top {
                BUSY = true;
                raw::set_visible((*CONTEXT).presentation, window, false);
                raw::rect_set(
                    window.cast::<u8>().add(0x0c).cast(),
                    left,
                    top,
                    left + 399,
                    top + 211,
                );
                raw::adjust_client(window);
                raw::set_visible((*CONTEXT).presentation, window, true);
                BUSY = false;
                draw(window, window.cast::<u8>().add(0x0c).cast());
                if CLOSE_PENDING {
                    close();
                }
            }
        }
        true
    }
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo<'_>) -> ! {
    reflex::panic_screen::halt(info)
}
