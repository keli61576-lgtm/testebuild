//! Surgical recompilation of hot title functions in native Rust
//! (`LARP_RECOMP=0` disables, `LARP_RECOMP_OCCLUSION=0` or
//! `LARP_OCCLUSION_AVX512=0` disables [`occlusion`] alone). On by default
//! except where noted: [`occlusion`] (`CPreScanGraph` AVX-512/AVX2+FMA
//! software occlusion) replaces four title functions whole.
//!
//! Instead of lifting the entire x86-64 PE image to C/IR (the binary is already
//! native x86-64), this module replaces selected hot functions whole with
//! clean-room Rust implementations compiled into the host, wired directly into
//! the title's own working memory:
//!
//! - [`occlusion`] (4 functions): replaces the `CPreScanGraph` (#12) CPU
//!   software occlusion rasterizer & triangle binner (`+0x4de9760`,
//!   `+0x4de98b0`, `+0x52836e0`, `+0x5283bf0`).
//!
//! Every target verifies its expected prologue bytes before installing a
//! zero-clobber tail-jump detour (`jmp rel32` to a nearby `jmp qword [rip+0]`
//! stub). A build whose bytes differ is left untouched and reported so the
//! loader can fall back cleanly.
//!
//! Ported from `larp-more-better`'s `larp-recomp` (GPL-3.0-or-later), trimmed
//! to the occlusion, sync, and alloc subsystems and their detour
//! infrastructure.

#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub mod alloc;
pub mod bridge;
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub mod occlusion;
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub mod sync;

use std::sync::atomic::AtomicU64;

/// Cumulative counters flushed in coarse batches from thread-local counters
/// to avoid cross-core cache-line contention on render threads.
pub struct RecompStats {
    pub events: AtomicU64,
}

pub static STATS: RecompStats = RecompStats {
    events: AtomicU64::new(0),
};

/// What became of replacing one title function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecompStatus {
    /// Prologue matched and tail-jump detour installed.
    Done,
    /// The title's bytes at the target offset did not match (another build).
    Differs,
    /// Outside the image, out of reach, or Windows refused protection change.
    Failed(&'static str),
}

/// Which surgical recompilation subsystems are requested by environment
/// switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    /// Replace `CPreScanGraph` (#12) CPU software occlusion rasterizer & triangle binner
    /// (`occlusion` module, AVX-512 with AVX2+FMA fallback; default on;
    /// `LARP_OCCLUSION_AVX512=0` or `LARP_RECOMP=0` disables).
    pub occlusion: bool,
    /// Replace core concurrency & lock-free primitives (`sync` module;
    /// `LARP_RECOMP_SYNC=0` or `LARP_RECOMP=0` disables).
    pub sync: bool,
    /// Replace LCM double-ended bump allocator, cache/NT buffer fills, and
    /// relative align helpers (`alloc` module; `LARP_RECOMP_ALLOC=0` or
    /// `LARP_RECOMP=0` disables).
    pub alloc: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            occlusion: true,
            sync: true,
            alloc: true,
        }
    }
}

impl Config {
    /// Whether any surgical recomp subsystem is enabled.
    pub fn any(self) -> bool {
        self.occlusion || self.sync || self.alloc
    }

