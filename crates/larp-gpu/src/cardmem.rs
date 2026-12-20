//! The card's memory as one budget for the whole layer: what the system
//! allows, what the layer aims to stay under, and what each pool may be
//! asked to give up for it.
//!
//! The system accounts a budget of the card's own memory to the process and
//! does not refuse what goes past it: it moves the excess to the PC's
//! memory, the card then reads it from there, and frames take seconds until
//! the device is removed (two release runs on a card with a budget of
//! 7.1 GB, as a Series S: 11.8 and 13.6 GB in use at the removal). Nothing
//! of the title's sizes itself by the host's card (its budgets are constants
//! by console), so the bound is the layer's to keep. `crate::hostmem` is
//! the account of what each pool holds; this module is what is done with it.
//!
//! **The figures.** The system's budget and use ([`figures`]) are asked once
//! a frame and held: every reader in a frame goes by the same figures, and
//! a copy made on a title thread costs no call into the system. The launch
//! may name a lower budget (`larp run --card-budget`, [`ask`]): for a
//! card other programs share, and for a run on a large card that is to
//! behave as a small one.
//!
//! **The target** is the budget less a margin ([`Figures::target`]): the
//! system's budget moves by hundreds of MB while a title runs, and what no
//! pool names (the runtime's and the driver's own) grows with it. The layer
//! aims to keep the use at or under the target.
//!
//! **The classes.** A pool is of one class ([`Class`]), which says what is
//! done with it when the use nears the target, in this order:
//! - a cache is dropped (the kept mip textures, `crate::mips` `Store::trim`;
//!   free space of the layer's heaps);
//! - what can be placed in the PC's memory instead is placed there
//!   ([`may_place`], asked when a copy is made);
//! - the title's own demand is left to the title, which bounds it by its
//!   stream budget: that budget stepped down while the world ran had the
//!   title retry refused loads tens of thousands of times a frame and shed
//!   slowly, so nothing here moves it; the player can ask for coarser
//!   streamed textures (the texture detail, [`ask_texture_drop`]), and the
//!   thins far textures first while the pool refuses, the card is past its
//!   target, or the card is past its budget (the last pressing to the top:
//!   its own memory is oversubscribed there), which the title then
//!   streams by its own level choice;
//! - the rest is required and is never refused.
//!
//! What was given up is counted in every build and said with the account's
//! line ([`line`]).

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

use crate::hostmem::Pool;

pub(crate) mod placeline;

/// What may be done with a pool's memory when the use nears the target
/// (module comment), in the order it is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Class {
    /// Held to save work, made again from what the title or the layer still
    /// has: dropped first.
    Cache = 0,
    /// On the card for speed, with a variant in the PC's memory.
    Placeable,
    /// What the title streams, bounded by its own stream budget.
    TitleDemand,
    /// What the title's frame cannot do without.
    Required,
}

/// Every class, in [`Class`]'s order, with its name in the line.
pub(crate) const CLASSES: [(Class, &str); 4] = [
    (Class::Cache, "cache"),
    (Class::Placeable, "placeable"),
    (Class::TitleDemand, "the title's streaming"),
    (Class::Required, "required"),
];

/// The class of `pool`'s memory on the card. The streamed textures are two
/// classes in one pool: the kept ones are a cache, counted apart by the
/// caller (`crate::mips::kept_bytes`).
pub(crate) fn class(pool: Pool) -> Class {
    match pool {
        Pool::Streamed | Pool::Geometry => Class::TitleDemand,
        Pool::Copies | Pool::Bind => Class::Placeable,
        Pool::Textures
        | Pool::FedHeap
        | Pool::RayTracing
        | Pool::FrameGen
        | Pool::Sharpen
        | Pool::RayReconstruction
        | Pool::Upload
        | Pool::ReadBack
        | Pool::Diagnostics
        | Pool::AliasPool => Class::Required,
    }
}

/// The budget the launch asked for, in bytes; 0: the system's.
static ASKED: AtomicU64 = AtomicU64::new(0);

/// The launch names a budget of the card's memory (`larp run
/// --card-budget`), in bytes: it takes the place of the system's where it
/// is lower. Call before the title runs.
pub fn ask(budget: Option<u64>) {
    ASKED.store(budget.unwrap_or(0), Relaxed);
    if let Some(b) = budget {
        tracing::info!("card memory: budget {} MB (--card-budget); the lower of it and the system's holds", b >> 20);
    }
}

/// The card's memory as the layer goes by it, in bytes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Figures {
    /// The budget: the system's, or the launch's where that is lower.
    pub(crate) budget: u64,
    /// The system's own budget.
    pub(crate) system: u64,
    /// The card's own memory in use, by the system's count.
    pub(crate) used: u64,
}

impl Figures {
    /// What the layer aims to stay under: the budget less a thirty-second
    /// of it, at least [`MARGIN_LEAST`].
    /// (LarpCity PR #5691.)
    pub(crate) fn target(&self) -> u64 {
        self.budget.saturating_sub((self.budget / 32).max(MARGIN_LEAST))
    }

    /// The free space the streamed textures' heaps are held at while the
    /// use is near the target (`crate::mips` `Store::trim`): what the
    /// textures of the next frames take with no heap made. A sixteenth of
    /// the budget, between [`RESERVE_LEAST`] and [`RESERVE_MOST`].
    pub(crate) fn reserve(&self) -> u64 {
        (self.budget / 16).clamp(RESERVE_LEAST, RESERVE_MOST)
    }
}

/// One DXGI sample: keep the local budget separate from the shared segment,
/// which can include ordinary uploads as well as evictions (ported from larpcity/larp #6911).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Snapshot {
    pub(crate) local: Figures,
    pub(crate) non_local_budget: u64,
    pub(crate) non_local_used: u64,
    non_local_tight: bool,
}

/// Treat the last 5% of the shared budget on discrete GPUs as headroom for required uploads.
const NON_LOCAL_MARGIN_DIVISOR: u64 = 20;

impl Snapshot {
    fn from_video_memory(
        [system, used, non_local_budget, non_local_used]: [u64; 4],
        asked: u64,
        uma: Option<bool>,
    ) -> Self {
        Self {
            local: Figures {
                budget: if asked == 0 { system } else { system.min(asked) },
                system,
                used,
            },
            non_local_budget,
            non_local_used,
            // UMA may report the same RAM in both segments. Only a known
            // discrete adapter supplies a separate shared-memory pressure signal.
            non_local_tight: uma == Some(false)
                && non_local_budget != 0
                && non_local_used >= non_local_budget - non_local_budget / NON_LOCAL_MARGIN_DIVISOR,
        }
    }

