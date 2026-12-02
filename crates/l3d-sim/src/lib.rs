//! Deterministic Lemmings 3D simulation: lemmings moving through a level's
//! collision geometry at a fixed tick rate. No rendering or engine types.
//!
//! Behaviour constants are provisional until measured against the original
//! game; see `docs/spec/behaviour.md`.

pub mod demos;
pub mod objects;
pub mod world;

use l3d_formats::blk::{BlockSet, flags};
use l3d_formats::level::{Level, SIZE_X, SIZE_Y, SIZE_Z};
pub use world::{Brick, Floor, GROUND, SUB, World};

/// Simulation ticks per second (verified: 14 Hz, `docs/spec/behaviour.md`).
pub const TICKS_PER_SECOND: u32 = 14;

/// Walking speed, sub-units per tick (verified: 1/32 unit per tick).
const WALK_SPEED: i32 = SUB / 32;
/// Falling: the speed grows by [`FALL_ACCEL`] sub-units per tick each tick up
/// to [`FALL_SPEED`] (¼ unit per tick); the lemming drifts on at walking
/// speed for the first [`FALL_DRIFT_TICKS`] ticks (measured tick by tick on
/// Practice "Trampoline", four identical falls).
const FALL_ACCEL: i32 = 8;
const FALL_SPEED: i32 = SUB / 4;
const FALL_DRIFT_TICKS: u32 = 12;
/// Floating speed with an open umbrella (verified ±5%: the walking speed).
const FLOAT_SPEED: i32 = SUB / 32;
/// Distance fallen before a floater opens the umbrella (verified, rough:
/// about 1½ units, ~7 ticks).
const FLOAT_OPEN: i32 = 3 * SUB / 2;
/// Climbing speed (rough measurement: about 0.04 unit per tick).
const CLIMB_SPEED: i32 = SUB / 25;
/// Highest step a walker climbs without turning (provisional: one segment).
const STEP_UP: i32 = SUB / 4;
/// How much more than [`STEP_UP`] a walker still steps up: the thin edge
/// a sloped cell keeps at its low side, so that a slope ending a sliver
/// below a step does not turn walkers round (Mayhem 16 "Fun Fair"'s spokes).
const STEP_SLACK: i32 = SUB / 32;
/// Lowest drop a walker steps down without falling (provisional).
const STEP_DOWN: i32 = SUB / 4;
/// Falls of this height or more splat (owner's observations: 3¾ units
/// survived and 4 killed out of a miner's tunnel in Practice "Miner", and
/// lemmings dropping 4 units into a hole dug on Fun 4's castle die).
const SPLAT_HEIGHT: i32 = 4 * SUB;
/// How far a lemming falls before it screams (recorded in the original,
/// 2026-10-24: falls of 5½ and 4½ units both screamed 17 ticks in, about
/// 3½ units down, whenever they would land).
const SCREAM_HEIGHT: i32 = 7 * SUB / 2;
/// Shorter falls of this height or more leave the lemming on its back for
/// [`STUN_TICKS`] (owner's observation: falls of 3, 3¼ and 3¾ units from a
/// miner's tunnel in Practice "Miner" stun, 2¾ does not; the time is ours).
const STUN_HEIGHT: i32 = 3 * SUB;
pub const STUN_TICKS: u32 = 28;
/// Clearance a walker needs above the surface it walks onto: openings exactly
/// this high (half-height gaps under a lintel) are passable (verified: the
/// half-unit doorways of Practice "Claustrophobic", `LEVEL.090`).
const HEAD_HEIGHT: i32 = SUB / 2;
/// How far ahead of its centre a walker probes for walls.
const REACH: i32 = SUB / 4;
/// Half-size of the area around a blocker or turner that redirects walkers
/// (verified along the path: 0.48 ± 0.05 unit; across the path assumed equal).
const BLOCK_RADIUS: i32 = 123;
/// Ticks per countdown digit shown over a bomber (verified: about 8).
pub const FUSE_DIGIT_TICKS: u32 = 8;
/// Bomber fuse length from assignment to explosion (verified: about 3.6 s,
/// a 5…1 countdown of 8-tick digits followed by the swelling animation).
pub const FUSE_TICKS: u32 = 50;
/// The last ticks of a fuse, after the countdown: the bomber holds its nose
/// and swells (observed: about 10 ticks after the last countdown digit).
pub const SWELL_TICKS: u32 = 10;
/// Ticks the entrance hatches take to open at the start of a level; the
/// first lemming drops on the tick after (the owner saw the hatch start
/// closed, open, and only then release; the duration is ours).
pub const HATCH_OPEN_TICKS: u32 = 10;
/// How far below and above the bomber's feet the blast reaches.
const BLAST_BELOW: i32 = SUB / 4;
const BLAST_ABOVE: i32 = SUB / 2;
/// Ticks per segment dug (measured: 3.0 ± 0.1 s per quarter unit through
/// Practice "Digger"'s bridge, seen side-on, with the first quarter gone
/// one period after the assignment).
pub const DIG_TICKS: u32 = 42;
/// Ticks between a digger's scooping sounds, a miner's picks, a climber's
/// suckers and an umbrella's flaps (recorded).
const DIG_SOUND_TICKS: u32 = 4;
const PICK_SOUND_TICKS: u32 = 4;
const CLIMB_SOUND_TICKS: u32 = 8;
const UMBRELLA_SOUND_TICKS: u32 = 19;
/// Ticks per brick laid by a builder (verified: 25 ± 1).
pub const BUILD_TICKS: u32 = 25;
/// Ticks from the assignment to the first brick: the builder stands still
/// with its sack until then (measured: 8 in the Practice "Builder" demo).
pub const FIRST_BRICK_TICKS: u32 = 8;
/// Bricks per builder (verified: 6).
const BRICKS: u8 = 6;
/// Ticks a builder takes to walk the length of a brick after laying it, at
/// walking speed.
pub const BRICK_WALK_TICKS: i32 = (BRICK_RUN + WALK_SPEED - 1) / WALK_SPEED;
/// How long a builder out of bricks stands on its last brick before walking
/// off along it (cells 474–488; verified on a changed "Team Work",
/// 2026-10-22: about 1.1 s at the start of the last brick, then about 17
/// ticks walking to its end, and the fall).
const SHRUG_TICKS: u32 = 15;
/// Each brick moves the builder this far forward, ½ unit, and ¼ unit up;
/// bricks reach from [`BRICK_START`] to [`BRICK_END`] ahead of the feet, so
/// consecutive bricks meet end to end (verified on a changed "Team Work",
/// 2026-10-23: twelve bricks from mid-cell, side-on against a reference
/// column, gave 0.50 and 0.249 a brick, the eleventh ending at the column).
const BRICK_RUN: i32 = SUB / 2;
/// Bricks start at the builder's feet, so one laid at a block's edge leaves
/// no gap for walkers to drop through (the published routes of Taxing 19
/// "Lemmtris" and Tricky 14 "Chocolate Drop" have followers cross that way).
const BRICK_START: i32 = 0;
const BRICK_END: i32 = SUB / 2;
/// Ticks per stroke of a basher (verified: the segments go 32 ticks after the
/// first crack).
pub const BASH_TICKS: u32 = 32;
/// Ticks from a basher reaching its block to the first crack (measured: about
/// 7 in the Practice "Basher" demo); its strokes then end every
/// [`BASH_TICKS`].
pub const BASH_CRACK_START: u32 = 7;
/// Ticks a miner cracks the block ahead before it breaks; with the walk
/// across the broken block (a unit at walking speed, 32 ticks) a stroke
/// takes 72 ticks (measured in the original: breaks 5.14 s apart, the walk
/// about 2.2 s of it).
pub const MINE_CRACK_TICKS: u32 = 40;
/// Cells of the block a miner breaks, each with its segments being broken.
pub type MineCells = Vec<([i32; 3], u8)>;
/// How far each block a miner breaks lies below the last (owner's
/// side-by-side comparison with the original in Practice "Miner": half a
/// unit cut far too deep a trench; ours, a segment).
const MINE_DROP: i32 = SUB / 4;
/// How far before the block ahead a miner stands to mine it: about half
/// its width, so that it stays in front of the block (owner's observation;
/// the Practice demo had the miner walk on to the edge of its cell, 14 ticks
/// from mid-cell, which this supersedes).
const MINE_STANDOFF: i32 = SUB / 4;
/// Duration of terminal animations, in ticks (provisional).
const EXIT_TICKS: u32 = 11;
pub const DEATH_TICKS: u32 = 14;
/// How long a lemming zapped at the level boundary takes to die: the storm
/// cloud strikes it for 15 ticks, then it is a puff of smoke for 8
/// (recorded in the original, 2026-10-24).
pub const ZAP_TICKS: u32 = 23;
/// How long an electrocuted lemming takes to die: 5 ticks of X-ray flashes,
/// then 8 of smoke (recorded).
pub const ELECTROCUTE_TICKS: u32 = 13;
/// How long a drowning lemming takes to sink out of sight: six frames, two
/// ticks each (recorded).
pub const DROWN_TICKS: u32 = 12;
/// How long an exploding bomber's pieces fly before it is gone (measured in
/// the original, 2026-10-23: they rise about 2 units and rain down for about
/// 2½ s).
pub const EXPLODE_TICKS: u32 = 35;
/// How long a bear trap or a squasher stays busy after taking a lemming
/// (**measured** in the original on a test lane, Practice "Blocker" changed,
/// one trap before the exit, 20 lemmings: for both, 4, 7, 10 and 20 killed
/// at release rates 99, 96, 91 and 81; 19 or 20 ticks give 3, 6, 10 and 20,
/// 21 lets lemmings by at 81, 18 kills 12 at 91).
pub const BEAR_TRAP_BUSY_TICKS: u32 = 20;
/// How long a flame-blower stays busy after taking a lemming (**measured**
/// on the same lane: 2, 4, 7 and 10 killed at rates 99, 96, 91 and 81,
/// which 30–32 ticks give exactly; 28 kills 14 at 81, 36 only 3 at 96).
pub const FLAME_BLOWER_BUSY_TICKS: u32 = 30;
/// How long a laser stays busy after taking a lemming (**measured** on the
/// same lane: 5, 10, 20 and 20 killed at rates 99, 96, 91 and 81; 10 ticks
/// give 5, 11, 20 and 20, 11 lets two by at 91).
pub const LASER_BUSY_TICKS: u32 = 10;
/// How long a weird trap (the mud pit) stays busy after taking a lemming
/// (**measured** in the original on Tricky 7 "Rescue Team" without skills,
/// deaths counted off the OUT counter at release rates 87–98: 9 ticks gives
/// 15 deaths at rate 98, 10 gives 13, 11 gives 12, the original 14; at rate
/// 99 the owner saw 4, evenly spaced, at the first pit, which favours 10).
pub const WEIRD_TRAP_BUSY_TICKS: u32 = 10;

/// How long a killing trap of `kind` stays busy after taking a lemming (0
/// for objects that don't kill).
pub fn trap_busy_ticks(kind: Option<objects::ObjectKind>) -> u32 {
    use objects::ObjectKind::*;
    match kind {
        Some(WeirdTrap) => WEIRD_TRAP_BUSY_TICKS,
        Some(BearTrap | Squasher) => BEAR_TRAP_BUSY_TICKS,
        Some(FlameBlower) => FLAME_BLOWER_BUSY_TICKS,
        Some(Laser) => LASER_BUSY_TICKS,
        _ => 0,
    }
}
/// How long a spring shows its launch after throwing a lemming (unmeasured:
/// one tick per frame of its seven-frame animation).
pub const SPRING_BUSY_TICKS: u32 = 7;
/// Ticks a spring's sender rests after a throw, per unit thrown: a walker
/// reaching it meanwhile walks over it. Practice "Catapults" (an 18-unit
/// throw) rests between 46 and 49 ticks (owner: walkers released 46 ticks
/// apart walk over it every other time, 49 apart are all thrown); Mayhem 15
/// "Hole in One, Two, Three!" (7 units) between 17 and 25 (observed: walkers
/// 31 ticks apart all thrown, 17 apart every other one, and one throw 25
/// ticks after the last). Proportional to the distance is ours.
const SPRING_REST_PER_UNIT: f32 = 2.65;
/// Ticks a teleporter pad rests after a lemming starts beaming from it: a
/// walker reaching its centre meanwhile walks across (measured in the
/// original, 2026-11-21: Practice "Teleporter" with two lemmings, the second
/// walked across 2, 10 and 12 ticks behind the first and beamed 13, 14, 16
/// and 20 or more behind).
const TELEPORT_REST_TICKS: u32 = 13;
/// How long a trampoline pad shows its dip after a lemming touches it
/// (its four frames, one per tick; timing unmeasured).
pub const PAD_BUSY_TICKS: u32 = 4;
/// Rope-slide speed, sub-units per tick (unmeasured).
const ROPE_SPEED: i32 = 35;
/// Ticks a lemming hangs from the rope's pulley before sliding (recorded in
/// the original's Practice "Rope Slide", 2026-10-25: it slides off within a
/// tick or two of the grab; with [`ROPE_SPEED`] the ride takes about the
/// 6.35 s from grab to release observed).
const ROPE_GRAB_TICKS: u32 = 1;
/// Spring flights: ticks per unit of horizontal distance (recorded in the
/// original's Practice "Catapults" demo, 2026-10-25: the launch sound and the
/// landing thud 46 ticks apart on every throw of about 18 units, as long as
/// the sender rests, see [`SPRING_REST_PER_UNIT`]; an earlier estimate of
/// 1.6 s for 16 units was too short), and peak height as a fraction of the
/// distance (unmeasured).
const SPRING_TICKS_PER_UNIT: f32 = 2.55;
const SPRING_ARC: f32 = 0.3;
/// Trampoline hops, measured tick by tick in the original's Practice
/// "Trampoline" and Fun 5 "Bounce Bounce" (`docs/spec/behaviour.md`): forward
/// speed in the air, sub-units per tick (none on the tick a pad is touched).
/// A hop of `N` ticks from pad to pad rises `120·k·(N − k)/(N + 1)` sub-units
/// above its take-off height `k` ticks in; [`MAX_HOP_TICKS`] bounds a chain.
const BOUNCE_VX: i32 = 32;
const MAX_HOP_TICKS: u32 = 486;

/// The hop off a red pad after the shortest drop, in ticks; a blue pad that
/// would throw a shorter hop lets the lemming walk on.
const MIN_HOP_TICKS: u32 = 10;

/// The hop off a red pad reached on foot along a level path, in ticks
/// (measured on a test level: 8 ticks in the air, then the touch).
const WALK_ON_HOP_TICKS: u32 = 9;

/// Ticks a red pad's hop gains per unit dropped onto it from a standstill.
const HOP_STEP_TICKS: u32 = 8;

/// Height of a trampoline hop of `ticks` above its take-off, `k` ticks in
/// (negative past its end, continuing the same curve down).
fn hop_height(ticks: u32, k: i32) -> i32 {
    let t = ticks as i64;
    (120 * k as i64 * (t - k as i64) / (t + 1)) as i32
}

/// Ticks of the hop off a red pad after dropping `fallen` sub-units onto it:
/// [`MIN_HOP_TICKS`] and [`HOP_STEP_TICKS`] more per unit dropped, to the
/// nearest tick, or [`WALK_ON_HOP_TICKS`] after none. Measured on Fun 5
/// "Bounce Bounce": about 14 and 18 ticks after drops of ½ and 1 unit;
/// Practice "Trampoline": 14 after its ½-unit drop. Fits the published
/// solutions of Fun 1 "Take a Dive" (a 10-unit drop must carry lemmings
/// about 11–12 units on: 90 ticks) and Tricky 2 "Which Exit?".
fn hop_after_drop(fallen: i32) -> u32 {
    if fallen <= 0 {
        return WALK_ON_HOP_TICKS;
    }
    let step = SUB / HOP_STEP_TICKS as i32;
    (MIN_HOP_TICKS + ((fallen + step / 2) / step) as u32).min(MAX_HOP_TICKS)
}

/// Ticks of the hop off a blue pad after dropping `fallen` sub-units onto it:
/// 7 per unit dropped, to the nearest tick, less 4 (none below
/// [`MIN_HOP_TICKS`]: the lemming walks on). Fitted to the original: on
/// Fun 5 "Bounce Bounce" drops of 3, 2 and 1 unit give hops of about 16
/// ticks (landing before the middle of the cell beyond the water), about 10
/// ticks, and no bounce; on a test level (`docs/spec/behaviour.md`), drops
/// of 3 and 4¼ units splash down about 3 and 3.5 units on (17 and 26–27
/// ticks).
fn blue_hop_after_drop(fallen: i32) -> Option<u32> {
    let ticks = (7 * fallen.max(0) + SUB / 2) / SUB - 4;
    (ticks >= MIN_HOP_TICKS as i32).then(|| (ticks as u32).min(MAX_HOP_TICKS))
}