    /// Parse configuration from an environment-style master value: `1`/`on`
    /// enables everything, `0`/`off` disables everything, and a module list
    /// (`occlusion`, `sync`, `alloc`, comma or space separated) enables only
    /// the listed subsystems.
    pub fn parse(master: Option<&str>) -> Self {
        let mut cfg = Self::default();
        let mut listed = false;
        if let Some(spec) = master {
            for part in spec
                .split([',', ';', ' '])
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                match part.to_ascii_lowercase().as_str() {
                    "1" | "on" | "all" | "true" => {
                        cfg.occlusion = true;
                        cfg.sync = true;
                        cfg.alloc = true;
                        listed = true;
                    }
                    "0" | "off" | "false" | "none" => {
                        cfg.occlusion = false;
                        cfg.sync = false;
                        cfg.alloc = false;
                        listed = true;
                    }
                    "occlusion" | "occ" => {
                        if !listed {
                            cfg = Self {
                                occlusion: false,
                                sync: false,
                                alloc: false,
                            };
                            listed = true;
                        }
                        cfg.occlusion = true;
                    }
                    "sync" | "locks" => {
                        if !listed {
                            cfg = Self {
                                occlusion: false,
                                sync: false,
                                alloc: false,
                            };
                            listed = true;
                        }
                        cfg.sync = true;
                    }
                    "alloc" | "lcm" => {
                        if !listed {
                            cfg = Self {
                                occlusion: false,
                                sync: false,
                                alloc: false,
                            };
                            listed = true;
                        }
                        cfg.alloc = true;
                    }
                    _ => {}
                }
            }
        }
        cfg
    }

    /// Reads `LARP_RECOMP`, `LARP_RECOMP_OCCLUSION`, `LARP_OCCLUSION_AVX512`,
    /// `LARP_RECOMP_SYNC` and `LARP_RECOMP_ALLOC` from the process
    /// environment. An unset master enables every subsystem by default
    /// (`LARP_OCCLUSION_AVX512=0`, `LARP_RECOMP_OCCLUSION=0`,
    /// `LARP_RECOMP_SYNC=0`, `LARP_RECOMP_ALLOC=0`, or `LARP_RECOMP=0`
    /// disables each; the master `0` disables all).
    pub fn from_env() -> Self {
        Self::from_vars(|k| std::env::var(k).ok())
    }

    fn from_vars(get: impl Fn(&str) -> Option<String>) -> Self {
        let mut cfg = Self::parse(get("LARP_RECOMP").as_deref());
        if let Some(v) = get("LARP_RECOMP_OCCLUSION").as_deref().and_then(parse_bool) {
            cfg.occlusion = v;
        }
        if let Some(v) = get("LARP_OCCLUSION_AVX512").as_deref().and_then(parse_bool) {
            cfg.occlusion = v;
        }
        if let Some(v) = get("LARP_RECOMP_SYNC").as_deref().and_then(parse_bool) {
            cfg.sync = v;
        }
        if let Some(v) = get("LARP_RECOMP_ALLOC").as_deref().and_then(parse_bool) {
            cfg.alloc = v;
        }
        cfg
    }
}

fn parse_bool(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "1" | "on" | "true" | "yes" => Some(true),
        "0" | "off" | "false" | "no" => Some(false),
        _ => None,
    }
}

/// Summary of what `apply` installed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Applied {
    /// `CPreScanGraph` software occlusion functions replaced (out of 4).
    pub occlusion_replaced: usize,
    /// Core concurrency/lock-free functions replaced.
    pub sync_replaced: usize,
    /// LCM bump allocator, cache/NT, and relative alignment functions replaced.
    pub alloc_replaced: usize,
}

/// A target function in the title image to replace with a compiled Rust
/// function of matching Windows x64 ABI.
pub struct FunctionTarget {
    pub name: &'static str,
    pub offset: usize,
    pub prologue: &'static [u8],
    pub replacement: usize,
}

/// Builds a 14-byte zero-clobber indirect absolute tail jump:
/// `jmp qword ptr [rip + 0]` followed by the 64-bit destination address.
/// Preserves every GPR, XMM/YMM register, flag, and stack alignment.
pub fn tail_jump_stub(target: usize) -> [u8; 14] {
    let mut out = [0u8; 14];
    out[..6].copy_from_slice(&[0xff, 0x25, 0x00, 0x00, 0x00, 0x00]);
    out[6..14].copy_from_slice(&(target as u64).to_le_bytes());
    out
}

const STUBS_LEN: usize = 64 * 1024;
const TLS_LOAD_LEN: usize = 9;

fn is_tls_load(c: &[u8]) -> bool {
    if c.len() < TLS_LOAD_LEN {
        return false;
    }
    let rex = c[1];
    let reg = usize::from((c[3] >> 3) & 7) | if rex & 4 != 0 { 8 } else { 0 };
    c[0] == 0x65
        && (rex == 0x48 || rex == 0x4c)
        && c[2] == 0x8b
        && (c[3] & 0xc7) == 0x04
        && c[4] == 0x25
        && c[5..9] == [0x58, 0, 0, 0]
        && reg != 4
}