    fn spill_cap(self, used: u64) -> Option<u64> {
        let threshold = self.local.budget - self.local.budget / 4;
        (self.non_local_tight && self.local.budget != 0 && used >= threshold).then_some(threshold)
    }

    fn spill_pressure(self) -> bool {
        self.spill_cap(self.local.used).is_some()
    }

    pub(crate) fn under_pressure(self) -> bool {
        self.local.used > self.local.target() || self.spill_pressure()
    }

    fn placement_cap(self, used_before_request: u64, upscaler: bool) -> u64 {
        let cap = placement_cap(self.local.budget, upscaler);
        self.spill_cap(used_before_request).map_or(cap, |spill| cap.min(spill))
    }
}

/// The least margin between the budget and the target. (A sixteenth of the
/// budget, at least 256 MB, held a 6 GB card at 4.7-4.8 GB of a budget of
/// 5226 MB that never moved, with streamed textures thinned for want of
/// room.)
/// (LarpCity PR #5691.)
const MARGIN_LEAST: u64 = 160 << 20;
/// The bounds of [`Figures::reserve`].
const RESERVE_LEAST: u64 = 256 << 20;
const RESERVE_MOST: u64 = 1 << 30;

/// How long figures are held when no frame begins (a load).
const HELD: Duration = Duration::from_millis(50);

/// The last look at the system: the frame and the time of it, what it
/// gave, and the bytes of the streamed textures' heaps then.
struct Look {
    frame: u64,
    at: Option<Instant>,
    figures: Option<Snapshot>,
    heaps: u64,
    placed: u64,
}

static LOOK: Mutex<Look> = Mutex::new(Look { frame: 0, at: None, figures: None, heaps: 0, placed: 0 });

/// The figures of this frame and the streamed textures' heaps' bytes at the
/// look that gave them; the system is asked at the first call of a frame
/// (and after [`HELD`] where none begins). `None`: the system reports none.
fn look_snapshot() -> (Option<Snapshot>, u64) {
    let mut l = LOOK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    refresh_look(&mut l);
    (l.figures, l.heaps)
}

fn look() -> (Option<Figures>, u64) {
    let (snap, heaps) = look_snapshot();
    (snap.map(|s| s.local), heaps)
}

fn refresh_look(l: &mut Look) {
    let frame = crate::frame::current();
    if l.at.is_some_and(|at| l.frame == frame && at.elapsed() < HELD) {
        return;
    }
    let asked = ASKED.load(Relaxed);
    l.figures = crate::host::host().map(|h| (h, h.video_memory())).and_then(|(h, v)| {
        v.map(|nums| Snapshot::from_video_memory(nums, asked, h.uma_classification()))
    });
    l.heaps = crate::texheap::bytes().map_or(0, |[heaps, _]| heaps);
    l.placed = 0;
    (l.frame, l.at) = (frame, Some(Instant::now()));
    add(LOOKS, 1);
    if l.figures.is_some_and(|s| s.local.used > s.local.target()) {
        add(LOOKS_OVER, 1);
    }
}

/// The card's memory as the layer goes by it this frame; `None`: the
/// system reports no figures.
pub(crate) fn figures() -> Option<Figures> {
    look().0
}

/// The texture detail the player asked for (`larp_game` `settings.rs`
/// `Target::TextureDetail`): how many levels below the title's choice every
/// streamed texture is asked for, 0 to 2. The title's own band choice is
/// replaced whole by one that takes this many bands off its answer
/// (`apps/larp` `hooks.rs` `stream_band`); the title then drops the
/// levels through its own jobs and sets its own views. Textures loaded
/// whole with their resource have no bands and keep every level.
static TEXTURE_DROP: AtomicU64 = AtomicU64::new(0);

/// Whether the title's band choice is the layer's (`stream_band` placed).
static TEXTURE_DROP_PLACED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The player's texture detail: `levels` below the title's choice.
pub fn ask_texture_drop(levels: u32) {
    let levels = levels.min(MOST_TEXTURE_DROP);
    if TEXTURE_DROP.swap(u64::from(levels), Relaxed) != u64::from(levels) {
        tracing::info!("card memory: streamed textures {levels} levels below the title's choice");
    }
}

/// The most levels [`ask_texture_drop`] takes: the bands are four, and the
/// coarsest stays.
const MOST_TEXTURE_DROP: u32 = 2;

/// The levels below the title's choice; read at every band the title
/// chooses.
pub fn texture_drop() -> u32 {
    TEXTURE_DROP.load(Relaxed) as u32
}

/// The levels below the title's choice for a texture the title put in
/// `band` (0 the coarsest, 3 the finest and nearest): the player's texture
/// detail, or the streaming pressure's where that asks for more
/// ([`Pressure`]). Called at every band the title chooses; the pressure is
/// stepped by the frame ([`pressure_tick`]), not here: the title chooses
/// bands only when it looks at a texture again, which may be seldom.
/// (LarpCity PR #5691.)
pub fn band_drop(band: u32) -> u32 {
    BAND_CALLS.fetch_add(1, Relaxed);
    texture_drop().max(adaptive_drop(PRESSURE_LEVEL.load(Relaxed) as u32, band))
}

/// Bands chosen since the start, for the pressure's periodic line.
static BAND_CALLS: AtomicU64 = AtomicU64::new(0);

/// The levels the streaming pressure `level` takes off a texture in `band`:
/// the farthest bands first, the nearest last, so what is in front of the
/// camera keeps its detail longest.
///
/// | level | bands 0-1 (far) | band 2 | band 3 (near) |
/// |-------|-----------------|--------|---------------|
/// | 0     | 0               | 0      | 0             |
/// | 1     | 1               | 0      | 0             |
/// | 2     | 1               | 1      | 0             |
/// | 3     | 2               | 1      | 1             |
/// | 4     | 2               | 2      | 2             |
/// | 5     | 3               | 3      | 3             |
///
/// With the card past its budget ([`CARD_OVER_BUDGET`]), level 4 takes one
/// level more from the far bands: what is near the camera keeps its detail,
/// and the driver is not left to evict or spill for the card's own memory.
/// Level 5 — the deep stage, reached only after the card has stayed past
/// its budget at the top ([`SUSTAINED_FRAMES`]) — takes a level from every
/// band: the thinning below it has not given the budget's room back, and
/// the pressure leaves it as soon as that room is. (LarpCity PR #5691.)
pub(crate) fn adaptive_drop(level: u32, band: u32) -> u32 {
    let far = band <= 1;
    match level {
        0 => 0,
        1 => u32::from(far),
        2 => u32::from(band <= 2),
        3 => 1 + u32::from(far),
        4 => MOST_TEXTURE_DROP + u32::from(far && CARD_OVER_BUDGET.load(Relaxed)),
        _ => MOST_TEXTURE_DROP + 1,
    }
}

