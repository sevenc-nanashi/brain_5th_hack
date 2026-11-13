use core::{arch::asm, ptr};

use brain_log::Buffer;

core::arch::global_asm!(include_str!("log_hook.S"), options(raw));

unsafe extern "C" {
    fn log_string();
    fn log_printf();
    fn log_printf_locked();
}

const SITES: [usize; 3] = [0x6009_35d4, 0x6009_3678, 0x6009_3700];
const ORIGINAL: [[u32; 2]; 3] = [
    [0xe3a0_1000, 0xea00_000b],
    [0xe3a0_1000, 0xea00_000c],
    [0xe3a0_1000, 0xea00_000c],
];
static mut BUFFER: Buffer = Buffer::new();
static mut INSTALLED: bool = false;

struct Interrupts(u32);

impl Interrupts {
    unsafe fn mask() -> Self {
        let saved;
        unsafe {
            asm!("mrs {saved}, cpsr", "cpsid if", saved = out(reg) saved,
                options(nostack, preserves_flags));
        }
        Self(saved)
    }
}

impl Drop for Interrupts {
    fn drop(&mut self) {
        unsafe {
            asm!("msr cpsr_c, {saved}", saved = in(reg) self.0,
                options(nostack, preserves_flags));
        }
    }
}

fn targets() -> [u32; 3] {
    [
        log_string as *const () as u32,
        log_printf as *const () as u32,
        log_printf_locked as *const () as u32,
    ]
}

unsafe fn translate<const WRITE: bool>(address: usize) -> u32 {
    let result: u32;
    unsafe {
        if WRITE {
            asm!("mcr p15, 0, {address}, c7, c8, 1", address = in(reg) address,
                options(nostack, preserves_flags)); // ATS1CPW
        } else {
            asm!("mcr p15, 0, {address}, c7, c8, 0", address = in(reg) address,
                options(nostack, preserves_flags)); // ATS1CPR
        }
        asm!(
            "isb",
            "mrc p15, 0, {result}, c7, c4, 0", // PAR
            result = out(reg) result,
            options(nostack, preserves_flags),
        );
    }
    result
}

// system.bin:0xce0c4 maps physical 0x60000000..0x68000000 at VA 0x30000000.
unsafe fn write_addresses() -> Result<[usize; 3], &'static str> {
    unsafe {
        let ttbcr: u32;
        asm!("mrc p15, 0, {ttbcr}, c2, c0, 2", ttbcr = out(reg) ttbcr,
            options(nostack, preserves_flags));
        if ttbcr & (1 << 31) != 0 {
            return Err("UNSUPPORTED MMU FORMAT");
        }
        let aliases = SITES.map(|site| site - 0x3000_0000);
        for (site, alias) in SITES.into_iter().zip(aliases) {
            for offset in [0, 4] {
                let code = translate::<false>(site + offset);
                let writable = translate::<true>(alias + offset);
                if code & 1 != 0 || writable & 1 != 0 {
                    return Err("RAM ALIAS IS NOT WRITABLE");
                }
                if code & 0xffff_f000 != (site as u32 & 0xffff_f000)
                    || (code ^ writable) & 0xffff_f000 != 0
                {
                    return Err("RAM ALIAS MAPPING MISMATCH");
                }
            }
        }
        Ok(aliases)
    }
}

unsafe fn sync_code(address: usize, alias: usize) {
    unsafe {
        let ctr: u32;
        asm!("mrc p15, 0, {ctr}, c0, c0, 1", ctr = out(reg) ctr,
            options(nostack, preserves_flags));
        let line = 4usize << ((ctr >> 16) & 15);
        let mut start = alias & !(line - 1);
        while start < alias + 8 {
            asm!("mcr p15, 0, {start}, c7, c10, 1", start = in(reg) start,
                options(nostack, preserves_flags));
            start += line;
        }
        asm!("dsb sy", options(nostack, preserves_flags));
        // Discard stale reads through the read-only execution mapping as well.
        start = address & !(line - 1);
        while start < address + 8 {
            asm!("mcr p15, 0, {start}, c7, c6, 1", start = in(reg) start,
                options(nostack, preserves_flags));
            start += line;
        }
        asm!(
            "dsb sy",
            "mcr p15, 0, {zero}, c7, c5, 0", // ICIALLU
            "mcr p15, 0, {zero}, c7, c5, 6", // BPIALL
            "dsb sy", "isb", zero = in(reg) 0u32,
            options(nostack, preserves_flags),
        );
    }
}

pub unsafe fn install() -> Result<(), &'static str> {
    unsafe {
        let _interrupts = Interrupts::mask();
        assert!(!INSTALLED);
        // Check all three routines, including the epilogues and lock release.
        let mut hash = 0x811c_9dc5u32;
        for address in 0x6009_35c8..0x6009_3754 {
            hash = (hash ^ u32::from((address as *const u8).read_volatile()))
                .wrapping_mul(0x0100_0193);
        }
        if hash != 0x36c4_cb59 {
            return Err("UNSUPPORTED FIRMWARE / HOOK CONFLICT");
        }
        let aliases = write_addresses()?;
        for ((site, alias), target) in SITES.into_iter().zip(aliases).zip(targets()) {
            (alias as *mut u32).write_volatile(0xe51f_f004); // ldr pc, [pc, #-4]
            ((alias + 4) as *mut u32).write_volatile(target);
            sync_code(site, alias);
        }
        INSTALLED = true;
        for (site, target) in SITES.into_iter().zip(targets()) {
            if (site as *const u32).read_volatile() != 0xe51f_f004
                || ((site + 4) as *const u32).read_volatile() != target
            {
                return Err("PATCH VERIFY FAILED - REBOOT REQUIRED");
            }
        }
        Ok(())
    }
}

pub unsafe fn uninstall() -> bool {
    unsafe {
        let _interrupts = Interrupts::mask();
        if !INSTALLED {
            return true;
        }
        let Ok(aliases) = write_addresses() else {
            return false;
        };
        for (site, target) in SITES.into_iter().zip(targets()) {
            if (site as *const u32).read_volatile() != 0xe51f_f004
                || ((site + 4) as *const u32).read_volatile() != target
            {
                return false;
            }
        }
        for ((site, alias), words) in SITES.into_iter().zip(aliases).zip(ORIGINAL) {
            (alias as *mut u32).write_volatile(words[0]);
            ((alias + 4) as *mut u32).write_volatile(words[1]);
            sync_code(site, alias);
        }
        for (site, words) in SITES.into_iter().zip(ORIGINAL) {
            if (site as *const u32).read_volatile() != words[0]
                || ((site + 4) as *const u32).read_volatile() != words[1]
            {
                return false;
            }
        }
        INSTALLED = false;
        true
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn log_capture(bytes: *const u8, length: usize) {
    unsafe {
        let _interrupts = Interrupts::mask();
        let buffer = &mut *ptr::addr_of_mut!(BUFFER);
        // shortcut: bound IRQ latency; increase only after measuring on hardware.
        let take = length.min(2048);
        buffer.truncated = buffer.truncated.saturating_add((length - take) as u32);
        for index in 0..take {
            buffer.push(bytes.add(index).read());
        }
    }
}

pub unsafe fn snapshot(output: *mut Buffer) {
    unsafe {
        let _interrupts = Interrupts::mask();
        ptr::copy_nonoverlapping(ptr::addr_of!(BUFFER), output, 1);
    }
}