/// Thousandths of a tick per unit a hop falls from its apex onto a pad.
const HOP_FALL_MILLITICKS: i64 = 8085;

/// The hops off a red pad and off a blue pad (none: the lemming walks on)
/// that a hop of `ticks` lands on, `below` sub-units under its take-off.
/// Counting [`HOP_FALL_MILLITICKS`] for each unit fallen from the hop's
/// apex, to the nearest tick: a red pad adds [`MIN_HOP_TICKS`], but throws
/// at most [`HOP_STEP_TICKS`] more than the hop, and as many again per unit
/// it lies below the take-off; a blue pad takes off 5½. Measured in the
/// original by counting ticks: the red row of Practice "Trampoline" hops 14,
/// 22, 30, 38, 45 and 52 ticks; on test levels, red pads level with a path
/// 9, 17, 24, 32 and 40 (ours 9, 17, 25, 33, 40), a red pad after a hop of
/// 49 ticks 55, and a blue pad 2 units below the take-off of a 41-tick hop
/// 49. Fitted: blue pads after red hops of about 26, 34, 42 and 50 ticks
/// gave 18, 26, 33 and 40.
fn hops_after_hop(ticks: u32, below: i32) -> (u32, Option<u32>) {
    let (n, k) = (ticks as i64, ticks as i64 / 2);
    // The fall, in sub-units times `n + 1`.
    let fallen = 120 * k * (n - k) + below as i64 * (n + 1);
    let milli = fallen.max(0) * HOP_FALL_MILLITICKS / ((n + 1) * SUB as i64);
    let step = HOP_STEP_TICKS as i64;
    let most = n + step + (below as i64 * step + SUB as i64 / 2).div_euclid(SUB as i64);
    let red = (MIN_HOP_TICKS as i64 + (milli + 500) / 1000).min(most);
    let blue = milli / 1000 - 5;
    (
        (red.max(1) as u32).min(MAX_HOP_TICKS),
        (blue >= MIN_HOP_TICKS as i64).then(|| (blue as u32).min(MAX_HOP_TICKS)),
    )
}

/// Speed on slippery blocks, sub-units per tick.
const ICE_SPEED: i32 = WALK_SPEED * 3;

/// The 22.5° ramp's shape (`docs/spec/level.md`).
const SHALLOW_RAMP: u8 = 8;

/// The 45° deflector wall's shape (`docs/spec/level.md`).
const DEFLECTOR: u8 = 7;

/// Block ids with hard-coded meaning (`docs/spec/blk.md`).
const ENTRANCE_ID: u8 = 0;
const EXIT_ID: u8 = 1;
const SPLITTER_ID: u8 = 2;

/// The height in quarter units that one dig cuts block `b` (dug down to
/// `cut` so far) down to, under a digger whose feet are `feet` above the
/// cell's bottom: a quarter off the top; a shaped block whose top reaches
/// above the feet is first cut level with them, so the digger stands on the
/// cut (a sixteenth of slack keeps a digger on a quarter line from cutting
/// below it). Of a plain block only the part under the feet counts: one
/// standing inside a bashed cell, its top still overhead, digs down, not up
/// (owner's report on Taxing 10 "It's the Name of the Game").
fn dig_cut(b: l3d_formats::level::BlockCell, cut: u8, feet: i32) -> u8 {
    let level = dig_level(feet);
    let under = if b.shape == 0 {
        b.segments & ((1u8 << level) - 1)
    } else {
        b.segments
    };
    let top = (8 - under.leading_zeros() as u8).min(cut);
    if b.shape != 0 && level < top {
        level
    } else {
        top.saturating_sub(1)
    }
}

/// The quarter line a digger whose feet are `feet` above a cell's bottom
/// stands on (with a sixteenth of slack), 0 to 4: a dig removes nothing
/// above it.
fn dig_level(feet: i32) -> u8 {
    ((feet + SUB / 16) / (SUB / 4)).clamp(0, 4) as u8
}

/// The segments of `segments` from height `from` up to `to`, in quarter
/// units.
fn segments_between(segments: u8, from: u8, to: u8) -> u8 {
    segments & !((1u8 << from) - 1) & ((1u8 << to) - 1)
}

/// The middle of the cell containing sub-unit coordinate `v`, along one axis.
fn mid(v: i32) -> i32 {
    v.div_euclid(SUB) * SUB + SUB / 2
}

/// Whether a step from `from` to `to` along an axis heading `step` (±1)
/// reaches `centre`, having started short of it.
fn crosses(from: i32, to: i32, centre: i32, step: i32) -> bool {
    (centre - from) * step > 0 && (centre - to) * step <= 0
}

/// The point `by` sub-units on from `p` along `d`, at the same height.
fn ahead_of(p: [i32; 3], d: [i32; 3], by: i32) -> [i32; 3] {
    [p[0] + d[0] * by, p[1], p[2] + d[2] * by]
}

/// The side an exit block's doorway faces: its +Z face, turned with the
/// block's rotation (verified for all four rotations).
fn door_of(b: l3d_formats::level::BlockCell) -> Dir {
    let mut door = Dir::PosZ;
    for _ in 0..b.rotation {
        door = door.anticlockwise();
    }
    door
}

/// One of the four horizontal headings lemmings walk in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    PosX,
    NegX,
    PosZ,
    NegZ,
}

impl Dir {
    /// Unit step in sub-unit coordinates.
    pub fn delta(self) -> [i32; 3] {
        match self {
            Dir::PosX => [1, 0, 0],
            Dir::NegX => [-1, 0, 0],
            Dir::PosZ => [0, 0, 1],
            Dir::NegZ => [0, 0, -1],
        }
    }

    pub fn reverse(self) -> Dir {
        match self {
            Dir::PosX => Dir::NegX,
            Dir::NegX => Dir::PosX,
            Dir::PosZ => Dir::NegZ,
            Dir::NegZ => Dir::PosZ,
        }
    }

    /// Quarter turn clockwise seen from above (+Z → −X → −Z → +X).
    pub fn clockwise(self) -> Dir {
        match self {
            Dir::PosZ => Dir::NegX,
            Dir::NegX => Dir::NegZ,
            Dir::NegZ => Dir::PosX,
            Dir::PosX => Dir::PosZ,
        }
    }

    /// Quarter turn anticlockwise seen from above; the block-rotation sense
    /// (+X → −Z → −X → +Z).
    pub fn anticlockwise(self) -> Dir {
        self.clockwise().reverse()
    }

    /// The heading after meeting a deflector face with outward normal `n`
    /// (x, z), as if reflected.
    fn deflected(self, n: [i32; 2]) -> Dir {
        let d = self.delta();
        let k = d[0] * n[0] + d[2] * n[1];
        match [d[0] - k * n[0], d[2] - k * n[1]] {
            [1, 0] => Dir::PosX,
            [-1, 0] => Dir::NegX,
            [0, 1] => Dir::PosZ,
            _ => Dir::NegZ,
        }
    }

    /// Heading as an angle for rendering: radians in the same convention as
    /// camera yaw (0 = −X, π/2 = −Z, π = +X, 3π/2 = +Z).
    pub fn yaw(self) -> f32 {
        use std::f32::consts::{FRAC_PI_2, PI};
        match self {
            Dir::NegX => 0.0,
            Dir::NegZ => FRAC_PI_2,
            Dir::PosX => PI,
            Dir::PosZ => 3.0 * FRAC_PI_2,
        }
    }
}

/// The skills, in the order of the original's skill panel and of the skill
/// ids in level files (`docs/spec/level.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Skill {
    Blocker,
    Turner,
    Bomber,
    Builder,
    Basher,
    Miner,
    Digger,
    Climber,
    Floater,
}

impl Skill {
    pub const ALL: [Skill; 9] = [
        Skill::Blocker,
        Skill::Turner,
        Skill::Bomber,
        Skill::Builder,
        Skill::Basher,
        Skill::Miner,
        Skill::Digger,
        Skill::Climber,
        Skill::Floater,
    ];

    pub fn from_id(id: u8) -> Option<Skill> {
        Skill::ALL.get(id as usize).copied()
    }

    pub fn name(self) -> &'static str {
        match self {
            Skill::Blocker => "Blocker",
            Skill::Turner => "Turner",
            Skill::Bomber => "Bomber",
            Skill::Builder => "Builder",
            Skill::Basher => "Basher",
            Skill::Miner => "Miner",
            Skill::Digger => "Digger",
            Skill::Climber => "Climber",
            Skill::Floater => "Floater",
        }
    }
}

/// What a lemming is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Falling {
        from_y: i32,
    },
    /// Falling slowly under an umbrella.
    Floating,
    Walking,
    Climbing,
    Blocking,
    /// Standing and pointing one arm sideways; walkers that reach it leave in
    /// the direction it points.
    Turning {
        to: Dir,
    },
    Digging,
    /// Laying steps; the count is the bricks still to lay.
    Building {
        bricks_left: u8,
    },
    /// A builder out of bricks, shrugging before it walks on.
    Shrugging,
    /// Removing terrain straight ahead.
    Bashing,
    /// Removing terrain ahead, a block at a time, each half a unit lower.
    Mining,
    Exiting,
    Exploding,
    Splatting,
    /// Lying on its back for a moment after a long fall, then walking on.
    Stunned,
    Drowning,
    /// Killed by the level boundary (the original shows a lightning zap).
    Zapped,
    /// Killed by electric liquid (header flag `0x8000`): no storm cloud,
    /// unlike [`State::Zapped`] (verified, `docs/spec/behaviour.md`, "Deaths").
    Electrocuted,
    /// Caught by a trap; the trap's own animation shows the death.
    Trapped,
    /// Hanging from a rope slide, riding towards its far end (feet
    /// position, sub-units).
    OnRope {
        to: [i32; 3],
    },
    /// Walking on a slippery block: faster, and no skill that needs a
    /// standing lemming can be given (the original shows "Sliding").
    Sliding,
    /// Bouncing on trampolines: `k` ticks into a hop lasting `ticks` from pad
    /// to pad (see [`hop_height`]), taken off at height `y0`; before tick 1 it
    /// stands on the pad (`k` below 0: ticks still to wait there).
    Bouncing {
        ticks: u32,
        k: i32,
        y0: i32,
    },
    /// Thrown through the air by a spring from `from` to
    /// `to` (feet positions) over `ticks` ticks, rising `peak`
    /// sub-units above the straight line at mid-flight.
    Flying {
        from: [i32; 3],
        to: [i32; 3],
        ticks: u32,
        peak: i32,
    },
    /// Standing on a teleporter pad, vanishing, away, and reappearing on
    /// the partner pad `to` (feet position); see [`TELEPORT_TICKS`].
    Teleporting {
        to: [i32; 3],
    },
}

/// Teleporting, in ticks from stopping on the pad centre (observed in the
/// original's Practice "Teleporter" demo, about 2 s in all): stands, is
/// squeezed to nothing, is away while sparkles show at both pads, stretches
/// out again on the partner, stands, and walks on.
pub const TELEPORT_STAND: u32 = 4;
pub const TELEPORT_VANISH: u32 = 3;
pub const TELEPORT_AWAY: u32 = 12;
pub const TELEPORT_APPEAR: u32 = 4;
pub const TELEPORT_TICKS: u32 =
    2 * TELEPORT_STAND + TELEPORT_VANISH + TELEPORT_AWAY + TELEPORT_APPEAR;

impl State {
    /// Whether the lemming is finished and only playing a last animation.
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            State::Exiting
                | State::Exploding
                | State::Splatting
                | State::Drowning
                | State::Zapped
                | State::Electrocuted
                | State::Trapped
        )
    }
}

#[derive(Debug, Clone)]
pub struct Lemming {
    /// Feet position, sub-units.
    pub pos: [i32; 3],
    pub dir: Dir,
    pub state: State,
    /// Ticks spent in the current state.
    pub state_ticks: u32,
    pub climber: bool,
    pub floater: bool,
    /// Ticks left until a bomber explodes.
    pub fuse: Option<u32>,
    /// Set once the lemming has left play (saved or dead).
    pub gone: bool,
    /// Standing on the teleporter it arrived on; it must step off before
    /// another teleport.
    pub teleported: bool,
    /// The spring sender (index into the objects) it is walking over, which
    /// was resting when it stepped on, and the way it is crossing; that
    /// sender doesn't throw it on this crossing.
    pub passing: Option<(usize, Dir)>,
    /// Has come down from a fall and not yet taken a walking step.
    pub landed: bool,
    /// Still in its first fall, out of the hatch; it falls straight down.
    pub from_hatch: bool,
    /// A skill given but not started yet: blockers, turners, bashers and
    /// miners walk on until they cross into the next cell along their
    /// heading, then take it up (measured in the original's Practice demos).
    pub pending: Option<State>,
    /// Ticks a basher has walked on towards its next wall since it last
    /// bashed; 0 while it bashes.
    pub bash_walk_ticks: u32,
    /// A builder switched from a digger: it walks to the far edge of its
    /// cell before building, whatever is there.
    pub build_at_edge: bool,
    /// A turner given to a miner: its heading then, and whether it has
    /// since passed a cell's middle. It walks on and takes the turner at the
    /// first cell edge after a middle, the side kept relative to its heading.
    pub turn_from: Option<(Dir, bool)>,
}

impl Lemming {
    /// A lemming just released at `pos`, falling, heading `dir`.
    fn new(pos: [i32; 3], dir: Dir) -> Self {
        Lemming {
            pos,
            dir,
            state: State::Falling { from_y: pos[1] },
            state_ticks: 0,
            climber: false,
            floater: false,
            fuse: None,
            gone: false,
            teleported: false,
            passing: None,
            landed: false,
            from_hatch: true,
            pending: None,
            bash_walk_ticks: 0,
            build_at_edge: false,
            turn_from: None,
        }
    }

    /// For a builder, building or shrugging, the end of the step it stands
    /// on or is climbing: on top of the newest brick laid, at its far end.
    fn step_end(&self) -> [i32; 3] {
        let d = self.dir.delta();
        let (run, up) = match self.state {
            State::Shrugging => (BRICK_RUN, 0),
            State::Building { .. } if self.state_ticks >= FIRST_BRICK_TICKS => {
                let phase = ((self.state_ticks - FIRST_BRICK_TICKS) % BUILD_TICKS) as i32;
                if phase < BRICK_WALK_TICKS {
                    let walked = BRICK_RUN * phase / BRICK_WALK_TICKS;
                    (BRICK_RUN - walked, if phase == 0 { SUB / 4 } else { 0 })
                } else {
                    (0, 0)
                }
            }
            _ => (0, 0),
        };
        [
            self.pos[0] + d[0] * run,
            self.pos[1] + up,
            self.pos[2] + d[2] * run,
        ]
    }

    /// Whether `p` lies nearer the centre of its cell than an edge, along
    /// this lemming's heading.
    fn centred(&self, p: [i32; 3]) -> bool {
        let d = self.dir.delta();
        let off = |v: i32| v.rem_euclid(SUB) - SUB / 2;
        (off(p[0]) * d[0] + off(p[2]) * d[2]).abs() < SUB / 4
    }

    /// Whether it has no skill waiting to start, or only a dig, bash or mine
    /// (on its way to where it starts, which a turner or blocker replaces).
    fn idle_or_work_pending(&self) -> bool {
        matches!(
            self.pending,
            None | Some(State::Digging | State::Bashing | State::Mining)
        )
    }

    fn set_state(&mut self, s: State) {
        self.state = s;
        self.state_ticks = 0;
        self.bash_walk_ticks = 0;
        self.from_hatch = false;
    }

    /// Starts falling from where it is.
    fn start_falling(&mut self) {
        self.set_state(State::Falling {
            from_y: self.pos[1],
        });
    }
}

/// An entrance hatch: lemmings appear below it.
#[derive(Debug, Clone, Copy)]
pub struct Entrance {
    pub spawn: [i32; 3],
    pub dir: Dir,
}

/// Counters shown in the game's HUD.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub released: u32,
    pub saved: u32,
    pub dead: u32,
}

/// Something a lemming did that the player hears (`docs/spec/sound.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Exited,
    Drowned,
    Splatted,
    Exploded,
    Zapped,
    Electrocuted,
    /// A falling lemming has fallen far enough to scream.
    Screamed,
    /// A lemming landed on its back, stunned.
    Thudded,
    /// A bomber starts to swell.
    OhNo,
    Trapped,
    Climbed,
    UmbrellaOpened,
    Bounced,
    Catapulted,
    Teleported,
    Brick,
    BuilderDone,
    Dug,
    Mined,
}

/// Something the player did to a running level. With the tick it happened
/// on (after that many steps), a list of these replays a game exactly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Assign { lemming: usize, skill: Skill },
    Turner { lemming: usize, to: Dir },
    ReleaseRate(i32),
    Nuke,
}