/// Whether the card's use is past its budget: the pressure's regime where
/// level 4 thins the far bands one level deeper ([`adaptive_drop`]) and
/// level 5, the deep stage, thins every band ([`Pressure`]); set and
/// cleared by the frame (`pressure_tick`).
static CARD_OVER_BUDGET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The streaming pressure: how far the streamed textures are thinned below
/// the title's choice, by distance ([`adaptive_drop`]), so the title's
/// streamed pool and the card hold what is near and needed now.
///
/// The title's streaming is sized for a console's memory. On a small card
/// its pool fills, and the title then retries the loads refused at the
/// pool's budget without end: tens of millions of refusals a minute, each
/// under its pager's lock, the CPU spent on them and the refused models
/// (roads, faces) and their lighting left out (#3080). Thinning far textures
/// gives that room back to what is near, which the title then streams by its
/// own jobs; its own priorities and prefetch by motion stay its own.
///
/// Stepped once a frame: up one level after [`RAISE_FRAMES`] frames in a row
/// with refusals at the pool's budget, the card's use past its target, or the
/// card's use past its budget (which presses to the top: its own memory is
/// oversubscribed there);
/// down one after a calm of [`LOWER_FRAMES`] frames (no refusals, the pool
/// under nine tenths of its budget, the card under its target), the calm
/// asked for doubling each time a lowering is undone soon after
/// ([`BOUNCE_FRAMES`]), up to [`MOST_BOUNCES`] doublings. At the top past
/// the budget for [`SUSTAINED_FRAMES`] frames in a row, it asks for the
/// deep stage ([`DEEPEST`]), where every band gives up a level
/// ([`adaptive_drop`]); it leaves it lowering as ever. A card with room
/// stays at level 0: nothing changes there.
/// (LarpCity PR #5691.)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pressure {
    pub(crate) level: u32,
    /// Frames in a row under pressure, and calm.
    hot: u32,
    calm: u32,
    /// Frames at the top in a row past the budget ([`SUSTAINED_FRAMES`]).
    soaked: u32,
    /// Lowerings undone soon after, which lengthen the calm asked for.
    bounces: u32,
    /// Frames since the last lowering (saturating).
    since_lower: u32,
}

/// One frame's figures for [`Pressure::step`].
/// (LarpCity PR #5691.)
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sample {
    /// Hand-outs refused at the pool's budget or for room since the last step.
    pub(crate) refused: u64,
    /// The pool's use in thousandths of its budget.
    pub(crate) pool_milli: u64,
    /// The card's use is past the layer's target.
    pub(crate) card_over: bool,
    /// The card's use is past the layer's budget, not only its target:
    /// the card's own memory is oversubscribed.
    pub(crate) card_over_budget: bool,
}

pub(crate) const MOST_PRESSURE: u32 = 4;
/// One past [`MOST_PRESSURE`]: the deep stage, where even the nearest band
/// gives up a level ([`adaptive_drop`]). The pressure asks for it only
/// after the card has stayed past its budget at the top
/// ([`SUSTAINED_FRAMES`]), and leaves it lowering as ever.
pub(crate) const DEEPEST: u32 = MOST_PRESSURE + 1;
/// The frames at the top past the budget the deep stage asks for: about a
/// quarter of a minute at 30, long enough that a scene's passing spike does
/// not take it.
const SUSTAINED_FRAMES: u32 = 450;
/// The most the card past its target raises the pressure to (far and middle
/// bands thinned, the nearest whole).
const CARD_OVER_MOST: u32 = 2;
const RAISE_FRAMES: u32 = 8;
const LOWER_FRAMES: u32 = 450;
const BOUNCE_FRAMES: u32 = 300;
const MOST_BOUNCES: u32 = 3;

impl Default for Pressure {
    fn default() -> Self {
        Self::NEW
    }
}

impl Pressure {
    /// At level 0, with no lowering behind it.
    const NEW: Pressure = Pressure { level: 0, hot: 0, calm: 0, soaked: 0, bounces: 0, since_lower: u32::MAX };

    /// Steps by one frame's figures; the new level if it changed.
    pub(crate) fn step(&mut self, s: Sample) -> Option<u32> {
        self.since_lower = self.since_lower.saturating_add(1);
        // At the top, the card's staying past its budget asks for the deep
        // stage: the thinning so far has not given the budget's room back,
        // and residency has the say there. A spike does not: it is counted
        // at the top only, and any frame back inside the budget undoes it.
        if s.card_over_budget && self.level >= MOST_PRESSURE {
            self.soaked = self.soaked.saturating_add(1);
        } else {
            self.soaked = 0;
        }
        if self.level == MOST_PRESSURE && self.soaked >= SUSTAINED_FRAMES {
            self.level = DEEPEST;
            return Some(self.level);
        }
        // The card past its target raises only to CARD_OVER_MOST and holds
        // there: much of its use is no streamed texture's (the runtime's,
        // the title's targets and geometry), and thinning the near ones for
        // it would leave them blurred for good. Refusals raise to the top.
        // The card past its budget, its own memory oversubscribed, presses
        // to the top as refusals do: residency itself is at stake there,
        // and the driver evicts or spills what the card cannot hold.
        let most = if s.card_over_budget { MOST_PRESSURE } else { CARD_OVER_MOST };
        let card_pressed = s.card_over && self.level < most;
        let pressed = s.refused > 0 || card_pressed;
        if pressed {
            self.calm = 0;
            self.hot += 1;
            if self.hot >= RAISE_FRAMES && self.level < MOST_PRESSURE {
                self.hot = 0;
                if self.since_lower <= BOUNCE_FRAMES {
                    self.bounces = (self.bounces + 1).min(MOST_BOUNCES);
                }
                self.level += 1;
                return Some(self.level);
            }
            return None;
        }
        self.hot = 0;
        if s.pool_milli >= 900 || s.card_over_budget || (s.card_over && self.level <= most) {
            // Full but taking what it asks for, or still past the budget:
            // hold.
            self.calm = 0;
            return None;
        }
        self.calm += 1;
        if self.level > 0 && self.calm >= LOWER_FRAMES << self.bounces {
            self.calm = 0;
            self.level -= 1;
            self.since_lower = 0;
            if self.level == 0 {
                self.bounces = self.bounces.saturating_sub(1);
            }
            return Some(self.level);
        }
        None
    }
}

