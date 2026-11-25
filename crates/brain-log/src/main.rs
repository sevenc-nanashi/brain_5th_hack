#![no_std]
#![no_main]
extern crate alloc;
use alloc::{ffi::CString, format, string::String};
use brain_log::{API_ADDRESS, API_MAGIC, Api, Snapshot};
use core::ffi::{CStr, c_void};
use reflex::{
    Action, Application, Event, TouchPhase, Window, app, fs,
    peg::{self, raw},
    runtime,
};

const TIMER: u32 = 0x4c47;
struct Log {
    state: Snapshot,
    window: *mut c_void,
    executable: *const u8,
    notice: String,
    connected: bool,
    held: u8,
    touch: u8,
}

#[reflex::main]
fn main() -> Log {
    Log {
        state: Snapshot::default(),
        window: core::ptr::null_mut(),
        executable: core::ptr::null(),
        notice: String::new(),
        connected: false,
        held: 0,
        touch: 0,
    }
}

// Validate the slot owner before reading the fixed API table, including after re-entry.
unsafe fn api() -> Option<&'static Api> {
    unsafe {
        if !app::timer_slot_in_use() {
            return None;
        }
        let context = &*(0x8604_30dcusize as *const app::AppContext);
        let path = CStr::from_ptr(context.exec_path.cast()).to_bytes();
        let name = path.rsplit(|&c| matches!(c, b'\\' | b'/')).next()?;
        if !name.eq_ignore_ascii_case(b"Log.bin") {
            return None;
        }
        if (API_ADDRESS as *const u32).read_volatile() != API_MAGIC {
            return None;
        }
        Some(&*(API_ADDRESS as *const Api))
    }
}

impl Log {
    fn refresh(&mut self) -> bool {
        if !self.connected {
            return false;
        }
        unsafe {
            let Some(api) = api() else {
                self.connected = false;
                self.notice = String::from("LOG SERVICE EXITED - REOPEN LOG");
                return true;
            };
            let old = (
                self.state.buffer.bytes,
                self.state.buffer.truncated,
                self.state.status,
                self.state.popup,
            );
            (api.snapshot)(&mut self.state);
            old != (
                self.state.buffer.bytes,
                self.state.buffer.truncated,
                self.state.status,
                self.state.popup,
            )
        }
    }

    fn activate(&mut self, action: u8) -> Action {
        self.refresh();
        if !self.connected {
            return Action::Redraw;
        }
        if action == 1 {
            unsafe {
                if let Some(api) = api() {
                    (api.command)(if self.state.popup {
                        brain_log::HIDE
                    } else {
                        brain_log::SHOW
                    });
                }
            }
            self.refresh();
        } else if action == 2 {
            self.notice = match unsafe { export(self.executable, &self.state) } {
                Ok(name) => format!("SAVED  {name}"),
                Err(error) => error,
            };
        }
        Action::Redraw
    }
}

impl Application for Log {
    fn mounted(&mut self, window: Window) -> Action {
        self.window = window.raw;
        self.executable = window.exec_path;
        unsafe {
            match launch(window) {
                Ok(()) => {
                    self.connected = true;
                    self.refresh();
                    raw::set_timer(window.raw, TIMER, 10, 10);
                }
                Err(error) => self.notice = String::from(error),
            }
        }
        Action::Redraw
    }

    fn raw_event(&mut self, message: &peg::Message) -> Option<Action> {
        if message.kind == peg::PM_TIMER && message.param == TIMER as u16 {
            Some(if self.refresh() {
                Action::Redraw
            } else {
                Action::None
            })
        } else {
            None
        }
    }

    fn can_exit(&mut self) -> bool {
        unsafe {
            if self.connected
                && let Some(api) = api()
                && !(api.command)(brain_log::DETACH)
            {
                self.refresh();
                self.notice = String::from("CANNOT UNLOAD - REBOOT REQUIRED");
                return false;
            }
            raw::kill_timer(self.window, TIMER);
        }
        true
    }