fn is_redirected_tls_load(c: &[u8]) -> bool {
    c.len() >= TLS_LOAD_LEN && c[0] == 0xe8 && c[5..9] == [0x0f, 0x1f, 0x40, 0x00]
}

fn same_code(live: &[u8], expected: &[u8]) -> bool {
    if live.len() != expected.len() {
        return false;
    }
    let mut i = 0;
    while i < expected.len() {
        if is_tls_load(&expected[i..])
            && (live[i..i + TLS_LOAD_LEN] == expected[i..i + TLS_LOAD_LEN]
                || is_redirected_tls_load(&live[i..]))
        {
            i += TLS_LOAD_LEN;
        } else if live[i] == expected[i] {
            i += 1;
        } else {
            return false;
        }
    }
    true
}

fn encode_jmp_rel32(from: usize, to: usize) -> Option<[u8; 5]> {
    let disp = (to as i128) - ((from + 5) as i128);
    let rel = i32::try_from(disp).ok()?;
    let mut out = [0xe9, 0, 0, 0, 0];
    out[1..5].copy_from_slice(&rel.to_le_bytes());
    Some(out)
}

#[cfg(windows)]
fn near_exec(near_addr: usize) -> Option<usize> {
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc,
    };
    let step: usize = 64 * 1024;
    let base = near_addr & !(step - 1);
    let max_dist: usize = 0x7000_0000;
    for d in (step..=max_dist).step_by(step) {
        for cand in [base.checked_sub(d), base.checked_add(d)]
            .into_iter()
            .flatten()
        {
            if cand < 0x1_0000 {
                continue;
            }
            // SAFETY: requesting a new RWX allocation at a candidate address.
            let p = unsafe {
                VirtualAlloc(
                    cand as *const _,
                    STUBS_LEN,
                    MEM_RESERVE | MEM_COMMIT,
                    PAGE_EXECUTE_READWRITE,
                )
            };
            if !p.is_null() {
                return Some(p as usize);
            }
        }
    }
    None
}

#[cfg(windows)]
unsafe fn write_code_bytes(at: usize, bytes: &[u8]) -> Result<(), &'static str> {
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut old: u32 = 0;
    // SAFETY: caller guarantees `[at, at + bytes.len())` is mapped title code and no thread executes it yet.
    if unsafe {
        VirtualProtect(
            at as *const _,
            bytes.len(),
            PAGE_EXECUTE_READWRITE,
            &mut old,
        )
    } == 0
    {
        return Err("VirtualProtect failed");
    }
    // SAFETY: page is now writable and owned before title threads start.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len());
        let _ = FlushInstructionCache(GetCurrentProcess(), at as *const _, bytes.len());
        let _ = VirtualProtect(at as *const _, bytes.len(), old, &mut old);
    }
    Ok(())
}

/// Pool of executable stub memory allocated within ±2 GiB of the title image
/// so 5-byte `jmp rel32` detours always reach.
#[cfg(windows)]
pub(crate) struct DetourPool {
    base: usize,
    used: usize,
    // The loader assigns this once, before any detours for this image.
    title_tls_index: Option<u32>,
}

#[cfg(windows)]
impl DetourPool {
    pub(crate) fn new(near_addr: usize) -> Option<Self> {
        Some(Self {
            base: near_exec(near_addr)?,
            used: 0,
            title_tls_index: larp_loader::title_tls_index(),
        })
    }

