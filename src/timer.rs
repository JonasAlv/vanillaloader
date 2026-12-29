#![cfg_attr(not(windows), allow(dead_code))]

#[cfg(not(windows))]
use std::path::Path;

pub const TIME_KEEPER_RET_4: [u8; 3] = [0xC2, 0x04, 0x00];

const SIG_TIME_KEEPER_THREAD_PROC: &[u8] = &[
    0x8B, 0x0D, 0x00, 0x00, 0x00, 0x00, 0xE8, 0x00, 0x00, 0x00, 0x00, 0x56, 0x8D, 0x64, 0x24,
];
const MASK_TIME_KEEPER_THREAD_PROC: u32 = 0b110_0001_0000_1111;

const SIG_GET_CPU_FREQUENCY: &[u8] = &[
    0xE8, 0x00, 0x00, 0x00, 0x00, 0x85, 0xC0, 0x74, 0x00, 0xA1, 0x00, 0x00, 0x00, 0x00, 0x8B, 0x15,
    0x00, 0x00, 0x00, 0x00, 0xC3,
];
const MASK_GET_CPU_FREQUENCY: u32 = 0b1_0000_1110_1000_0110_0001;

const SIG_USE_TSC: &[u8] = &[
    0xA1, 0x00, 0x00, 0x00, 0x00, 0x85, 0xC0, 0x89, 0x45, 0x00, 0x75,
];
const MASK_USE_TSC: u32 = 0b100_0011_1101;
const XREF_OFFSET_USE_TSC: usize = 1;

const SIG_TIMER_TICKS_PER_SECOND: &[u8] = &[
    0x8B, 0x15, 0x00, 0x00, 0x00, 0x00, 0xC7, 0x45, 0x00, 0x00, 0x00, 0x00, 0x00, 0x89, 0x45, 0x00,
    0x89, 0x75,
];
const MASK_TIMER_TICKS_PER_SECOND: u32 = 0b11_0000_1100_0001_1011;
const XREF_OFFSET_TIMER_TICKS_PER_SECOND: usize = 2;

const SIG_TIMER_TO_MILLISECONDS: &[u8] = &[
    0xDC, 0x0D, 0x00, 0x00, 0x00, 0x00, 0xDC, 0x05, 0x00, 0x00, 0x00, 0x00, 0xDD, 0x45,
];
const MASK_TIMER_TO_MILLISECONDS: u32 = 0b11_0000_1100_0011;
const XREF_OFFSET_TIMER_TO_MILLISECONDS: usize = 2;

const SIG_TIMER_OFFSET: &[u8] = &[
    0xDC, 0x05, 0x00, 0x00, 0x00, 0x00, 0xE8, 0x00, 0x00, 0x00, 0x00, 0x8B, 0xE5,
];
const MASK_TIMER_OFFSET: u32 = 0b1_1000_0100_0011;
const XREF_OFFSET_TIMER_OFFSET: usize = 2;