/// A blocker or turner: a lemming that redirects walkers.
#[derive(Debug, Clone, Copy)]
struct Obstacle {
    /// The index of the lemming standing there.
    lemming: usize,
    pos: [i32; 3],
    /// For turners: the heading walkers are sent off in.
    turn_to: Option<Dir>,
    /// The heading the blocker or turner had when it stopped.
    heading: Dir,
}

/// The state of a level being played.
#[derive(Clone)]
pub struct Simulation {
    pub world: World,
    pub lemmings: Vec<Lemming>,
    pub entrances: Vec<Entrance>,
    /// Lemmings to release in total.
    pub to_release: u32,
    pub counts: Counts,
    /// Skills left to assign, indexed like [`Skill::ALL`].
    pub skills_left: [u32; 9],
    /// Release rate, 1..=99 (higher releases faster).
    pub release_rate: i32,
    /// The level's starting release rate; the player can't go below it.
    pub min_release_rate: i32,
    /// Ticks left on the level clock.
    pub time_left: u32,
    /// Set once the player has nuked the level.
    pub nuked: bool,
    pub tick: u64,
    /// Every accepted command so far, with the tick it was given on.
    pub log: Vec<(u64, Command)>,
    /// Ticks until the next release.
    release_timer: u32,
    /// Splitter cells, and for each heading in (in [`Dir`] order) whether
    /// the next walker through turns left.
    splitters: Vec<([i32; 3], [bool; 4])>,
    /// Events since the last [`Simulation::take_events`].
    events: Vec<Event>,
    /// The level's interactive objects and what they all are.
    pub object_kind: Option<objects::ObjectKind>,
    pub objects: Vec<objects::Object>,
    /// Kill boundary `[min_x, min_z, max_x, max_z]` in cells.
    border: [i32; 4],
    ceiling: i32,
}

impl Simulation {
    pub fn new(level: &Level, blocks: &BlockSet) -> Self {
        let world = World::new(level, blocks);
        let mut entrances = Vec::new();
        for (x, y, z, b, _) in level.cells() {
            // Entrances only work with the top two segments present and the
            // bottom two absent; at most four are active ([L3DEdit], unverified).
            if b.id == ENTRANCE_ID && b.segments == 0b1100 && entrances.len() < 4 {
                // Release direction by rotation: 0 → −Z, 1 → +X, 2 → +Z,
                // 3 → −X, i.e. clockwise steps from −Z (verified in the
                // original for all four rotations; [L3DEdit]'s +Z start is
                // wrong).
                let mut dir = Dir::NegZ;
                for _ in 0..b.rotation {
                    dir = dir.clockwise();
                }
                // Lemmings start in the bottom quarter of the hatch cell
                // (verified with a changed Practice "Blocker", 2026-11-04:
                // a hatch fall from the bottom quarter of the cell of 2.7
                // units walks on (Tricky 19), 3 stuns, 3¾ survives, 4
                // splats); we take the middle of that quarter.
                let spawn = [
                    x as i32 * SUB + SUB / 2,
                    y as i32 * SUB + SUB / 8,
                    z as i32 * SUB + SUB / 2,
                ];
                entrances.push(Entrance { spawn, dir });
            }
        }
        let mut skills_left = [0; 9];
        for (id, n) in level.skills {
            if let Some(s) = Skill::from_id(id) {
                skills_left[s as usize] += n as u32;
            }
        }
        let b = level.border_kill;
        Simulation {
            world,
            lemmings: Vec::new(),
            entrances,
            to_release: level.lemmings as u32,
            counts: Counts::default(),
            skills_left,
            release_rate: (level.release_rate as i32).clamp(1, 99),
            min_release_rate: (level.release_rate as i32).clamp(1, 99),
            time_left: (level.time_minutes as u32 * 60 + level.time_seconds as u32)
                * TICKS_PER_SECOND,
            nuked: false,
            tick: 0,
            log: Vec::new(),
            release_timer: HATCH_OPEN_TICKS,
            events: Vec::new(),
            object_kind: objects::level_objects(level).map(|(k, _)| k),
            objects: objects::level_objects(level)
                .map(|(_, o)| o)
                .unwrap_or_default(),
            splitters: level
                .cells()
                .filter(|(_, _, _, b, _)| b.id == SPLITTER_ID && !b.is_empty())
                .map(|(x, y, z, _, _)| ([x as i32, y as i32, z as i32], [true, true, false, false]))
                .collect(),
            // Stored Z first: [min z, min x, max z, max x] (docs/spec/level.md).
            border: [b[1] as i32, b[0] as i32, b[3] as i32, b[2] as i32],
            ceiling: level.ceiling_kill as i32,
        }
    }

    /// Ticks between releases (verified: `101 − rate`).
    fn release_interval(&self) -> u32 {
        (101 - self.release_rate) as u32
    }

    /// Whether `skill` can be given to lemming `i` right now.
    pub fn can_assign(&self, i: usize, skill: Skill) -> bool {
        let Some(l) = self.lemmings.get(i) else {
            return false;
        };
        if l.gone || l.state.is_terminal() || self.skills_left[skill as usize] == 0 {
            return false;
        }
        // A lemming at one of the terrain skills takes another in its place
        // (inferred, as in the 2D games: Mayhem 1 "The Five Arches" needs a
        // digger to be switched to building [XeyeWalk]); not the one it has.
        let working = match l.state {
            State::Digging => Some(Skill::Digger),
            State::Building { .. } => Some(Skill::Builder),
            State::Bashing => Some(Skill::Basher),
            State::Mining => Some(Skill::Miner),
            _ => None,
        };
        // No blocker or turner in a splitter's cell (recorded in the original
        // on a changed Practice "Splitter", 2026-11-22: both were refused
        // there, the turner twice, while a turner a cell before it, on the
        // open path, and the seven other skills in the cell were all taken).
        let in_splitter = || {
            self.splitters
                .iter()
                .any(|(c, _)| *c == Self::cell_of(l.pos))
        };
        match skill {
            Skill::Blocker | Skill::Turner if in_splitter() => false,
            Skill::Climber => !l.climber,
            Skill::Floater => !l.floater,
            Skill::Bomber => l.fuse.is_none(),
            // Not to a climber on its wall: there a digger is refused and
            // not paid for (verified by the owner on "Candyland Climber").
            // Diggers, bashers and miners take them too, where they work (the
            // owner: a miner takes a turner in the original; the others and
            // where it then stands are provisional).
            Skill::Blocker => {
                l.idle_or_work_pending()
                    && (l.state == State::Walking
                        || matches!(l.state, State::Digging | State::Bashing | State::Mining)
                        || matches!(l.state, State::Building { .. } | State::Shrugging)
                            && l.centred(l.step_end()))
            }
            // A builder only where its step ends at a cell's centre, even
            // while it still climbs that step; elsewhere it refuses it and
            // keeps it (the owner on Fun 9 "Castle Lemmalot", 2026-10-24:
            // taken after 2, 4 and 6 bricks, also as soon as the 4th was
            // laid, and never after 3).
            Skill::Turner => {
                l.idle_or_work_pending()
                    && (l.state == State::Walking
                        || matches!(l.state, State::Digging | State::Bashing | State::Mining)
                        || matches!(l.state, State::Building { .. } | State::Shrugging)
                            && l.centred(l.step_end()))
            }
            // A builder out of bricks, laid or shrugging, takes more
            // (provisional, as in the 2D games; Fun 10 "Castle Lemmalot"
            // otherwise leaves a few ticks for it).
            Skill::Builder
                if matches!(
                    l.state,
                    State::Shrugging | State::Building { bricks_left: 0 }
                ) =>
            {
                l.pending.is_none()
            }
            Skill::Digger | Skill::Builder | Skill::Basher | Skill::Miner => {
                l.pending.is_none()
                    && (l.state == State::Walking || working.is_some_and(|w| w != skill))
            }
        }
    }

    /// Gives `skill` to lemming `i`; returns whether it was accepted.
    pub fn assign(&mut self, i: usize, skill: Skill) -> bool {
        let ok = self.give(i, skill);
        if ok {
            self.log
                .push((self.tick, Command::Assign { lemming: i, skill }));
        }
        ok
    }

    fn give(&mut self, i: usize, skill: Skill) -> bool {
        if !self.can_assign(i, skill) {
            return false;
        }
        self.skills_left[skill as usize] -= 1;
        if self.lemmings[i].state == State::Digging {
            let digger = self.lemmings[i].clone();
            self.leave_dig(&digger);
        }
        // A miner switched part way through cracking the block ahead leaves
        // its cracks on it (the owner: they vanished in ours, and stay in
        // the original).
        let cracking = self.mine_target(&self.lemmings[i]).is_some();
        if let Some((cells, t)) = self.mine_target(&self.lemmings[i])
            && t > 0
        {
            for (c, mask) in cells {
                self.world.mine_wear.retain(|w| w.0 != c);
                self.world.mine_wear.push((c, mask, t));
            }
        }
        let l = &mut self.lemmings[i];
        // A builder still building given more carries on with the same
        // staircase, its bricks topped up: starting a new one where it
        // stood would lay a brick on a brick (owner: a step two bricks high).
        if skill == Skill::Builder
            && let State::Building { bricks_left } = l.state
            && bricks_left > 0
        {
            l.state = State::Building {
                bricks_left: BRICKS,
            };
            return true;
        }
        // A builder out of bricks given more walks on to the end of its last
        // brick and builds on from there (verified on a changed "Team Work",
        // 2026-10-22: given while it stood on its last brick or walked along
        // it, the next staircase began at the brick's end).
        if skill == Skill::Builder
            && matches!(
                l.state,
                State::Shrugging | State::Building { bricks_left: 0 }
            )
        {
            l.pending = Some(State::Building {
                bricks_left: BRICKS,
            });
            return true;
        }
        // A digger given a builder climbs out onto the floor of its hole and
        // walks to the far edge of its cell, then builds from there
        // (verified on a changed "Team Work", 2026-10-24: switched at a
        // platform's last cell after a quarter was dug, it walked to the
        // edge and its staircase began out over the drop; the owner saw the
        // same on Mayhem 1).
        if skill == Skill::Builder && l.state == State::Digging {
            l.set_state(State::Walking);
            l.pending = Some(State::Building {
                bricks_left: BRICKS,
            });
            l.build_at_edge = true;
            return true;
        }
        // A builder given a turner stops and turns at the end of its step,
        // on its unfinished staircase (verified on a changed "Team Work",
        // 2026-10-24: given over the drop, it stood at the staircase's end
        // and did not fall; the owner on Fun 9: given while it still
        // climbed its step, it stood at the step's end).
        // A miner given a turner becomes a walker with it: between blocks,
        // as any walker, it turns at the end of its cell; while cracking a
        // block it walks on, over that block, and turns at the first cell
        // edge after a cell's middle, at a wall turning round first, the
        // side kept relative to it (the owner on Fun 18 "Corkscrew Digger",
        // 2026-10-25).
        if skill == Skill::Turner && l.state == State::Mining {
            if cracking {
                l.turn_from = Some((l.dir, false));
            }
            l.set_state(State::Walking);
            return true;
        }
        // A digger, basher or miner given a blocker or turner stops work and
        // stands where it is (provisional).
        if matches!(l.state, State::Digging | State::Bashing | State::Mining) {
            match skill {
                Skill::Blocker => {
                    l.set_state(State::Blocking);
                    return true;
                }
                Skill::Turner => {
                    l.set_state(State::Turning {
                        to: l.dir.anticlockwise(),
                    });
                    return true;
                }
                _ => {}
            }
        }
        // A blocker likewise (verified by the owner on Fun 13, 2026-10-24).
        if skill == Skill::Blocker && matches!(l.state, State::Building { .. } | State::Shrugging) {
            l.pos = l.step_end();
            l.set_state(State::Blocking);
            return true;
        }
        if skill == Skill::Turner && matches!(l.state, State::Building { .. } | State::Shrugging) {
            l.pos = l.step_end();
            l.set_state(State::Turning {
                to: l.dir.anticlockwise(),
            });
            return true;
        }
        // Switched from another terrain skill, a lemming starts where it
        // stands (provisional).
        if l.state != State::Walking
            && let Some(s) = match skill {
                Skill::Basher => Some(State::Bashing),
                Skill::Miner => Some(State::Mining),
                Skill::Digger => Some(State::Digging),
                Skill::Builder => Some(State::Building {
                    bricks_left: BRICKS,
                }),
                _ => None,
            }
        {
            l.set_state(s);
            return true;
        }
        match skill {
            Skill::Climber => l.climber = true,
            Skill::Floater => l.floater = true,
            Skill::Bomber => l.fuse = Some(FUSE_TICKS),
            // Diggers and builders start at the middle of their cell, miners
            // a little before its edge, the others at the edge (see `update`).
            Skill::Blocker => l.pending = Some(State::Blocking),
            // The turner's own left (the one verified case; see `assign_turner`).
            Skill::Turner => {
                l.pending = Some(State::Turning {
                    to: l.dir.anticlockwise(),
                })
            }
            Skill::Digger => l.pending = Some(State::Digging),
            Skill::Builder => {
                l.pending = Some(State::Building {
                    bricks_left: BRICKS,
                })
            }
            Skill::Basher => l.pending = Some(State::Bashing),
            Skill::Miner => l.pending = Some(State::Mining),
        }
        true
    }

    /// Makes lemming `i` a turner pointing `to`, a quarter turn either way
    /// from its heading. In the original the player picks the side with a
    /// second click (`docs/spec/behaviour.md`, "A turner takes two clicks").
    pub fn assign_turner(&mut self, i: usize, to: Dir) -> bool {
        let Some(l) = self.lemmings.get(i) else {
            return false;
        };
        if to == l.dir || to == l.dir.reverse() || !self.give(i, Skill::Turner) {
            return false;
        }
        let l = &mut self.lemmings[i];
        if let State::Turning { .. } = l.state {
            l.state = State::Turning { to };
        } else {
            l.pending = Some(State::Turning { to });
        }
        self.log
            .push((self.tick, Command::Turner { lemming: i, to }));
        true
    }

    /// Carries out a command; returns whether it was accepted.
    pub fn apply(&mut self, c: Command) -> bool {
        match c {
            Command::Assign { lemming, skill } => self.assign(lemming, skill),
            Command::Turner { lemming, to } => self.assign_turner(lemming, to),
            Command::ReleaseRate(delta) => {
                self.adjust_release_rate(delta);
                true
            }
            Command::Nuke => {
                let first = !self.nuked;
                self.nuke();
                first
            }
        }
    }

    /// Advances the simulation by one tick.
    pub fn step(&mut self) {
        if self.finished() {
            return;
        }
        self.tick += 1;
        self.time_left = self.time_left.saturating_sub(1);
        if self.counts.released < self.to_release && !self.entrances.is_empty() {
            if self.release_timer == 0 {
                // Every hatch drops one at once (owner's observation of the
                // three hatches of Mayhem 18 "Castle Peralus").
                for i in 0..self.entrances.len() {
                    if self.counts.released == self.to_release {
                        break;
                    }
                    let e = self.entrances[i];
                    self.lemmings.push(Lemming::new(e.spawn, e.dir));
                    self.counts.released += 1;
                }
                // The countdown includes the releasing tick: the next release
                // comes `release_interval` ticks after this one.
                self.release_timer = self.release_interval() - 1;
            } else {
                self.release_timer -= 1;
            }
        }
        for o in &mut self.objects {
            o.busy = o.busy.saturating_sub(1);
            o.rest = o.rest.saturating_sub(1);
        }
        // A turner turns walkers from the moment it is given, while it still
        // walks on to the edge of its cell (measured in the original).
        let obstacles: Vec<Obstacle> =
            self.lemmings
                .iter()
                .enumerate()
                .filter(|(_, l)| !l.gone)
                .filter_map(|(i, l)| {
                    let turn_to = match (l.state, l.pending) {
                        (State::Blocking, _) => None,
                        (State::Turning { to }, _)
                        | (State::Walking, Some(State::Turning { to })) => Some(to),
                        _ => return None,
                    };
                    Some(Obstacle {
                        lemming: i,
                        pos: l.pos,
                        turn_to,
                        heading: l.dir,
                    })
                })
                .collect();
        for i in 0..self.lemmings.len() {
            if !self.lemmings[i].gone {
                let mut l = self.lemmings[i].clone();
                self.update(&mut l, i, &obstacles);
                let before = &self.lemmings[i];
                if let Some(e) = self.event_for(before, &l) {
                    self.events.push(e);
                }
                self.lemmings[i] = l;
            }
        }
    }

