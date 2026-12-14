//! Temporary CPU translation & console-vs-PC gap profiler (`LARP_TRANS_XRAY=<dir>`).
//! Breaks down `State::bind` sub-phases, `stage_lists` descriptor-table cache hits/misses,
//! top compute `DISPATCH` pipelines, Xbox-vs-PC memory sync/copy-back costs, and translator
//! thread / list lifecycle timings. Zero overhead when `LARP_TRANS_XRAY` is unset.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread::ThreadId;
use std::time::Instant;
use windows::core::Interface;

use crate::pipeline::host::HostPipeline;

/// 0 = uninitialized, 1 = disabled, 2 = enabled.
static STATE: AtomicU8 = AtomicU8::new(0);
static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();

#[inline]
pub(crate) fn on() -> bool {
    match STATE.load(Ordering::Relaxed) {
        0 => init_dir().is_some(),
        1 => false,
        _ => true,
    }
}

#[cold]
fn init_dir() -> Option<&'static Path> {
    let opt = DIR.get_or_init(|| {
        let raw = std::env::var_os("LARP_TRANS_XRAY")?;
        let trimmed = raw.to_string_lossy().trim().to_owned();
        if trimmed.is_empty() {
            return None;
        }
        let path = PathBuf::from(trimmed);
        if let Err(e) = std::fs::create_dir_all(&path) {
            tracing::warn!(error = %e, path = %path.display(), "trans-xray: failed to create output dir");
            return None;
        }
        tracing::info!(path = %path.display(), "trans-xray: capturing translation and console-vs-PC gap telemetry");
        Some(path)
    });
    STATE.store(if opt.is_some() { 2 } else { 1 }, Ordering::Relaxed);
    opt.as_deref()
}

fn dir() -> Option<&'static Path> {
    if STATE.load(Ordering::Relaxed) == 0 {
        init_dir()
    } else {
        DIR.get().and_then(|o| o.as_deref())
    }
}

#[derive(Default)]
struct BindAtomics {
    calls: AtomicU64,
    total_ns: AtomicU64,
    replay_pso_ns: AtomicU64,
    table_lists_ns: AtomicU64,
    memory_ready_ns: AtomicU64,
    memory_ready_calls: AtomicU64,
    memory_ready_writes: AtomicU64,
    user_data_ns: AtomicU64,
    root_cbv_srv_ns: AtomicU64,
    root_uav_ns: AtomicU64,
    root_uav_writes: AtomicU64,
    same_pso_hits: AtomicU64,
}

impl BindAtomics {
    const fn new() -> Self {
        Self {
            calls: AtomicU64::new(0),
            total_ns: AtomicU64::new(0),
            replay_pso_ns: AtomicU64::new(0),
            table_lists_ns: AtomicU64::new(0),
            memory_ready_ns: AtomicU64::new(0),
            memory_ready_calls: AtomicU64::new(0),
            memory_ready_writes: AtomicU64::new(0),
            user_data_ns: AtomicU64::new(0),
            root_cbv_srv_ns: AtomicU64::new(0),
            root_uav_ns: AtomicU64::new(0),
            root_uav_writes: AtomicU64::new(0),
            same_pso_hits: AtomicU64::new(0),
        }
    }

    fn take(&self) -> BindSnap {
        BindSnap {
            calls: self.calls.swap(0, Ordering::Relaxed),
            total_ns: self.total_ns.swap(0, Ordering::Relaxed),
            replay_pso_ns: self.replay_pso_ns.swap(0, Ordering::Relaxed),
            table_lists_ns: self.table_lists_ns.swap(0, Ordering::Relaxed),
            memory_ready_ns: self.memory_ready_ns.swap(0, Ordering::Relaxed),
            memory_ready_calls: self.memory_ready_calls.swap(0, Ordering::Relaxed),
            memory_ready_writes: self.memory_ready_writes.swap(0, Ordering::Relaxed),
            user_data_ns: self.user_data_ns.swap(0, Ordering::Relaxed),
            root_cbv_srv_ns: self.root_cbv_srv_ns.swap(0, Ordering::Relaxed),
            root_uav_ns: self.root_uav_ns.swap(0, Ordering::Relaxed),
            root_uav_writes: self.root_uav_writes.swap(0, Ordering::Relaxed),
            same_pso_hits: self.same_pso_hits.swap(0, Ordering::Relaxed),
        }
    }
}

#[derive(Clone, Copy, Default)]
struct BindSnap {
    calls: u64,
    total_ns: u64,
    replay_pso_ns: u64,
    table_lists_ns: u64,
    memory_ready_ns: u64,
    memory_ready_calls: u64,
    memory_ready_writes: u64,
    user_data_ns: u64,
    root_cbv_srv_ns: u64,
    root_uav_ns: u64,
    root_uav_writes: u64,
    same_pso_hits: u64,
}

