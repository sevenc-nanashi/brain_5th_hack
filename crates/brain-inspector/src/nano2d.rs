//! Pixel verification for the shared Reflex Nano2D API.
pub const SIDE: usize = 16;
pub const PIXELS: usize = SIDE * SIDE;

#[derive(Clone, Copy)]
pub struct Measurements {
    pub status: &'static str,
    pub error: Option<reflex::nano2d::Error>,
    pub elapsed_us: u64,
    pub fill_bad: Option<usize>,
    pub blit_bad: Option<usize>,
    pub first_bad: Option<(usize, u32, u32)>,
    pub preview: [u16; PIXELS],
}

impl Default for Measurements {
    fn default() -> Self {
        Self {
            status: "IDLE",
            error: None,
            elapsed_us: 0,
            fill_bad: None,
            blit_bad: None,
            first_bad: None,
            preview: [0; PIXELS],
        }
    }
}

pub(crate) fn expected(x: usize, y: usize) -> u32 {
    if (3..10).contains(&x) && (5..9).contains(&y) {
        u32::MAX
    } else {
        0
    }
}

#[cfg(any(test, all(target_arch = "arm", feature = "device")))]
impl Measurements {
    fn check(&mut self, values: &[u32; PIXELS], blit: bool) {
        let mut bad = 0;
        for (i, &value) in values.iter().enumerate() {
            let want = expected(i % SIDE, i / SIDE);
            if value != want {
                bad += 1;
                if self.first_bad.is_none() {
                    self.first_bad = Some((i, value, want));
                }
            }
            if blit {
                self.preview[i] = if value == u32::MAX {
                    0xffff
                } else if value == 0 {
                    0
                } else {
                    0xf81f
                };
            }
        }
        if blit {
            self.blit_bad = Some(bad);
        } else {
            self.fill_bad = Some(bad);
        }
    }
}

#[cfg(all(target_arch = "arm", feature = "device"))]
/// # Safety
/// Requires the privileged V690_H1 PEG task and exclusive Nano2D access.
#[inline(never)]
pub unsafe fn run() -> Measurements {
    use reflex::nano2d::{self, Rect};
    let mut m = Measurements::default();
    let started = unsafe { reflex::runtime::micros() };
    let result = unsafe {
        nano2d::with_context(|gpu| {
            let src = gpu.create_surface(SIDE as u32, SIDE as u32)?;
            let dst = gpu.create_surface(SIDE as u32, SIDE as u32)?;
            gpu.write_pixels(&src, &[0x5555_5555; PIXELS])?;
            gpu.write_pixels(&dst, &[0x5555_5555; PIXELS])?;
            gpu.fill(&src, 0)?;
            gpu.fill_rect(
                &src,
                Rect {
                    x: 3,
                    y: 5,
                    width: 7,
                    height: 4,
                },
                u32::MAX,
            )?;
            let mut pixels = [0; PIXELS];
            gpu.read_pixels(&src, &mut pixels)?;
            m.check(&pixels, false);
            gpu.copy(&src, &dst)?;
            gpu.read_pixels(&dst, &mut pixels)?;
            m.check(&pixels, true);
            Ok(())
        })
    };
    m.elapsed_us = unsafe { reflex::runtime::micros() }.saturating_sub(started);
    m.error = result.err();
    m.status = if m.error.is_some() {
        "API ERROR"
    } else if m.fill_bad == Some(0) && m.blit_bad == Some(0) {
        "PASS"
    } else {
        "FAIL"
    };
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verifies_every_pixel_and_rejects_an_untouched_buffer() {
        let values = core::array::from_fn(|i| expected(i % SIDE, i / SIDE));
        let mut m = Measurements::default();
        m.check(&values, false);
        m.check(&values, true);
        assert_eq!(m.fill_bad, Some(0));
        assert_eq!(m.blit_bad, Some(0));
        for i in 0..PIXELS {
            let mut corrupt = values;
            corrupt[i] ^= 1;
            let mut m = Measurements::default();
            m.check(&corrupt, true);
            assert_eq!(m.blit_bad, Some(1));
            assert_eq!(m.first_bad, Some((i, corrupt[i], values[i])));
        }
        let mut m = Measurements::default();
        m.check(&[0x5555_5555; PIXELS], false);
        assert_eq!(m.fill_bad, Some(PIXELS));
    }
}