/// [`Pressure::level`], read at every band.
static PRESSURE_LEVEL: AtomicU64 = AtomicU64::new(0);
/// The frame the pressure was last stepped in.
static PRESSURE_FRAME: AtomicU64 = AtomicU64::new(u64::MAX);
/// The pressure and the refusal count at its last step.
static PRESSURE: Mutex<(Pressure, u64)> = Mutex::new((Pressure::NEW, 0));

/// Steps the pressure once for the title's frame `frame`; called as the
/// frame begins (`crate::frame`). A second call for the same frame does
/// nothing.
/// (LarpCity PR #5691: compaction cadence hook.)
pub(crate) fn pressure_tick(frame: u64) {
    let last = PRESSURE_FRAME.load(Relaxed);
    if last == frame || PRESSURE_FRAME.compare_exchange(last, frame, Relaxed, Relaxed).is_err() {
        return;
    }
    let Some((refused_total, used, budget)) = crate::pager::pressure_sample() else { return };
    let Ok(mut g) = PRESSURE.try_lock() else { return };
    let (p, seen) = &mut *g;
    let refused = refused_total.saturating_sub(*seen);
    *seen = refused_total;
    let (card_over, card_over_budget) =
        look_snapshot().0.map_or((false, false), |s| (s.under_pressure(), s.local.used > s.local.budget));
    CARD_OVER_BUDGET.store(card_over_budget, Relaxed);
    let pool_milli = if budget == 0 { 0 } else { (u128::from(used) * 1000 / u128::from(budget)) as u64 };
    if frame % SUMMARY_FRAMES == 0 {
        summary(p.level, used, budget, refused);
    }
    if let Some(level) = p.step(Sample { refused, pool_milli, card_over, card_over_budget }) {
        PRESSURE_LEVEL.store(u64::from(level), Relaxed);
        if level == DEEPEST {
            tracing::info!(
                level,
                pool_mb = used >> 20,
                budget_mb = budget >> 20,
                refused,
                card_over,
                card_over_budget,
                "streaming pressure: the card has stayed past its budget, so every band is thinned to level \
                 {DEEPEST} of {DEEPEST}; the pressure leaves it as the budget's room is back"
            );
        } else {
            tracing::info!(
                level,
                pool_mb = used >> 20,
                budget_mb = budget >> 20,
                refused,
                card_over,
                card_over_budget,
                "streaming pressure: far streamed textures thinned to level {level} of {DEEPEST} (0: as the title \
                 chooses); the nearest keep their detail longest"
            );
        }
    }
    drop(g);
    // The pool's budget follows a new scene's demand while the card has room
    // (`crate::pager` "The elastic budget"), outside the pressure's lock.
    if let Some(f) = figures() {
        crate::pager::elastic_tick(f.used, texture_heap_room(), f.target());
    }
}

/// Free space in the texture heaps the pool's next textures are placed in,
/// less one heap (the allocator keeps one empty): room under the card's
/// target for the elastic budget (`crate::pager`).
/// (LarpCity PR #5691.)
fn texture_heap_room() -> u64 {
    crate::texheap::bytes().map_or(0, |[heaps, taken]| {
        heaps.saturating_sub(taken).saturating_sub(crate::texheap::block())
    })
}

/// Frames between two [`summary`] lines (about half a minute at 30).
const SUMMARY_FRAMES: u64 = 900;

/// The card's memory in one line, in every build: the use against the
/// budget and target, the streamed textures' heaps and what they hold, the
/// compaction (`crate::mips` `compact`), the pool and the pressure. The
/// figures a run on a small card is judged by.
/// (LarpCity PR #5691.)
fn summary(level: u32, pool: u64, pool_budget: u64, refused: u64) {
    let mb = |b: u64| b >> 20;
    let Some(f) = figures() else { return };
    let (heaps, taken) = crate::texheap::blocks()
        .zip(crate::texheap::bytes())
        .map_or((0, 0), |([_, pooled, all], [_, taken])| (pooled, taken.saturating_sub(all.saturating_sub(pooled))));
    let [moved, moved_bytes, dropped, no_room] = crate::mips::compacted();
    let a = crate::hostmem::now();
    let pools = a
        .largest(crate::hostmem::Place::Card)
        .iter()
        .map(|(pool, bytes)| format!("{pool:?} {}", mb(*bytes)))
        .collect::<Vec<_>>()
        .join(", ");
    let free = mb(a.free[crate::hostmem::Place::Card as usize]);
    tracing::info!(
        pools = %pools,
        free_in_layer_heaps_mb = free,
        card_mb = mb(f.used),
        budget_mb = mb(f.budget),
        target_mb = mb(f.target()),
        heaps_mb = mb(heaps),
        taken_mb = mb(taken),
        kept_mb = mb(crate::mips::kept_bytes()),
        moved,
        moved_mb = mb(moved_bytes),
        dropped,
        no_room,
        pool_mb = mb(pool),
        pool_budget_mb = mb(pool_budget),
        refused,
        level,
        copies_uploaded_mb = mb(crate::shadow::uploaded_copies()[1]),
        copies_owned_mb = mb(crate::shadow::owned_copies()[1]),
        copies_taken_mb = mb(crate::shadow::taken_copies()[1]),
        copies_pc_mb = mb(a.pools[crate::hostmem::Pool::Copies as usize][crate::hostmem::Place::Pc as usize]),
        bind_pc_mb = mb(a.pools[crate::hostmem::Pool::Bind as usize][crate::hostmem::Place::Pc as usize]),
        tight_saved_mb = crate::heaps::tight_saved_mb(),
        // (Each host pipeline's code lies in the card's memory in no pool:
        // what the driver holds grows with them.)
        pipelines = { let [made, loaded, ..] = crate::pipeline::host_counts(); made + loaded },
        "card memory summary"
    );
    flush_pgo_profile();
}