    /// What a lemming's update did that a player would hear.
    fn event_for(&self, before: &Lemming, after: &Lemming) -> Option<Event> {
        let (b, a) = (before.state, after.state);
        let changed =
            std::mem::discriminant(&a) != std::mem::discriminant(&b) || after.state_ticks == 0;
        if !before.teleported && after.teleported {
            return Some(Event::Teleported);
        }
        if let (State::Falling { from_y }, State::Falling { .. }) = (b, a)
            && from_y - before.pos[1] < SCREAM_HEIGHT
            && from_y - after.pos[1] >= SCREAM_HEIGHT
        {
            return Some(Event::Screamed);
        }
        // Recorded in the original's Practice demos, 2026-10-25: a boing on
        // every pad touch, not just the first, and a thud as a catapulted
        // lemming lands.
        if let (State::Bouncing { k: kb, .. }, State::Bouncing { k: ka, .. }) = (b, a)
            && ka < kb
        {
            return Some(Event::Bounced);
        }
        if matches!(b, State::Flying { .. }) && !matches!(a, State::Flying { .. }) {
            return Some(Event::Thudded);
        }
        if changed {
            return match a {
                State::Exiting => Some(Event::Exited),
                State::Drowning => Some(Event::Drowned),
                State::Splatting => Some(Event::Splatted),
                State::Exploding => Some(Event::Exploded),
                State::Zapped => Some(Event::Zapped),
                State::Electrocuted => Some(Event::Electrocuted),
                State::Trapped => Some(Event::Trapped),
                State::Climbing => Some(Event::Climbed),
                State::Floating => Some(Event::UmbrellaOpened),
                State::Bouncing { .. } => Some(Event::Bounced),
                State::Flying { .. } => Some(Event::Catapulted),
                State::Shrugging => Some(Event::BuilderDone),
                // Landing on its back after a long fall (recorded: THUD1).
                State::Stunned => Some(Event::Thudded),
                _ => None,
            };
        }
        let on = |n: u32| after.state_ticks.is_multiple_of(n);
        match a {
            State::Building { bricks_left } if matches!(b, State::Building { bricks_left: was } if was > bricks_left) => {
                Some(Event::Brick)
            }
            // A scoop every few ticks while it digs (recorded in the
            // original's Practice "Digger" demo, 2026-10-25: GRAVEL3 every
            // 4 ticks).
            State::Digging if on(DIG_SOUND_TICKS) => Some(Event::Dug),
            // The rest recorded in the original's Practice demos,
            // 2026-10-25: a miner's pick every 4 ticks while it cracks the
            // block ahead, none while it walks down; a climber's suckers
            // every 8 ticks and an open umbrella every 19 while they last; a
            // bomber's "Oh no!" as it starts to swell. A basher makes no
            // sound at all.
            State::Mining if after.state_ticks < MINE_CRACK_TICKS && on(PICK_SOUND_TICKS) => {
                Some(Event::Mined)
            }
            State::Climbing if on(CLIMB_SOUND_TICKS) => Some(Event::Climbed),
            State::Floating if on(UMBRELLA_SOUND_TICKS) => Some(Event::UmbrellaOpened),
            _ if !a.is_terminal() && after.fuse == Some(SWELL_TICKS) => Some(Event::OhNo),
            _ => None,
        }
    }

    /// Drains the events since the last call.
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// Changes the release rate by `delta`, between the level's starting rate
    /// and 99.
    pub fn adjust_release_rate(&mut self, delta: i32) {
        let rate = (self.release_rate + delta).clamp(self.min_release_rate, 99);
        if rate != self.release_rate {
            self.log
                .push((self.tick, Command::ReleaseRate(rate - self.release_rate)));
            self.release_rate = rate;
        }
    }

    /// Stops further releases and gives every lemming in play a bomber fuse,
    /// staggered by one tick per lemming (provisional).
    pub fn nuke(&mut self) {
        if self.nuked {
            return;
        }
        self.nuked = true;
        self.log.push((self.tick, Command::Nuke));
        self.to_release = self.counts.released;
        let mut stagger = 0;
        for l in self
            .lemmings
            .iter_mut()
            .filter(|l| !l.gone && !l.state.is_terminal())
        {
            if l.fuse.is_none() {
                l.fuse = Some(FUSE_TICKS + stagger);
                stagger += 1;
            }
        }
    }

    /// Whether the level is over: time ran out, or every lemming has been
    /// released and has left play.
    pub fn finished(&self) -> bool {
        self.time_left == 0 || (self.counts.released >= self.to_release && self.out() == 0)
    }

    /// The middle of the level's boundary (the area lemmings are zapped
    /// outside of), in units, as `[x, z]`.
    pub fn centre(&self) -> [f32; 2] {
        let [min_x, min_z, max_x, max_z] = self.border;
        [(min_x + max_x) as f32 / 2.0, (min_z + max_z) as f32 / 2.0]
    }

    /// Lemmings still in play.
    pub fn out(&self) -> usize {
        self.lemmings.iter().filter(|l| !l.gone).count()
    }

    /// Whether `p` is inside the kill boundary: cells from its minimum up to,
    /// but not including, its maximum (**verified** with a walker heading +X
    /// on Practice "Blocker" with maximum X 23: it was zapped entering cell
    /// 23; the owner saw ours zap a cell too far out on "Motherboard"),
    /// and not above the kill ceiling. The minimum is assumed
    /// inclusive.
    fn in_bounds(&self, p: [i32; 3]) -> bool {
        let c = p.map(|v| v.div_euclid(SUB));
        let [min_x, min_z, max_x, max_z] = self.border;
        c[0] >= min_x && c[0] < max_x && c[2] >= min_z && c[2] < max_z && c[1] <= self.ceiling
    }

    fn update(&mut self, l: &mut Lemming, me: usize, obstacles: &[Obstacle]) {
        l.state_ticks += 1;
        if let Some(f) = &mut l.fuse
            && !l.state.is_terminal()
        {
            *f = f.saturating_sub(1);
            if *f == 0 {
                self.explode(l);
                return;
            }
            // Holding its nose and swelling, a bomber on its feet stands
            // still (owner's observation); one in the air keeps moving.
            let on_feet = matches!(
                l.state,
                State::Walking
                    | State::Sliding
                    | State::Building { .. }
                    | State::Shrugging
                    | State::Bashing
                    | State::Mining
                    | State::Digging
                    | State::Climbing
            );
            if *f <= SWELL_TICKS && on_feet {
                return;
            }
        }
        match l.state {
            State::Exiting => {
                if l.state_ticks >= EXIT_TICKS {
                    l.gone = true;
                    self.counts.saved += 1;
                }
            }
            State::Trapped => {
                if l.state_ticks >= trap_busy_ticks(self.object_kind) {
                    l.gone = true;
                    self.counts.dead += 1;
                }
            }
            State::Stunned => {
                if l.state_ticks >= STUN_TICKS {
                    l.set_state(State::Walking);
                }
            }
            State::Exploding
            | State::Splatting
            | State::Drowning
            | State::Zapped
            | State::Electrocuted => {
                let ticks = match l.state {
                    // A splat bursts into pieces like a bomber (recorded).
                    State::Exploding | State::Splatting => EXPLODE_TICKS,
                    State::Zapped => ZAP_TICKS,
                    State::Electrocuted => ELECTROCUTE_TICKS,
                    State::Drowning => DROWN_TICKS,
                    _ => DEATH_TICKS,
                };
                if l.state_ticks >= ticks {
                    l.gone = true;
                    self.counts.dead += 1;
                }
            }
            State::Falling { from_y } => self.fall(l, from_y),
            State::Floating => self.float(l),
            State::Walking | State::Sliding => {
                // A builder on bricks starts its staircase at the end of the
                // brick it walks on, where its next brick would have gone,
                // so the staircases join (verified: the original's second
                // staircase went on from the first with no gap), not at the
                // middle of the cell.
                let on_bricks = l.state == State::Walking
                    && matches!(l.pending, Some(State::Building { .. }))
                    && self.on_brick(l);
                let started = if on_bricks {
                    match self.brick_end_ahead(l) {
                        Some(d) => {
                            let step = ahead_of(l.pos, l.dir.delta(), d);
                            l.pos[0] = step[0];
                            l.pos[2] = step[2];
                            let s = l.pending.take().expect("pending builder");
                            l.set_state(s);
                            true
                        }
                        None => false,
                    }
                } else {
                    // Climbing a slope: its cell under its feet is not a
                    // whole block, and the ground a step on is higher.
                    let climbing = l.pending == Some(State::Mining) && {
                        let next = ahead_of(l.pos, l.dir.delta(), WALK_SPEED);
                        let (ahead, _) =
                            self.world
                                .surface_below(next[0], l.pos[1] + STEP_UP, next[2]);
                        ahead > l.pos[1] && self.dig_cell(l).is_some_and(|(_, b, _)| b.shape != 0)
                    };
                    let started = l.state == State::Walking && Self::take_up_pending(l, climbing);
                    if started && climbing {
                        // At the edge, up on the slope it walked along.
                        self.settle(l);
                    }
                    started
                };
                if !started {
                    let d = l.dir.delta();
                    let to_middle =
                        matches!(l.pending, Some(State::Building { .. } | State::Digging));
                    let dir = l.dir;
                    if l.build_at_edge {
                        // Within its own cell, along the floor of its hole.
                        let next = ahead_of(l.pos, d, WALK_SPEED);
                        l.pos[0] = next[0];
                        l.pos[2] = next[2];
                    } else {
                        self.walk(l, me, obstacles);
                    }
                    // Or at a wall that would turn the walker round, facing
                    // the wall (the original's basher demo bashes the crate it
                    // walked up to). A miner steps up to its place before the cell's edge when
                    // the wall starts there, so that it mines the wall and not
                    // the cell it stands in (measured: the skills start at the
                    // edge of the cell; inferred: in Tricky 3 "This Is the
                    // Army" a miner on a thin plank mines through the wall
                    // ahead; bashers stay put, their stroke reaching the wall
                    // either way). A builder turns and walks back to the
                    // middle (ours).
                    // A miner's turner not yet past a cell's middle turns
                    // round instead (see `Lemming::turn_from`).
                    if l.state == State::Walking
                        && l.dir == dir.reverse()
                        && !to_middle
                        && !matches!(l.turn_from, Some((_, false)))
                        && let Some(s) = l.pending.take()
                    {
                        l.dir = dir;
                        l.turn_from = None;
                        let at = Self::mine_stand(l.pos, d);
                        if s == State::Mining
                            && Self::to_edge(l.pos, d) > MINE_STANDOFF
                            && [SUB / 8, HEAD_HEIGHT - 1]
                                .iter()
                                .all(|&h| !self.world.solid([at[0], at[1] + h, at[2]]))
                        {
                            l.pos = at;
                        }
                        l.set_state(s);
                    }
                }
            }
            State::Bouncing { ticks, k, y0 } => self.fly(l, ticks, k, y0),
            State::Climbing => self.climb(l),
            State::Digging => self.dig(l),
            State::Building { bricks_left } => {
                self.build(l, bricks_left);
                if let Some(to) = Self::builder_redirected(l, me, obstacles) {
                    // Turned aside, it leaves along the middle of the cell.
                    if to != l.dir.reverse() {
                        let axis = if l.dir.delta()[0] != 0 { 0 } else { 2 };
                        l.pos[axis] = mid(l.pos[axis]);
                    }
                    l.set_state(State::Walking);
                    l.dir = to;
                }
            }
            State::Shrugging => {
                if l.state_ticks >= SHRUG_TICKS {
                    l.set_state(State::Walking);
                }
            }
            State::Bashing => self.bash(l),
            State::Mining => self.mine(l),
            // The lemming first hangs on the handle for a moment (observed).
            State::OnRope { .. } if l.state_ticks <= ROPE_GRAB_TICKS => {}
            State::Teleporting { to } => {
                if l.state_ticks == TELEPORT_STAND + TELEPORT_VANISH + TELEPORT_AWAY {
                    l.pos = to;
                    l.teleported = true;
                }
                if l.state_ticks >= TELEPORT_TICKS {
                    l.set_state(State::Walking);
                }
            }
            State::OnRope { to } => {
                let d = [0, 1, 2].map(|i| to[i] - l.pos[i]);
                let len = ((d[0] as i64).pow(2) + (d[1] as i64).pow(2) + (d[2] as i64).pow(2))
                    .isqrt() as i32;
                if len <= ROPE_SPEED {
                    l.pos = to;
                    l.set_state(State::Walking);
                    self.settle(l);
                } else {
                    for (p, d) in l.pos.iter_mut().zip(d) {
                        *p += d * ROPE_SPEED / len;
                    }
                }
            }
            State::Flying {
                from,
                to,
                ticks,
                peak,
            } => {
                let f = (l.state_ticks as f32 / ticks as f32).min(1.0);
                let lerp = |i: usize| from[i] + ((to[i] - from[i]) as f32 * f) as i32;
                let arc = (peak as f32 * 4.0 * f * (1.0 - f)) as i32;
                l.pos = [lerp(0), lerp(1) + arc, lerp(2)];
                if f >= 1.0 {
                    l.pos = to;
                    l.set_state(State::Walking);
                    self.settle(l);
                }
            }
            State::Blocking | State::Turning { .. } => {
                // Standing still; fall if the ground disappears. Looked for
                // from a step up, as a walker does, so that one standing on
                // the join of two bricks stands on the higher one. Also just
                // behind its feet: a builder stopped at the end of a step
                // stands on the far edge of its newest brick (verified: it
                // stood there and did not fall).
                let d = l.dir.delta();
                let ground = [0, 1]
                    .map(|back| {
                        self.world
                            .surface_below(
                                l.pos[0] - d[0] * back,
                                l.pos[1] + STEP_UP,
                                l.pos[2] - d[2] * back,
                            )
                            .0
                    })
                    .into_iter()
                    .max()
                    .unwrap_or(i32::MIN);
                if ground < l.pos[1] - STEP_DOWN {
                    l.start_falling();
                }
            }
        }
        if !l.state.is_terminal() && !self.in_bounds(l.pos) {
            l.set_state(State::Zapped);
        }
        self.spring_traps(l);
        self.teleport(l);
        self.board_rope_slide(l);
        self.spring(l);
    }

    /// Whether a lemming stands on a builder's brick rather than on terrain.
    /// Whether the lemming stands on a brick: under its feet, or just
    /// ahead of them (a builder that has stepped onto its last brick stands
    /// on that brick's back edge, which isn't under it).
    fn on_brick(&self, l: &Lemming) -> bool {
        let d = l.dir.delta();
        [0, 1].iter().any(|&a| {
            let below = [l.pos[0] + d[0] * a, l.pos[1] - 1, l.pos[2] + d[2] * a];
            self.world.solid(below) && !self.world.terrain_solid(below)
        })
    }

    /// How far a walker is from the end of the ground it stands on, when its
    /// next step would carry it off: just past the last point along its
    /// heading where the ground is still under it (bricks end there).
    fn brick_end_ahead(&self, l: &Lemming) -> Option<i32> {
        let grounded = |d: i32| {
            let p = ahead_of(l.pos, l.dir.delta(), d);
            let (ground, _) = self.world.surface_below(p[0], l.pos[1] + STEP_UP, p[2]);
            ground >= l.pos[1] - STEP_DOWN
        };
        if grounded(WALK_SPEED) {
            return None;
        }
        (0..WALK_SPEED).rev().find(|&d| grounded(d)).map(|d| d + 1)
    }

    /// Starts a walker's pending skill if it has reached the place to: the
    /// edge of its cell, where the next step would cross it, standing on the
    /// edge (before any fall beyond it); a digger at the middle of the cell,
    /// where the next step would reach or pass it (owner's observation: it
    /// starts in the middle of a block); a builder at the middle or the
    /// edge, whichever comes first ([LOAP]; the owner saw it walk on with
    /// the sack before building); a miner [`MINE_STANDOFF`] before the edge,
    /// in front of the block ahead (owner's observation), or at the edge
    /// itself when `climbing` a slope (its cell under its feet not a whole
    /// block, the ground ahead higher), at the slope's top (verified in the
    /// original on a changed Practice "Digger", 2026-11-20: given low on a
    /// ramp, it walked up to the wall at its top and mined from there; on a
    /// slope two cells long, from the top of the lower ramp). Returns
    /// whether it started.
    fn take_up_pending(l: &mut Lemming, climbing: bool) -> bool {
        let Some(s) = l.pending else {
            return false;
        };
        let d = l.dir.delta();
        let to_edge = Self::to_edge(l.pos, d);
        let at_mid = |v: i32, step: i32| {
            step == 0 || ((v - mid(v)) * step <= 0 && (v + step * WALK_SPEED - mid(v)) * step >= 0)
        };
        if let (Some((from, past)), State::Turning { to }) = (l.turn_from, s) {
            if !past {
                if at_mid(l.pos[0], d[0]) && at_mid(l.pos[2], d[2]) {
                    l.turn_from = Some((from, true));
                }
                return false;
            }
            if to_edge > WALK_SPEED {
                return false;
            }
            l.pos = ahead_of(l.pos, d, to_edge - 1);
            let right = to == from.clockwise();
            let to = if right {
                l.dir.clockwise()
            } else {
                l.dir.anticlockwise()
            };
            l.turn_from = None;
            l.pending = None;
            l.set_state(State::Turning { to });
            return true;
        }
        if l.build_at_edge {
            if to_edge > WALK_SPEED {
                return false;
            }
            l.pos = ahead_of(l.pos, d, to_edge - 1);
            l.build_at_edge = false;
        } else if matches!(s, State::Building { .. } | State::Digging)
            && at_mid(l.pos[0], d[0])
            && at_mid(l.pos[2], d[2])
        {
            for a in [0, 2] {
                if d[a] != 0 {
                    l.pos[a] = mid(l.pos[a]);
                }
            }
        } else if s == State::Mining && climbing {
            if to_edge > WALK_SPEED {
                return false;
            }
            l.pos = ahead_of(l.pos, d, to_edge - 1);
        } else if s == State::Mining {
            if to_edge - WALK_SPEED > MINE_STANDOFF {
                return false;
            }
            if to_edge > MINE_STANDOFF {
                l.pos = Self::mine_stand(l.pos, d);
            }
        } else if to_edge <= WALK_SPEED && s != State::Digging {
            l.pos = ahead_of(l.pos, d, to_edge - 1);
        } else {
            return false;
        }
        l.pending = None;
        l.set_state(s);
        true
    }

