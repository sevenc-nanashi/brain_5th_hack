use reflex::{
    display::{HEIGHT, WIDTH},
    peg::{self, key},
};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Text,
    Keys,
    Touch,
    Nano2d,
    Settings,
    Audio,
    Fpu,
    Bar,
    Floating,
    Power,
}

#[derive(Clone, Copy, Default)]
pub struct KeyEvent {
    pub key: u16,
    pub kind: u16,
    pub flags: i32,
}

#[derive(Clone, Copy)]
pub struct Input {
    pub mode: Mode,
    pub locked: bool,
    pub window_clip: bool,
    pub panic_confirm: bool,
    pub fpu_requested: bool,
    pub nano2d_requested: bool,
    pub reboot_requested: bool,
    reboot_down: bool,
    test_enter_down: bool,
    pub history: [KeyEvent; 16],
    pub count: usize,
    pub cursor: (usize, usize),
    shift_since: Option<u64>,
    shift_used: bool,
}

impl Default for Input {
    fn default() -> Self {
        Self {
            mode: Mode::Text,
            locked: false,
            window_clip: true,
            panic_confirm: false,
            fpu_requested: false,
            nano2d_requested: false,
            reboot_requested: false,
            reboot_down: false,
            test_enter_down: false,
            history: [KeyEvent::default(); 16],
            count: 0,
            cursor: (400, 240),
            shift_since: None,
            shift_used: false,
        }
    }
}

impl Input {
    /// Some(true) confirms a panic; Some(false) consumes the confirmation input.
    pub fn panic_test(&mut self, event: KeyEvent) -> Option<bool> {
        if self.mode != Mode::Settings || self.locked {
            self.panic_confirm = false;
            return None;
        }
        let down = event.kind != peg::PM_KEY_UP;
        if self.panic_confirm {
            if down && matches!(event.key, 0x59 | 0x79) {
                self.panic_confirm = false;
                return Some(true);
            }
            if down && matches!(event.key, 0x4e | 0x6e | key::ESCAPE | key::BACKSPACE) {
                self.panic_confirm = false;
            }
            return Some(false);
        }
        if down && matches!(event.key, 0x50 | 0x70) && event.flags as u32 & peg::KMOD_SHIFT != 0 {
            self.panic_confirm = true;
            return Some(false);
        }
        None
    }

    /// Returns whether the event is an app control, including its release.
    pub fn key(&mut self, event: KeyEvent, now: u64) -> bool {
        self.history.copy_within(0..15, 1);
        self.history[0] = event;
        self.count = (self.count + 1).min(self.history.len());
        let down = event.kind != peg::PM_KEY_UP;
        if event.key == key::ENTER && !down {
            self.test_enter_down = false;
        }
        if event.key == key::SHIFT {
            if down {
                if self.shift_since.is_none() {
                    self.shift_since = Some(now);
                    self.shift_used = false;
                }
            } else if let Some(start) = self.shift_since.take()
                && !self.shift_used
                && now.saturating_sub(start) >= 1_000_000
            {
                self.locked = !self.locked;
            }
        } else if self.shift_since.is_some() {
            // A Shift chord must never toggle the lock on release.
            self.shift_used = true;
        }
        let mode = match event.key {
            key::HOME => Some(Mode::Text),
            key::JAPANESE_DICTIONARY => Some(Mode::Keys),
            key::ENGLISH_DICTIONARY => Some(Mode::Touch),
            key::MY_DICTIONARY => Some(Mode::Nano2d),
            key::HISTORY => Some(Mode::Audio),
            key::SELECT_FROM_LIST => Some(Mode::Settings),
            _ => None,
        };
        if let Some(mode) = mode {
            if down && !self.locked {
                self.mode = mode;
                self.fpu_requested = false;
                self.nano2d_requested = false;
                self.reboot_requested = false;
            }
            return true;
        }
        if matches!(event.key, 0x52 | 0x72) {
            let fresh = down && !self.reboot_down;
            self.reboot_down = down;
            if self.mode == Mode::Settings {
                if fresh
                    && !self.locked
                    && !self.panic_confirm
                    && event.flags as u32 & peg::KMOD_SHIFT != 0
                {
                    self.reboot_requested = true;
                }
                return true;
            }
        }
        if self.mode == Mode::Settings
            && matches!(
                event.key,
                0x46 | 0x66 | 0x42 | 0x62 | 0x57 | 0x77 | 0x53 | 0x73
            )
        {
            if down && !self.locked && !self.panic_confirm {
                self.mode = if matches!(event.key, 0x53 | 0x73) {
                    Mode::Power
                } else if matches!(event.key, 0x42 | 0x62) {
                    Mode::Bar
                } else if matches!(event.key, 0x57 | 0x77) {
                    Mode::Floating
                } else {
                    Mode::Fpu
                };
            }
            return true;
        }
        if matches!(self.mode, Mode::Fpu | Mode::Nano2d) && event.key == key::ENTER {
            if down {
                if !self.test_enter_down && !self.locked {
                    self.fpu_requested = self.mode == Mode::Fpu;
                    self.nano2d_requested = self.mode == Mode::Nano2d;
                }
                self.test_enter_down = true;
            }
            return true;
        }
        if self.mode == Mode::Settings && matches!(event.key, key::LEFT | key::RIGHT) {
            if down && !self.locked {
                self.window_clip = event.key == key::RIGHT;
            }
            return true;
        }
        if self.mode == Mode::Touch
            && matches!(event.key, key::LEFT | key::RIGHT | key::UP | key::DOWN)
        {
            if down {
                let step = if event.flags as u32 & peg::KMOD_SHIFT != 0 {
                    10
                } else {
                    1
                };
                let (x, y) = &mut self.cursor;
                match event.key {
                    key::LEFT => *x = x.saturating_sub(step),
                    key::RIGHT => *x = (*x + step).min(WIDTH - 1),
                    key::UP => *y = y.saturating_sub(step),
                    key::DOWN => *y = (*y + step).min(HEIGHT - 1),
                    _ => unreachable!(),
                }
            }
            return true;
        }
        event.key == key::ESCAPE
    }