#[allow(unexpected_cfgs)]
fn flush_pgo_profile() {
    #[cfg(apex_pgo_generate)]
    {
        unsafe extern "C" {
            fn __llvm_profile_write_file() -> i32;
        }
        // SAFETY: linked by rustc's `-C profile-generate` profiler runtime;
        // periodically flushes PGO counters so even launcher Stop (`TerminateProcess`)
        // leaves a complete `.profraw` on disk.
        let rc = unsafe { __llvm_profile_write_file() };
        tracing::info!(rc, "pgo: periodic LLVM profile flush");
    }
}

/// The streaming pressure's level now, for the menu and the panel.
/// (LarpCity PR #5691.)
pub fn pressure_level() -> u32 {
    PRESSURE_LEVEL.load(Relaxed) as u32
}

/// The title's band choice is the layer's: [`ask_texture_drop`] reaches it.
pub fn texture_drop_placed() {
    TEXTURE_DROP_PLACED.store(true, Relaxed);
}

/// The texture detail's line for the menu: empty when it takes effect.
pub fn texture_drop_status() -> String {
    if TEXTURE_DROP_PLACED.load(Relaxed) {
        String::new()
    } else {
        "sem efeito: a escolha de faixa do jogo nao e a da camada neste build".to_owned()
    }
}

/// Whether the streamed textures' heaps may grow by `bytes`: the use, with
/// what those heaps grew by since the frame's look, stays at or under the
/// target. With no figures, they may.
pub(crate) fn may_grow(bytes: u64) -> bool {
    let (Some(f), at_look) = look() else { return true };
    let grown = crate::texheap::bytes().map_or(0, |[heaps, _]| heaps.saturating_sub(at_look));
    f.used + grown + bytes <= f.target()
}

fn parse_bool_env(raw: Option<&str>) -> bool {
    let Some(v) = raw else {
        return false;
    };
    let v = v.trim();
    v == "1" || v.eq_ignore_ascii_case("on") || v.eq_ignore_ascii_case("true")
}

/// When `LARP_PLACEABLE_ON_PC=1`, keep `Class::Placeable` title-memory
/// copies in PC system memory so 4 GB cards preserve card VRAM for
/// textures, geometry, and hardware RT structures. On a card whose budget
/// is 4.5 GB or less this is so without the env (the layer asks the
/// system's budget at the first call, `ask` names a lower one): their
/// reads' cost over the bus is worth the VRAM there, where the copies on
/// the card had the use a gigabyte past the target and the streamed
/// textures thinned for want of room. The env's `0`/`off` keeps them on
/// the card there.
pub(crate) fn placeable_on_pc() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let asked = std::env::var("LARP_PLACEABLE_ON_PC").ok();
        let on = if asked.is_some() {
            parse_bool_env(asked.as_deref())
        } else {
            crate::host::host()
                .and_then(|h| h.video_memory())
                .is_some_and(|[budget, ..]| budget != 0 && budget <= SMALL_CARD_BUDGET)
        };
        if on {
            tracing::info!(
                "card memory: keeping placeable copies and bind scratch in PC memory to reserve VRAM for textures, geometry and RT{}",
                asked.map(|_| " (LARP_PLACEABLE_ON_PC)").unwrap_or_else(|| " (the card's budget is 4.5 GB or less)")
            );
        }
        on
    })
}

/// The budget at or under which [`placeable_on_pc`] holds without the env:
/// a 4 GB card's, and half a 6 GB card's.
const SMALL_CARD_BUDGET: u64 = (4 << 30) + (512 << 20);

/// Whether a copy of title memory of `bytes` may be made in the card's
/// memory instead of the PC's (`crate::shadow`): with it the use stays
/// under four fifths of the budget ([`placement_cap`]). Copies are made as
/// the world loads, before its textures and targets are on the card: the
/// fifth is theirs.
/// With no figures, it may. What was allowed since the frame's look is
/// counted with the use: a load makes many copies between two looks.
pub(crate) fn may_place(bytes: u64) -> bool {
    if placeable_on_pc() {
        return false;
    }
    let mut look = LOOK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    refresh_look(&mut look);
    let Some(s) = look.figures else { return true };
    if bytes > placement_room_since(s, look.placed, upscaler_on()) {
        return false;
    }
    look.placed += bytes;
    true
}

fn placement_room_since(s: Snapshot, placed: u64, upscaler: bool) -> u64 {
    let used_before = s.local.used.saturating_add(placed);
    s.placement_cap(used_before, upscaler).saturating_sub(used_before)
}

/// What the copies leave on a card under [`SHARE_UNDER`] for Ray
/// Reconstruction or frame generation, past the fifth: their own targets
/// and input copies, and what NGX and Streamline make for themselves, which
/// no pool names. An estimate, not a measurement: at a 1440p render the
/// guides are about 100 MB and frame generation's input copies 30 to 45 MB
/// a frame held, and the runtimes' own share is not reported.
const UPSCALER_ROOM: u64 = 512 << 20;

/// Threshold below which a 4 GB card caps early `Class::Placeable` GPU
/// copies at 50% of its DXGI budget so active textures and geometry keep
/// fast VRAM.
const FOUR_GB_UNDER: u64 = 45 * (1 << 30) / 10;

/// The use the copies placed on the card may bring the card's to: four
/// fifths of the budget (or half on 4 GB cards under [`FOUR_GB_UNDER`]), less
/// [`UPSCALER_ROOM`] on a card under [`SHARE_UNDER`] with Ray Reconstruction
/// or frame generation on. A copy past it is placed in the PC's memory,
/// which costs reads over the bus; past the budget the system pages and the
/// device is removed.
fn placement_cap(budget: u64, upscaler: bool) -> u64 {
    let cap = if budget < FOUR_GB_UNDER {
        budget / 2
    } else {
        budget / 10 * 8
    };
    if upscaler && budget < SHARE_UNDER { cap.saturating_sub(UPSCALER_ROOM) } else { cap }
}

/// Whether Ray Reconstruction or frame generation is on, so takes card
/// memory of its own ([`placement_cap`]).
fn upscaler_on() -> bool {
    crate::rr::ready() || crate::dlssfg::generated_each() > 0
}