    /// Killing traps take a lemming that reaches the middle of their cell,
    /// then are busy for a while, letting others pass (provisional, as in
    /// the 2D games). Taking it anywhere in the cell would let none pass on
    /// foot, a cell taking longer to cross than a trap is busy, while Taxing
    /// 5 "3D - A Lemming Odyssey" lines its exit with traps.
    fn spring_traps(&mut self, l: &mut Lemming) {
        if !self.object_kind.is_some_and(|k| k.kills())
            || l.state.is_terminal()
            || matches!(l.state, State::Falling { .. } | State::Floating)
        {
            return;
        }
        let d = l.dir.delta();
        let off = |v: i32| (v.rem_euclid(SUB) - SUB / 2).abs();
        if off(l.pos[0]) * d[0].abs() + off(l.pos[2]) * d[2].abs() > SUB / 8 {
            return;
        }
        if let Some(o) = self
            .objects
            .iter_mut()
            .find(|o| o.busy == 0 && o.touches(l.pos))
        {
            o.busy = trap_busy_ticks(self.object_kind);
            l.fuse = None;
            // A laser electrocutes the lemming as electric liquid does,
            // with no beam to be seen (recorded in the original,
            // 2026-10-24, with the laser under a block as in "Lemlab").
            l.set_state(if self.object_kind == Some(objects::ObjectKind::Laser) {
                State::Electrocuted
            } else {
                State::Trapped
            });
        }
    }

    /// Teleporters: a walker reaching the centre of one stops there and,
    /// after [`TELEPORT_TICKS`], walks on in the same direction from its
    /// partner (the other object with the same value; with more, the last
    /// two pair up [L3DEdit]).
    fn teleport(&mut self, l: &mut Lemming) {
        if self.object_kind != Some(objects::ObjectKind::Teleporter)
            || !matches!(l.state, State::Walking | State::Sliding)
        {
            return;
        }
        let Some(here) = self.objects.iter().position(|o| o.touches(l.pos)) else {
            l.teleported = false;
            return;
        };
        if l.teleported {
            return;
        }
        let value = self.objects[here].value;
        let pair: Vec<usize> = self
            .objects
            .iter()
            .enumerate()
            .filter(|(_, o)| o.value == value)
            .map(|(i, _)| i)
            .collect();
        let [.., a, b] = pair[..] else { return };
        let to = match here {
            h if h == a => b,
            h if h == b => a,
            _ => return,
        };
        // Wait for the centre of the pad.
        let centre = self.objects[here].feet();
        let d = l.dir.delta();
        if (centre[0] - l.pos[0]) * d[0] + (centre[2] - l.pos[2]) * d[2] > 0 {
            return;
        }
        if self.objects[here].rest > 0 {
            l.teleported = true;
            return;
        }
        self.objects[here].rest = TELEPORT_REST_TICKS;
        l.pos[0] = centre[0];
        l.pos[2] = centre[2];
        l.set_state(State::Teleporting {
            to: self.objects[to].feet(),
        });
    }

    /// For a sender (an even value) the lemming at `p` stands on: the
    /// sender and its receiver, the next value up. With several of a value
    /// only the last works [L3DEdit].
    fn sender_at(&self, p: [i32; 3]) -> Option<(usize, usize)> {
        let last = |v: u8| self.objects.iter().rposition(|o| o.value == v);
        let sender = self
            .objects
            .iter()
            .position(|o| o.value % 2 == 0 && o.touches(p))?;
        let value = self.objects[sender].value;
        (last(value) == Some(sender)).then_some(())?;
        Some((sender, last(value + 1)?))
    }

    /// Rope slides: a lemming reaching a sender rides to its receiver
    /// ([`Self::sender_at`]). One lemming rides a rope at a time; others reaching
    /// the sender meanwhile walk on (owner's observation: at release rate
    /// 11 every other lemming of Practice "Rope Slide" is lost). Provisional:
    /// a straight line at [`ROPE_SPEED`], then it walks on in its old
    /// direction.
    fn board_rope_slide(&mut self, l: &mut Lemming) {
        if self.object_kind != Some(objects::ObjectKind::RopeSlide)
            || !matches!(
                l.state,
                State::Walking | State::Sliding | State::Falling { .. }
            )
        {
            return;
        }
        let Some((sender, receiver)) = self.sender_at(l.pos) else {
            return;
        };
        // It grabs as it reaches the middle of the sender's cell (recorded).
        let centre = self.objects[sender].feet();
        let d = l.dir.delta();
        let before = (centre[0] - l.pos[0]) * d[0] + (centre[2] - l.pos[2]) * d[2];
        // Where the floor ends before the middle (the ledges of Tricky 6
        // "Lemmhanger"), it grabs as it enters the cell (inferred: the
        // published route needs it).
        let floor_at_centre = self
            .world
            .surface_below(centre[0], l.pos[1] + STEP_UP, centre[2])
            .0
            >= l.pos[1] - STEP_DOWN;
        if before > 0 && floor_at_centre && !matches!(l.state, State::Falling { .. }) {
            return;
        }
        let to = self.objects[receiver].feet();
        if self
            .lemmings
            .iter()
            .any(|r| !r.gone && r.state == State::OnRope { to })
        {
            return;
        }
        l.set_state(State::OnRope { to });
    }

    /// Springs: a walker reaching a sender's centre is thrown in an arc onto its
    /// receiver ([`Self::sender_at`]) and lands unhurt, walking on in its old direction.
    /// Flight time and arc height are unmeasured. A sender still resting
    /// from a throw ([`SPRING_REST_PER_UNIT`]) lets a walker walk over it; the
    /// sender's rest then ends as usual, and it throws the next walker to
    /// step on, or one that turned round on it (a crossing ends there).
    fn spring(&mut self, l: &mut Lemming) {
        if self.object_kind != Some(objects::ObjectKind::Spring)
            || !matches!(l.state, State::Walking | State::Sliding)
        {
            return;
        }
        let pair = self.sender_at(l.pos);
        if l.passing.map(|(s, _)| s) != pair.map(|(s, _)| s)
            || l.passing.is_some_and(|(_, d)| d != l.dir)
        {
            l.passing = None;
        }
        let Some((sender, receiver)) = pair else {
            return;
        };
        // A walker is thrown at the sender's centre, walking onto the plate
        // first (recorded in the original's Practice "Catapults", 2026-11-22:
        // over its middle on the frame before the throw, about 7 ticks after
        // stepping on).
        let centre = self.objects[sender].feet();
        let d = l.dir.delta();
        if (0..3).any(|a| (centre[a] - l.pos[a]) * d[a] > 0) {
            return;
        }
        if self.objects[sender].rest > 0 {
            l.passing = Some((sender, l.dir));
        }
        if l.passing.is_some() {
            return;
        }
        let to = self.objects[receiver].feet();
        let span = ((to[0] - l.pos[0]) as f32).hypot((to[2] - l.pos[2]) as f32) / SUB as f32;
        let ticks = ((span * SPRING_TICKS_PER_UNIT) as u32).max(8);
        let peak = (span * SPRING_ARC * SUB as f32) as i32;
        self.objects[sender].busy = SPRING_BUSY_TICKS;
        self.objects[sender].rest = (span * SPRING_REST_PER_UNIT) as u32;
        l.set_state(State::Flying {
            from: l.pos,
            to,
            ticks,
            peak,
        });
    }

    /// Starts the dip of the trampoline pad under `p` (played only on
    /// contact, as in the original).
    fn press_pad(&mut self, p: [i32; 3]) {
        if let Some(o) = self.objects.iter_mut().find(|o| o.touches(p)) {
            o.busy = PAD_BUSY_TICKS;
        }
    }

    /// Trampolines: a lemming arriving on a pad bounces into the hop
    /// [`hop_after_drop`] gives for the height it dropped off a red pad, or
    /// [`blue_hop_after_drop`] off a blue one (which may let it walk on).
    /// Stepping down at most half a unit onto it, it stands one more tick on
    /// the pad (measured: a walker
    /// stepping down onto the first pad of Practice "Trampoline" stands there
    /// two ticks); from a longer drop it bounces straight off as from a hop
    /// (observed in the lemming view on Tricky 2 "Which Exit?": after its
    /// 1¾-unit drop the view rests on the pad one tick). A lemming walking
    /// onto a pad level with its path walks to the pad's middle first
    /// (measured on Fun 5 "Bounce Bounce"; lemmings stepping or dropping
    /// onto a pad bounce where they touch it). Returns whether it bounced.
    fn bounce(&mut self, l: &mut Lemming, height: i32) -> bool {
        if self.object_kind != Some(objects::ObjectKind::Trampoline) {
            return false;
        }
        let Some(pad) = self.objects.iter().find(|o| o.touches(l.pos)) else {
            return false;
        };
        let Some(ticks) = (if pad.value >= 0x64 {
            blue_hop_after_drop(height)
        } else {
            Some(hop_after_drop(height))
        }) else {
            return false;
        };
        if height == 0 && matches!(l.state, State::Walking | State::Sliding) {
            let d = l.dir.delta();
            let into = |v: i32, step: i32| match step {
                1 => v.rem_euclid(SUB),
                -1 => SUB - 1 - v.rem_euclid(SUB),
                _ => SUB,
            };
            if into(l.pos[0], d[0]).min(into(l.pos[2], d[2])) < SUB / 2 {
                return false;
            }
        }
        self.press_pad(l.pos);
        l.set_state(State::Bouncing {
            ticks,
            k: if height > SUB / 2 { 0 } else { -1 },
            y0: l.pos[1],
        });
        true
    }

    /// One tick of a bouncing lemming: forward [`BOUNCE_VX`] and along its
    /// hop's height curve. Walls turn it back and deflectors turn it aside in
    /// the air; coming down onto a pad it stands there for the tick and
    /// bounces into the next hop up; elsewhere it lands unhurt.
    fn fly(&mut self, l: &mut Lemming, ticks: u32, k: i32, y0: i32) {
        if k < 0 {
            // Still on the pad, stepping on at walking speed (measured: the
            // first pad's take-off is about 8 sub-units past the touch).
            let d = l.dir.delta();
            let ahead = ahead_of(l.pos, d, WALK_SPEED);
            if !self.world.solid([ahead[0], ahead[1] + SUB / 8, ahead[2]]) {
                l.pos = ahead;
            }
            l.state = State::Bouncing {
                ticks,
                k: k + 1,
                y0,
            };
            return;
        }
        let d = l.dir.delta();
        let k1 = k + 1;
        let y = y0 + hop_height(ticks, k1);
        let rising = y >= l.pos[1];
        let next = [l.pos[0] + d[0] * BOUNCE_VX, y, l.pos[2] + d[2] * BOUNCE_VX];
        let body = next[1] + SUB / 8;
        let advance = |l: &mut Lemming| l.state = State::Bouncing { ticks, k: k1, y0 };
        if let Some(n) = self
            .deflector_across(next[0], next[1], next[2])
            .filter(|n| d[0] * n[0] + d[2] * n[1] < 0)
        {
            l.dir = l.dir.deflected(n);
            // Turned at the centre of the deflector's cell (inferred: lemmings
            // turned in the air at the far corner of Practice "Trampoline"
            // must land on the one-cell-wide back row).
            l.pos[0] = mid(next[0]);
            l.pos[2] = mid(next[2]);
            l.pos[1] = y;
            advance(l);
            return;
        }
        // A hop that carries the lemming into an exit through its doorway
        // saves it (inferred: Tricky 2 "Which Exit?" is solved by bouncing
        // into a door raised above the pads).
        if let Some(b) = self
            .world
            .block_at([next[0], next[1] + SUB / 8, next[2]])
            .filter(|b| b.id == EXIT_ID)
            && l.dir == door_of(b).reverse()
        {
            l.pos = next;
            l.set_state(State::Exiting);
            return;
        }
        let wall =
            |w: &World, y: i32| w.solid([next[0], y, next[2]]) && !w.solid([l.pos[0], y, l.pos[2]]);
        if rising && (wall(&self.world, body) || wall(&self.world, next[1] + HEAD_HEIGHT - 1)) {
            l.dir = l.dir.reverse();
            l.pos[1] = y;
            advance(l);
            return;
        }
        if !rising {
            let (ground, on_block) = self
                .world
                .surface_below(next[0], l.pos[1] + STEP_UP, next[2]);
            // Terrain at body height ahead (a slope's side) turns it back.
            if self.world.solid([next[0], ground + STEP_UP + 1, next[2]])
                || ground > l.pos[1] + STEP_UP
            {
                l.dir = l.dir.reverse();
                l.pos[1] = y.max(ground);
                advance(l);
                return;
            }
            // The touching tick, where the hop comes down to the surface
            // under it or just ahead: down onto it without moving on, so the
            // surface it stays over counts (measured: no forward move on the
            // touching tick; inferred: in Tricky 2 "Which Exit?" a hop that
            // comes down at the far edge of a pad must bounce off it to reach
            // the exit door).
            let (here, here_on_block) =
                self.world
                    .surface_below(l.pos[0], l.pos[1] + STEP_UP, l.pos[2]);
            let (ground, on_block) = if here >= next[1] {
                (here, here_on_block)
            } else {
                (ground, on_block)
            };
            if ground >= next[1] {
                l.pos[1] = ground;
                let pad = (self.object_kind == Some(objects::ObjectKind::Trampoline))
                    .then(|| self.objects.iter().find(|o| o.touches(l.pos)))
                    .flatten()
                    .copied();
                if let Some(pad) = pad {
                    self.press_pad(l.pos);
                    // Red pads are 0x60–0x63, blue ones 0x64–0x67.
                    let (red, blue) = hops_after_hop(ticks, y0 - ground);
                    let next = if pad.value >= 0x64 { blue } else { Some(red) };
                    match next {
                        Some(ticks) => l.set_state(State::Bouncing {
                            ticks,
                            k: 0,
                            y0: ground,
                        }),
                        None => l.set_state(State::Walking),
                    }
                } else {
                    self.land(l, on_block, 0);
                }
                return;
            }
            if wall(&self.world, body) {
                l.dir = l.dir.reverse();
                l.pos[1] = y;
                advance(l);
                return;
            }
        } else if self.world.solid([next[0], next[1] + HEAD_HEIGHT, next[2]]) {
            // A ceiling stops the rise: the hop goes on from its way down.
            let mirrored = ticks as i32 - k;
            l.state = State::Bouncing {
                ticks,
                k: mirrored.max(k1),
                y0,
            };
            return;
        }
        l.pos = next;
        advance(l);
    }

