use super::Device;
use alloc::{ffi::CString, format};
use brain_explorer::Explorer;
use core::{ffi::c_void, ptr};
use reflex::{
    Action, Application, Event, TouchPhase, Window, display,
    peg::{self, key, raw},
    runtime, text,
};

const TIMER: u32 = 0x5553;

// V690_H1's experimental PCConnect ABI; see docs/usb.md.
unsafe fn control(
    command: u32,
    input: *const c_void,
    size: u32,
    output: *mut c_void,
    length: u32,
    count: *mut u32,
) -> u32 {
    let call: unsafe extern "C" fn(u32, *const c_void, u32, *mut c_void, u32, *mut u32) -> u32 =
        unsafe { core::mem::transmute(0x6000_63c0usize) };
    unsafe { call(command, input, size, output, length, count) }
}
fn request(command: u32) -> bool {
    unsafe { control(command, ptr::null(), 0, ptr::null_mut(), 0, ptr::null_mut()) != 0 }
}
fn connected() -> bool {
    let mut value = 0u8;
    unsafe {
        control(
            0x20039,
            ptr::null(),
            0,
            (&mut value as *mut u8).cast(),
            1,
            ptr::null_mut(),
        );
    }
    value == 1
}

// PCConnect disables these power transitions while connected; see docs/power.md.
struct PowerInhibit(u32);
impl PowerInhibit {
    fn new() -> Self {
        let call: unsafe extern "C" fn(u32, u32) -> u32 =
            unsafe { core::mem::transmute(0x8401_0080usize) };
        Self(unsafe { call(7, 0) })
    }
}
impl Drop for PowerInhibit {
    fn drop(&mut self) {
        let call: unsafe extern "C" fn(u32, u32) -> u32 =
            unsafe { core::mem::transmute(0x8401_0080usize) };
        unsafe { call(self.0, 1) };
    }
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Browsing,
    Detaching,
    Connecting,
    Storage,
    Busy,
    Error,
    Stopping,
}