fn placement_room() -> u64 {
    if placeable_on_pc() {
        return 0;
    }
    let mut look = LOOK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    refresh_look(&mut look);
    look.figures.map_or(0, |s| placement_room_since(s, look.placed, upscaler_on()))
}

/// Whether the host copies of the title's alias pool share memory as the
/// title's resources share pages (`crate::poolheap`): on a card whose
/// budget is under [`SHARE_UNDER`]. Sharing saves memory and nothing else,
/// so a card with room keeps a host copy of its own for each resource.
/// `LARP_ALIAS_SHARE=1` or `0` says it for the run, whatever the card.
pub(crate) fn share_pool() -> bool {
    static ASKED: std::sync::LazyLock<Option<bool>> =
        std::sync::LazyLock::new(|| match std::env::var("LARP_ALIAS_SHARE").as_deref() {
            Ok("1") => Some(true),
            Ok("0") => Some(false),
            _ => None,
        });
    // By the first figures there are, and then for the run: the budget
    // moves while the title runs, and a pool laid out is not taken apart.
    static BY_BUDGET: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    ASKED.unwrap_or_else(|| match BY_BUDGET.get() {
        Some(&share) => share,
        None => figures().is_some_and(|f| *BY_BUDGET.get_or_init(|| f.budget < SHARE_UNDER)),
    })
}

/// Whether the card's budget is under [`SHARE_UNDER`] (e.g. 8 GB GPUs),
/// independent of `LARP_ALIAS_SHARE`: used to pick smaller streamed-texture
/// pool blocks to curb heap slack and WDDM paging near the VRAM budget.
pub(crate) fn tight_budget() -> bool {
    static TIGHT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    match TIGHT.get() {
        Some(&tight) => tight,
        None => figures().is_some_and(|f| *TIGHT.get_or_init(|| f.budget < SHARE_UNDER)),
    }
}

/// The budget under which the alias pool's host copies share memory
/// ([`share_pool`]): as a Series S, with a host copy each, the layer held
/// 9.4 to 9.7 GB on the card. (The system's budget is under the card's
/// size: a card of 10 GB has about 9.)
const SHARE_UNDER: u64 = 10 << 30;

// What was given up and what went past the target, since the last line.
const LOOKS: usize = 0;
const LOOKS_OVER: usize = 1;
/// Kept textures dropped for the target, and their bytes.
pub(crate) const KEPT_DROPPED: usize = 2;
pub(crate) const KEPT_DROPPED_BYTES: usize = 3;
/// Textures placed in a heap made past the target (no room in the heaps
/// there were), and textures larger than a heap, given one of their own.
pub(crate) const PAST_TARGET: usize = 4;
pub(crate) const OWN_HEAP: usize = 5;
/// Streamed textures placed; those of them placed on 4 KiB, and the bytes
/// that took less than the default alignment would have
/// (`crate::texheap`).
pub(crate) const PLACED: usize = 6;
pub(crate) const PLACED_SMALL: usize = 7;
pub(crate) const PLACED_SMALL_SAVED: usize = 8;
const COUNTS: usize = 9;

static COUNT: [AtomicU64; COUNTS] = [const { AtomicU64::new(0) }; COUNTS];

/// Counts `n` of `what` (one of the constants above).
pub(crate) fn add(what: usize, n: u64) {
    COUNT[what].fetch_add(n, Relaxed);
}