    /// Allocates 16-byte-aligned stub space and writes a `tail_jump_stub` to
    /// `replacement`, returning the stub address.
    pub(crate) fn emit_tail_jump(&mut self, replacement: usize) -> Option<usize> {
        let stub = tail_jump_stub(replacement);
        let align_len = stub.len().next_multiple_of(16);
        if self.used + align_len > STUBS_LEN {
            return None;
        }
        let addr = self.base + self.used;
        // SAFETY: `self.base` is RWX memory allocated by `near_exec`,
        // of length `STUBS_LEN`, exclusively owned by this pool before any
        // title thread executes.
        unsafe {
            std::ptr::copy_nonoverlapping(stub.as_ptr(), addr as *mut u8, stub.len());
        }
        self.used += align_len;
        Some(addr)
    }
}

// Fail closed for new targets. Only replacements known to avoid title TLS
// (including indirect lock and allocator calls) may run without a title slot.
#[cfg(any(windows, test))]
fn target_tls_ready(offset: usize, title_index: Option<u32>) -> bool {
    const TLS_INDEPENDENT: &[usize] = &[
        occlusion::OCC_TRANSFORM_AND_BIN_MESH_RVA,
        occlusion::OCC_SETUP_AND_BIN_TRIANGLE_RVA,
        occlusion::OCC_RASTERIZE_SMALL_RVA,
        occlusion::OCC_RASTERIZE_LARGE_RVA,
        alloc::ALIGN_DOWN_REL_RVA,
        alloc::ALIGN_UP_REL_RVA,
        alloc::FILL_BUFFER_NT_0XFF_RVA,
        alloc::ZERO_BUFFER_1024_NT_RVA,
        sync::NODE_SPIN_LOCK_RVA,
        sync::NODE_SPIN_TRY_LOCK_RVA,
        sync::CRIT_SECTION_UNLOCK_RVA,
        sync::MPMC_PRIORITY_POP_RVA,
        sync::MPMC_PRIORITY_PUSH_RVA,
        sync::MPMC_DRAIN_QUEUE_RVA,
        sync::MARK_STREAMING_BIT_RVA,
        sync::MARK_STREAMING_RAW_RVA,
        sync::RWLOCK_REL_WRITE_RVA,
        sync::RWLOCK_REL_SHARED_DIRECT_RVA,
    ];
    title_index.is_some() || TLS_INDEPENDENT.contains(&offset)
}

/// Verifies `target.prologue` at `base + target.offset` without modifying
/// memory, accepting TLS-redirected `mov r64, gs:[0x58]` loads via
/// [`same_code`].
///
/// # Safety
/// The image of `size` bytes at `base` must be mapped and readable.
#[cfg(windows)]
pub(crate) unsafe fn verify_target(
    base: usize,
    size: usize,
    target: &FunctionTarget,
) -> RecompStatus {
    if target.prologue.len() < 5 {
        return RecompStatus::Failed("prologue signature shorter than 5-byte jump");
    }
    if target
        .offset
        .checked_add(target.prologue.len())
        .is_none_or(|end| end > size)
    {
        return RecompStatus::Failed("target prologue extends past mapped image");
    }
    // SAFETY: delegated to caller; range checked within `[base, base + size)`.
    let live = unsafe {
        std::slice::from_raw_parts((base + target.offset) as *const u8, target.prologue.len())
    };
    if same_code(live, target.prologue) {
        RecompStatus::Done
    } else {
        RecompStatus::Differs
    }
}