impl BindSnap {
    fn add(&mut self, o: &Self) {
        self.calls += o.calls;
        self.total_ns += o.total_ns;
        self.replay_pso_ns += o.replay_pso_ns;
        self.table_lists_ns += o.table_lists_ns;
        self.memory_ready_ns += o.memory_ready_ns;
        self.memory_ready_calls += o.memory_ready_calls;
        self.memory_ready_writes += o.memory_ready_writes;
        self.user_data_ns += o.user_data_ns;
        self.root_cbv_srv_ns += o.root_cbv_srv_ns;
        self.root_uav_ns += o.root_uav_ns;
        self.root_uav_writes += o.root_uav_writes;
        self.same_pso_hits += o.same_pso_hits;
    }
}

/// `[0]` = graphics, `[1]` = compute.
static BIND: [BindAtomics; 2] = [BindAtomics::new(), BindAtomics::new()];

/// Descriptor table cache counters in `State::stage_lists`.
static TABLE_FAST_HIT: AtomicU64 = AtomicU64::new(0);
static TABLE_FAST_NS: AtomicU64 = AtomicU64::new(0);
static TABLE_SLOW_MISS: AtomicU64 = AtomicU64::new(0);
static TABLE_SLOW_NS: AtomicU64 = AtomicU64::new(0);
static MISS_NOT_MADE: AtomicU64 = AtomicU64::new(0);
static MISS_LIST_PART_LIVE: AtomicU64 = AtomicU64::new(0);
static MISS_WRITES: AtomicU64 = AtomicU64::new(0);
static MISS_COUNTS: AtomicU64 = AtomicU64::new(0);
static MISS_OWED: AtomicU64 = AtomicU64::new(0);
static MISS_BYTE_VIEWS: AtomicU64 = AtomicU64::new(0);
static MISS_OTHER: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TableMissReason {
    NotMade,
    ListPartLive,
    Writes,
    Counts,
    Owed,
    ByteViews,
    Other,
}

#[derive(Clone, Copy, Default)]
struct TableSnap {
    fast_hit: u64,
    fast_ns: u64,
    slow_miss: u64,
    slow_ns: u64,
    miss_not_made: u64,
    miss_list_part_live: u64,
    miss_writes: u64,
    miss_counts: u64,
    miss_owed: u64,
    miss_byte_views: u64,
    miss_other: u64,
}

impl TableSnap {
    fn take_atomics() -> Self {
        Self {
            fast_hit: TABLE_FAST_HIT.swap(0, Ordering::Relaxed),
            fast_ns: TABLE_FAST_NS.swap(0, Ordering::Relaxed),
            slow_miss: TABLE_SLOW_MISS.swap(0, Ordering::Relaxed),
            slow_ns: TABLE_SLOW_NS.swap(0, Ordering::Relaxed),
            miss_not_made: MISS_NOT_MADE.swap(0, Ordering::Relaxed),
            miss_list_part_live: MISS_LIST_PART_LIVE.swap(0, Ordering::Relaxed),
            miss_writes: MISS_WRITES.swap(0, Ordering::Relaxed),
            miss_counts: MISS_COUNTS.swap(0, Ordering::Relaxed),
            miss_owed: MISS_OWED.swap(0, Ordering::Relaxed),
            miss_byte_views: MISS_BYTE_VIEWS.swap(0, Ordering::Relaxed),
            miss_other: MISS_OTHER.swap(0, Ordering::Relaxed),
        }
    }

    fn add(&mut self, o: &Self) {
        self.fast_hit += o.fast_hit;
        self.fast_ns += o.fast_ns;
        self.slow_miss += o.slow_miss;
        self.slow_ns += o.slow_ns;
        self.miss_not_made += o.miss_not_made;
        self.miss_list_part_live += o.miss_list_part_live;
        self.miss_writes += o.miss_writes;
        self.miss_counts += o.miss_counts;
        self.miss_owed += o.miss_owed;
        self.miss_byte_views += o.miss_byte_views;
        self.miss_other += o.miss_other;
    }
}

/// Sync & copy-back counters.
static SHADOW_REFRESH_CALLS: AtomicU64 = AtomicU64::new(0);
static SHADOW_REFRESH_NS: AtomicU64 = AtomicU64::new(0);
static SHADOW_REFRESH_BYTES: AtomicU64 = AtomicU64::new(0);
static SHADOW_GPU_WRITES_CALLS: AtomicU64 = AtomicU64::new(0);
static SHADOW_GPU_WRITES_NS: AtomicU64 = AtomicU64::new(0);
static SHADOW_GPU_WRITES_BYTES: AtomicU64 = AtomicU64::new(0);
static BARRIER_GROUPS_CALLS: AtomicU64 = AtomicU64::new(0);
static BARRIER_GROUPS_NS: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Default)]
struct SyncSnap {
    refresh_calls: u64,
    refresh_ns: u64,
    refresh_bytes: u64,
    gpu_writes_calls: u64,
    gpu_writes_ns: u64,
    gpu_writes_bytes: u64,
    barrier_groups_calls: u64,
    barrier_groups_ns: u64,
}