pub struct StorageApp {
    explorer: Explorer<Device>,
    window: *mut c_void,
    state: State,
    since: u64,
    message: &'static str,
    drive: Option<CString>,
    power_inhibit: Option<PowerInhibit>,
    exit: bool,
    cancel_pressed: bool,
}
impl StorageApp {
    pub fn new(explorer: Explorer<Device>) -> Self {
        Self {
            explorer,
            window: ptr::null_mut(),
            state: State::Browsing,
            since: 0,
            message: "",
            drive: None,
            power_inhibit: None,
            exit: false,
            cancel_pressed: false,
        }
    }
    fn set(&mut self, state: State, message: &'static str) {
        self.state = state;
        self.message = message;
        self.since = unsafe { runtime::micros() };
    }
    fn start_drive(&mut self, name: &[u8]) -> Result<(), &'static str> {
        self.drive = Some(super::path(name)?);
        self.power_inhibit = Some(PowerInhibit::new());
        self.set(State::Detaching, "Switching USB...");
        if !request(0x2002c) {
            return Err("USB disconnect failed");
        }
        Ok(())
    }
    fn stop(&mut self) {
        if self.drive.is_none() {
            self.set(State::Browsing, "");
            return;
        }
        self.set(State::Stopping, "Disconnecting...");
        let detached = request(0x2002c);
        if !detached {
            self.set(State::Error, "Disconnect failed. Esc to retry");
        }
    }
    fn tick(&mut self) -> Result<Action, &'static str> {
        let elapsed = unsafe { runtime::micros() }.wrapping_sub(self.since);
        if matches!(
            self.state,
            State::Detaching | State::Connecting | State::Stopping
        ) && elapsed > 120_000_000
        {
            return Err("USB timeout. Esc to disconnect");
        }
        match self.state {
            State::Detaching if elapsed >= 2_000_000 && !connected() => {
                self.set(State::Busy, "Switching USB...");
                let drive = self.drive.as_ref().unwrap();
                let start: unsafe extern "C" fn(*const core::ffi::c_char) -> u32 =
                    unsafe { core::mem::transmute(0x8401_016cusize) };
                if unsafe { start(drive.as_ptr()) } == 0 {
                    return Err("Drive connection failed. Esc to disconnect");
                }
                self.set(State::Connecting, "Connect USB to PC");
            }
            State::Connecting if elapsed >= 2_000_000 && connected() => {
                self.set(State::Storage, "USB connected");
            }
            State::Storage => {
                if !connected() {
                    return Err("USB disconnected. Esc to return");
                }
                return Ok(Action::None);
            }
            State::Stopping if elapsed >= 2_000_000 && !connected() => {
                if self.drive.take().is_some() {
                    // PC writes can invalidate the directory, viewer and clipboard.
                    self.explorer = Explorer::new(Device);
                }
                self.power_inhibit = None;
                self.set(State::Browsing, "");
                if self.exit {
                    return Ok(Action::Exit);
                }
            }
            _ => return Ok(Action::None),
        }
        Ok(Action::Redraw)
    }
}
impl Application for StorageApp {
    fn mounted(&mut self, window: Window) -> Action {
        self.window = window.raw;
        unsafe {
            raw::set_timer(self.window, TIMER, 1, 1);
        }
        self.explorer.mounted(window)
    }
    fn raw_event(&mut self, message: &peg::Message) -> Option<Action> {
        if message.kind != peg::PM_TIMER || message.param != TIMER as u16 {
            return None;
        }
        if self.state == State::Browsing {
            let action = self.explorer.poll(unsafe { runtime::micros() });
            if !self.explorer.copying() {
                self.power_inhibit = None;
            }
            return Some(action);
        }
        Some(match self.tick() {
            Ok(action) => action,
            Err(error) => {
                self.set(State::Error, error);
                Action::Redraw
            }
        })
    }
    fn event(&mut self, event: Event) -> Action {
        if self.state != State::Browsing {
            if matches!(
                event,
                Event::Key {
                    code: key::HOME,
                    down: true,
                    ..
                }
            ) {
                self.explorer.event(event);
                self.explorer.reset_input();
                if self.state != State::Stopping {
                    self.stop();
                }
                return Action::Redraw;
            }
            let cancel = match event {
                Event::Key {
                    code: key::ESCAPE,
                    down: true,
                    ..
                } => true,
                Event::Touch { x, y, phase } => {
                    let inside = (16..=350).contains(&x) && (400..=474).contains(&y);
                    match phase {
                        TouchPhase::Down => {
                            self.cancel_pressed = inside;
                            false
                        }
                        TouchPhase::Move => {
                            self.cancel_pressed &= inside;
                            false
                        }
                        TouchPhase::Up => core::mem::take(&mut self.cancel_pressed) && inside,
                    }
                }
                _ => false,
            };
            if cancel && self.state != State::Stopping {
                self.stop();
                return Action::Redraw;
            }
            return Action::None;
        }
        if self.power_inhibit.is_none() {
            self.power_inhibit = Some(PowerInhibit::new());
        }
        let action = self.explorer.event(event);
        if !self.explorer.copying() {
            self.power_inhibit = None;
        }
        if let Some(name) = self.explorer.take_connect_target() {
            if let Err(error) = self.start_drive(&name) {
                self.set(State::Error, error);
            }
            return Action::Redraw;
        }
        action
    }
    fn can_exit(&mut self) -> bool {
        if self.state == State::Browsing && !self.explorer.can_exit() {
            self.power_inhibit = None;
            return false;
        }
        if self.state == State::Browsing || self.drive.is_none() {
            self.power_inhibit = None;
            unsafe {
                raw::kill_timer(self.window, TIMER);
            }
            true
        } else {
            self.exit = true;
            if self.state != State::Stopping {
                self.stop();
            }
            false
        }
    }
    fn draw(&self, pixels: &mut [u16]) {
        if self.state == State::Browsing {
            self.explorer.draw(pixels);
            return;
        }
        pixels.fill(0xffff);
        for y in 400..475 {
            pixels[y * display::WIDTH + 16..y * display::WIDTH + 351].fill(0xdedb);
        }
        let drive = match &self.drive {
            Some(drive) => format!("Drive {}", drive.to_str().unwrap()),
            None => alloc::string::String::new(),
        };
        for (y, line) in [
            (18, "Connect drive to PC"),
            (72, self.message),
            (118, drive.as_str()),
            (170, "PC may write to this drive."),
            (210, "Eject the drive on PC before disconnecting."),
            (418, "Esc  Disconnect / Back"),
        ] {
            text::draw(
                |x, y, color| pixels[y * display::WIDTH + x] = color,
                16,
                y,
                line,
                0,
                if y == 418 { 0xdedb } else { 0xffff },
                1,
            );
        }
    }
}