/// Installs a 5-byte `jmp rel32` at `base + target.offset` targeting a
/// `tail_jump_stub` in `pool` that transfers control to `target.replacement`.
///
/// # Safety
/// The image of `size` bytes at `base` stays mapped and no thread executes
/// `base + target.offset` yet. `target.replacement` must point to a valid
/// `extern "win64"` function with matching ABI that does not unwind.
#[cfg(windows)]
pub(crate) unsafe fn install_detour(
    base: usize,
    size: usize,
    pool: &mut DetourPool,
    target: &FunctionTarget,
) -> RecompStatus {
    // SAFETY: delegated to caller. Report an existing host hook as Differs
    // even when no title TLS slot is available.
    if bridge::host_claimed(target.offset) {
        bridge::publish(target.offset, target.replacement);
        tracing::info!(
            func = target.name,
            offset = format_args!("{:#x}", target.offset),
            "surgical recomp: entry owned by a host detour; replacement published into its slot"
        );
        return RecompStatus::Done;
    }
    let verified = unsafe { verify_target(base, size, target) };
    if verified != RecompStatus::Done {
        return verified;
    }
    if !target_tls_ready(target.offset, pool.title_tls_index) {
        return RecompStatus::Failed("title TLS index unavailable");
    }
    let at = base + target.offset;
    let Some(stub_addr) = pool.emit_tail_jump(target.replacement) else {
        return RecompStatus::Failed("no room in detour pool");
    };
    let Some(jump) = encode_jmp_rel32(at, stub_addr) else {
        return RecompStatus::Failed("detour stub out of rel32 reach");
    };
    let mut saved = [0u8; 5];
    unsafe { std::ptr::copy_nonoverlapping(at as *const u8, saved.as_mut_ptr(), 5) };
    // SAFETY: verified >= 5 bytes inside mapped image, no thread running yet.
    match unsafe { write_code_bytes(at, &jump) } {
        Ok(()) => {
            bridge::record_owned(target.offset, &saved, target.replacement);
            RecompStatus::Done
        }
        Err(why) => RecompStatus::Failed(why),
    }
}

/// Applies the requested surgical recompilations to the title image at
/// `[base, base + size)`.
///
/// # Safety
/// The image of `size` bytes at `base` stays mapped for the lifetime of the
/// process and no thread executes its code yet.
#[cfg(windows)]
pub unsafe fn apply_asked(base: usize, size: usize) -> Applied {
    let cfg = Config::from_env();
    // SAFETY: delegated to caller.
    unsafe { apply_with_config(base, size, cfg) }
}