    /// Ends a bomber by blowing a hole: for a walker, its own column from a
    /// quarter unit below its feet to half a unit above them, and the four
    /// columns beside it (not the diagonal ones) from its feet up as far; for
    /// a climber, the wall cell it climbs from a quarter below its feet to
    /// three quarters above, and the wall cells either side of that from its
    /// feet up. Verified on changed "Team Work" lanes and Practice "Bomber",
    /// 2026-10-23/24, seen side-on and face-on: on Practice "Bomber" a
    /// bomber swelling over half a unit short of the wall took the wall from
    /// its feet up, and the path under itself; bombers walking along X,
    /// early, midway and late in their cell, holed the cubes beside them and
    /// the path cell under them, never the path cell ahead or behind; one
    /// walking along Z holed a row across X; with stone beside the path, a
    /// bomber on the floor took the floor's top quarter and the stone's
    /// lower half, one on a quarter-unit slab the slab and the stone from
    /// the slab's top up half a unit; one pressed against a wall took the
    /// wall cell from a quarter below its feet to half above and left the
    /// wall's neighbours whole; climbers with their feet a quarter and
    /// a unit and a quarter up a wall took a unit of their wall cell, from a
    /// quarter below the feet, and three quarters of the neighbouring one; a
    /// climber just below stayed on the wall.
    fn explode(&mut self, l: &mut Lemming) {
        let climbing = matches!(l.state, State::Climbing);
        let above = if climbing { 3 * SUB / 4 } else { BLAST_ABOVE };
        let (lo, hi) = (l.pos[1] - BLAST_BELOW, l.pos[1] + above);
        let cell = |v: i32| v.div_euclid(SUB);
        let d = l.dir.delta();
        let feet = l.pos[1];
        // The centre column (losing from below the feet) and those around
        // it (only from the feet up): for a walker its own and the four
        // beside it; for a climber the wall cell and those beside it along
        // the wall.
        let columns: Vec<([i32; 2], i32)> = if climbing {
            let into = REACH + 1;
            let at = Self::cell_of([l.pos[0] + d[0] * into, feet, l.pos[2] + d[2] * into]);
            [-1, 0, 1]
                .map(|k| {
                    (
                        [at[0] + k * d[2], at[2] + k * d[0]],
                        if k == 0 { lo } else { feet },
                    )
                })
                .to_vec()
        } else {
            let at = Self::cell_of(l.pos);
            [[0, 0], [1, 0], [-1, 0], [0, 1], [0, -1]]
                .map(|[dx, dz]| {
                    (
                        [at[0] + dx, at[2] + dz],
                        if dx == 0 && dz == 0 { lo } else { feet },
                    )
                })
                .to_vec()
        };
        for ([cx, cz], lo) in columns {
            {
                for cy in cell(lo)..=cell(hi - 1) {
                    // Segments whose centres lie in the band.
                    let mask = (0..4)
                        .filter(|seg| (lo..hi).contains(&(cy * SUB + seg * SUB / 4 + SUB / 8)))
                        .fold(0u8, |m, seg| m | 1 << seg);
                    let c = [cx, cy, cz];
                    let low = mask.trailing_zeros();
                    let present = self.world.present(c);
                    let above_band = present & !mask & 0xFu8.checked_shl(low).unwrap_or(0);
                    let below_band = present & !mask & !0xFu8.checked_shl(low).unwrap_or(0);
                    let high = 8 - mask.leading_zeros();
                    // A shaped block losing its top is shaved flat and keeps
                    // its slopes below the cut, as for the digger (blasts on
                    // a hill of 45° ramps in the original left flat steps
                    // with vertical faces, no shallower slope). One losing
                    // its bottom keeps its shape above, cut off flat
                    // underneath, rather than squeezed into what is left
                    // (ours: a ramp so squeezed changed its angle, owner).
                    match self.world.block(c) {
                        Some((b, _))
                            if b.shape != 0
                                && mask != 0
                                && above_band == 0
                                && self.world.breakable_towards(c, None) =>
                        {
                            self.world.shave(c, low as u8);
                        }
                        Some((b, _))
                            if b.shape != 0
                                && mask != 0
                                && below_band == 0
                                && self.world.breakable_towards(c, None) =>
                        {
                            self.world.lift(c, high as u8);
                        }
                        _ => {
                            self.world.remove_segments(c, mask);
                        }
                    }
                }
            }
        }
        l.fuse = None;
        l.set_state(State::Exploding);
    }

    /// For feet at `p`, on a block or on the level floor: the flags of the
    /// block stood on, and whether that is water.
    fn underfoot(&self, p: [i32; 3], on_block: bool) -> (Option<u8>, bool) {
        let f = on_block
            .then(|| self.world.flags_at([p[0], p[1] - 1, p[2]]))
            .flatten();
        let wet = f.is_some_and(|f| f & flags::LIQUID != 0)
            || (!on_block && self.world.floor(p[0], p[2]) == Floor::Water);
        (f, wet)
    }

    /// What becomes of a lemming whose feet are in liquid, the sea or a liquid
    /// block top: it drowns, unless the level makes liquid electric.
    fn sunk(&self) -> State {
        if self.world.liquid_zaps {
            State::Electrocuted
        } else {
            State::Drowning
        }
    }

    /// Lands a lemming on whatever is at its feet.
    fn land(&mut self, l: &mut Lemming, on_block: bool, fell: i32) {
        if self.bounce(l, fell) {
            return;
        }
        l.landed = true;
        let (ground_flags, wet) = self.underfoot(l.pos, on_block);
        if wet {
            l.set_state(self.sunk());
        } else if ground_flags.is_some_and(|f| f & flags::NO_SPLAT != 0) {
            l.set_state(State::Walking);
        } else if fell >= SPLAT_HEIGHT {
            l.set_state(State::Splatting);
        } else if fell >= STUN_HEIGHT {
            l.set_state(State::Stunned);
        } else {
            l.set_state(State::Walking);
        }
    }

    fn fall(&mut self, l: &mut Lemming, from_y: i32) {
        // Drifting forward at walking speed for the first ticks, unless
        // something solid is in the way. Out of the hatch it falls straight:
        // in the original, Mayhem 5's lemmings released over the diagonal of
        // a deflector fall past its top (recorded 2026-11-04), which ours,
        // drifting, landed on.
        let d = if l.state_ticks <= FALL_DRIFT_TICKS && !l.from_hatch {
            l.dir.delta()
        } else {
            [0; 3]
        };
        let ahead = ahead_of(l.pos, d, WALK_SPEED);
        if !self.world.solid([ahead[0], ahead[1] + SUB / 8, ahead[2]])
            && !self
                .world
                .solid([ahead[0], ahead[1] + HEAD_HEIGHT - 1, ahead[2]])
        {
            l.pos[0] = ahead[0];
            l.pos[2] = ahead[2];
        }
        let speed = (FALL_ACCEL * l.state_ticks.max(1) as i32).min(FALL_SPEED);
        let target = l.pos[1] - speed;
        let (surface, on_block) = self.world.surface_below(l.pos[0], l.pos[1], l.pos[2]);
        if surface >= target {
            l.pos[1] = surface;
            self.land(l, on_block, from_y - surface);
        } else {
            l.pos[1] = target;
            if l.floater && from_y - target > FLOAT_OPEN {
                l.set_state(State::Floating);
            }
        }
    }

    fn float(&mut self, l: &mut Lemming) {
        let target = l.pos[1] - FLOAT_SPEED;
        let (surface, on_block) = self.world.surface_below(l.pos[0], l.pos[1], l.pos[2]);
        if surface >= target {
            l.pos[1] = surface;
            self.land(l, on_block, 0);
        } else {
            l.pos[1] = target;
        }
    }

    /// A climber stands [`REACH`] out from the wall face, where it stopped
    /// walking; `ahead` is just inside the wall. At the top it steps in to
    /// there, onto the edge, and walks on from it (the original, 2026-11-20:
    /// it pulled itself up and stood at the edge).
    fn climb(&mut self, l: &mut Lemming) {
        let d = l.dir.delta();
        let ahead = [l.pos[0] + d[0] * (REACH + 1), l.pos[2] + d[2] * (REACH + 1)];
        if self
            .world
            .terrain_solid([l.pos[0], l.pos[1] + HEAD_HEIGHT + CLIMB_SPEED, l.pos[2]])
        {
            // Ceiling: let go and fall back (verified with a changed
            // Practice "Climber": a slab jutting from the top of the wall
            // over the climbers). Bricks are no ceiling: in the
            // original a climber climbed a wall straight past the first
            // brick of a builder standing at its top edge.
            l.dir = l.dir.reverse();
            l.start_falling();
            return;
        }
        l.pos[1] += CLIMB_SPEED;
        // An exit's doorway at the feet takes the climber in (verified with a
        // changed level: Practice "Climber" with an exit block on its first
        // wall, door facing the climbers, which went in one after another).
        if let Some(b) = self
            .world
            .block_at([ahead[0], l.pos[1] + SUB / 8, ahead[1]])
            .filter(|b| b.id == EXIT_ID)
            && l.dir == door_of(b).reverse()
        {
            l.set_state(State::Exiting);
            return;
        }
        if !self.world.solid([ahead[0], l.pos[1], ahead[1]]) {
            if self
                .world
                .solid([ahead[0], l.pos[1] + HEAD_HEIGHT - 1, ahead[1]])
            {
                // At the top edge with no room for the body: let go and fall
                // back (verified with a changed level: Practice "Climber"
                // with a block ¼ unit above its first wall's top; the
                // climbers fell back off at the gap).
                l.dir = l.dir.reverse();
                l.start_falling();
                return;
            }
            // Reached the top edge, with room for the body: step onto it.
            l.pos[0] = ahead[0];
            l.pos[2] = ahead[1];
            let (ground, _) = self
                .world
                .surface_below(l.pos[0], l.pos[1] + STEP_UP, l.pos[2]);
            l.pos[1] = ground.max(l.pos[1]);
            l.set_state(State::Walking);
        }
    }

    /// The cell containing a sub-unit point.
    fn cell_of(p: [i32; 3]) -> [i32; 3] {
        p.map(|v| v.div_euclid(SUB))
    }

    /// Whether two positions are in the same column of cells and within
    /// half a unit of each other's height: a turner standing on the high
    /// edge of a slope, at a whole-unit height, is in the cell above the
    /// walkers it turns.
    /// The heading a turner or blocker sends a builder off in, as it reaches
    /// the end of a step: a turner whose centre it has reached turns it
    /// (the owner on Fun 9, 2026-10-24: building from the cell before a
    /// turner's, it was turned after 2 bricks, half a unit above the turner,
    /// and so were the walkers following it); a blocker its next step would
    /// reach turns it back (verified by the owner on Fun 13, 2026-10-24).
    /// It then walks, its bricks left unlaid.
    fn builder_redirected(l: &Lemming, me: usize, obstacles: &[Obstacle]) -> Option<Dir> {
        if !matches!(l.state, State::Building { .. })
            || l.state_ticks < FIRST_BRICK_TICKS
            || ((l.state_ticks - FIRST_BRICK_TICKS) % BUILD_TICKS) as i32 != BRICK_WALK_TICKS
        {
            return None;
        }
        let d = l.dir.delta();
        let next = [
            l.pos[0] + d[0] * BRICK_RUN,
            l.pos[1] + SUB / 4,
            l.pos[2] + d[2] * BRICK_RUN,
        ];
        obstacles
            .iter()
            .filter(|o| o.lemming != me)
            .find_map(|o| match o.turn_to {
                Some(to) => (to != l.dir
                    && l.dir == o.heading
                    && l.centred(l.pos)
                    && Self::same_column(o.pos, l.pos))
                .then_some(to),
                None => ((next[0] - o.pos[0]).abs() < BLOCK_RADIUS
                    && (next[2] - o.pos[2]).abs() < BLOCK_RADIUS
                    && (l.pos[1] - o.pos[1]).abs() <= SUB / 2)
                    .then(|| l.dir.reverse()),
            })
    }

    fn same_column(a: [i32; 3], b: [i32; 3]) -> bool {
        let (ca, cb) = (Self::cell_of(a), Self::cell_of(b));
        ca[0] == cb[0] && ca[2] == cb[2] && (a[1] - b[1]).abs() <= SUB / 2
    }

    /// Falls or stands depending on the ground now under the feet.
    fn settle(&mut self, l: &mut Lemming) -> bool {
        let (ground, _) = self
            .world
            .surface_below(l.pos[0], l.pos[1] + STEP_UP, l.pos[2]);
        if ground < l.pos[1] - STEP_DOWN {
            l.start_falling();
            false
        } else {
            l.pos[1] = ground;
            true
        }
    }

    /// Lays a step of one segment's height in the cell ahead, then climbs
    /// onto it (provisional: one segment per cell, inheriting the block id
    /// of the cell stood on).
    fn build(&mut self, l: &mut Lemming, bricks_left: u8) {
        if l.state_ticks < FIRST_BRICK_TICKS {
            return;
        }
        // After laying a brick the builder steps up onto it and walks along
        // it at walking speed to where the next is laid (owner: it walks
        // over the brick, it does not jump to its end).
        let phase = ((l.state_ticks - FIRST_BRICK_TICKS) % BUILD_TICKS) as i32;
        if bricks_left == 0 && phase == 1 {
            // After the last brick it steps up onto it and stands there
            // before walking off along it (verified, see SHRUG_TICKS).
            l.pos[1] += SUB / 4;
            l.set_state(State::Shrugging);
            return;
        }
        if (1..=BRICK_WALK_TICKS).contains(&phase) {
            let d = l.dir.delta();
            let run = |p: i32| BRICK_RUN * p / BRICK_WALK_TICKS;
            let step = run(phase) - run(phase - 1);
            l.pos[0] += d[0] * step;
            l.pos[2] += d[2] * step;
            if phase == 1 {
                l.pos[1] += SUB / 4;
            }
            return;
        }
        if phase != 0 {
            return;
        }
        if bricks_left == 0 {
            l.set_state(State::Shrugging);
            return;
        }
        let d = l.dir.delta();
        // A builder standing a hair above a segment line (on the thin edge
        // of a ramp) builds from the line, so that walkers can step onto its
        // first brick (Fun 10 "Castle Lemmalot", whose published staircase
        // starts at the foot of a ramp).
        let above = l.pos[1].rem_euclid(SUB / 4);
        if bricks_left == BRICKS && above > 0 && above < SUB / 16 {
            l.pos[1] -= above;
        }
        let template = match self
            .world
            .block(Self::cell_of([l.pos[0], l.pos[1] - 1, l.pos[2]]))
        {
            Some((b, _)) if b.id >= 9 => b.id,
            _ => self.world.common_id,
        };
        // A brick from just ahead of the feet to just past the next standing
        // point, one segment thick, a unit wide (width unmeasured).
        let along = |from: i32, to: i32, axis: usize| {
            let (a, b) = (l.pos[axis] + d[axis] * from, l.pos[axis] + d[axis] * to);
            if d[axis] == 0 {
                (l.pos[axis] - SUB / 2, l.pos[axis] + SUB / 2)
            } else {
                (a.min(b), a.max(b))
            }
        };
        let next = [
            l.pos[0] + d[0] * BRICK_RUN,
            l.pos[1] + SUB / 4,
            l.pos[2] + d[2] * BRICK_RUN,
        ];
        let head_blocked = [next[1] + 1, next[1] + HEAD_HEIGHT - 1]
            .iter()
            .any(|&y| self.world.solid([next[0], y, next[2]]));
        // A brick that would run into terrain is cut short at it, filling
        // the gap up to the wall, and is laid even where the builder's head
        // would not fit on it; the builder then stops (observed in Practice
        // "Builder" with a wall across the bridge: the brick running into it
        // is laid, then the builder walks back).
        // Terrain no higher than the brick's top doesn't stop it: the brick
        // is laid over it and the builder builds on from it (the owner's
        // play of Mayhem 1: a brick level with a crate's lid was laid onto
        // the crate, the builder climbed it and laid another).
        let (x0, x1) = along(BRICK_START, BRICK_END, 0);
        let (z0, z1) = along(BRICK_START, BRICK_END, 2);
        let full = world::Brick {
            min: [x0, l.pos[1], z0],
            max: [x1, l.pos[1] + SUB / 4, z1],
            id: template,
        };
        if !head_blocked && !self.world.brick_hits(&full, full.max[1]) {
            self.world.lay_brick(full);
            l.state = State::Building {
                bricks_left: bricks_left - 1,
            };
            return;
        }
        let mut end = BRICK_END;
        let laid = loop {
            let (x0, x1) = along(BRICK_START, end, 0);
            let (z0, z1) = along(BRICK_START, end, 2);
            let brick = world::Brick {
                min: [x0, l.pos[1], z0],
                max: [x1, l.pos[1] + SUB / 4, z1],
                id: template,
            };
            if (!head_blocked || end < BRICK_END) && self.world.add_brick(brick) {
                break Some(end);
            }
            end -= 1;
            if end - BRICK_START < SUB / 8 {
                break None;
            }
        };
        if laid != Some(BRICK_END) || head_blocked {
            l.set_state(State::Walking);
            return;
        }
        // It climbs onto the new brick over the next ticks.
        l.state = State::Building {
            bricks_left: bricks_left - 1,
        };
    }

    /// For a basher at work: the cell it is bashing, the segments it will
    /// remove there (the lower half-unit from its feet up), and the ticks
    /// since that stroke's cracks began (0 to [`BASH_TICKS`] − 1), once they
    /// have. `None` before the first crack or when nothing is there to bash.
    pub fn bash_target(&self, l: &Lemming) -> Option<([i32; 3], u8, u32)> {
        if l.state != State::Bashing || l.state_ticks < BASH_CRACK_START {
            return None;
        }
        let (cell, mask) = Self::bash_cell(l);
        let present = self.world.present(cell) & mask;
        (present != 0).then(|| {
            (
                cell,
                present,
                (l.state_ticks - BASH_CRACK_START) % BASH_TICKS,
            )
        })
    }