impl SyncSnap {
    fn take_atomics() -> Self {
        Self {
            refresh_calls: SHADOW_REFRESH_CALLS.swap(0, Ordering::Relaxed),
            refresh_ns: SHADOW_REFRESH_NS.swap(0, Ordering::Relaxed),
            refresh_bytes: SHADOW_REFRESH_BYTES.swap(0, Ordering::Relaxed),
            gpu_writes_calls: SHADOW_GPU_WRITES_CALLS.swap(0, Ordering::Relaxed),
            gpu_writes_ns: SHADOW_GPU_WRITES_NS.swap(0, Ordering::Relaxed),
            gpu_writes_bytes: SHADOW_GPU_WRITES_BYTES.swap(0, Ordering::Relaxed),
            barrier_groups_calls: BARRIER_GROUPS_CALLS.swap(0, Ordering::Relaxed),
            barrier_groups_ns: BARRIER_GROUPS_NS.swap(0, Ordering::Relaxed),
        }
    }

    fn add(&mut self, o: &Self) {
        self.refresh_calls += o.refresh_calls;
        self.refresh_ns += o.refresh_ns;
        self.refresh_bytes += o.refresh_bytes;
        self.gpu_writes_calls += o.gpu_writes_calls;
        self.gpu_writes_ns += o.gpu_writes_ns;
        self.gpu_writes_bytes += o.gpu_writes_bytes;
        self.barrier_groups_calls += o.barrier_groups_calls;
        self.barrier_groups_ns += o.barrier_groups_ns;
    }
}

/// Translator threads & list lifecycle counters.
static CHUNKS_TRANSLATED: AtomicU64 = AtomicU64::new(0);
static TRANSLATE_NS: AtomicU64 = AtomicU64::new(0);
static LOCK_WAIT_NS: AtomicU64 = AtomicU64::new(0);
static RESET_CALLS: AtomicU64 = AtomicU64::new(0);
static RESET_NS: AtomicU64 = AtomicU64::new(0);
static CLOSE_CALLS: AtomicU64 = AtomicU64::new(0);
static CLOSE_NS: AtomicU64 = AtomicU64::new(0);
static INDIRECT_CALLS: AtomicU64 = AtomicU64::new(0);
static INDIRECT_NS: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Default)]
struct ThreadSnap {
    chunks: u64,
    translate_ns: u64,
    lock_wait_ns: u64,
    reset_calls: u64,
    reset_ns: u64,
    close_calls: u64,
    close_ns: u64,
    indirect_calls: u64,
    indirect_ns: u64,
}

impl ThreadSnap {
    fn take_atomics() -> Self {
        Self {
            chunks: CHUNKS_TRANSLATED.swap(0, Ordering::Relaxed),
            translate_ns: TRANSLATE_NS.swap(0, Ordering::Relaxed),
            lock_wait_ns: LOCK_WAIT_NS.swap(0, Ordering::Relaxed),
            reset_calls: RESET_CALLS.swap(0, Ordering::Relaxed),
            reset_ns: RESET_NS.swap(0, Ordering::Relaxed),
            close_calls: CLOSE_CALLS.swap(0, Ordering::Relaxed),
            close_ns: CLOSE_NS.swap(0, Ordering::Relaxed),
            indirect_calls: INDIRECT_CALLS.swap(0, Ordering::Relaxed),
            indirect_ns: INDIRECT_NS.swap(0, Ordering::Relaxed),
        }
    }

    fn add(&mut self, o: &Self) {
        self.chunks += o.chunks;
        self.translate_ns += o.translate_ns;
        self.lock_wait_ns += o.lock_wait_ns;
        self.reset_calls += o.reset_calls;
        self.reset_ns += o.reset_ns;
        self.close_calls += o.close_calls;
        self.close_ns += o.close_ns;
        self.indirect_calls += o.indirect_calls;
        self.indirect_ns += o.indirect_ns;
    }
}

struct DispatchEntry {
    name: String,
    flags: String,
    calls: u64,
    total_ns: u64,
    bind_ns: u64,
    memory_ns: u64,
    table_ns: u64,
    uav_ns: u64,
}

static DISPATCHES: OnceLock<Mutex<HashMap<usize, DispatchEntry>>> = OnceLock::new();
static THREADS: OnceLock<Mutex<HashSet<ThreadId>>> = OnceLock::new();

fn dispatches() -> &'static Mutex<HashMap<usize, DispatchEntry>> {
    DISPATCHES.get_or_init(|| Mutex::new(HashMap::with_capacity(256)))
}

fn threads() -> &'static Mutex<HashSet<ThreadId>> {
    THREADS.get_or_init(|| Mutex::new(HashSet::with_capacity(32)))
}

#[derive(Default)]
struct AccumState {
    frames: f64,
    draws: f64,
    windows: u64,
    bind: [BindSnap; 2],
    table: TableSnap,
    sync: SyncSnap,
    thread: ThreadSnap,
    max_active_threads: usize,
    headers_written: bool,
}

static ACCUM: OnceLock<Mutex<AccumState>> = OnceLock::new();

#[derive(Clone, Copy)]
pub(crate) enum ShadowOp {
    Refresh,
    GpuWrites,
}

pub(crate) struct ScopeGuard {
    op: ShadowOp,
    bytes: u64,
    start: Instant,
}