    pub fn touch(&mut self, x: u16, y: u16) {
        if self.shift_since.is_some() {
            self.shift_used = true;
        }
        if self.mode == Mode::Touch {
            self.cursor = (
                usize::from(x).min(WIDTH - 1),
                usize::from(y).min(HEIGHT - 1),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reboot_requires_a_fresh_shift_r_in_unlocked_settings() {
        let mut input = Input::default();
        let press = KeyEvent {
            key: 0x52,
            kind: peg::PM_KEY,
            flags: peg::KMOD_SHIFT as i32,
        };
        let release = KeyEvent {
            kind: peg::PM_KEY_UP,
            ..press
        };
        input.key(press, 0);
        assert!(!input.reboot_requested);
        input.mode = Mode::Settings;
        input.key(press, 0);
        assert!(!input.reboot_requested);
        input.key(release, 0);
        input.key(KeyEvent { flags: 0, ..press }, 0);
        assert!(!input.reboot_requested);
        input.key(release, 0);
        input.locked = true;
        input.key(press, 0);
        assert!(!input.reboot_requested);
        input.key(release, 0);
        input.locked = false;
        input.panic_confirm = true;
        input.key(press, 0);
        assert!(!input.reboot_requested);
        input.key(release, 0);
        input.panic_confirm = false;
        input.key(press, 0);
        assert!(core::mem::take(&mut input.reboot_requested));
        input.key(press, 0);
        assert!(!input.reboot_requested);
        input.key(release, 0);
        input.key(press, 0);
        input.key(
            KeyEvent {
                key: key::HOME,
                ..press
            },
            0,
        );
        assert!(!input.reboot_requested);
    }

    #[test]
    fn merged_touch_controls_and_nano2d_request() {
        let mut input = Input::default();
        let event = |key, flags| KeyEvent {
            key,
            kind: peg::PM_KEY,
            flags,
        };
        input.key(event(key::ENGLISH_DICTIONARY, 0), 0);
        assert!(input.mode == Mode::Touch);
        input.touch(853, 479);
        input.key(event(key::RIGHT, 0), 0);
        input.key(event(key::DOWN, 0), 0);
        assert_eq!(input.cursor, (853, 479));
        input.key(event(key::LEFT, peg::KMOD_SHIFT as i32), 0);
        input.key(event(key::UP, 0), 0);
        assert_eq!(input.cursor, (843, 478));
        input.touch(0, 0);
        input.key(event(key::LEFT, 0), 0);
        input.key(event(key::UP, peg::KMOD_SHIFT as i32), 0);
        assert_eq!(input.cursor, (0, 0));
        input.key(event(key::MY_DICTIONARY, 0), 0);
        assert!(input.mode == Mode::Nano2d);
        input.locked = true;
        input.key(event(key::ENTER, 0), 0);
        assert!(!input.nano2d_requested);
        input.locked = false;
        input.key(event(key::ENTER, 0), 0);
        assert!(!input.nano2d_requested);
        input.key(
            KeyEvent {
                kind: peg::PM_KEY_UP,
                ..event(key::ENTER, 0)
            },
            0,
        );
        input.key(event(key::ENTER, 0), 0);
        assert!(core::mem::take(&mut input.nano2d_requested));
        input.key(event(key::ENTER, 0), 0);
        assert!(!input.nano2d_requested);
        input.key(
            KeyEvent {
                kind: peg::PM_KEY_UP,
                ..event(key::ENTER, 0)
            },
            0,
        );
        input.key(event(key::ENTER, 0), 0);
        input.key(event(key::HOME, 0), 0);
        assert!(!input.nano2d_requested);
    }

    #[test]
    fn fpu_controls_require_unlock_and_a_fresh_press() {
        let mut input = Input::default();
        let event = |key, kind| KeyEvent {
            key,
            kind,
            flags: 0,
        };
        input.key(event(key::SELECT_FROM_LIST, peg::PM_KEY), 0);
        input.panic_confirm = true;
        input.key(event(0x46, peg::PM_KEY), 0);
        assert!(input.mode == Mode::Settings);
        input.panic_confirm = false;
        input.locked = true;
        input.key(event(0x46, peg::PM_KEY), 0);
        assert!(input.mode == Mode::Settings);
        input.locked = false;
        input.key(event(0x66, peg::PM_KEY), 0);
        assert!(input.mode == Mode::Fpu);
        input.key(event(key::ENTER, peg::PM_KEY), 0);
        assert!(core::mem::take(&mut input.fpu_requested));
        input.key(event(key::ENTER, peg::PM_KEY), 0);
        assert!(!input.fpu_requested);
        input.key(event(key::ENTER, peg::PM_KEY_UP), 0);
        input.locked = true;
        input.key(event(key::ENTER, peg::PM_KEY), 0);
        assert!(!input.fpu_requested);
        input.key(event(key::ENTER, peg::PM_KEY_UP), 0);
        input.locked = false;
        input.key(event(key::ENTER, peg::PM_KEY), 0);
        assert!(input.fpu_requested);
        input.key(event(key::HOME, peg::PM_KEY), 0);
        assert!(!input.fpu_requested);
    }
}
