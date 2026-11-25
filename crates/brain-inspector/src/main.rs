#![no_std]
#![no_main]
use brain_inspector::{
    Measurements,
    input::{Input, KeyEvent, Mode},
    render,
};
use core::ffi::c_void;
use reflex::{
    Action, Application, Event, Window,
    peg::{self, raw},
    runtime,
};
mod audio;
mod bar;
mod floating;
mod resident;
const TIMER: u32 = 0x5052;
const USABLE_WIDTH: usize = 800;
#[derive(Default)]
struct Inspector {
    measurements: Measurements,
    input: Input,
    window: *mut c_void,
    presentation: *mut c_void,
    exec_path: *const u8,
    audio_keys: u8,
    floating_keys: u8,
    bar: bar::Bar,
}
#[reflex::main]
fn main() -> Inspector {
    Inspector::default()
}
unsafe fn rectangle(object: *mut c_void, offset: usize) -> [i16; 4] {
    unsafe { object.cast::<u8>().add(offset).cast::<[i16; 4]>().read() }
}
impl Inspector {
    unsafe fn sample(&mut self) {
        unsafe {
            let m = &mut self.measurements;
            raw::screen_rect(self.presentation, m.screen.as_mut_ptr());
            m.pm_real = rectangle(self.presentation, 0x0c);
            m.pm_client = rectangle(self.presentation, 0x14);
            m.pm_clip = rectangle(self.presentation, 0x1c);
            m.window_real = rectangle(self.window, 0x0c);
            m.window_client = rectangle(self.window, 0x14);
            m.window_clip = rectangle(self.window, 0x1c);
        }
    }
    unsafe fn message(&mut self, msg: &peg::Message) -> Option<Action> {
        unsafe {
            let window = self.window;
            self.measurements.floating.active = floating::active();
            self.measurements.floating.hidden = floating::hidden();

            if msg.kind == bar::MESSAGE && self.input.mode == Mode::Bar {
                let m = &mut self.measurements.bar;
                m.events = m.events.wrapping_add(1);
                m.param = msg.param;
                m.data = msg.data.ext_params;
                return Some(Action::Redraw);
            }
            if self.input.mode == Mode::Bar && matches!(msg.kind, 7 | 8) {
                self.bar.control(
                    if msg.kind == 7 { 4 } else { 8 },
                    &mut self.measurements.bar,
                );
            }
            if msg.kind >= 0x100 && self.input.mode == Mode::Audio {
                let mut m = self.measurements;
                audio::event(msg, &mut m.audio);
                self.measurements = m;
                if msg.kind == reflex::audio::PM_AUDIO {
                    return Some(Action::None);
                }
            }
            match msg.kind {
                peg::PM_KEY if msg.param == peg::TOUCH_MOVE_PARAM => {
                    let mut m = self.measurements;
                    let p = msg.data.point;
                    m.touch = Some((p.x, p.y));
                    m.touch_down = true;
                    let mut input = self.input;
                    input.touch(p.x, p.y);
                    self.input = input;
                    self.measurements = m;
                    // shortcut: suppress bubbling like PCConnect; verify the system gesture on device.
                    if !input.window_clip {
                        return Some(Action::Redraw);
                    }
                }
                peg::PM_KEY | peg::PM_KEY_DOWN | peg::PM_KEY_UP => {
                    let mut m = self.measurements;
                    m.kind = msg.kind;
                    m.key = msg.param;
                    m.flags = msg.data.ext_params[0];
                    if msg.kind != peg::PM_KEY_UP {
                        m.pressed_key = Some(msg.param);
                        m.pressed_flags = msg.data.ext_params[0];
                    }
                    self.measurements = m;
                    let mut input = self.input;
                    let previous_mode = input.mode;
                    let consumed = input.key(
                        KeyEvent {
                            key: msg.param,
                            kind: msg.kind,
                            flags: m.flags,
                        },
                        runtime::micros(),
                    );
                    if previous_mode == Mode::Audio
                        && input.mode != Mode::Audio
                        && !audio::stop(&mut m.audio)
                    {
                        input.mode = Mode::Audio;
                    }
                    if previous_mode == Mode::Floating && input.mode != Mode::Floating {
                        floating::close();
                    }
                    let floating_bit = match msg.param {
                        0x43 | 0x63 => 1,
                        0x44 | 0x64 => 2,
                        0x48 | 0x68 => 4,
                        0x53 | 0x73 => 8,
                        0x46 | 0x66 => 16,
                        0x47 | 0x67 => 32,
                        0x52 | 0x72 => 64,
                        _ => 0,
                    };
                    let floating_control = input.mode == Mode::Floating && floating_bit != 0;
                    if msg.kind == peg::PM_KEY_UP {
                        self.floating_keys &= !floating_bit;
                    } else if floating_control {
                        if self.floating_keys & floating_bit == 0 && !input.locked {
                            match floating_bit {
                                1 => floating::create(
                                    window,
                                    self.presentation,
                                    m.floating.style,
                                    m.floating.status,
                                ),
                                2 => floating::close(),
                                4 => floating::toggle_owner(),
                                8 => m.floating.style ^= 0x0800_0000,
                                16 => m.floating.status ^= 0x4000,
                                32 => m.floating.status ^= 0x10,
                                64 => {
                                    floating::close();
                                    m.floating.resident =
                                        resident::launch(self.presentation, self.exec_path);
                                }
                                _ => unreachable!(),
                            }
                        }
                        self.floating_keys |= floating_bit;
                    }
                    m.floating.active = floating::active();
                    m.floating.hidden = floating::hidden();
                    let audio_bit = match msg.param {
                        0x51 | 0x71 => 1, // Q/q: single tone
                        0x57 | 0x77 => 2, // W/w: stream
                        0x50 | 0x70 => 4, // P/p: stop
                        peg::key::PAGE_UP => 8,
                        peg::key::PAGE_DOWN => 16,
                        peg::key::LEFT => 32,
                        peg::key::RIGHT => 64,
                        _ => 0,
                    };
                    if previous_mode == Mode::Bar && input.mode != Mode::Bar {
                        self.bar.close(&mut m.bar);
                    }
                    let bar_control = self.bar.key(
                        msg.param,
                        m.flags as u32,
                        msg.kind == peg::PM_KEY_UP,
                        input.mode == Mode::Bar && !input.locked,
                        window,
                        &mut m.bar,
                    );
                    let audio_control = input.mode == Mode::Audio && audio_bit != 0;
                    if audio_control {
                        if msg.kind == peg::PM_KEY_UP {
                            self.audio_keys &= !audio_bit;
                        } else if self.audio_keys & audio_bit == 0 {
                            self.audio_keys |= audio_bit;
                            if audio_bit == 4 {
                                audio::stop(&mut m.audio);
                            } else if audio_bit >= 32 && !input.locked {
                                audio::change_buffer(audio_bit == 64, &mut m.audio);
                            } else if audio_bit >= 8 && !input.locked {
                                audio::change_volume(audio_bit == 8, &mut m.audio);
                            } else if !input.locked {
                                audio::play(window, audio_bit == 2, &mut m.audio);
                            }
                        }
                    } else if msg.kind == peg::PM_KEY_UP {
                        self.audio_keys &= !audio_bit;
                    }
                    let power_control = m.power.key(
                        KeyEvent {
                            key: msg.param,
                            kind: msg.kind,
                            flags: m.flags,
                        },
                        input.mode == Mode::Power,
                        input.locked,
                    );
                    self.measurements = m;
                    self.input = input;
                    if power_control {
                        return Some(Action::Redraw);
                    }
                    if let Some(confirmed) = self.input.panic_test(KeyEvent {
                        key: msg.param,
                        kind: msg.kind,
                        flags: m.flags,
                    }) {
                        if confirmed {
                            panic!("Inspector: intentional panic test");
                        }
                        return Some(Action::Redraw);
                    }
                    if msg.kind != peg::PM_KEY_UP && msg.param == peg::key::ESCAPE && !input.locked
                    {
                        return Some(Action::Exit);
                    }
                    if consumed
                        || floating_control
                        || bar_control
                        || audio_control
                        || matches!(
                            msg.param,
                            peg::key::LEFT
                                | peg::key::RIGHT
                                | peg::key::UP
                                | peg::key::DOWN
                                | peg::key::ENTER
                        )
                    {
                        return Some(Action::Redraw);
                    }
                }
                peg::PM_LBUTTONDOWN | peg::PM_LBUTTONUP => {
                    let mut m = self.measurements;
                    let p = msg.data.point;
                    m.touch = Some((p.x, p.y));
                    m.touch_down = msg.kind == peg::PM_LBUTTONDOWN;
                    let mut input = self.input;
                    input.touch(p.x, p.y);
                    self.input = input;
                    self.measurements = m;
                    if !input.window_clip {
                        return Some(Action::Redraw);
                    }
                }
                peg::PM_TIMER if msg.param == TIMER as u16 => {
                    let mut m = self.measurements;
                    if core::mem::take(&mut self.input.reboot_requested)
                        && self.input.mode == Mode::Settings
                        && !self.input.locked
                        && !self.input.panic_confirm
                    {
                        m.reboot_status = Some(brain_inspector::power::reboot());
                    }
                    audio::maintain(window, &mut m.audio);
                    if self.input.mode != Mode::Power || self.input.locked {
                        m.power.cancel();
                    }
                    if let Some(event) = m.power.take_request() {
                        // The key event has already redrawn the queued request. Dispatch once from the timer.
                        let started = runtime::micros();
                        let call: unsafe extern "C" fn(
                            u32,
                            *const u32,
                            u32,
                            *mut c_void,
                            u32,
                            *mut u32,
                        ) -> u32 = core::mem::transmute(0x6000_63c0usize);
                        let result = call(
                            0x1001b,
                            &event,
                            4,
                            core::ptr::null_mut(),
                            0,
                            core::ptr::null_mut(),
                        );
                        m.power.result = Some(result);
                        m.power.elapsed_us = runtime::micros().saturating_sub(started);
                    }
                    if core::mem::take(&mut self.input.nano2d_requested)
                        && self.input.mode == Mode::Nano2d
                        && !self.input.locked
                    {
                        m.nano2d = brain_inspector::nano2d::run();
                    }
                    if core::mem::take(&mut self.input.fpu_requested)
                        && self.input.mode == Mode::Fpu
                        && !self.input.locked
                    {
                        m.fpu = brain_inspector::fpu::run();
                    }
                    self.measurements = m;
                    self.sample();
                    return Some(Action::Redraw);
                }
                _ => return None,
            }
            Some(Action::RedrawAndBubble)
        }
    }
}
impl Application for Inspector {
    fn mounted(&mut self, window: Window) -> Action {
        self.window = window.raw;
        self.presentation = window.presentation;
        self.exec_path = window.exec_path;
        unsafe {
            self.sample();
            raw::set_timer(self.window, TIMER, 10, 10);
        }
        Action::Redraw
    }
    fn raw_event(&mut self, message: &peg::Message) -> Option<Action> {
        unsafe {
            let action = self.message(message);
            if floating::hidden() {
                match action {
                    Some(Action::Redraw) => Some(Action::None),
                    Some(Action::RedrawAndBubble) => None,
                    other => other,
                }
            } else {
                action
            }
        }
    }
    fn event(&mut self, _: Event) -> Action {
        Action::None
    }
    fn can_exit(&mut self) -> bool {
        self.measurements.power.cancel();
        unsafe {
            if floating::busy() {
                return false;
            }
            if !audio::stop(&mut self.measurements.audio) {
                self.input.mode = Mode::Audio;
                return false;
            }
            floating::close();
            raw::kill_timer(self.window, TIMER);
            self.bar.close(&mut self.measurements.bar);
        }
        true
    }
    fn before_draw(&mut self, invalid: peg::Rect) {
        self.measurements.invalid = Some([
            invalid.left as i16,
            invalid.top as i16,
            invalid.right as i16,
            invalid.bottom as i16,
        ]);
        unsafe {
            self.sample();
        }
    }
    fn draw(&self, pixels: &mut [u16]) {
        render(pixels, &self.measurements, USABLE_WIDTH, &self.input);
    }
}
