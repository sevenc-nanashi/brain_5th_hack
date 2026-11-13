#![no_std]
use reflex::display::{HEIGHT, WIDTH};

pub const CAPACITY: usize = 16 * 1024;
pub const API_ADDRESS: usize = 0x8340_0100;
pub const API_MAGIC: u32 = 0x4c4f_4703;
pub const ATTACH: u32 = 1;
pub const SHOW: u32 = 2;
pub const HIDE: u32 = 3;
pub const DETACH: u32 = 4;

#[repr(C)]
pub struct Api {
    pub magic: u32,
    pub snapshot: unsafe extern "C" fn(*mut Snapshot),
    pub command: unsafe extern "C" fn(u32) -> bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Buffer {
    data: [u8; CAPACITY],
    next: usize,
    length: usize,
    pub bytes: u32,
    pub truncated: u32,
}
impl Default for Buffer {
    fn default() -> Self {
        Self::new()
    }
}
impl Buffer {
    pub const fn new() -> Self {
        Self {
            data: [0; CAPACITY],
            next: 0,
            length: 0,
            bytes: 0,
            truncated: 0,
        }
    }
    pub fn push(&mut self, byte: u8) {
        self.data[self.next] = byte;
        self.next = (self.next + 1) % CAPACITY;
        self.length = (self.length + 1).min(CAPACITY);
        self.bytes = self.bytes.wrapping_add(1);
    }
    pub fn chunks(&self) -> (&[u8], &[u8]) {
        let first = (self.next + CAPACITY - self.length) % CAPACITY;
        let count = self.length.min(CAPACITY - first);
        (
            &self.data[first..first + count],
            &self.data[..self.length - count],
        )
    }
}

#[repr(C)]
pub struct Snapshot {
    pub buffer: Buffer,
    pub status: [u8; 48],
    pub popup: bool,
}
impl Default for Snapshot {
    fn default() -> Self {
        Self {
            buffer: Buffer::new(),
            status: [b' '; 48],
            popup: false,
        }
    }
}

const FONT: &[u8; 95 * 13] = include_bytes!("../../reflex/assets/ascii-6x13.bin");
pub const BACKGROUND: u16 = 0x0841;
pub const HEADER: u16 = 0x1945;

pub fn small_text(pixels: &mut [u16], x: usize, y: usize, text: &[u8], color: u16) {
    for (column, &byte) in text.iter().enumerate() {
        let byte = if (b' '..=b'~').contains(&byte) {
            byte
        } else {
            b'?'
        };
        for dy in 0..13 {
            for dx in 0..6 {
                let px = x + column * 6 + dx;
                let py = y + dy;
                if px < WIDTH
                    && py < HEIGHT
                    && FONT[usize::from(byte - 32) * 13 + dy] & (1 << (5 - dx)) != 0
                {
                    pixels[py * WIDTH + px] = color;
                }
            }
        }
    }
}

pub fn logs(pixels: &mut [u16], buffer: &Buffer, x: usize, y: usize, columns: usize, rows: usize) {
    assert!((1..=128).contains(&columns) && (1..=30).contains(&rows));
    let mut lines = [[b' '; 128]; 30];
    let mut row = 0;
    let mut column = 0;
    let mut count = 1;
    let (first, second) = buffer.chunks();
    for &byte in first.iter().chain(second) {
        if byte == b'\r' {
            column = 0;
            continue;
        }
        if byte == b'\n' || column == columns {
            row = (row + 1) % rows;
            lines[row].fill(b' ');
            count = (count + 1).min(rows);
            column = 0;
        }
        if byte != b'\n' {
            lines[row][column] = match byte {
                b'\t' => b' ',
                b' '..=b'~' => byte,
                _ => b'?',
            };
            column += 1;
        }
    }
    let oldest = if count == rows { (row + 1) % rows } else { 0 };
    for index in 0..count {
        small_text(
            pixels,
            x,
            y + index * 13,
            &lines[(oldest + index) % rows][..columns],
            0xffff,
        );
    }
}

pub fn render_full(pixels: &mut [u16], state: &Snapshot, notice: &[u8]) {
    pixels.fill(BACKGROUND);
    pixels[..36 * WIDTH].fill(HEADER);
    small_text(pixels, 16, 12, b"SYSTEM LOG", 0xffff);
    small_text(
        pixels,
        510,
        12,
        if state.popup {
            b"W  HIDE WINDOW"
        } else {
            b"W  SHOW WINDOW"
        },
        0xffff,
    );
    small_text(pixels, 654, 12, b"E  SAVE LOG", 0xffff);
    logs(pixels, &state.buffer, 16, 44, 128, 30);
    small_text(pixels, 16, 440, &state.status, 0xffe0);
    small_text(
        pixels,
        420,
        440,
        if state.buffer.truncated != 0 {
            b"RECENT 16 KiB - LONG OUTPUT TRUNCATED"
        } else {
            b"RECENT 16 KiB"
        },
        0xffe0,
    );
    small_text(pixels, 16, 461, notice, 0xffff);
    small_text(pixels, 722, 461, b"ESC EXIT", 0xffff);
}

pub fn render_popup(pixels: &mut [u16], state: &Snapshot, x: usize, y: usize) {
    for row in y..y + 212 {
        pixels[row * WIDTH + x..row * WIDTH + x + 400].fill(BACKGROUND);
    }
    for row in y..y + 28 {
        pixels[row * WIDTH + x..row * WIDTH + x + 400].fill(HEADER);
    }
    small_text(pixels, x + 8, y + 7, b"SYSTEM LOG", 0xffff);
    small_text(pixels, x + 378, y + 7, b"X", 0xffff);
    logs(pixels, &state.buffer, x + 8, y + 32, 64, 12);
    small_text(
        pixels,
        x + 8,
        y + 194,
        if state.buffer.truncated != 0 && state.status.starts_with(b"LIVE") {
            b"LIVE - LONG OUTPUT TRUNCATED"
        } else {
            &state.status
        },
        0xffe0,
    );
}