impl ScopeGuard {
    #[inline]
    pub(crate) fn new(op: ShadowOp, bytes: u64) -> Option<Self> {
        if !on() {
            return None;
        }
        Some(Self { op, bytes, start: Instant::now() })
    }
}

impl Drop for ScopeGuard {
    #[inline]
    fn drop(&mut self) {
        let ns = self.start.elapsed().as_nanos() as u64;
        match self.op {
            ShadowOp::Refresh => {
                SHADOW_REFRESH_CALLS.fetch_add(1, Ordering::Relaxed);
                SHADOW_REFRESH_NS.fetch_add(ns, Ordering::Relaxed);
                SHADOW_REFRESH_BYTES.fetch_add(self.bytes, Ordering::Relaxed);
            }
            ShadowOp::GpuWrites => {
                SHADOW_GPU_WRITES_CALLS.fetch_add(1, Ordering::Relaxed);
                SHADOW_GPU_WRITES_NS.fetch_add(ns, Ordering::Relaxed);
                SHADOW_GPU_WRITES_BYTES.fetch_add(self.bytes, Ordering::Relaxed);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[inline]
pub(crate) fn record_bind(
    compute: bool,
    total_ns: u64,
    replay_pso_ns: u64,
    table_lists_ns: u64,
    memory_ready_ns: u64,
    memory_ready_calls: u64,
    memory_ready_writes: u64,
    user_data_ns: u64,
    root_cbv_srv_ns: u64,
    root_uav_ns: u64,
    same_pso_hit: bool,
) {
    let b = &BIND[usize::from(compute)];
    b.calls.fetch_add(1, Ordering::Relaxed);
    b.total_ns.fetch_add(total_ns, Ordering::Relaxed);
    b.replay_pso_ns.fetch_add(replay_pso_ns, Ordering::Relaxed);
    b.table_lists_ns.fetch_add(table_lists_ns, Ordering::Relaxed);
    if memory_ready_calls > 0 {
        b.memory_ready_ns.fetch_add(memory_ready_ns, Ordering::Relaxed);
        b.memory_ready_calls.fetch_add(memory_ready_calls, Ordering::Relaxed);
        b.memory_ready_writes.fetch_add(memory_ready_writes, Ordering::Relaxed);
    }
    b.user_data_ns.fetch_add(user_data_ns, Ordering::Relaxed);
    b.root_cbv_srv_ns.fetch_add(root_cbv_srv_ns, Ordering::Relaxed);
    b.root_uav_ns.fetch_add(root_uav_ns, Ordering::Relaxed);
    if same_pso_hit {
        b.same_pso_hits.fetch_add(1, Ordering::Relaxed);
    }
}

#[inline]
pub(crate) fn record_root_uav_write(compute: bool) {
    BIND[usize::from(compute)].root_uav_writes.fetch_add(1, Ordering::Relaxed);
}

#[inline]
pub(crate) fn record_table_fast_hit(ns: u64) {
    TABLE_FAST_HIT.fetch_add(1, Ordering::Relaxed);
    TABLE_FAST_NS.fetch_add(ns, Ordering::Relaxed);
}

#[inline]
pub(crate) fn record_table_slow_miss(reason: TableMissReason, ns: u64) {
    TABLE_SLOW_MISS.fetch_add(1, Ordering::Relaxed);
    TABLE_SLOW_NS.fetch_add(ns, Ordering::Relaxed);
    let c = match reason {
        TableMissReason::NotMade => &MISS_NOT_MADE,
        TableMissReason::ListPartLive => &MISS_LIST_PART_LIVE,
        TableMissReason::Writes => &MISS_WRITES,
        TableMissReason::Counts => &MISS_COUNTS,
        TableMissReason::Owed => &MISS_OWED,
        TableMissReason::ByteViews => &MISS_BYTE_VIEWS,
        TableMissReason::Other => &MISS_OTHER,
    };
    c.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn record_dispatch(
    p: &HostPipeline,
    total_ns: u64,
    bind_ns: u64,
    memory_ns: u64,
    table_ns: u64,
    uav_ns: u64,
) {
    if !on() {
        return;
    }
    let key = p.pso.as_raw() as usize;
    let mut map = dispatches().lock().unwrap_or_else(|e| e.into_inner());
    let entry = map.entry(key).or_insert_with(|| {
        let stage = p.stages.first();
        let (stores, stores_addr, stores_img, plan_mem, plan_lists, root_uavs) = match stage {
            Some(s) => {
                let t = s.translated();
                (t.stores, t.stores_by_address, t.stores_images, s.plan.memory, s.plan.lists, s.root_uavs.len())
            }
            None => (false, false, false, false, false, 0),
        };
        let clean_name = p.name.replace(['\t', '\r', '\n'], " ");
        let flags = format!(
            "st={};addr={};img={};mem={};lst={};uav={}",
            u8::from(stores),
            u8::from(stores_addr),
            u8::from(stores_img),
            u8::from(plan_mem),
            u8::from(plan_lists),
            root_uavs,
        );
        DispatchEntry {
            name: clean_name,
            flags,
            calls: 0,
            total_ns: 0,
            bind_ns: 0,
            memory_ns: 0,
            table_ns: 0,
            uav_ns: 0,
        }
    });
    entry.calls += 1;
    entry.total_ns += total_ns;
    entry.bind_ns += bind_ns;
    entry.memory_ns += memory_ns;
    entry.table_ns += table_ns;
    entry.uav_ns += uav_ns;
}

#[inline]
pub(crate) fn record_barrier_groups(ns: u64) {
    BARRIER_GROUPS_CALLS.fetch_add(1, Ordering::Relaxed);
    BARRIER_GROUPS_NS.fetch_add(ns, Ordering::Relaxed);
}

#[inline]
pub(crate) fn record_translator_thread() {
    let tid = std::thread::current().id();
    let mut set = threads().lock().unwrap_or_else(|e| e.into_inner());
    set.insert(tid);
}

#[inline]
pub(crate) fn record_chunk_translated(translate_ns: u64, lock_wait_ns: u64) {
    CHUNKS_TRANSLATED.fetch_add(1, Ordering::Relaxed);
    TRANSLATE_NS.fetch_add(translate_ns, Ordering::Relaxed);
    LOCK_WAIT_NS.fetch_add(lock_wait_ns, Ordering::Relaxed);
}

#[inline]
pub(crate) fn record_lock_wait(ns: u64) {
    LOCK_WAIT_NS.fetch_add(ns, Ordering::Relaxed);
}

#[inline]
pub(crate) fn record_reset(ns: u64) {
    RESET_CALLS.fetch_add(1, Ordering::Relaxed);
    RESET_NS.fetch_add(ns, Ordering::Relaxed);
}

#[inline]
pub(crate) fn record_close(ns: u64) {
    CLOSE_CALLS.fetch_add(1, Ordering::Relaxed);
    CLOSE_NS.fetch_add(ns, Ordering::Relaxed);
}

#[inline]
pub(crate) fn record_indirect(ns: u64) {
    INDIRECT_CALLS.fetch_add(1, Ordering::Relaxed);
    INDIRECT_NS.fetch_add(ns, Ordering::Relaxed);
}

fn open_file(path: &Path, append: bool) -> Option<File> {
    let mut opts = OpenOptions::new();
    opts.create(true).write(true);
    if append {
        opts.append(true);
    } else {
        opts.truncate(true);
    }
    opts.open(path).ok()
}

fn write_all(path: &Path, text: &str, append: bool) {
    if let Some(mut f) = open_file(path, append) {
        let _ = f.write_all(text.as_bytes());
    }
}

pub(crate) fn report(frames: f64, draws_per_frame: f64) {
    if !on() || frames <= 0.0 {
        return;
    }
    let Some(out_dir) = dir() else { return };

    let g = BIND[0].take();
    let c = BIND[1].take();
    let t = TableSnap::take_atomics();
    let s = SyncSnap::take_atomics();
    let th = ThreadSnap::take_atomics();

    let active_threads = {
        let mut set = threads().lock().unwrap_or_else(|e| e.into_inner());
        let n = set.len();
        set.clear();
        n
    };

    let f = frames;

    let mut accum = ACCUM.get_or_init(|| Mutex::new(AccumState::default())).lock().unwrap_or_else(|e| e.into_inner());
    let first_write = !accum.headers_written;
    accum.headers_written = true;
    accum.frames += f;
    accum.draws += draws_per_frame * f;
    accum.windows += 1;
    accum.bind[0].add(&g);
    accum.bind[1].add(&c);
    accum.table.add(&t);
    accum.sync.add(&s);
    accum.thread.add(&th);
    accum.max_active_threads = accum.max_active_threads.max(active_threads);

    // 1. bind_phases.tsv (append per window; truncate with header on first window)
    {
        let mut buf = String::with_capacity(512);
        if first_write {
            buf.push_str(
                "window\tframes\tdraws_per_frame\t\
                 gfx_binds_pf\tgfx_bind_us_pf\tgfx_replay_pso_us_pf\tgfx_tables_us_pf\tgfx_mem_ready_us_pf\tgfx_user_us_pf\tgfx_cbv_srv_us_pf\tgfx_uav_us_pf\tgfx_same_pso_pct\t\
                 cmp_binds_pf\tcmp_bind_us_pf\tcmp_replay_pso_us_pf\tcmp_tables_us_pf\tcmp_mem_ready_us_pf\tcmp_user_us_pf\tcmp_cbv_srv_us_pf\tcmp_uav_us_pf\tcmp_same_pso_pct\t\
                 tbl_fast_hit\ttbl_slow_miss\ttbl_hit_pct\ttbl_fast_us_pf\ttbl_slow_us_pf\t\
                 miss_not_made\tmiss_list_part_live\tmiss_writes\tmiss_counts\tmiss_owed\tmiss_byte_views\tmiss_other\n",
            );
        }
        let gfx_pso_pct = if g.calls > 0 { 100.0 * g.same_pso_hits as f64 / g.calls as f64 } else { 0.0 };
        let cmp_pso_pct = if c.calls > 0 { 100.0 * c.same_pso_hits as f64 / c.calls as f64 } else { 0.0 };
        let tbl_total = t.fast_hit + t.slow_miss;
        let tbl_hit_pct = if tbl_total > 0 { 100.0 * t.fast_hit as f64 / tbl_total as f64 } else { 0.0 };
        let _ = writeln!(
            buf,
            "{}\t{}\t{:.1}\t\
             {:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t\
             {:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t\
             {}\t{}\t{:.1}\t{:.1}\t{:.1}\t\
             {}\t{}\t{}\t{}\t{}\t{}\t{}",
            accum.windows,
            frames as u64,
            draws_per_frame,
            g.calls as f64 / f,
            g.total_ns as f64 / (1000.0 * f),
            g.replay_pso_ns as f64 / (1000.0 * f),
            g.table_lists_ns as f64 / (1000.0 * f),
            g.memory_ready_ns as f64 / (1000.0 * f),
            g.user_data_ns as f64 / (1000.0 * f),
            g.root_cbv_srv_ns as f64 / (1000.0 * f),
            g.root_uav_ns as f64 / (1000.0 * f),
            gfx_pso_pct,
            c.calls as f64 / f,
            c.total_ns as f64 / (1000.0 * f),
            c.replay_pso_ns as f64 / (1000.0 * f),
            c.table_lists_ns as f64 / (1000.0 * f),
            c.memory_ready_ns as f64 / (1000.0 * f),
            c.user_data_ns as f64 / (1000.0 * f),
            c.root_cbv_srv_ns as f64 / (1000.0 * f),
            c.root_uav_ns as f64 / (1000.0 * f),
            cmp_pso_pct,
            t.fast_hit,
            t.slow_miss,
            tbl_hit_pct,
            t.fast_ns as f64 / (1000.0 * f),
            t.slow_ns as f64 / (1000.0 * f),
            t.miss_not_made,
            t.miss_list_part_live,
            t.miss_writes,
            t.miss_counts,
            t.miss_owed,
            t.miss_byte_views,
            t.miss_other,
        );
        write_all(&out_dir.join("bind_phases.tsv"), &buf, !first_write);
    }

    // 2. sync_and_copyback.tsv
    {
        let mut buf = String::with_capacity(256);
        if first_write {
            buf.push_str(
                "window\tframes\t\
                 refresh_calls_pf\trefresh_us_pf\trefresh_mb_pf\t\
                 gpu_writes_calls_pf\tgpu_writes_us_pf\tgpu_writes_mb_pf\t\
                 mem_ready_calls_pf\tmem_ready_writes_pf\tmem_ready_us_pf\t\
                 uav_writes_pf\tbarrier_groups_calls_pf\tbarrier_groups_us_pf\n",
            );
        }
        let mib = 1024.0 * 1024.0;
        let _ = writeln!(
            buf,
            "{}\t{}\t\
             {:.1}\t{:.1}\t{:.2}\t\
             {:.1}\t{:.1}\t{:.2}\t\
             {:.1}\t{:.1}\t{:.1}\t\
             {:.1}\t{:.1}\t{:.1}",
            accum.windows,
            frames as u64,
            s.refresh_calls as f64 / f,
            s.refresh_ns as f64 / (1000.0 * f),
            s.refresh_bytes as f64 / (mib * f),
            s.gpu_writes_calls as f64 / f,
            s.gpu_writes_ns as f64 / (1000.0 * f),
            s.gpu_writes_bytes as f64 / (mib * f),
            (g.memory_ready_calls + c.memory_ready_calls) as f64 / f,
            (g.memory_ready_writes + c.memory_ready_writes) as f64 / f,
            (g.memory_ready_ns + c.memory_ready_ns) as f64 / (1000.0 * f),
            (g.root_uav_writes + c.root_uav_writes) as f64 / f,
            s.barrier_groups_calls as f64 / f,
            s.barrier_groups_ns as f64 / (1000.0 * f),
        );
        write_all(&out_dir.join("sync_and_copyback.tsv"), &buf, !first_write);
    }

    // 3. threads_and_lists.tsv
    {
        let mut buf = String::with_capacity(256);
        if first_write {
            buf.push_str(
                "window\tframes\tactive_threads\tchunks_pf\ttranslate_us_pf\tlock_wait_us_pf\t\
                 reset_calls_pf\treset_us_pf\tclose_calls_pf\tclose_us_pf\tindirect_calls_pf\tindirect_us_pf\n",
            );
        }
        let _ = writeln!(
            buf,
            "{}\t{}\t{}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}",
            accum.windows,
            frames as u64,
            active_threads,
            th.chunks as f64 / f,
            th.translate_ns as f64 / (1000.0 * f),
            th.lock_wait_ns as f64 / (1000.0 * f),
            th.reset_calls as f64 / f,
            th.reset_ns as f64 / (1000.0 * f),
            th.close_calls as f64 / f,
            th.close_ns as f64 / (1000.0 * f),
            th.indirect_calls as f64 / f,
            th.indirect_ns as f64 / (1000.0 * f),
        );
        write_all(&out_dir.join("threads_and_lists.tsv"), &buf, !first_write);
    }

    let sf = accum.frames.max(1.0);

    // 4. dispatch_top.tsv (Top 40 cumulative)
    let mut top_lines_for_summary = String::new();
    {
        let map = dispatches().lock().unwrap_or_else(|e| e.into_inner());
        let mut items: Vec<&DispatchEntry> = map.values().collect();
        items.sort_unstable_by(|a, b| b.total_ns.cmp(&a.total_ns));

        let mut buf = String::with_capacity(4096);
        buf.push_str(
            "rank\tpipeline\tflags\tcalls_pf\ttotal_us_pf\tus_per_call\tbind_us_pf\tmemory_us_pf\ttable_us_pf\tuav_us_pf\n",
        );
        for (idx, e) in items.iter().take(40).enumerate() {
            let calls_pf = e.calls as f64 / sf;
            let total_us_pf = e.total_ns as f64 / (1000.0 * sf);
            let us_per_call = if e.calls > 0 { e.total_ns as f64 / (1000.0 * e.calls as f64) } else { 0.0 };
            let bind_us_pf = e.bind_ns as f64 / (1000.0 * sf);
            let mem_us_pf = e.memory_ns as f64 / (1000.0 * sf);
            let tbl_us_pf = e.table_ns as f64 / (1000.0 * sf);
            let uav_us_pf = e.uav_ns as f64 / (1000.0 * sf);
            let _ = writeln!(
                buf,
                "{}\t{}\t{}\t{:.2}\t{:.1}\t{:.2}\t{:.1}\t{:.1}\t{:.1}\t{:.1}",
                idx + 1,
                e.name,
                e.flags,
                calls_pf,
                total_us_pf,
                us_per_call,
                bind_us_pf,
                mem_us_pf,
                tbl_us_pf,
                uav_us_pf,
            );
            if idx < 10 {
                let _ = writeln!(
                    top_lines_for_summary,
                    "  #{:<2} {:>7.1} us/f ({:>5.1} calls/f, {:>5.1} us/call) bind={:>6.1} mem={:>5.1} tbl={:>5.1} uav={:>5.1} [{}] {}",
                    idx + 1,
                    total_us_pf,
                    calls_pf,
                    us_per_call,
                    bind_us_pf,
                    mem_us_pf,
                    tbl_us_pf,
                    uav_us_pf,
                    e.flags,
                    e.name,
                );
            }
        }
        write_all(&out_dir.join("dispatch_top.tsv"), &buf, false);
    }

    // 5. summary.txt (cumulative session averages)
    {
        let sg = &accum.bind[0];
        let sc = &accum.bind[1];
        let st = &accum.table;
        let ss = &accum.sync;
        let sth = &accum.thread;
        let sg_pso = if sg.calls > 0 { 100.0 * sg.same_pso_hits as f64 / sg.calls as f64 } else { 0.0 };
        let sc_pso = if sc.calls > 0 { 100.0 * sc.same_pso_hits as f64 / sc.calls as f64 } else { 0.0 };
        let tbl_all = st.fast_hit + st.slow_miss;
        let tbl_hit_pct = if tbl_all > 0 { 100.0 * st.fast_hit as f64 / tbl_all as f64 } else { 0.0 };
        let mib = 1024.0 * 1024.0;

        let mut buf = String::with_capacity(2048);
        let _ = writeln!(buf, "=== LARP_TRANS_XRAY SUMMARY (cumulative session averages) ===");
        let _ = writeln!(
            buf,
            "windows={} frames={:.0} draws/frame={:.1} max_active_translator_threads={}",
            accum.windows,
            sf,
            accum.draws / sf,
            accum.max_active_threads,
        );
        let _ = writeln!(buf, "\n[1] State::bind sub-phases (us/frame across translator threads)");
        let _ = writeln!(
            buf,
            "  GRAPHICS: calls/f={:.1} total={:.1} us | replay_pso={:.1} tables={:.1} mem_ready={:.1} user={:.1} cbv_srv={:.1} uav={:.1} | same_pso={:.1}%",
            sg.calls as f64 / sf,
            sg.total_ns as f64 / (1000.0 * sf),
            sg.replay_pso_ns as f64 / (1000.0 * sf),
            sg.table_lists_ns as f64 / (1000.0 * sf),
            sg.memory_ready_ns as f64 / (1000.0 * sf),
            sg.user_data_ns as f64 / (1000.0 * sf),
            sg.root_cbv_srv_ns as f64 / (1000.0 * sf),
            sg.root_uav_ns as f64 / (1000.0 * sf),
            sg_pso,
        );
        let _ = writeln!(
            buf,
            "  COMPUTE:  calls/f={:.1} total={:.1} us | replay_pso={:.1} tables={:.1} mem_ready={:.1} user={:.1} cbv_srv={:.1} uav={:.1} | same_pso={:.1}%",
            sc.calls as f64 / sf,
            sc.total_ns as f64 / (1000.0 * sf),
            sc.replay_pso_ns as f64 / (1000.0 * sf),
            sc.table_lists_ns as f64 / (1000.0 * sf),
            sc.memory_ready_ns as f64 / (1000.0 * sf),
            sc.user_data_ns as f64 / (1000.0 * sf),
            sc.root_cbv_srv_ns as f64 / (1000.0 * sf),
            sc.root_uav_ns as f64 / (1000.0 * sf),
            sc_pso,
        );
        let _ = writeln!(buf, "\n[2] stage_lists descriptor-table cache");
        let _ = writeln!(
            buf,
            "  fast_hits={} ({:.1}%, {:.1} us/f) | slow_misses={} ({:.1} us/f)",
            st.fast_hit,
            tbl_hit_pct,
            st.fast_ns as f64 / (1000.0 * sf),
            st.slow_miss,
            st.slow_ns as f64 / (1000.0 * sf),
        );
        let _ = writeln!(
            buf,
            "  miss reasons: not_made={} list_part_live={} writes={} counts={} owed={} byte_views={} other={}",
            st.miss_not_made,
            st.miss_list_part_live,
            st.miss_writes,
            st.miss_counts,
            st.miss_owed,
            st.miss_byte_views,
            st.miss_other,
        );
        let _ = writeln!(buf, "\n[3] Xbox-vs-PC memory sync, copy-back, and barriers (per frame)");
        let _ = writeln!(
            buf,
            "  Shadow::refresh:    {:.1} calls/f, {:.1} us/f, {:.2} MiB/f",
            ss.refresh_calls as f64 / sf,
            ss.refresh_ns as f64 / (1000.0 * sf),
            ss.refresh_bytes as f64 / (mib * sf),
        );
        let _ = writeln!(
            buf,
            "  Shadow::gpu_writes: {:.1} calls/f, {:.1} us/f, {:.2} MiB/f (root_uav_writes={:.1}/f)",
            ss.gpu_writes_calls as f64 / sf,
            ss.gpu_writes_ns as f64 / (1000.0 * sf),
            ss.gpu_writes_bytes as f64 / (mib * sf),
            (sg.root_uav_writes + sc.root_uav_writes) as f64 / sf,
        );
        let _ = writeln!(
            buf,
            "  memory::ready:      {:.1} calls/f (writes={:.1}/f), {:.1} us/f",
            (sg.memory_ready_calls + sc.memory_ready_calls) as f64 / sf,
            (sg.memory_ready_writes + sc.memory_ready_writes) as f64 / sf,
            (sg.memory_ready_ns + sc.memory_ready_ns) as f64 / (1000.0 * sf),
        );
        let _ = writeln!(
            buf,
            "  BARRIER_GROUPS:     {:.1} calls/f, {:.1} us/f",
            ss.barrier_groups_calls as f64 / sf,
            ss.barrier_groups_ns as f64 / (1000.0 * sf),
        );
        let _ = writeln!(buf, "\n[4] Translator threads & list lifecycle (per frame)");
        let _ = writeln!(
            buf,
            "  chunks={:.1}/f | translate={:.1} us/f | lock_wait={:.1} us/f",
            sth.chunks as f64 / sf,
            sth.translate_ns as f64 / (1000.0 * sf),
            sth.lock_wait_ns as f64 / (1000.0 * sf),
        );
        let _ = writeln!(
            buf,
            "  RESET: {:.1} calls/f ({:.1} us/f) | CLOSE: {:.1} calls/f ({:.1} us/f) | EXECUTE_INDIRECT: {:.1} calls/f ({:.1} us/f)",
            sth.reset_calls as f64 / sf,
            sth.reset_ns as f64 / (1000.0 * sf),
            sth.close_calls as f64 / sf,
            sth.close_ns as f64 / (1000.0 * sf),
            sth.indirect_calls as f64 / sf,
            sth.indirect_ns as f64 / (1000.0 * sf),
        );
        let _ = writeln!(buf, "\n[5] Top 10 compute DISPATCH pipelines");
        buf.push_str(&top_lines_for_summary);

        write_all(&out_dir.join("summary.txt"), &buf, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_when_env_unset() {
        // Unless explicitly set in the test runner environment, ScopeGuard is a no-op.
        if std::env::var_os("LARP_TRANS_XRAY").is_none() {
            assert!(!on());
            assert!(ScopeGuard::new(ShadowOp::Refresh, 128).is_none());
        }
    }

    #[test]
    fn snap_accumulation_adds_all_fields() {
        let mut a = BindSnap::default();
        let b = BindSnap {
            calls: 10,
            total_ns: 5000,
            replay_pso_ns: 400,
            table_lists_ns: 1200,
            memory_ready_ns: 900,
            memory_ready_calls: 3,
            memory_ready_writes: 1,
            user_data_ns: 300,
            root_cbv_srv_ns: 800,
            root_uav_ns: 700,
            root_uav_writes: 2,
            same_pso_hits: 7,
        };
        a.add(&b);
        a.add(&b);
        assert_eq!(a.calls, 20);
        assert_eq!(a.total_ns, 10_000);
        assert_eq!(a.same_pso_hits, 14);
        assert_eq!(a.memory_ready_writes, 2);
        assert_eq!(a.root_uav_writes, 4);
    }
}