/// Applies surgical recompilations according to an explicit [`Config`].
///
/// # Safety
/// Same requirements as [`apply_asked`].
#[cfg(windows)]
pub unsafe fn apply_with_config(base: usize, size: usize, cfg: Config) -> Applied {
    let mut applied = Applied::default();
    if !cfg.any() {
        return applied;
    }
    let Some(mut pool) = DetourPool::new(base) else {
        tracing::warn!("surgical recomp: could not allocate executable stub pool near title image");
        return applied;
    };
    // Initialize shared cross-module globals (`sync` CS locks, `alloc` TLS heap
    // scopes) unconditionally so partial env-var configs never see zero bases.
    sync::init_base(base);
    alloc::init_base(base);
    if cfg.occlusion {
        // SAFETY: delegated to caller.
        let (replaced, isa) = unsafe { occlusion::apply(base, size, &mut pool) };
        applied.occlusion_replaced = replaced;
        if replaced > 0 {
            println!(
                "surgical recomp [occlusion]: {replaced} of 4 CPreScanGraph software occlusion functions replaced in Rust ({isa}, default on; LARP_OCCLUSION_AVX512=0 turns it off)"
            );
            tracing::info!(
                replaced,
                isa,
                "surgical recomp [occlusion]: active (default on; LARP_OCCLUSION_AVX512=0 turns it off)"
            );
        }
    }
    if cfg.sync {
        // SAFETY: delegated to caller.
        let replaced = unsafe { sync::apply(base, size, &mut pool) };
        applied.sync_replaced = replaced;
        if replaced > 0 {
            println!(
                "surgical recomp [sync]: {replaced} of {} lock/MPMC/RWLock/streaming-bit functions replaced in Rust (default on; LARP_RECOMP_SYNC=0 turns it off)",
                sync::TARGET_RANGES.len()
            );
            tracing::info!(replaced, "surgical recomp [sync]: active");
        }
    }
    if cfg.alloc {
        // SAFETY: delegated to caller.
        let replaced = unsafe { alloc::apply(base, size, &mut pool) };
        applied.alloc_replaced = replaced;
        if replaced > 0 {
            println!(
                "surgical recomp [alloc]: {replaced} of 14 LCM-bump, cache/NT, and TLS-alloc functions replaced in Rust (default on; LARP_RECOMP_ALLOC=0 turns it off)"
            );
            tracing::info!(replaced, "surgical recomp [alloc]: active");
        }
    }
    applied
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn occlusion_env_switches_are_default_on_with_kill_switches() {
        let vars = |pairs: &[(&str, &str)]| {
            Config::from_vars(|k| {
                pairs
                    .iter()
                    .find(|(n, _)| *n == k)
                    .map(|(_, v)| (*v).to_owned())
            })
        };
        let only_occ = Config {
            occlusion: true,
            sync: false,
            alloc: false,
        };
        let only_sync = Config {
            occlusion: false,
            sync: true,
            alloc: false,
        };
        let only_alloc = Config {
            occlusion: false,
            sync: false,
            alloc: true,
        };
        let all_off = Config {
            occlusion: false,
            sync: false,
            alloc: false,
        };
        let all_on = Config::default();
        assert_eq!(vars(&[]), all_on);
        assert!(vars(&[]).any());
        assert_eq!(
            vars(&[("LARP_OCCLUSION_AVX512", "0")]),
            Config {
                occlusion: false,
                ..all_on
            }
        );
        assert_eq!(
            vars(&[("LARP_RECOMP_OCCLUSION", "0")]),
            Config {
                occlusion: false,
                ..all_on
            }
        );
        assert_eq!(
            vars(&[("LARP_RECOMP_SYNC", "0")]),
            Config {
                sync: false,
                ..all_on
            }
        );
        assert_eq!(
            vars(&[("LARP_RECOMP_ALLOC", "0")]),
            Config {
                alloc: false,
                ..all_on
            }
        );
        for off_val in ["0", "off", "false", "none"] {
            assert_eq!(
                vars(&[("LARP_RECOMP", off_val)]),
                all_off,
                "LARP_RECOMP={off_val}"
            );
        }
        assert!(!vars(&[("LARP_RECOMP", "0")]).any());
        assert_eq!(
            vars(&[("LARP_RECOMP", "0"), ("LARP_OCCLUSION_AVX512", "1")]),
            only_occ
        );
        assert_eq!(
            vars(&[("LARP_RECOMP", "0"), ("LARP_RECOMP_OCCLUSION", "1")]),
            only_occ
        );
        assert!(vars(&[("LARP_RECOMP", "1")]).occlusion);
        assert_eq!(vars(&[("LARP_RECOMP", "occlusion")]), only_occ);
        assert_eq!(vars(&[("LARP_RECOMP", "occ")]), only_occ);
        assert_eq!(vars(&[("LARP_RECOMP", "sync")]), only_sync);
        assert_eq!(vars(&[("LARP_RECOMP", "locks")]), only_sync);
        assert_eq!(vars(&[("LARP_RECOMP", "alloc")]), only_alloc);
        assert_eq!(vars(&[("LARP_RECOMP", "lcm")]), only_alloc);
        assert_eq!(
            vars(&[("LARP_RECOMP", "sync,alloc")]),
            Config {
                occlusion: false,
                sync: true,
                alloc: true
            }
        );
        assert!(!vars(&[("LARP_RECOMP", "1"), ("LARP_OCCLUSION_AVX512", "0")]).occlusion);
        assert!(!vars(&[("LARP_RECOMP", "1"), ("LARP_RECOMP_OCCLUSION", "0")]).occlusion);
        assert!(!vars(&[("LARP_RECOMP", "occlusion"), ("LARP_OCCLUSION_AVX512", "0")]).any());
    }

    #[test]
    fn unknown_title_tls_refuses_direct_and_indirect_users_only() {
        for offset in [usize::MAX] {
            assert!(!target_tls_ready(offset, None), "offset {offset:#x}");
            assert!(target_tls_ready(offset, Some(7)));
        }
        for offset in [
            occlusion::OCC_TRANSFORM_AND_BIN_MESH_RVA,
            occlusion::OCC_SETUP_AND_BIN_TRIANGLE_RVA,
            occlusion::OCC_RASTERIZE_SMALL_RVA,
            occlusion::OCC_RASTERIZE_LARGE_RVA,
        ] {
            assert!(target_tls_ready(offset, None), "offset {offset:#x}");
        }
    }
}