const SIG_GET_ASYNC_TIME_CLOCKS: &[u8] = &[
    0xA1, 0x00, 0x00, 0x00, 0x00, 0x48, 0x74, 0x09, 0xFF, 0x15, 0x00, 0x00, 0x00, 0x00, 0x33, 0xD2,
    0xC3,
];
const MASK_GET_ASYNC_TIME_CLOCKS: u32 = 0b1_0000_1111_1000_0111;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimerAddresses {
    pub time_keeper_thread_proc: u32,
    pub get_cpu_frequency: u32,
    pub get_async_time_clocks: Option<u32>,
    pub use_tsc: u32,
    pub timer_ticks_per_second: u32,
    pub timer_to_milliseconds: u32,
    pub timer_offset: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerFixMode {
    Auto,
    ForceOn,
    ForceQpc,
    ForceOff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerBackend {
    None,
    Tsc,
    Qpc,
}

pub fn parse_timer_fix_mode(extra_args: &[String]) -> (TimerFixMode, Vec<String>) {
    let mut mode = TimerFixMode::Auto;
    let mut forwarded = Vec::with_capacity(extra_args.len());
    for arg in extra_args {
        if arg.eq_ignore_ascii_case("--timer-fix") {
            mode = TimerFixMode::ForceOn;
        } else if arg.eq_ignore_ascii_case("--qpc-timer") {
            mode = TimerFixMode::ForceQpc;
        } else if arg.eq_ignore_ascii_case("--no-timer-fix") {
            mode = TimerFixMode::ForceOff;
        } else {
            forwarded.push(arg.clone());
        }
    }
    (mode, forwarded)
}

pub fn resolve_timer_backend(mode: TimerFixMode, is_wine: bool) -> TimerBackend {
    match mode {
        TimerFixMode::ForceOn => TimerBackend::Tsc,
        TimerFixMode::ForceQpc => TimerBackend::Qpc,
        TimerFixMode::ForceOff => TimerBackend::None,
        TimerFixMode::Auto => {
            if is_wine {
                TimerBackend::None
            } else {
                TimerBackend::Tsc
            }
        }
    }
}

pub fn find_signature(image: &[u8], pattern: &[u8], mask: u32) -> Option<usize> {
    if pattern.is_empty() || image.len() < pattern.len() {
        return None;
    }
    let last_start = image.len() - pattern.len();
    for start in 0..=last_start {
        let mut matched = true;
        for (offset, &expected) in pattern.iter().enumerate() {
            let bit = 1u32 << (pattern.len() - offset - 1);
            if (mask & bit) != 0 && image[start + offset] != expected {
                matched = false;
                break;
            }
        }
        if matched {
            return Some(start);
        }
    }
    None
}

fn read_u32_le(image: &[u8], offset: usize) -> Option<u32> {
    let bytes: [u8; 4] = image.get(offset..offset + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(bytes))
}

pub fn scan_timer_addresses(image: &[u8], image_base: u32) -> Option<TimerAddresses> {
    let tk_off = find_signature(
        image,
        SIG_TIME_KEEPER_THREAD_PROC,
        MASK_TIME_KEEPER_THREAD_PROC,
    )?;
    let freq_off = find_signature(image, SIG_GET_CPU_FREQUENCY, MASK_GET_CPU_FREQUENCY)?;
    let use_tsc_off = find_signature(image, SIG_USE_TSC, MASK_USE_TSC)?;
    let ticks_off = find_signature(
        image,
        SIG_TIMER_TICKS_PER_SECOND,
        MASK_TIMER_TICKS_PER_SECOND,
    )?;
    let to_ms_off = find_signature(image, SIG_TIMER_TO_MILLISECONDS, MASK_TIMER_TO_MILLISECONDS)?;
    let offset_off = find_signature(image, SIG_TIMER_OFFSET, MASK_TIMER_OFFSET)?;
    let clocks_off = find_signature(image, SIG_GET_ASYNC_TIME_CLOCKS, MASK_GET_ASYNC_TIME_CLOCKS);

    Some(TimerAddresses {
        time_keeper_thread_proc: image_base.checked_add(tk_off as u32)?,
        get_cpu_frequency: image_base.checked_add(freq_off as u32)?,
        get_async_time_clocks: clocks_off.and_then(|o| image_base.checked_add(o as u32)),
        use_tsc: read_u32_le(image, use_tsc_off + XREF_OFFSET_USE_TSC)?,
        timer_ticks_per_second: read_u32_le(image, ticks_off + XREF_OFFSET_TIMER_TICKS_PER_SECOND)?,
        timer_to_milliseconds: read_u32_le(image, to_ms_off + XREF_OFFSET_TIMER_TO_MILLISECONDS)?,
        timer_offset: read_u32_le(image, offset_off + XREF_OFFSET_TIMER_OFFSET)?,
    })
}

pub fn build_get_cpu_frequency_stub(ticks_per_sec: u64) -> [u8; 11] {
    let lo = (ticks_per_sec as u32).to_le_bytes();
    let hi = ((ticks_per_sec >> 32) as u32).to_le_bytes();
    [
        0xB8, lo[0], lo[1], lo[2], lo[3], 0xBA, hi[0], hi[1], hi[2], hi[3], 0xC3,
    ]
}

fn push_mov_abs_u32(out: &mut Vec<u8>, addr: u32, value: u32) {
    out.push(0xC7);
    out.push(0x05);
    out.extend_from_slice(&addr.to_le_bytes());
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_mov_abs_u64(out: &mut Vec<u8>, addr: u32, value: u64) {
    push_mov_abs_u32(out, addr, value as u32);
    push_mov_abs_u32(out, addr.wrapping_add(4), (value >> 32) as u32);
}

pub fn build_time_keeper_stub(
    addrs: &TimerAddresses,
    ticks_per_sec: u64,
    timer_to_ms: f64,
    timer_offset: f64,
) -> Vec<u8> {
    let mut code = Vec::with_capacity(75);
    push_mov_abs_u64(&mut code, addrs.timer_ticks_per_second, ticks_per_sec);
    push_mov_abs_u64(
        &mut code,
        addrs.timer_to_milliseconds,
        timer_to_ms.to_bits(),
    );
    push_mov_abs_u64(&mut code, addrs.timer_offset, timer_offset.to_bits());
    push_mov_abs_u32(&mut code, addrs.use_tsc, 1);
    code.extend_from_slice(&[0x33, 0xC0, 0xC2, 0x04, 0x00]);
    code
}

pub fn build_rel32_jmp(from_addr: u32, to_addr: u32) -> [u8; 5] {
    let rel = to_addr.wrapping_sub(from_addr.wrapping_add(5));
    let b = rel.to_le_bytes();
    [0xE9, b[0], b[1], b[2], b[3]]
}

pub fn build_qpc_clocks_stub(qpc_addr: u32) -> [u8; 17] {
    let b = qpc_addr.to_le_bytes();
    [
        0x83, 0xEC, 0x08, 0x54, 0xB8, b[0], b[1], b[2], b[3], 0xFF, 0xD0, 0x58, 0x5A, 0xC3, 0x90,
        0x90, 0x90,
    ]
}

#[cfg(windows)]
pub use win_impl::{apply_timer_fix, is_running_under_wine};

#[cfg(not(windows))]
#[allow(dead_code)]
pub fn is_running_under_wine() -> bool {
    false
}

#[cfg(not(windows))]
#[allow(dead_code)]
pub fn apply_timer_fix(
    _h_process: *mut std::ffi::c_void,
    _target_exe: &Path,
    _backend: TimerBackend,
) -> Result<bool, String> {
    Ok(false)
}

#[cfg(windows)]
mod win_impl {
    use std::ffi::{CString, c_void};
    use std::path::Path;

    use super::{
        TIME_KEEPER_RET_4, TimerBackend, build_get_cpu_frequency_stub, build_qpc_clocks_stub,
        build_rel32_jmp, build_time_keeper_stub, scan_timer_addresses,
    };

    const MEM_COMMIT: u32 = 0x0000_1000;
    const MEM_RESERVE: u32 = 0x0000_2000;
    const PAGE_EXECUTE_READWRITE: u32 = 0x40;
    const THREAD_PRIORITY_HIGHEST: i32 = 2;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleA(lp_module_name: *const i8) -> *mut c_void;
        fn GetProcAddress(h_module: *mut c_void, lp_proc_name: *const i8) -> *mut c_void;
        fn VirtualAllocEx(
            h_process: *mut c_void,
            lp_address: *mut c_void,
            dw_size: usize,
            fl_allocation_type: u32,
            fl_protect: u32,
        ) -> *mut c_void;
        fn ReadProcessMemory(
            h_process: *mut c_void,
            lp_base_address: *const c_void,
            lp_buffer: *mut c_void,
            n_size: usize,
            lp_number_of_bytes_read: *mut usize,
        ) -> i32;
        fn WriteProcessMemory(
            h_process: *mut c_void,
            lp_base_address: *mut c_void,
            lp_buffer: *const c_void,
            n_size: usize,
            lp_number_of_bytes_written: *mut usize,
        ) -> i32;
        fn VirtualProtectEx(
            h_process: *mut c_void,
            lp_address: *mut c_void,
            dw_size: usize,
            fl_new_protect: u32,
            lp_fl_old_protect: *mut u32,
        ) -> i32;
        fn QueryPerformanceCounter(lp_performance_count: *mut i64) -> i32;
        fn QueryPerformanceFrequency(lp_frequency: *mut i64) -> i32;
        fn GetTickCount() -> u32;
        fn GetCurrentThread() -> *mut c_void;
        fn GetThreadPriority(h_thread: *mut c_void) -> i32;
        fn SetThreadPriority(h_thread: *mut c_void, n_priority: i32) -> i32;
        fn SetThreadAffinityMask(h_thread: *mut c_void, dw_thread_affinity_mask: usize) -> usize;
        fn GetCurrentProcessorNumber() -> u32;
        fn Sleep(dw_milliseconds: u32);
    }

    pub fn is_running_under_wine() -> bool {
        let Ok(ntdll) = CString::new("ntdll.dll") else {
            return false;
        };
        let Ok(proc_name) = CString::new("wine_get_version") else {
            return false;
        };
        // SAFETY: ntdll.dll is always loaded in Win32/Wine processes.
        unsafe {
            let h = GetModuleHandleA(ntdll.as_ptr());
            if h.is_null() {
                return false;
            }
            !GetProcAddress(h, proc_name.as_ptr()).is_null()
        }
    }

    #[cfg(target_arch = "x86")]
    fn read_tsc() -> u64 {
        // SAFETY: rdtsc + lfence are standard unprivileged x86 instructions.
        unsafe {
            let tsc = std::arch::x86::_rdtsc();
            std::arch::x86::_mm_lfence();
            tsc
        }
    }

    #[cfg(not(target_arch = "x86"))]
    fn read_tsc() -> u64 {
        0
    }

    fn time_sample() -> (i64, u64) {
        let mut qpc: i64 = 0;
        // SAFETY: Sleep(0) yields timeslice; qpc is a valid stack pointer.
        unsafe {
            Sleep(0);
            QueryPerformanceCounter(&mut qpc);
        }
        (qpc, read_tsc())
    }

    fn calibrate_tsc() -> Option<u64> {
        let mut freq: i64 = 0;
        // SAFETY: freq is a valid stack pointer.
        if unsafe { QueryPerformanceFrequency(&mut freq) } == 0 || freq <= 0 {
            return None;
        }

        // SAFETY: Queries/adjusts current thread priority and affinity, restored below.
        let (old_priority, old_affinity) = unsafe {
            let thread = GetCurrentThread();
            let old_p = GetThreadPriority(thread);
            SetThreadPriority(thread, THREAD_PRIORITY_HIGHEST);
            let proc_num = GetCurrentProcessorNumber();
            let mask = 1usize.wrapping_shl(proc_num & 31);
            let old_a = SetThreadAffinityMask(thread, mask);
            (old_p, old_a)
        };

        let (base_qpc, base_tsc) = time_sample();
        // SAFETY: Sleep(500) matches VanillaFixes calibration window.
        unsafe {
            Sleep(500);
        }
        let (end_qpc, end_tsc) = time_sample();

        // SAFETY: Restore previous priority and affinity.
        unsafe {
            let thread = GetCurrentThread();
            SetThreadPriority(thread, old_priority);
            if old_affinity != 0 {
                SetThreadAffinityMask(thread, old_affinity);
            }
        }

        let dqpc = end_qpc.checked_sub(base_qpc)?;
        let dtsc = end_tsc.checked_sub(base_tsc)?;
        if dqpc <= 0 || dtsc == 0 {
            return None;
        }
        let elapsed = (dqpc as f64) / (freq as f64);
        let est = ((dtsc as f64) / elapsed).round();
        if !est.is_finite() || est <= 0.0 {
            return None;
        }
        Some(est as u64)
    }

    fn write_remote_bytes(h_process: *mut c_void, addr: u32, data: &[u8]) -> Result<(), String> {
        let mut old_protect: u32 = 0;
        // SAFETY: addr points inside the mapped suspended WoW.exe image.
        let prot_ok = unsafe {
            VirtualProtectEx(
                h_process,
                addr as usize as *mut c_void,
                data.len(),
                PAGE_EXECUTE_READWRITE,
                &mut old_protect,
            )
        };
        if prot_ok == 0 {
            return Err(format!("VirtualProtectEx failed at 0x{addr:08x}"));
        }
        let mut written = 0usize;
        // SAFETY: data is valid for data.len() bytes and remote page is writable.
        let write_ok = unsafe {
            WriteProcessMemory(
                h_process,
                addr as usize as *mut c_void,
                data.as_ptr().cast(),
                data.len(),
                &mut written,
            )
        };
        let mut ignored: u32 = 0;
        // SAFETY: Restore original protection regardless of write outcome.
        unsafe {
            VirtualProtectEx(
                h_process,
                addr as usize as *mut c_void,
                data.len(),
                old_protect,
                &mut ignored,
            );
        }
        if write_ok == 0 || written != data.len() {
            return Err(format!("WriteProcessMemory failed at 0x{addr:08x}"));
        }
        Ok(())
    }

    fn read_pe_image_bounds(target_exe: &Path) -> Option<(u32, usize)> {
        let raw = std::fs::read(target_exe).ok()?;
        if raw.len() < 0x40 || raw[0] != b'M' || raw[1] != b'Z' {
            return None;
        }
        let pe_off = u32::from_le_bytes(raw.get(0x3C..0x40)?.try_into().ok()?) as usize;
        if raw.get(pe_off..pe_off + 4)? != b"PE\0\0" {
            return None;
        }
        let opt_off = pe_off + 24;
        let image_base = u32::from_le_bytes(raw.get(opt_off + 28..opt_off + 32)?.try_into().ok()?);
        let size_of_image =
            u32::from_le_bytes(raw.get(opt_off + 56..opt_off + 60)?.try_into().ok()?) as usize;
        Some((image_base, size_of_image))
    }

    fn resolve_qpc_addr() -> Option<u32> {
        let kernel32 = CString::new("kernel32.dll").ok()?;
        let proc_name = CString::new("QueryPerformanceCounter").ok()?;
        // SAFETY: kernel32.dll is always loaded in Win32/Wine processes.
        let addr = unsafe {
            let h = GetModuleHandleA(kernel32.as_ptr());
            if h.is_null() {
                return None;
            }
            GetProcAddress(h, proc_name.as_ptr())
        };
        if addr.is_null() {
            None
        } else {
            Some(addr as usize as u32)
        }
    }

    pub fn apply_timer_fix(
        h_process: *mut c_void,
        target_exe: &Path,
        backend: TimerBackend,
    ) -> Result<bool, String> {
        if backend == TimerBackend::None {
            return Ok(false);
        }
        let Some((image_base, size_of_image)) = read_pe_image_bounds(target_exe) else {
            return Ok(false);
        };
        if size_of_image == 0 || size_of_image > 64 * 1024 * 1024 {
            return Ok(false);
        }

        let mut image = vec![0u8; size_of_image];
        let mut bytes_read = 0usize;
        // SAFETY: Reads the mapped image from the suspended target process.
        let ok = unsafe {
            ReadProcessMemory(
                h_process,
                image_base as usize as *const c_void,
                image.as_mut_ptr().cast(),
                image.len(),
                &mut bytes_read,
            )
        };
        if ok == 0 || bytes_read == 0 {
            return Ok(false);
        }
        let Some(addrs) = scan_timer_addresses(&image[..bytes_read], image_base) else {
            return Ok(false);
        };

        let (ticks_per_sec, timer_to_ms, timer_offset) = match backend {
            TimerBackend::None => return Ok(false),
            TimerBackend::Tsc => {
                let Some(ticks) = calibrate_tsc() else {
                    return Ok(false);
                };
                let to_ms = 1000.0_f64 / (ticks as f64);
                // SAFETY: GetTickCount has no preconditions and returns milliseconds since boot.
                let gtc = unsafe { GetTickCount() } as f64;
                let tsc = read_tsc() as f64;
                (ticks, to_ms, gtc - (tsc * to_ms))
            }
            TimerBackend::Qpc => {
                let Some(clocks_addr) = addrs.get_async_time_clocks else {
                    return Ok(false);
                };
                let Some(qpc_fn) = resolve_qpc_addr() else {
                    return Ok(false);
                };
                let mut freq: i64 = 0;
                let mut qpc: i64 = 0;
                // SAFETY: freq and qpc are valid stack pointers; GetTickCount has no preconditions.
                let (freq_ok, qpc_ok, gtc) = unsafe {
                    let f = QueryPerformanceFrequency(&mut freq);
                    let c = QueryPerformanceCounter(&mut qpc);
                    let t = GetTickCount();
                    (f, c, t)
                };
                if freq_ok == 0 || qpc_ok == 0 || freq <= 0 {
                    return Ok(false);
                }
                let qpc_stub = build_qpc_clocks_stub(qpc_fn);
                write_remote_bytes(h_process, clocks_addr, &qpc_stub)?;
                let ticks = freq as u64;
                let to_ms = 1000.0_f64 / (ticks as f64);
                (ticks, to_ms, (gtc as f64) - ((qpc as f64) * to_ms))
            }
        };

        let stub = build_time_keeper_stub(&addrs, ticks_per_sec, timer_to_ms, timer_offset);
        // SAFETY: Allocates a small RWX page in the suspended target process for the TimeKeeper stub.
        let remote_stub = unsafe {
            VirtualAllocEx(
                h_process,
                std::ptr::null_mut(),
                stub.len(),
                MEM_COMMIT | MEM_RESERVE,
                PAGE_EXECUTE_READWRITE,
            )
        };
        if !remote_stub.is_null() {
            let mut written = 0usize;
            // SAFETY: remote_stub was just allocated for stub.len() writable bytes.
            let ok = unsafe {
                WriteProcessMemory(
                    h_process,
                    remote_stub,
                    stub.as_ptr().cast(),
                    stub.len(),
                    &mut written,
                )
            };
            if ok != 0 && written == stub.len() {
                let jmp =
                    build_rel32_jmp(addrs.time_keeper_thread_proc, remote_stub as usize as u32);
                write_remote_bytes(h_process, addrs.time_keeper_thread_proc, &jmp)?;
            } else {
                write_remote_bytes(h_process, addrs.time_keeper_thread_proc, &TIME_KEEPER_RET_4)?;
            }
        } else {
            write_remote_bytes(h_process, addrs.time_keeper_thread_proc, &TIME_KEEPER_RET_4)?;
        }

        let freq_stub = build_get_cpu_frequency_stub(ticks_per_sec);
        write_remote_bytes(h_process, addrs.get_cpu_frequency, &freq_stub)?;

        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_timer_fix_mode_strips_loader_flags() {
        let args = vec![
            "-windowed".to_string(),
            "--timer-fix".to_string(),
            "-opengl".to_string(),
        ];
        let (mode, forwarded) = parse_timer_fix_mode(&args);
        assert_eq!(mode, TimerFixMode::ForceOn);
        assert_eq!(forwarded, vec!["-windowed", "-opengl"]);

        let args_qpc = vec!["--qpc-timer".to_string(), "-windowed".to_string()];
        let (mode_qpc, forwarded_qpc) = parse_timer_fix_mode(&args_qpc);
        assert_eq!(mode_qpc, TimerFixMode::ForceQpc);
        assert_eq!(forwarded_qpc, vec!["-windowed"]);

        let args_off = vec!["--no-timer-fix".to_string()];
        let (mode_off, forwarded_off) = parse_timer_fix_mode(&args_off);
        assert_eq!(mode_off, TimerFixMode::ForceOff);
        assert!(forwarded_off.is_empty());
    }

    #[test]
    fn resolve_timer_backend_handles_auto_and_flags() {
        assert_eq!(
            resolve_timer_backend(TimerFixMode::Auto, false),
            TimerBackend::Tsc
        );
        assert_eq!(
            resolve_timer_backend(TimerFixMode::Auto, true),
            TimerBackend::None
        );
        assert_eq!(
            resolve_timer_backend(TimerFixMode::ForceOn, true),
            TimerBackend::Tsc
        );
        assert_eq!(
            resolve_timer_backend(TimerFixMode::ForceQpc, true),
            TimerBackend::Qpc
        );
        assert_eq!(
            resolve_timer_backend(TimerFixMode::ForceOff, false),
            TimerBackend::None
        );
    }

    #[test]
    fn build_qpc_clocks_stub_calls_qpc_and_returns_edx_eax() {
        let stub = build_qpc_clocks_stub(0x7654_3210);
        assert_eq!(
            stub,
            [
                0x83, 0xEC, 0x08, 0x54, 0xB8, 0x10, 0x32, 0x54, 0x76, 0xFF, 0xD0, 0x58, 0x5A, 0xC3,
                0x90, 0x90, 0x90
            ]
        );
    }

    #[test]
    fn build_get_cpu_frequency_stub_encodes_edx_eax_ret() {
        let stub = build_get_cpu_frequency_stub(0x0000_0001_2345_6789);
        assert_eq!(
            stub,
            [
                0xB8, 0x89, 0x67, 0x45, 0x23, 0xBA, 0x01, 0x00, 0x00, 0x00, 0xC3
            ]
        );
    }

    #[test]
    fn build_time_keeper_stub_writes_all_timer_globals_and_returns() {
        let addrs = TimerAddresses {
            time_keeper_thread_proc: 0x0042_B9C0,
            get_cpu_frequency: 0x0042_C060,
            get_async_time_clocks: Some(0x0042_B750),
            use_tsc: 0x0088_4C80,
            timer_ticks_per_second: 0x0083_32C0,
            timer_to_milliseconds: 0x0083_32C8,
            timer_offset: 0x0088_4C88,
        };
        let stub = build_time_keeper_stub(&addrs, 3_000_000_000, 1000.0 / 3_000_000_000.0, 42.0);
        assert_eq!(stub.len(), 75);
        assert_eq!(&stub[70..75], &[0x33, 0xC0, 0xC2, 0x04, 0x00]);
        assert_eq!(
            build_rel32_jmp(0x0042_B9C0, 0x0050_0000),
            [0xE9, 0x3B, 0x46, 0x0D, 0x00]
        );
    }

    #[test]
    fn find_signature_respects_wildcard_mask() {
        let image = [
            0x90, 0x8B, 0x0D, 0xAA, 0xBB, 0xCC, 0xDD, 0xE8, 0x11, 0x22, 0x33, 0x44, 0x56, 0x8D,
            0x64, 0x24,
        ];
        assert_eq!(
            find_signature(
                &image,
                SIG_TIME_KEEPER_THREAD_PROC,
                MASK_TIME_KEEPER_THREAD_PROC
            ),
            Some(1)
        );
    }
}