    /// The cell a basher works on and the segments it removes there.
    fn bash_cell(l: &Lemming) -> ([i32; 3], u8) {
        Self::bash_cell_at(l, SUB / 2)
    }

    /// The cell `along` sub-units ahead of a basher and the segments it
    /// would remove there.
    fn bash_cell_at(l: &Lemming, along: i32) -> ([i32; 3], u8) {
        let d = l.dir.delta();
        let ahead = ahead_of(l.pos, d, along);
        let cell = Self::cell_of(ahead);
        // Segments from the feet up to about head height.
        let first = ((l.pos[1] - cell[1] * SUB) / (SUB / 4)).clamp(0, 3);
        // The lower half-unit (two segments) from the feet up (verified, rough).
        (cell, (0b11u8 << first) & 0xF)
    }

    /// Whether anything is left in the segments a basher works on: terrain
    /// or builder's bricks (a ramp of bricks over open ground is bashed
    /// like a wall).
    fn bash_cell_full(&self, l: &Lemming) -> bool {
        let (cell, mask) = Self::bash_cell(l);
        self.world.present(cell) & mask != 0 || self.world.bricks_in(cell, mask)
    }

    /// Whether the block a basher works on is a 22.5° ramp, which it cuts
    /// level at its feet instead of walking up it.
    fn bash_cell_shallow_ramp(&self, l: &Lemming) -> bool {
        let (cell, _) = Self::bash_cell(l);
        self.world
            .block(cell)
            .is_some_and(|(b, _)| b.shape == SHALLOW_RAMP)
    }

    /// Whether the block a basher works on is a 45° deflector wall turning
    /// its diagonal face towards the basher (open just inside the cell's
    /// near side, where a square back would be solid).
    fn bash_cell_deflector_facing(&self, l: &Lemming) -> bool {
        let (cell, _) = Self::bash_cell(l);
        if !self
            .world
            .block(cell)
            .is_some_and(|(b, _)| b.shape == DEFLECTOR)
        {
            return false;
        }
        let d = l.dir.delta();
        let mut near = l.pos;
        near[1] += SUB / 8;
        for a in [0, 2] {
            if d[a] != 0 {
                let edge = if d[a] > 0 {
                    cell[a] * SUB
                } else {
                    (cell[a] + 1) * SUB - 1
                };
                near[a] = edge + d[a] * (SUB / 16);
            }
        }
        !self.world.solid(near)
    }

    /// Whether solid terrain is within a walker's reach ahead of a basher, at
    /// the height of the segments it bashes. A cube's side is as soon as the
    /// basher reaches its cell; a deflector's diagonal face lies further in.
    fn bash_reaches_solid(&self, l: &Lemming) -> bool {
        let d = l.dir.delta();
        [SUB / 8, 3 * SUB / 8].into_iter().any(|h| {
            (1..=REACH).step_by(WALK_SPEED as usize).any(|a| {
                self.world
                    .solid([l.pos[0] + d[0] * a, l.pos[1] + h, l.pos[2] + d[2] * a])
            })
        })
    }

    /// Whether a basher `ticks` into bashing ends a stroke now.
    fn bash_stroke_ends(ticks: u32) -> bool {
        ticks >= BASH_CRACK_START + BASH_TICKS
            && (ticks - BASH_CRACK_START).is_multiple_of(BASH_TICKS)
    }

    /// Whether there is wall a basher can break in the cell after the one it
    /// works on: something in its band there that a walker would turn at,
    /// solid at the cell's near face above a step's height. A slope rising
    /// from that face is not: the basher walks on up it, whatever lies behind
    /// the slope; another basher given there bashes it (verified, owner, on
    /// test lanes in the original: after a cube or a wall-faced ramp, a
    /// rising ramp was walked up, with nothing or a cube behind it; a basher
    /// started at a rising ramp bashes it; Taxing 10 "It's the Name of the
    /// Game" alike).
    fn bash_more_ahead(&self, l: &Lemming) -> bool {
        let (next, mask) = Self::bash_cell_at(l, SUB / 2 + SUB);
        let d = l.dir.delta();
        let mut face = [l.pos[0], l.pos[1] + 3 * SUB / 8, l.pos[2]];
        for a in [0, 2] {
            if d[a] != 0 {
                let edge = if d[a] > 0 {
                    next[a] * SUB
                } else {
                    (next[a] + 1) * SUB - 1
                };
                face[a] = edge + d[a] * (SUB / 16);
            }
        }
        (self.world.present(next) & mask != 0 || self.world.bricks_in(next, mask))
            && self.world.solid(face)
            && self.world.breakable_towards(next, Some(d))
    }

    /// Removes body-height terrain in the cell ahead and moves into the gap;
    /// with more wall in the next cell it walks on through the gap to it and
    /// bashes on, so walls thicker than a cell can be bashed through (Tricky
    /// 3 "This Is the Army"); otherwise it walks on as soon as nothing is
    /// left to bash (verified in the Practice "Basher" demo: walking on the
    /// tick its last stroke's segments vanish).
    fn bash(&mut self, l: &mut Lemming) {
        let d = l.dir.delta();
        let (cell, mask) = Self::bash_cell(l);
        let full = self.bash_cell_full(l);
        if full && !self.world.breakable_towards(cell, Some(d)) {
            // Steel or a one-way block facing elsewhere: no cracks, it walks
            // on (owner's observation).
            l.set_state(State::Walking);
            return;
        }
        let shallow = self.bash_cell_shallow_ramp(l);
        if full && self.bash_cell_deflector_facing(l) && !self.bash_reaches_solid(l) {
            // A deflector's diagonal face out of reach: the basher walks to
            // it as a walker and is turned there (verified on a changed "Team
            // Work", 2026-10-22: taking the skill up at the edge of the
            // deflector's cell, or meeting the face half a unit after a
            // bashed cube, the basher left the deflector whole). A square
            // back is a wall like any other.
            l.set_state(State::Walking);
            return;
        }
        if (!full && self.bash_more_ahead(l)) || (full && !shallow && !self.bash_reaches_solid(l)) {
            // On through the gap; the next stroke starts at the wall.
            l.pos[0] += d[0] * WALK_SPEED;
            l.pos[2] += d[2] * WALK_SPEED;
            l.bash_walk_ticks += 1;
            if self.settle(l) {
                l.state_ticks = 0;
            }
            return;
        }
        l.bash_walk_ticks = 0;
        if !Self::bash_stroke_ends(l.state_ticks) {
            return;
        }
        if self.bash_cell_full(l) {
            // A 22.5° ramp is cut level at the feet (observed in a
            // Practice "Basher" changed to have one before the crate: a
            // notch with a vertical face, the basher standing in it);
            // a shaped block keeps its slope below the cut.
            // With more of it above the stroke (the sloped top of a ramp
            // against a wall, bashed into at its foot), that stays, cut
            // off flat underneath (owner, Fun 15: the cracks showed the
            // lower half, then the whole ramp went).
            let present = self.world.present(cell);
            let low = mask.trailing_zeros();
            let above = present & !mask & 0xFu8.checked_shl(low).unwrap_or(0) != 0;
            let below = present & !mask & !0xFu8.checked_shl(low).unwrap_or(0) != 0;
            let cut = if shallow && above && !below {
                self.world.breakable_towards(cell, Some(d))
                    && self.world.lift(cell, (8 - mask.leading_zeros()) as u8)
            } else if shallow && !above {
                self.world.breakable_towards(cell, Some(d)) && self.world.shave(cell, low as u8)
            } else {
                // A single quarter left above the stroke goes with it;
                // half a block or more stays (owner, Taxing 10 "It's the
                // Name of the Game": bashing from bricks a quarter up, the
                // block's last quarter vanished with the stroke; bashing
                // from the floor, its top half stayed).
                let over = present & !mask & 0xFu8.checked_shl(low).unwrap_or(0);
                let take = if over.count_ones() == 1 {
                    mask | over
                } else {
                    mask
                };
                self.world.remove_segments_towards(cell, take, Some(d))
            };
            if !cut {
                l.set_state(State::Walking);
                return;
            }
            l.pos[0] += d[0] * (SUB / 4);
            l.pos[2] += d[2] * (SUB / 4);
            if self.settle(l) && !self.bash_cell_full(l) && !self.bash_more_ahead(l) {
                l.set_state(State::Walking);
            }
        } else {
            l.set_state(State::Walking);
        }
    }

    /// The block a miner breaks, for a miner whose feet are at `feet` with
    /// the block ahead in column `ahead` (x, z): the cells there and the
    /// segments cleared in each, from [`MINE_DROP`] below the feet to a
    /// walker's headroom above them; and its feet afterwards.
    fn mine_plan(feet: i32, ahead: [i32; 2]) -> (MineCells, i32) {
        // Feet are on a quarter-unit step. The cut's top: in Practice "Miner"
        // a miner starting on the plank (top 5¼) on the tower (top 5) leaves
        // ground above from its fourth block on (owner's observation).
        let feet = (feet + SUB / 8).div_euclid(SUB / 4) * (SUB / 4);
        let (bottom, top) = (feet - MINE_DROP, feet + HEAD_HEIGHT);
        let cells = (bottom.div_euclid(SUB)..=(top - 1).div_euclid(SUB))
            .map(|y| {
                let mask = (0..4)
                    .filter(|s| {
                        let lo = y * SUB + s * SUB / 4;
                        lo + SUB / 4 > bottom && lo < top
                    })
                    .fold(0u8, |m, s| m | 1 << s);
                ([ahead[0], y, ahead[1]], mask)
            })
            .collect();
        (cells, bottom)
    }

    /// The plan for the block ahead of miner `l`: the column after the one
    /// it stands in.
    fn mine_plan_for(l: &Lemming) -> (MineCells, i32) {
        let d = l.dir.delta();
        let c = Self::cell_of(l.pos);
        Self::mine_plan(l.pos[1], [c[0] + d[0], c[2] + d[2]])
    }

    /// Of a miner's plan: the cells and segments with terrain or builder's
    /// bricks in them (a cell holding only bricks: all its planned segments),
    /// and whether all of it gives way to mining towards `d` (no steel, no
    /// one-way block facing elsewhere).
    fn mine_present(&self, cells: &[([i32; 3], u8)], d: [i32; 3]) -> (MineCells, bool) {
        let present: Vec<_> = cells
            .iter()
            .filter_map(|&(c, mask)| {
                let m = self.world.block(c).map_or(0, |(b, _)| b.segments) & mask;
                let m = if m == 0 && self.world.bricks_in(c, mask) {
                    mask
                } else {
                    m
                };
                (m != 0).then_some((c, m))
            })
            .collect();
        let ok = present
            .iter()
            .all(|&(c, _)| self.world.breakable_towards(c, Some(d)));
        (present, ok)
    }

    /// For a miner cracking the block ahead: the cells and segments being
    /// broken there, and the ticks since the cracks began (0 to
    /// [`MINE_CRACK_TICKS`] − 2). `None` otherwise.
    pub fn mine_target(&self, l: &Lemming) -> Option<(MineCells, u32)> {
        if l.state != State::Mining || !(1..MINE_CRACK_TICKS).contains(&l.state_ticks) {
            return None;
        }
        let (cells, _) = Self::mine_plan_for(l);
        let (present, _) = self.mine_present(&cells, l.dir.delta());
        Some((present, l.state_ticks - 1))
    }

    /// Mining (owner's observation): standing at the end of its block, the
    /// miner cracks the block ahead and breaks it, clearing it from half a
    /// unit below its feet up to the space its body needs (a blocky
    /// tunnel, half a unit down per block), then steps down into it, walks
    /// to its far end and starts again. It stops at steel, at a one-way
    /// block facing the other way, when nothing is left to remove, and at
    /// the level bottom; it falls if it breaks out into the open.
    fn mine(&mut self, l: &mut Lemming) {
        let d = l.dir.delta();
        let next = [l.pos[0] + d[0] * WALK_SPEED, l.pos[2] + d[2] * WALK_SPEED];
        // A stroke starts on tick 1 (the count goes up before each update),
        // [`MINE_STANDOFF`] before the end of the block stood on: one set to
        // mine further back walks there first.
        if l.state_ticks == 1 && Self::to_edge(l.pos, d) > MINE_STANDOFF {
            l.pos[0] = next[0];
            l.pos[2] = next[1];
            if Self::to_edge(l.pos, d) <= MINE_STANDOFF {
                l.pos = Self::mine_stand(l.pos, d);
            }
            if self.settle(l) {
                l.state_ticks = 0;
            }
            return;
        }
        if l.state_ticks == 1 {
            let (cells, bottom) = Self::mine_plan_for(l);
            let (present, ok) = self.mine_present(&cells, d);
            if present.is_empty() || !ok || bottom < GROUND {
                l.set_state(State::Walking);
                return;
            }
        }
        if l.state_ticks < MINE_CRACK_TICKS {
            return;
        }
        if l.state_ticks == MINE_CRACK_TICKS {
            let (cells, _) = Self::mine_plan_for(l);
            let (present, ok) = self.mine_present(&cells, d);
            if !ok {
                l.set_state(State::Walking);
                return;
            }
            for (c, mask) in present {
                self.world.remove_segments_towards(c, mask, Some(d));
            }
        }
        // A unit on, into the broken block, down onto what is left of it (a
        // segment down, or up to two from feet raised on a slope it stood
        // on; out in the open, it falls), to the same place in it, where the
        // next stroke starts. Verified in the original: a miner given
        // halfway up a slope rising into a block mines on block after block.
        l.pos[0] = next[0];
        l.pos[2] = next[1];
        let (ground, _) = self
            .world
            .surface_below(l.pos[0], l.pos[1] + STEP_UP, l.pos[2]);
        if ground < l.pos[1] - 2 * MINE_DROP {
            l.start_falling();
            return;
        }
        l.pos[1] = ground;
        if l.state_ticks + 1 == MINE_CRACK_TICKS + (SUB / WALK_SPEED) as u32 {
            l.state_ticks = 0;
        }
    }

    /// Sub-units from `pos` to the far side of its cell along `d` (1 at the
    /// last position inside it).
    fn to_edge(pos: [i32; 3], d: [i32; 3]) -> i32 {
        let along = |v: i32, s: i32| match s.signum() {
            1 => (v.div_euclid(SUB) + 1) * SUB - v,
            -1 => v - v.div_euclid(SUB) * SUB + 1,
            _ => i32::MAX,
        };
        along(pos[0], d[0]).min(along(pos[2], d[2]))
    }

    /// Where a miner at `pos` facing `d` stands to mine the block ahead:
    /// [`MINE_STANDOFF`] before the far side of its cell.
    fn mine_stand(pos: [i32; 3], d: [i32; 3]) -> [i32; 3] {
        ahead_of(pos, d, Self::to_edge(pos, d) - MINE_STANDOFF)
    }

    /// For a digger: the cell under it, the segments it is digging out there
    /// (for a shaped block, the quarters its cut passes through), and the
    /// ticks since it started on them (0 to [`DIG_TICKS`] − 1). `None`
    /// otherwise or with nothing to dig.
    pub fn dig_target(&self, l: &Lemming) -> Option<([i32; 3], u8, u32)> {
        if l.state != State::Digging || self.brick_underfoot(l) {
            return None;
        }
        let (c, b, _) = self.dig_cell(l)?;
        let cut = self.world.cut(c);
        let feet = l.pos[1] - c[1] * SUB;
        let to = dig_cut(b, cut, feet);
        let up_to = if b.shape == 0 {
            cut.min(dig_level(feet))
        } else {
            cut
        };
        Some((
            c,
            segments_between(b.segments, to, up_to),
            l.state_ticks % DIG_TICKS,
        ))
    }

    /// Whether lemming `l` stands on a builder's brick: one whose top is at
    /// its feet, under them or with an end at them (a builder stands where
    /// one brick ends and the next begins).
    fn brick_underfoot(&self, l: &Lemming) -> bool {
        self.world.bricks.iter().any(|b| {
            b.max[1] == l.pos[1]
                && (b.min[0]..=b.max[0]).contains(&l.pos[0])
                && (b.min[2]..=b.max[2]).contains(&l.pos[2])
        })
    }

    /// The cell under a digger's feet and its block.
    fn dig_cell(&self, l: &Lemming) -> Option<([i32; 3], l3d_formats::level::BlockCell, u8)> {
        let c = [
            l.pos[0].div_euclid(SUB),
            (l.pos[1] - 1).div_euclid(SUB),
            l.pos[2].div_euclid(SUB),
        ];
        let (b, f) = self.world.block(c)?;
        Some((c, b, f))
    }

    /// Leaves the segments digger `l` is part way through dug that far: their
    /// cracks stay, and a later digger there carries on from them (owner's
    /// observation: a digger turned builder left its cracks behind; carrying
    /// on is inferred).
    fn leave_dig(&mut self, l: &Lemming) {
        let Some((c, mask, t)) = self.dig_target(l) else {
            return;
        };
        self.world.dig_wear.retain(|w| w.0 != c);
        if t > 0 && mask != 0 {
            self.world.dig_wear.push((c, mask, t));
        }
    }