/// The budget's part of the account's line (`crate::hostmem` `line`), with
/// `kept` bytes of kept textures and the account `a`; the counts are since
/// the last call.
pub(crate) fn line(a: &crate::hostmem::Account, kept: u64) -> String {
    let c: [u64; COUNTS] = std::array::from_fn(|i| COUNT[i].swap(0, Relaxed));
    let mb = |b: u64| b >> 20;
    let Some(f) = figures() else {
        return "; the card's budget: the system reports no figures, so nothing is bounded".to_owned();
    };
    let mut by = [0u64; CLASSES.len()];
    for (pool, bytes) in a.largest(crate::hostmem::Place::Card) {
        by[class(pool) as usize] += bytes;
    }
    // The kept textures are the streamed pool's cache; the heaps' free
    // space is nobody's.
    let kept = kept.min(by[Class::TitleDemand as usize]);
    by[Class::TitleDemand as usize] -= kept;
    by[Class::Cache as usize] += kept + a.free[crate::hostmem::Place::Card as usize];
    let named: u64 = by.iter().sum();
    by[Class::Required as usize] += f.used.saturating_sub(named);
    let classes = CLASSES.iter().map(|&(class, name)| format!("{name} {}", mb(by[class as usize]))).collect::<Vec<_>>().join(", ");
    let heaps = crate::texheap::blocks().map_or(String::new(), |[blocks, pooled, all]| {
        let taken = crate::texheap::bytes().map_or(0, |[_, taken]| taken.saturating_sub(all.saturating_sub(pooled)));
        let [moved, moved_bytes, dropped, no_room] = crate::mips::compacted();
        format!(
            "; the streamed textures' heaps: {blocks} blocks ({} MB pooled, {} MB of them taken), {} MB in heaps of one \
             texture; compacted since the start: {moved} textures moved ({} MB), {dropped} kept ones dropped from \
             sparse heaps, {no_room} moves with no room",
            mb(pooled),
            mb(taken),
            mb(all.saturating_sub(pooled)),
            mb(moved_bytes)
        )
    });
    format!(
        "; the card's budget: target {} of a budget of {}{}, the use {} it by {}; by class: {classes} (what no pool names \
         is with the required){heaps}; since the last line: {} of {} looks over the target, {} kept textures dropped for \
         it ({} MB), {} textures placed in a heap made past it, {} given a heap of their own; of {} streamed textures \
         placed {} on 4 KiB, {} MB less than at 64 KiB",
        mb(f.target()),
        mb(f.budget),
        if f.budget < f.system { " (--card-budget)" } else { "" },
        if f.used > f.target() { "over" } else { "under" },
        mb(f.used.abs_diff(f.target())),
        c[LOOKS_OVER],
        c[LOOKS],
        c[KEPT_DROPPED],
        mb(c[KEPT_DROPPED_BYTES]),
        c[PAST_TARGET],
        c[OWN_HEAP],
        c[PLACED],
        c[PLACED_SMALL],
        mb(c[PLACED_SMALL_SAVED]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1 << 30;
    /// A Series S-like budget: what the system gives an 8 GB card.
    const EIGHT_GB_BUDGET: u64 = 71 * GIB / 10;

    #[test]
    fn an_eight_gb_card_keeps_room_for_the_upscaler_and_frame_generation() {
        let plain = placement_cap(EIGHT_GB_BUDGET, false);
        let upscaled = placement_cap(EIGHT_GB_BUDGET, true);
        assert_eq!(plain, EIGHT_GB_BUDGET / 10 * 8, "with neither on, as before");
        assert_eq!(plain - upscaled, UPSCALER_ROOM);
        let s = Snapshot::from_video_memory([EIGHT_GB_BUDGET, 4 * GIB, 0, 0], 0, Some(false));
        assert_eq!(placement_room_since(s, 0, true), upscaled - 4 * GIB);
        assert_eq!(placement_room_since(s, 0, false), plain - 4 * GIB);
        // A placement that fits under four fifths but eats the upscaler's room is refused.
        let s = Snapshot::from_video_memory([EIGHT_GB_BUDGET, upscaled, 0, 0], 0, Some(false));
        assert_eq!(placement_room_since(s, 0, true), 0);
        assert!(placement_room_since(s, 0, false) >= UPSCALER_ROOM);
    }

    #[test]
    fn discrete_shared_memory_pressure_triggers_at_75_percent_local_and_ignores_uma() {
        let budget = 4 * GIB;
        let shared_budget = 8 * GIB;
        let tight_shared = shared_budget - shared_budget / 20;
        let s_discrete_below = Snapshot::from_video_memory([budget, 3 * GIB - 1, shared_budget, tight_shared], 0, Some(false));
        assert!(!s_discrete_below.under_pressure());
        let s_discrete_at = Snapshot::from_video_memory([budget, 3 * GIB, shared_budget, tight_shared], 0, Some(false));
        assert!(s_discrete_at.under_pressure());
        let s_uma = Snapshot::from_video_memory([budget, 3 * GIB, shared_budget, tight_shared], 0, Some(true));
        assert!(!s_uma.under_pressure());
        let s_unknown = Snapshot::from_video_memory([budget, 3 * GIB, shared_budget, tight_shared], 0, None);
        assert!(!s_unknown.under_pressure());
    }

    #[test]
    fn cards_with_room_place_as_before_with_the_upscaler_on() {
        for budget in [SHARE_UNDER, 15 * GIB, 16 * GIB, 22 * GIB, 24 * GIB] {
            assert_eq!(placement_cap(budget, true), budget / 10 * 8, "budget {} MB", budget >> 20);
            assert_eq!(placement_cap(budget, false), budget / 10 * 8);
        }
    }

    #[test]
    fn a_four_gb_card_caps_placeable_copies_to_protect_vram() {
        let four_gb = 3367 << 20;
        let six_gb = 5226 << 20;
        assert_eq!(placement_cap(four_gb, false), four_gb / 2);
        assert_eq!(placement_cap(six_gb, false), six_gb / 10 * 8);
    }

    #[test]
    fn placeable_on_pc_env_parser_handles_on_and_off() {
        assert!(parse_bool_env(Some("1")));
        assert!(parse_bool_env(Some("true")));
        assert!(parse_bool_env(Some(" ON ")));
        assert!(!parse_bool_env(Some("0")));
        assert!(!parse_bool_env(Some("off")));
        assert!(!parse_bool_env(None));
    }

    #[test]
    fn the_target_is_unchanged_by_the_upscaler_room() {
        // (LarpCity PR #5691: the margin is a thirty-second now.)
        let f = Figures { budget: EIGHT_GB_BUDGET, system: EIGHT_GB_BUDGET, used: 0 };
        assert_eq!(f.target(), EIGHT_GB_BUDGET - EIGHT_GB_BUDGET / 32);
    }

    // LarpCity PR #5691: the streaming pressure.
    const PRESSED: Sample = Sample { refused: 1000, pool_milli: 1000, card_over: false, card_over_budget: false };
    const CALM: Sample = Sample { refused: 0, pool_milli: 700, card_over: false, card_over_budget: false };

    fn run(p: &mut Pressure, s: Sample, frames: u32) -> Vec<u32> {
        (0..frames).filter_map(|_| p.step(s)).collect()
    }

    #[test]
    fn far_bands_are_thinned_first_and_the_nearest_last() {
        CARD_OVER_BUDGET.store(false, Relaxed);
        for level in 0..=MOST_PRESSURE {
            for band in 0..3 {
                assert!(adaptive_drop(level, band) >= adaptive_drop(level, band + 1), "level {level} band {band}");
            }
            if level < MOST_PRESSURE {
                for band in 0..=3 {
                    assert!(adaptive_drop(level, band) <= adaptive_drop(level + 1, band));
                }
            }
        }
        assert_eq!((0..=3).map(|b| adaptive_drop(0, b)).collect::<Vec<_>>(), [0, 0, 0, 0]);
        assert_eq!((0..=3).map(|b| adaptive_drop(1, b)).collect::<Vec<_>>(), [1, 1, 0, 0]);
        assert_eq!((0..=3).map(|b| adaptive_drop(MOST_PRESSURE, b)).collect::<Vec<_>>(), [2, 2, 2, 2]);
    }

    #[test]
    fn a_card_with_room_is_never_thinned() {
        let mut p = Pressure::default();
        assert!(run(&mut p, CALM, 10_000).is_empty());
        assert!(run(&mut p, Sample { refused: 0, pool_milli: 950, card_over: false, card_over_budget: false }, 10_000).is_empty());
        assert_eq!(p.level, 0);
    }

    #[test]
    fn refusals_raise_fast_and_calm_lowers_slowly() {
        let mut p = Pressure::default();
        assert_eq!(run(&mut p, PRESSED, RAISE_FRAMES * MOST_PRESSURE), [1, 2, 3, 4]);
        // Held at the most.
        assert!(run(&mut p, PRESSED, 1000).is_empty());
        // A full pool that takes what it asks for holds the level.
        assert!(run(&mut p, Sample { refused: 0, pool_milli: 990, card_over: false, card_over_budget: false }, 10_000).is_empty());
        assert_eq!(run(&mut p, CALM, LOWER_FRAMES - 1), Vec::<u32>::new());
        assert_eq!(run(&mut p, CALM, 1), [3]);
        // The card past its target presses as refusals do.
        let mut q = Pressure::default();
        assert_eq!(run(&mut q, Sample { refused: 0, pool_milli: 500, card_over: true, card_over_budget: false }, RAISE_FRAMES), [1]);
    }

    #[test]
    fn a_card_past_its_budget_thins_every_band_in_time() {
        // The card past its budget alone presses to the top and holds there.
        const PAST_BUDGET: Sample = Sample { refused: 0, pool_milli: 500, card_over: true, card_over_budget: true };
        let mut p = Pressure::default();
        assert_eq!(run(&mut p, PAST_BUDGET, RAISE_FRAMES * MOST_PRESSURE), [1, 2, 3, 4]);
        // Held at the most until the card has stayed past the budget long
        // enough for the deep stage (`staying_past_the_budget_...`).
        assert!(run(&mut p, PAST_BUDGET, SUSTAINED_FRAMES - RAISE_FRAMES - 1).is_empty());
        // A card past its target but inside its budget still stops at the
        // card's most.
        const OVER: Sample = Sample { refused: 0, pool_milli: 500, card_over: true, card_over_budget: false };
        let mut q = Pressure::default();
        assert_eq!(run(&mut q, OVER, 100_000), (1..=CARD_OVER_MOST).collect::<Vec<_>>());
    }

    #[test]
    fn past_the_budget_the_top_level_thins_the_far_bands_deeper() {
        const PAST_BUDGET: Sample = Sample { refused: 0, pool_milli: 500, card_over: true, card_over_budget: true };
        let mut p = Pressure::default();
        assert_eq!(run(&mut p, PAST_BUDGET, RAISE_FRAMES * MOST_PRESSURE), [1, 2, 3, 4]);
        // At the top and past the budget, the far bands give up one level
        // more; the near ones keep theirs.
        CARD_OVER_BUDGET.store(true, Relaxed);
        assert_eq!((0..=3).map(|b| adaptive_drop(MOST_PRESSURE, b)).collect::<Vec<_>>(), [3, 3, 2, 2]);
        // The other levels are as they were.
        assert_eq!((0..=3).map(|b| adaptive_drop(3, b)).collect::<Vec<_>>(), [2, 2, 1, 1]);
        // Back inside the budget, the deep thinning goes away.
        CARD_OVER_BUDGET.store(false, Relaxed);
        assert_eq!((0..=3).map(|b| adaptive_drop(MOST_PRESSURE, b)).collect::<Vec<_>>(), [2, 2, 2, 2]);
    }

    #[test]
    fn staying_past_the_budget_the_near_bands_give_up_a_level_too() {
        const PAST_BUDGET: Sample = Sample { refused: 0, pool_milli: 500, card_over: true, card_over_budget: true };
        let mut p = Pressure::default();
        assert_eq!(run(&mut p, PAST_BUDGET, RAISE_FRAMES * MOST_PRESSURE), [1, 2, 3, 4]);
        // At the top, the budget alone holds the deep stage off for a
        // while.
        assert!(run(&mut p, PAST_BUDGET, SUSTAINED_FRAMES - 1).is_empty());
        // The card's staying past it asks for it: every band gives up a
        // level.
        assert_eq!(run(&mut p, PAST_BUDGET, 1), [DEEPEST]);
        assert_eq!((0..=3).map(|b| adaptive_drop(p.level, b)).collect::<Vec<_>>(), [3, 3, 3, 3]);
        // Held there while the budget is oversubscribed.
        assert!(run(&mut p, PAST_BUDGET, 10_000).is_empty());
        // The budget's room back, it lowers itself down through the top
        // and out.
        const CALM: Sample = Sample { refused: 0, pool_milli: 700, card_over: false, card_over_budget: false };
        let levels = run(&mut p, CALM, LOWER_FRAMES * DEEPEST + 10);
        assert_eq!(levels.first(), Some(&MOST_PRESSURE));
        assert_eq!(levels.last(), Some(&0));
    }

    #[test]
    fn a_small_cards_target_leaves_a_thirty_second_of_its_budget() {
        let f = |budget: u64| Figures { budget, system: budget, used: 0 };
        // A 6 GB laptop's budget: 5226 MB, the target 163 MB under it.
        assert_eq!(f(5226 << 20).target() >> 20, 5226 - 5226 / 32 - 1);
        // A small budget keeps the least margin.
        assert_eq!(f(4096 << 20).target(), (4096 - 160) << 20);
        // A large one a thirty-second.
        assert_eq!(f(16 << 30).target(), (16 << 30) - (512 << 20));
    }

    #[test]
    fn the_card_past_its_target_thins_far_bands_only_and_holds() {
        const OVER: Sample = Sample { refused: 0, pool_milli: 500, card_over: true, card_over_budget: false };
        let mut p = Pressure::default();
        // Raised to the card's most and held there, however long.
        assert_eq!(run(&mut p, OVER, 100_000), (1..=CARD_OVER_MOST).collect::<Vec<_>>());
        // Refusals raise past it; the card past its target alone then
        // lowers back to its most, not below.
        let hot = Sample { refused: 5, pool_milli: 1000, card_over: true, card_over_budget: false };
        assert_eq!(run(&mut p, hot, RAISE_FRAMES * 2), [3, 4]);
        let levels = run(&mut p, OVER, 1_000_000);
        assert_eq!(levels.last(), Some(&CARD_OVER_MOST));
        assert!(levels.iter().all(|&l| l >= CARD_OVER_MOST));
    }

    #[test]
    fn a_lowering_undone_soon_after_asks_for_a_longer_calm() {
        let mut p = Pressure::default();
        run(&mut p, PRESSED, RAISE_FRAMES * 2);
        assert_eq!(p.level, 2);
        assert_eq!(run(&mut p, CALM, LOWER_FRAMES), [1]);
        // Pressed again at once: a bounce.
        assert_eq!(run(&mut p, PRESSED, RAISE_FRAMES), [2]);
        assert_eq!(p.bounces, 1);
        assert!(run(&mut p, CALM, LOWER_FRAMES * 2 - 1).is_empty());
        assert_eq!(run(&mut p, CALM, 1), [1]);
        // Bounces are bounded.
        for _ in 0..10 {
            run(&mut p, PRESSED, RAISE_FRAMES);
            run(&mut p, CALM, LOWER_FRAMES << MOST_BOUNCES);
        }
        assert!(p.bounces <= MOST_BOUNCES);
    }
}