    fn event(&mut self, event: Event) -> Action {
        match event {
            Event::Key { code, down, .. } => {
                if code == peg::key::ESCAPE && down {
                    return Action::Exit;
                }
                let bit = match code {
                    0x57 | 0x77 => 1,
                    0x45 | 0x65 => 2,
                    _ => 0,
                };
                if !down {
                    self.held &= !bit;
                } else if bit != 0 && self.held & bit == 0 {
                    self.held |= bit;
                    return self.activate(bit);
                }
            }
            Event::Touch { x, y, phase } => {
                let target = if y < 36 {
                    match x {
                        500..=639 => 1,
                        640..=799 => 2,
                        _ => 0,
                    }
                } else {
                    0
                };
                match phase {
                    TouchPhase::Down => self.touch = target,
                    TouchPhase::Move if self.touch != target => self.touch = 0,
                    TouchPhase::Up => {
                        let action = self.touch;
                        self.touch = 0;
                        if action != 0 && action == target {
                            return self.activate(action);
                        }
                    }
                    _ => (),
                }
            }
        }
        Action::None
    }

    fn draw(&self, pixels: &mut [u16]) {
        brain_log::render_full(pixels, &self.state, self.notice.as_bytes());
    }
}

unsafe fn sibling(executable: *const u8, name: &[u8]) -> Result<CString, &'static str> {
    let path = unsafe { CStr::from_ptr(executable.cast()) }.to_bytes();
    let Some(separator) = path.iter().rposition(|&c| matches!(c, b'\\' | b'/')) else {
        return Err("INVALID APP PATH");
    };
    let mut path = path[..=separator].to_vec();
    path.extend_from_slice(name);
    if path.len() >= 260 {
        return Err("PATH TOO LONG");
    }
    Ok(CString::new(path).unwrap())
}

unsafe fn launch(window: Window) -> Result<(), &'static str> {
    unsafe {
        if !app::timer_slot_in_use() {
            let path = sibling(window.exec_path, b"Log.bin")?;
            let metadata = fs::metadata(&path).map_err(|_| "LOG.BIN MISSING")?;
            if !(128..=0x0040_0000).contains(&metadata.size) {
                return Err("INVALID LOG.BIN SIZE");
            }
            if app::launch_timer_slot(window.presentation, &path).is_null() {
                return Err("LOAD FAILED");
            }
        }
        let api = api().ok_or("SLOT 3 BUSY / OLD LOG.BIN - CLOSE RESIDENT")?;
        if !(api.command)(brain_log::ATTACH) {
            return Err("LOG SERVICE BUSY");
        }
        Ok(())
    }
}

unsafe fn export(executable: *const u8, state: &Snapshot) -> Result<String, String> {
    unsafe {
        let timestamp = runtime::micros();
        for sequence in 0..100 {
            let name = format!("log-{timestamp:016x}-{sequence:02}.txt");
            let path = sibling(executable, name.as_bytes()).map_err(String::from)?;
            match fs::metadata(&path) {
                Ok(_) => continue,
                // Same FAT not-found result used by Explorer; all other errors stop saving.
                Err(fs::Error(-0x460d)) => (),
                Err(_) => return Err(String::from("CANNOT CHECK SAVE PATH")),
            }
            let mut file =
                fs::File::create(&path).ok_or_else(|| String::from("CANNOT CREATE LOG FILE"))?;
            let (first, second) = state.buffer.chunks();
            let written = file
                .write(first)
                .and_then(|()| file.write(second))
                .and_then(|()| file.flush());
            let closed = file.close();
            if written.is_err() || closed.is_err() {
                return Err(format!("SAVE FAILED - PARTIAL FILE  {name}"));
            }
            return Ok(name);
        }
        Err(String::from("SAVE NAME COLLISION"))
    }
}