    fn dig(&mut self, l: &mut Lemming) {
        // Nothing it can dig under it (steel, the bottom layer, a block
        // holding an object, or nothing at all): it walks
        // straight on, the skill used up (verified on a changed "Team Work",
        // 2026-10-24: on a steel lane the digger count dropped and stayed
        // down, and the lemming never stopped walking).
        if l.state_ticks == 1
            && !self.brick_underfoot(l)
            && !matches!(self.dig_cell(l), Some((c, _, _)) if self.world.breakable_towards(c, None))
        {
            l.set_state(State::Walking);
            return;
        }
        // Standing on a builder's bricks, it digs through them before the
        // terrain below them (owner's report on Fun 6 "Ricochet": a builder
        // turned digger on its stairs cracked the stone under them instead).
        if self.brick_underfoot(l) {
            if l.state_ticks.is_multiple_of(DIG_TICKS) {
                let below = [l.pos[0], l.pos[1] - 1, l.pos[2]];
                let c = Self::cell_of(below);
                let seg = (below[1] - c[1] * SUB) / (SUB / 4);
                self.world.remove_bricks(c, 1 << seg);
                let (ground, on_block) = self.world.surface_below(l.pos[0], l.pos[1], l.pos[2]);
                if !on_block || ground < l.pos[1] - STEP_DOWN {
                    l.start_falling();
                } else {
                    l.pos[1] = ground;
                }
            }
            return;
        }
        // Starting on segments another digger left part dug: as far on.
        if l.state_ticks == 1
            && let Some((c, mask, _)) = self.dig_target(l)
            && let Some(&(_, _, t)) = self.world.dig_wear.iter().find(|w| w.0 == c && w.1 == mask)
        {
            l.state_ticks += t;
        }
        if !l.state_ticks.is_multiple_of(DIG_TICKS) {
            return;
        }
        if let Some((c, _, _)) = self.dig_target(l) {
            self.world.dig_wear.retain(|w| w.0 != c);
        }
        match self.dig_cell(l) {
            Some((c, b, _)) if self.world.breakable_towards(c, None) => {
                let cut = self.world.cut(c);
                let feet = l.pos[1] - c[1] * SUB;
                let to = dig_cut(b, cut, feet);
                // A shaped block is shaved flat and keeps its slopes below
                // the cut: where a sloped underside leaves nothing under the
                // digger it falls, and the rest stays as a ledge (owner,
                // comparing Fun 2 with the original).
                if b.shape == 0 {
                    self.world.remove_segments(
                        c,
                        segments_between(b.segments, to, dig_level(feet).max(to + 1)),
                    );
                } else {
                    self.world.shave(c, to);
                }
                let (ground, on_block) = self.world.surface_below(l.pos[0], l.pos[1], l.pos[2]);
                if !on_block || ground < l.pos[1] - STEP_DOWN {
                    l.start_falling();
                } else {
                    l.pos[1] = ground;
                }
            }
            _ => l.set_state(State::Walking),
        }
    }

    /// The outward normal of a deflector face crossing the body of a lemming
    /// standing at `(x, feet, z)`, anywhere from its feet to its head (a
    /// deflector may hang above the floor).
    fn deflector_across(&self, x: i32, feet: i32, z: i32) -> Option<[i32; 2]> {
        [SUB / 8, HEAD_HEIGHT / 2, HEAD_HEIGHT - 1]
            .into_iter()
            .find_map(|h| self.world.deflector_normal([x, feet + h, z]))
    }

    /// The top of the highest brick in column `(x, z)` that a walker with
    /// its feet at `feet` steps up onto (above its feet, within a step).
    fn brick_step_up(&self, [x, z]: [i32; 2], feet: i32) -> Option<i32> {
        self.world
            .bricks
            .iter()
            .filter(|b| {
                (b.min[0]..b.max[0]).contains(&x)
                    && (b.min[2]..b.max[2]).contains(&z)
                    && b.max[1] > feet
                    && b.max[1] <= feet + STEP_UP + STEP_SLACK
            })
            .map(|b| b.max[1])
            .max()
    }

    fn walk(&mut self, l: &mut Lemming, me: usize, obstacles: &[Obstacle]) {
        let d = l.dir.delta();
        let landed = std::mem::take(&mut l.landed);
        // Exits: walking into an exit block through its doorway (the block's
        // +Z face, rotated with the block).
        // Probe as far ahead as the wall check below (one step plus REACH), so a
        // doorway is recognised before the walker would bounce off it.
        // On ice lemmings move about 3× as fast (observed: 3.1 ± 0.3).
        let speed = if l.state == State::Sliding {
            ICE_SPEED
        } else {
            WALK_SPEED
        };
        let reach = REACH + speed;
        // At the feet, or a step up (Taxing 4 "Poles Apart" has an exit
        // floor ¼ above the path leading to it).
        let exit = [SUB / 8, STEP_UP + SUB / 8].into_iter().find_map(|h| {
            self.world
                .block_at([
                    l.pos[0] + d[0] * reach,
                    l.pos[1] + h,
                    l.pos[2] + d[2] * reach,
                ])
                .filter(|b| b.id == EXIT_ID)
        });
        if let Some(b) = exit
            && l.dir == door_of(b).reverse()
        {
            l.set_state(State::Exiting);
            return;
        }
        let next = ahead_of(l.pos, d, speed);
        let axis = if d[0] != 0 { 0 } else { 2 };
        // Blockers and turners: walking into one redirects the walker.
        // Splitters turn walkers aside as they cross the cell centre
        // ([L3DEdit]: block 2 where non-solid), left and right in turn, each
        // heading in keeping its own turn: walkers along X start left, walkers
        // along Z start right, whatever the block's rotation
        // (docs/spec/behaviour.md, "Splitter").
        let here = Self::cell_of(l.pos);
        if let Some(s) = self.splitters.iter_mut().find(|(c, _)| *c == here) {
            let centre = mid(l.pos[axis]);
            if crosses(l.pos[axis], next[axis], centre, d[axis]) {
                l.pos[axis] = centre;
                let left = &mut s.1[l.dir as usize];
                l.dir = if *left {
                    l.dir.anticlockwise()
                } else {
                    l.dir.clockwise()
                };
                *left = !*left;
                return;
            }
        }
        for o in obstacles.iter().filter(|o| o.lemming != me) {
            let near = |p: [i32; 3]| {
                (p[0] - o.pos[0]).abs() < BLOCK_RADIUS
                    && (p[2] - o.pos[2]).abs() < BLOCK_RADIUS
                    && (p[1] - o.pos[1]).abs() <= SUB / 2
            };
            let towards = (o.pos[axis] - l.pos[axis]) * d[axis] > 0;
            match o.turn_to {
                // Blockers turn walkers back at arm's length, and turn back
                // those already that close walking towards them (observed:
                // a blocker set in a tight pack turns the lemmings right
                // behind it; none walks through), up to half a unit above or below
                // it (verified by the owner: 2 steps up a staircase over it).
                None if near(next) && towards => {
                    l.dir = l.dir.reverse();
                    return;
                }
                // Turners turn only walkers going the way the turner was
                // walking when it was given; walkers meeting it from any
                // other side are not affected (owner). They are sent off as
                // they cross the centre of the turner's cell, so all leave
                // along its middle; one already past the centre walks on and
                // is lost (measured in the original's Practice "Turner" at
                // release rate 99). One landing past the centre is turned
                // where it lands (measured on a test level: hatch lemmings
                // landing about ¼ past the centre of a turner's cell). One
                // just turned at the centre by something else is turned
                // again (verified on a changed "Team Work", 2026-10-23: with
                // a turner in a deflector's cell, the deflected walkers were
                // all turned by it and paced in that cell).
                Some(to)
                    if to != l.dir && l.dir == o.heading && Self::same_column(o.pos, l.pos) =>
                {
                    let centre = mid(l.pos[axis]);
                    let past = (centre - l.pos[axis]) * d[axis] <= 0;
                    if (landed && past) || l.pos[axis] == centre {
                        l.pos[axis] = centre;
                        l.dir = to;
                        return;
                    }
                    if crosses(l.pos[axis], next[axis], centre, d[axis]) {
                        l.pos[axis] = centre;
                        l.dir = to;
                        return;
                    }
                }
                _ => {}
            }
        }
        let ahead = [next[0] + d[0] * REACH, next[2] + d[2] * REACH];
        // Deflectors: a walker meeting the diagonal face of a 45° wall turns a
        // quarter, as if reflected, once its centre reaches the face
        // (provisional). Their square backs are ordinary walls.
        // A deflector under a brick the walker steps up onto is passed over:
        // only its face above that brick turns it (verified: Practice
        // "Builder" with a one-segment deflector under its staircase's last
        // two bricks, 2026-12-02, the followers climbed on to the exit).
        let facing = |n: [i32; 2]| d[0] * n[0] + d[2] * n[1] < 0;
        let from = self.brick_step_up(ahead, l.pos[1]).unwrap_or(l.pos[1]);
        if let Some(n) = self
            .deflector_across(ahead[0], from, ahead[1])
            .filter(|&n| facing(n))
        {
            if self.deflector_across(next[0], from, next[2]).is_some() {
                // A climber climbs the face instead (the original: a climber
                // landing from Taxing 20 "Death Slide"'s hatch climbed the
                // deflector column the walkers are turned at). As at a wall,
                // only a face reaching down to its feet.
                if l.climber
                    && l.pending.is_none()
                    && self.world.solid([ahead[0], l.pos[1] + SUB / 8, ahead[1]])
                {
                    l.set_state(State::Climbing);
                } else if l.pending == Some(State::Bashing) {
                    // A basher given inside the deflector's cell takes the
                    // skill up at the face, as at a wall, and bashes it
                    // (inferred: Practice "Deflector" asks for its corner to
                    // be bashed, and bashers that reach the cell's edge first
                    // are turned by the face instead). It stands an eighth
                    // of a unit before the face, which crosses the middle of
                    // the cell.
                    for a in [0, 2] {
                        if d[a] != 0 {
                            l.pos[a] = mid(l.pos[a]) - d[a] * (SUB / 8);
                        }
                    }
                    l.pending = None;
                    l.set_state(State::Bashing);
                } else {
                    // Turned at the centre of the deflector's cell, so that
                    // it leaves along the middle (as in the air, below).
                    l.pos[axis] = mid(next[axis]);
                    l.dir = l.dir.deflected(n);
                }
                return;
            }
            l.pos[0] = next[0];
            l.pos[2] = next[2];
            return;
        }
        // The surface where the feet will be after this step: a step up of
        // more than STEP_UP there is a wall. (Probing further ahead would
        // read a 45° ramp as a wall.)
        let (surface, _) =
            self.world
                .surface_below(next[0], l.pos[1] + STEP_UP + STEP_SLACK + 1, next[2]);
        // Body clearance ahead: solid at step height above that surface is a
        // wall (a ramp rises at most REACH over the probe distance, which stays
        // below this), and a ceiling lower than the walker's head blocks too.
        // Bricks are floors only, never walls (owner's recollection: walkers
        // meeting a staircase from the side step onto a low step or pass
        // under).
        let wall = |w: &World, at: [i32; 2], y: i32| w.terrain_solid([at[0], y, at[1]]);
        // Stepping off an edge, the walker is still at its own height when
        // it moves on (then falls), so that is where it needs room: walls
        // down by a lower surface don't turn it round.
        let body = if surface < l.pos[1] - STEP_DOWN {
            l.pos[1]
        } else {
            surface
        };
        // A ceiling turns the walker only where its head would touch it, on
        // the next step: under a 45° overhang a walker gets as far as the
        // middle of the cell, where the underside is half a unit up
        // (verified on a changed "Team Work", 2026-10-22: a climber that
        // climbed a cube with an upside-down ramp on top walked in under the
        // ramp to about the middle before turning).
        let ceiling = self
            .world
            .terrain_solid([next[0], body + HEAD_HEIGHT - 1, next[2]]);
        // A walker going up a slope looks only at its next step: it steps
        // onto a ledge a step above the slope's top (verified on a changed
        // "Team Work", 2026-10-23: walkers came up a 22.5° slope from the
        // floor to half a unit and stepped onto a slab a quarter above it).
        let rising = surface > l.pos[1] && surface - l.pos[1] <= WALK_SPEED;
        // Only terrain reaching down to step height is a wall; terrain above
        // it is a ceiling, met by the centre's next step (verified on a
        // changed Practice "Mud", 2026-10-25: under a cube leaving a quarter
        // unit of headroom, walkers walked on until their centre reached
        // the cell's edge before turning).
        let blocked_at = |at: [i32; 2]| {
            surface > l.pos[1] + STEP_UP + STEP_SLACK
                || (!rising
                    && wall(&self.world, at, body + STEP_UP + 2)
                    && wall(&self.world, at, body + STEP_UP - 1))
                || ceiling
        };
        // A walker turns a step before its centre would reach the wall face,
        // either way along an axis (measured in the original, 2026-11-21: a
        // walker pacing between two walls four units apart took 127½ ticks
        // a length). A climber starts up [`REACH`] before the wall face.
        let climbs = l.climber
            && l.pending.is_none()
            && blocked_at(ahead)
            && self.world.solid([ahead[0], l.pos[1] + SUB / 8, ahead[1]]);
        let blocked = climbs || blocked_at([next[0] + d[0], next[2] + d[2]]);
        // A brick step up with too little headroom over it is not taken: the
        // walker walks on at its own height, under that brick (bricks are
        // floors only), and off the end of the one it is on (owner's
        // observation on Mayhem 1, the original beside ours: lemmings
        // reaching a staircase's last brick under a stone overhang did not
        // step onto it and fell; ours had turned them back).
        let (terrain_surface, _) =
            self.world
                .terrain_surface_below(next[0], l.pos[1] + STEP_UP + STEP_SLACK + 1, next[2]);
        if ceiling
            && surface > l.pos[1]
            && terrain_surface <= l.pos[1]
            && !self
                .world
                .terrain_solid([next[0], l.pos[1] + HEAD_HEIGHT - 1, next[2]])
            && !wall(&self.world, ahead, l.pos[1] + STEP_UP + 2)
        {
            l.pos[0] = next[0];
            l.pos[2] = next[2];
            let (ground, _) = self.world.surface_below(l.pos[0], l.pos[1], l.pos[2]);
            if ground < l.pos[1] - STEP_DOWN {
                l.start_falling();
            } else {
                l.pos[1] = ground;
            }
            return;
        }
        if blocked {
            // Climbers climb walls that reach down to their feet; at an
            // overhang they turn like walkers (provisional: lets the
            // climbers of "Candyland Climber" reach its exit). A climber with
            // a skill pending takes the skill up at the wall instead
            // (inferred: Tricky 3 "This Is the Army" has a climber mine
            // through a wall it walks up to).
            if climbs {
                l.set_state(State::Climbing);
            } else {
                l.dir = l.dir.reverse();
            }
            return;
        }
        l.pos[0] = next[0];
        l.pos[2] = next[2];
        let (ground, on_block) = self
            .world
            .surface_below(l.pos[0], l.pos[1] + STEP_UP, l.pos[2]);
        if ground >= l.pos[1] - STEP_DOWN {
            let stepped = (l.pos[1] - ground).max(0);
            l.pos[1] = ground;
            let (ground_flags, wet) = self.underfoot(l.pos, on_block);
            if wet {
                l.set_state(self.sunk());
            } else if !self.bounce(l, stepped) {
                // Slippery tops and floors make walkers slide; leaving them,
                // they walk.
                let slippery = ground_flags.is_some_and(|f| f & flags::SLIPPERY != 0)
                    || (!on_block && self.world.floor_slippery(l.pos[0], l.pos[2]));
                l.state = if slippery {
                    State::Sliding
                } else {
                    State::Walking
                };
            }
        } else {
            l.start_falling();
        }
    }
}

/// Grid extents in sub-units, for callers that clamp cameras or cursors.
pub const EXTENT: [i32; 3] = [
    SIZE_X as i32 * SUB,
    SIZE_Y as i32 * SUB,
    SIZE_Z as i32 * SUB,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dir_turns() {
        assert_eq!(Dir::PosZ.clockwise().clockwise(), Dir::NegZ);
        assert_eq!(Dir::PosX.anticlockwise(), Dir::NegZ);
        assert_eq!(Dir::PosZ.anticlockwise().clockwise(), Dir::PosZ);
    }

    #[test]
    fn skill_order() {
        assert_eq!(Skill::from_id(0), Some(Skill::Blocker));
        assert_eq!(Skill::from_id(8), Some(Skill::Floater));
        assert_eq!(Skill::from_id(9), None);
    }
}
