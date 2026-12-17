# Lemming behaviour

Implemented in `crates/l3d-sim`. Each value below is marked **verified**
(measured in the running original, with method and precision) or
**provisional** (chosen to be plausible, not yet measured). Where the
implementation still uses an older provisional value, the table says so.

## How the measurements were made

All measurements come from watching the original in DOSBox-X
(`docs/original-game-navigation.md`), mostly on the Practice levels
(`LEVEL.080`–`099`). Their hatches release onto long straight paths along
z = 13.5. The tools:

- `tools/original/burst.ps1` grabs timed screenshot series (down to about
  17 ms apart) into the git-ignored `temp/shots`.
- `l3d-tool img-changes` finds the frames where a screen region changes. On
  the HUD counters this gives the release times; on a lemming it gives the
  game ticks.
- `l3d-tool img-blobs` finds lemming sprites (by colour or against a
  background frame) and prints their positions. `img-montage` makes
  contact sheets for inspection.
- `l3d-tool level-map` prints a level's block layers, giving the geometry
  the lemmings walk on; `--steel` marks steel blocks as `S`.

Screen distances are turned into grid units with the verified projection in
[camera.md](camera.md): focal length about 503 px at 640×480, with the
horizon near row 150. Preset camera positions come from the level header.
Because the focal length is only known to about ±2%, speeds derived from
screen motion carry that uncertainty. Counts and timings don't.

**HUD counters (verified):** "IN" is the number of lemmings still to be
saved. It counts down when a lemming enters the exit. "OUT" is the number of
lemmings currently alive in the level. It goes up at each release and down
at each death.

## Coordinates and timing

- **Positions** are fixed point, with 256 sub-units per grid unit (`SUB`).
  The point tracked is the lemming's feet.
- **Simulation rate: 14 ticks per second (verified, ±1%).** Lemming sprites
  and positions change in discrete steps. In dense captures (about 60 frames
  per second) of walking lemmings, 92 changes took 6.55 s, which is 71.2 ms
  per tick. The release intervals below fit 71.4–71.8 ms per tick. The
  game's clock runs in real time: 1.00 s per displayed second over 12 s.
  14 Hz is 70 Hz VGA refresh divided by 5, which may be the underlying
  timer. The implementation runs at 14 ticks per second.
- **On slow machines the game slows down (verified).** Each pass of the
  original's main loop draws one frame and runs at most one tick, once 1/14 s
  has passed; unused time carries over, but missed ticks are never made up.
  So the game runs at the lower of 14 ticks/s and the frame rate. Measured
  in DOSBox-X on Practice "Blocker" at fixed CPU speeds: at max, 60000 and
  30000 cycles (about 60, 37 and 18 frames/s) it ticked 14 times a second
  with a real-time clock; at 15000 cycles (about 8.5–9 frames/s) and 8000
  (about 4.4) it ticked once per frame, and the clock, the release interval
  and walking all slowed to 0.59 and 0.31 of real time. The lemming's steps
  were identical at every speed, only further apart. On the PCs of 1995,
  heavier views will often have dropped below 14 frames/s, so the game
  will often have run slower than its design speed; 14 ticks/s is that
  design speed.

## Collision

- **Solid geometry** is the block shapes exactly as the renderer draws them:
  cubes clipped to their segment span, ramps, pyramids, corners and
  deflectors (`world::inside_shape`). Blocks flagged "not solid to lemmings"
  are ignored.
- **Ground plane** at y = 1, the top of layer 0. Inside a land polygon it is
  land; elsewhere it is water, unless the level flag "bottom is solid" is set.
  Verified: on the Practice levels, walkers that walk off the land die (OUT
  goes down).

## Release

**The hatch opens first (observed by the owner).** A level starts with its
hatches closed; they swing open, and only then does the first lemming drop.
The opening time is unmeasured: ours opens the doors over the first 10
ticks and drops the first lemming on the 11th (stored solutions count their
ticks from then).

**Interval: `101 − rate` ticks (verified).** Releases were timed from the
OUT counter:

| Rate | Measured interval | `(101 − rate)` ticks at 14 Hz | Sample |
|---|---|---|---|
| 99 | 0.143 s | 0.143 s | 58 releases, Fun 1 |
| 89 | 0.862 s | 0.857 s | 13 intervals, Fun 1 |
| 80 | 1.500 s | 1.500 s | 7 intervals, Fun 1 |
| 50 | 3.661 s (±0.004) | 3.643 s | 14 intervals, Practice "Basher" |

The original Lemmings formula assumed before (`(99 − rate)/2 + 4` frames at
17 Hz) is **wrong** for L3D: it gives 0.79 s at rate 80.

**− and + (verified):** the panel shows two numbers under the buttons: the
level's release rate on the left and the current rate on the right. +
raises the current rate up to 99. − lowers it, but never below the level's
rate. With the button held, the value changes very quickly: from 80 to 99 in
under 0.5 s while paused, and 12 steps in a 150 ms hold. A press shorter
than about 120 ms changed nothing. A press takes effect while the game is
paused.

**Direction (verified for all four rotations):** an unrotated entrance
releases towards **−Z**, and each rotation step turns the direction
−Z → +X → +Z → −X. [L3DEdit] says +Z → +X → −Z → −X, which is right for
rotations 1 and 3 but **wrong** for 0 and 2.

- Rotation 0 → −Z: **verified** on two levels. Practice "Rope Slide"
  (`LEVEL.096`, hatch (20,7,23)), camera 1 facing +X (screen left is −Z):
  each lemming appeared under the hatch at screen x ≈ 379 and walked
  straight to the left at about 48 px/s, onto the rope slide that runs
  towards −Z. Tricky 1 "Jelly Climber" (`LEVEL.020`, hatch (15,3,30) at the
  +Z end of a path), camera 1 facing +X: new lemmings dropped at screen
  x ≈ 449 and walked left (−Z) along the path, 14 px per 0.5 s.
- Rotation 1 → +X: **verified** on Fun 1 (`LEVEL.000`, hatch (3,2,16)).
  Camera 1 faces +Z, so +X is screen left. The lemmings walk out to the
  left, along the hatch's row, onto the ramp at x = 6.
- Rotation 2 → +Z: **verified** on Practice "Turner" (`LEVEL.081`, hatch
  (19,2,8) on a path along x = 19). Camera 2 faces −X, so +Z is screen left:
  every lemming came in from the screen right (z = 8 side) and walked left
  to the junction at z = 13. Camera 3, at the +Z end looking −Z, saw them
  walk towards the camera.
- Rotation 3 → −X: **verified** on Practice 1, 3, 5, 6, 8 and 9
  (`LEVEL.080`/`082`/`084`/`085`/`087`/`088`). Lemmings walk from the hatch
  towards the exit at x = 14.

**Implemented** as clockwise steps from −Z.

**Release point (partly verified):** the lemming drops from the hatch and
walks along the centre line of the hatch's row. On the Practice paths, the
screen speeds of walkers seen from camera 1 (z = 20.5) and camera 3
(z = 5.5) on the same path put the path at z = 13.49. That is the cell
centre, 13.5, and the result doesn't depend on the focal length. The
position along the release direction was not measured.

**Release height (verified within a quarter unit):** the lemming starts in
the bottom quarter of the hatch's cell and falls straight down, without the
forward drift of a lemming walking off an edge. Measured on a changed
Practice "Blocker" (2026-11-04) by moving the hatch up and the floor under
it: hatch cell bottom 3 units above the floor stunned, 4 units splatted,
3¾ (a quarter-unit floor) survived; the owner saw Tricky 19 "Stilt
Walkers"' drop (cell bottom 2.75 above its landing) not stun. With the
stun height between 2¾ and 3 and splats from 4, the start lies at or above
the cell bottom and below a quarter unit over it; ours takes ⅛. The fall is
taken to be straight (inferred): on Mayhem 5 "The Prisoner" a hatch sits above the diagonal of
a deflector, and in the original its lemmings fall past the deflector's top
to the ground (recorded) where a drifting fall from the lower start lands
on it.

## Movement

| Quantity | Value | Status |
|---|---|---|
| Walking speed | 1/32 unit per tick (0.4375 units/s) | **verified ±3%** (implemented) |
| Falling speed | grows by 8 sub-units per tick each tick (8, 16, … 56), then ¼ unit (64) per tick; for the first 12 ticks the lemming drifts on at walking speed (8 per tick, 0.375 units in all), then drops straight down | **measured** tick by tick (Practice "Trampoline", lemmings walking off the cube, four identical falls; the cap could be 60–64). An earlier coarse estimate was 1/6 unit per tick for 4 ticks, then ¼ |
| Fall height that splats | 4 units or more | **observed** (implemented: 4 or more, as in [LOAP]). **Verified with a changed level** (Practice "Miner" with a block added where the lemmings land off the tower, in a copy of the CD; see the navigation notes): landing 3¾ units down they lived and were saved, 4 units down they all died. A gap cut in Fun 2's ramp (cells (11,10–11,17) removed, a 6-unit drop) killed every lemming. **Verified with a level built for it** (Practice "Miner" changed: the walkway lowered to 4, a 45° ramp up to 5, then a sheer 4-unit drop to the path): every lemming walking off the ramp's top edge burst on landing, none were saved, so ramps are not measured lower. The owner saw lemmings survive dropping through a *digger's* hole in Fun 2; ours explains it (inferred): those inside the shaft while the digger is still working fall only from its floor when it breaks through (3 units there); those arriving after it opens fall 4 and die. Fun 4 "It's a Run Around": lemmings falling 4 units (9 → 5) through a hole dug in the castle top on the hatch side die, those falling 3 on the east side live (owner's observation). In Practice "Miner" lemmings falling out of a miner's tunnel after four or two blocks survived (stunned), after one block died (owner's observation): with ours a quarter unit lower per block, falls of 3¼ and 3¾ survived and 4 killed |
| Fall height that stuns | Shorter falls that still go far leave the lemming lying on its back for a short time; then it gets up and walks on. Practice "Miner", lemmings falling out of a miner's tunnel where it left the tower (owner's observation; heights with ours a quarter unit lower per block): after two, four and five blocks (falls of 3¾, 3¼ and 3 units) they were stunned, after six (2¾) they walked on. **Verified with a changed level** (Practice "Blocker" with a 3-cell platform under a raised hatch, lemmings walking off its end onto the path, camera beside the drop, 2026-11-04): a 2¾-unit fall walked on, 3 and 3¼ units stunned. Falls out of the hatch count alike, measured from the release height (see "Release point"): Tricky 19 "Stilt Walkers"' hatch drop of about 2.8 units does not stun (owner) | **observed**; implemented: falls of 3 units or more (as in [LOAP]), lying 28 ticks (2 s; the time is ours), drawn lying still on its back (the first frame of cells 429–443; owner: no animation). A no-splat block doesn't stun either (ours) |
| Highest step climbed without turning | ¼ unit | **verified with a changed level** (Practice "Mud", mud filled in, a slab across the path, 2026-10-25): walkers climbed a ¼-unit slab and turned at a ½-unit one. Walkers climb builder steps of ¼. Steps of 1 and 2 units turn them around; ½ turned a builder back at a wall (2026-10-23). Walkers coming up a 22.5° slope step onto a ledge ¼ above the slope's top without turning (**verified with a changed level**, 2026-10-23); ours looks only at the next step while going up a slope, and allows 1/32 over ¼ for the thin edge our sloped cells keep |
| Largest drop stepped down without falling | ¼ unit | provisional |
| Headroom needed to walk | ½ unit | **verified with a changed level** (the same, a cube hanging over the path): walkers walked under it with ½ unit of headroom and turned with ¼. With ¼ they walked in under the cube until their centre reached its cell's edge, as under a 45° overhang, before turning: terrain is a wall only where it reaches down to step height (implemented) |
| Climbing speed | about 0.04 unit per tick (≈0.6 units/s) | **rough** (implemented: 1/25 per tick) |

How each value was measured:

- **Walking speed.** On Practice "Basher" (camera 1, path 7 units away), a
  walker tracked for 11 s moved 31.1 px/s, which is 2.22 px per tick or
  0.0309 units per tick. On Fun 1 at rate 89, walkers spaced 12 ticks
  apart were 24.0 px apart at 8 units' depth: 0.0318 units per tick. Both
  agree with 1/32 (8 sub-units) per tick to within the focal-length
  uncertainty.
- **Falling.** On Practice "Floater" (camera 3), a walker stepped off the
  slab at y = 7¼, x = 20 and fell 6¼ units to the ground at 10.4 units'
  depth. That took about 25 ticks. The feet moved 7–9 px per tick for the
  first four ticks, then a steady 12–13 px per tick (0.26 units per tick).
- **Splat.** Lemmings died with a burst of blue fragments after falling
  6¼ units (Practice "Floater") and 4¼ units (Practice "Miner", from
  y = 5¼). A climber on Practice "Climber" dropped 2 units off each of two
  walls and was then saved. Falls of 1 unit (hatch on "Basher") and
  1½ units (hatch on "Bomber") were survived.
- **Turning.** Walkers turn around at a 1-unit crate (Practice "Basher") and
  at a 2-unit wall (Practice "Climber").

- **Headings:** lemmings walk along one of the four axis directions. A wall,
  meaning a step higher than the step limit or no headroom, turns them around
  (180°).

- **Ceilings.** A walker under a sloping ceiling walks on until its head
  would touch it: **verified with a changed level** (Taxing 12 "Team Work"
  copied into a Practice slot, a cube in the lane with an upside-down 45° ramp
  on top, its underside towards the lemmings, 2026-10-22): a climber that
  climbed the cube walked in under the ramp to about the middle of the cell,
  where the underside is half a unit up, turned, and dropped back off the
  edge. Ours turns a walker where its head would touch on its next step, while
  a wall reaching down to step height turns it a quarter unit (its reach)
  before.

## Exits

A walker enters an exit block (id 1) when it walks into the block through its
doorway, also from a path up to a step (¼ unit) below the exit's floor
(provisional: Taxing 4 "Poles Apart" has such an approach). A lemming bouncing on trampolines enters too when a hop carries it into the block through its doorway (inferred: Tricky 2 "Which Exit?" [LemWiki] [LU3DWalk]). So does a climber whose feet reach the doorway of an exit standing on top of the wall it climbs, without climbing the exit block (**verified with a changed level**, 2026-10-25: Practice "Climber" with an exit block on its first wall, door facing the lemmings, played by the original's own demo; the climbers went in one after another at the top of the wall; a video of Tricky 1 "Jelly Climber" seen by the owner saves its lemmings this way). A basher that cuts through a crate standing right in front of a doorway walks on into the exit, and the lemmings behind it follow (**verified with a changed level**, the same day: Practice "Basher" with an exit block behind its crate; ours does the same). The doorway is the block's +Z face turned with the block's rotation
[L3DEdit], one quarter turn per step: rotation 0 → +Z, 1 → +X, 2 → −Z,
3 → −X. **Verified for all four rotations** (the same turning order as the
entrance's release direction, but starting from +Z instead of −Z):

- Rotation 0 → +Z: Taxing 1 "Spaghetti Junction" (`LEVEL.040`), exit house
  (8,1,7). Camera 4 (looking −Z from z = 14.5) shows the house door head-on,
  with the path leading up to it from the +Z side.
- Rotation 1 → +X: on the Practice levels the exit (14,1,13) has rotation 1.
  Its house door faces +X (camera 4, looking −X, sees the door head-on). A
  climber walking −X along the path was saved there, entering through that
  face.
- Rotation 2 → −Z: Fun 3 "The Bean Machine" (`LEVEL.002`), exit (8,5,22) on
  top of a cake. Camera 4 (looking +Z from z = 15.5, x = 8.5) shows the
  doorway in the cake's −Z side, facing the camera.
- Rotation 3 → −X: Practice "One Way" (`LEVEL.093`), exit house (21,1,13);
  camera 2 (looking −Z) shows its door on the −X face.

Only the rotation-1 case was confirmed by a lemming being saved through the
door; the others are seen in the graphics.

**Corroborated by the level data.** `l3d-tool level N` prints which side
neighbours of each exit are empty. Over all 100 levels, exits with exactly
one open side mostly have it on the predicted face: rotation 0 → +Z (17
of 17), 1 → +X (39 of 41), 2 → −Z (7 of 7), 3 → −X (10 of 11). The
exceptions (`LEVEL.009` and `LEVEL.027`: rotation 1 with only −X open; `LEVEL.012`: rotation 3 with only +X open;
`LEVEL.011` and `LEVEL.064`: rotation 2 with +X, −X and +Z open but −Z
blocked) were not examined; the blocking neighbour may be a non-solid or
decorative block. Exits drawn as flat pads (Tricky 1, `LEVEL.020`) show no door.

## Skills

Skill ids follow the skill-panel order: blocker, turner, bomber, builder,
basher, miner, digger, climber, floater. Evidence: [L3DEdit] says the ids
follow the panel, and the Practice level titles (`LEVEL.080`–`088`) run in
the same order. **Verified** in game: the panel icons run in this order, and
the Practice menu's first nine items are these skills.

**Assigning (verified):** select the skill icon (this works while paused),
then click a lemming while the game runs. Clicks on a paused game didn't
assign.

**Switching skills.** A lemming at work as a digger, builder, basher or
miner takes another of those four in place of the one it has, as in the 2D
games; it cannot be given the one it already has. A digger given a builder
walks along the floor of its hole to the far edge of its cell and builds
from there (**verified with a changed level**, 2026-10-24: switched at a
platform's last cell after a quarter was dug, it walked to the edge and its
staircase began out over the drop; the owner saw the same on Mayhem 1. An
earlier run in the middle of a platform, read as "builds where it stands",
fits this too: there the first brick met the hole's far wall). The cracks of a segment the digger was part way through stay on the block (owner's observation), and a digger later set to work there carries on from them (inferred). The published solution of Mayhem 1 "The Five Arches" [XeyeWalk]
makes a digger a builder too; with ½-unit bricks our simulation of it no
longer saves the 78 needed (open). Implemented as such; a basher or miner
switched to starts where it stands (ours). Blockers and turners are given
to walkers and builders (below), and to diggers, bashers and miners at work,
which stop and stand where they are (the owner: a miner takes a turner in the
original; the other four combinations and where the lemming then stands are
provisional), but not the reverse: a blocker or a turner given a miner, basher or digger
stayed as it was and the count did not drop (**verified with a changed
level**, 2026-10-23). A builder that has laid its last
brick, or is shrugging, can be given more bricks (provisional, as in the 2D
games; otherwise only a few ticks between its last brick and stepping off
the staircase allow it, while Fun 10 "Castle Lemmalot" needs it).

**A miner takes a turner, but not where it stands (owner, Fun 18 "Corkscrew
Digger", 2026-10-25).** Between blocks, walking down the cell it has carved,
it takes it as a walker does: it stands at the end of that cell, in front of
the next block. While cracking a block it walks on and becomes the turner at
the first cell edge it reaches after passing a cell's middle: from the top,
or after one block, it walks over the cracked block and turns at that
block's far edge. Deeper down, where it cannot walk on, it turns round, walks
back and stands at the edge behind it, pointing to the other side than the
one chosen: the side stays relative to the lemming. The cracks it made stay
on the block.
Ours does exactly this; diggers and bashers given a turner were not tried.

**A turner takes two clicks (verified).** The first click on a lemming (with
the turner selected) puts a white arrow over it; the lemming keeps walking
and the arrow follows it. A second click, with the pointer moved to one side
of the lemming, makes it a turner where it then stands. On Fun 1 (camera 3,
looking +Z), a second click about 50 px to the screen left of the lemming
made the following walkers turn towards screen left (+X). Which side gives
which turn in general was not tested further.

**A builder takes a turner (verified with a changed level, 2026-10-24).**
Given both clicks while building over a drop, it stopped laying bricks and
stood as a turner at the end of its unfinished staircase; it did not walk on
or fall, and the turner count dropped by one. The owner confirmed it on Fun 9
"Castle Lemmalot" after 2, 4 and 6 bricks: the builder stood as a turner at
the end of its last step, and walkers coming up the staircase were sent
sideways off it. After 3 bricks the turner was ignored, repeatedly, and not
used up. The turner is taken as soon as the 4th brick is laid,
before the builder climbs onto it, and the builder then stands at that
step's end. A builder starts at its cell's centre and each brick takes it
half a unit on, so after an even count its step ends at a cell's centre and
after an odd one on an edge; the implementation takes the turner only where
the step it stands on or climbs ends nearer a cell's centre than its edge, and
moves it to that end (inferred from the counts; a builder that started at an
edge was not tried).

A builder that reaches a turner is turned like a walker (owner, Fun 9,
2026-10-24): a turner stood at the far end of a block, and a builder set to
work in the cell before stopped after 2 bricks, half a unit above the turner,
and walked off the turner's way; the walkers following it climbed the 2 steps
and were turned there too. So a turner reaches walkers up to half a unit
above it. Ours turns a builder at the end of a step that ends at the turner's
centre.

Blockers act the same with builders (**verified** by the owner on Fun 13
"Tower of Stone", 2026-10-24): ours gives a blocker to a builder under the same rule,
standing it at its step's end, and turns a builder back when its next step
would reach a blocker no more than half a unit below or above. Walkers half a
unit above a blocker are turned back too, as by a turner (**verified** by the
owner, 2026-10-24: walkers 2 steps up a staircase over a blocker on the
ground turned back). A walker climbing a
staircase towards a blocker standing on it is turned back as it reaches the
start of the blocker's step, sharing that step with it for a single frame
(owner, Fun 13, 2026-10-24); ours turns it there too. A builder stopped at
the end of a step stands on the far edge of its newest brick and does not
fall (ours once let one heading +X or +Z drop off it, as the edge counted as
off the brick).

A walker that catches up with a
builder still building walks past it and off the staircase's unfinished end
(same test, release rate 50); it is not turned back.

Terrain is changed one quarter-height segment at a time. The basher and the
digger were seen to remove segments across a whole cell at once. Steel stops the
basher and the bomber's blast (**verified with changed levels**,
2026-11-26): in the Practice "Basher" demo with the crate's block given the
steel flag, the basher walked up to it and turned back, with no cracks or
pieces, and the crate stayed whole; in the Practice "Bomber" demo with both
blocks of its wall given the flag, the blast holed the path under the bomber
as usual and left the wall whole. Ours does the same, and never removes
steel; the miner at steel is untested. None of the levels
reachable so far (level 1 of each rating, Fun 2 and 3, the Practice levels)
puts a basher, miner or digger next to steel: their only steel cells
(`level-map --steel`) are the entrance and exit blocks, which are flagged
steel, and solid blocks around the exits (the Practice exit house; invisible
block 4 under the trees by the Fun 2 exit). Testing it needs a later level code.

Invisible blocks (ids 3 and 4) that are not flagged steel are bashed like
any other, but the original draws no cracks on them while they are cut
(**observed by the owner**, Tricky 9 "Land Ahoy", 2026-10-26: the ring of
invisible block 4 around the exit, which turns walkers away from the exit
flags, was bashed through and the lemmings walked into the exit). Ours
draws no cracks on them either.

| Skill | Behaviour | Status |
|---|---|---|
| Blocker | Stands still. A walker turns around when its centre comes within about ½ unit of the blocker's centre, measured along the walker's path. The width of the area across the path is not measured. A walker already that close when the blocker starts turns around too if it is heading towards it (observed: a blocker set in a tight pack at release rate 99 on Practice "Blocker" turned back the lemmings right behind it; none walked through). | **turn distance verified: 0.48 ± 0.05 unit** (implemented: a 0.48-unit square) |
| Turner | Stands still and keeps standing after turning walkers. It points one arm sideways, and walkers that reach it leave in the direction the arm points. Seen close up and side-on (**verified**, Taxing 12 "Team Work" changed with `cdcopy`, 2026-10-25, walkers sent towards the camera): it stands turned round to face the walkers coming up behind it, the ¾ view of sprite cells 37–43, with one hand held straight out towards them and the other on its belly, its head turning between looking away and looking the way it sends them. Ours, sending them the same way, draws the same cells. A turner assigned while walking +Z pointed +X, and walkers arriving along +Z were sent to +X: the turner's own left. Walkers arriving from other directions were not tested. | **verified for one heading** (implemented: the second click picks the side, as seen on screen, and walkers leave a quarter turn that way; Practice "Turner" needs the turner's right, −X, so both sides must be possible. A walker turns as it crosses the centre of the turner's cell, ahead of the turner standing at the cell's edge (owner's observation in Practice "Turner"; **measured side-on** on a changed "Team Work", 2026-10-25: walkers left along a line half a unit before the standing turner, within a tenth of a unit of ours); the turner turns walkers from the moment it is given, while it still walks on to the edge. A walker already past the centre at that moment walks on and is lost, and no walker ever turns at the cell's end, so all leave along its middle (owner, measured in the original's Practice "Turner" at release rate 99: the first lemming made a turner, its followers all left in single file along the middle of the path; made a turner after the next one had crossed the middle, that one walked on). A lemming that lands from a fall past the centre of a turner's cell is turned where it lands (measured on a test level made with cdcopy, 2026-10-14: hatch lemmings land about ¼ unit past the centre of the stand cell below; with the first one made a turner, which walked on to the cell's edge, each later one turned on its landing spot and none walked past). A lemming landing before the centre walks on and turns at the centre (**verified with a changed level**, 2026-11-26: Practice "Turner" with the lane raised ¾ unit up to the turning cell, the first lemming made a turner after dropping into it; the later ones landed about a fifth of a unit into the cell and turned midway between the drop and the turner); ours does the same. A walker that a deflector has just turned exactly at the centre is turned again by a turner in the same cell, if it now goes the turner's way (**verified with a changed level**, 2026-10-23: Taxing 12 "Team Work" with its lane cleared, the first lemming made a turner just after the lane's deflector had turned it, so that it stood at the edge of the deflector's cell; every later lemming, turned by the deflector, was turned by the turner and paced in that cell, none walked on); the owner saw the same on Fun 1 "Take a Dive", 2026-10-24, with a turner just past its first deflector pointing back into it: all 79 later lemmings stood stacked in one spot, and ours matched. Two turners can stand in one cell, each turning the walkers going its own way (**verified with a changed level**, 2026-10-23: a second hatch at the far end of the same lane, the first lemming from each side made a turner in the cell where they met; both stood, at its two edges, and each turned the walkers from its side). Ours also turns again a walker that another turner has just turned at the centre, so two turners in one cell can pass a walker back and forth (**verified with a changed level**, 2026-11-23: Practice "Turner" with a second turner given in the first one's cell, pointing back at it; walkers meeting the pair were passed back and forth at the centre and trapped). A turner standing at the high edge of a slope, at a whole-unit height, turns the walkers coming up the slope in its cell (**verified with a changed level**, 2026-10-23: lemmings from a second hatch walked −X up two 22.5° cells onto a platform; the first made a turner at the top of the slope, the later ones turned at the cell's centre and none reached the platform). Only walkers going the way the turner was walking when it was given are turned; walkers meeting it from any other side pass unaffected (owner)) |
| Bomber | A countdown 5…1 over the lemming's head, each digit for about 8 ticks (0.57 s). After about 10 more ticks the lemming swells and explodes, about 3.6 s after assignment. The blast left a hole roughly one cell long in the 1-unit path blocks. | **timing verified ±1 tick per digit**; blast shape rough (implemented: 50-tick fuse; for the last 10 ticks a bomber on its feet stands still, holding its nose and swelling, owner's observation; the blast removes, for a walker, its own column from ¼ unit below its feet to ½ unit above, and the four columns beside it (ahead, behind and to either side; not the diagonal ones) from its feet up as far, so that a path ahead or behind is not holed but a wall there is; for a climber, the wall cell it climbs from ¼ below its feet to ¾ above, and the wall cells either side of it from its feet up as far (**verified on Practice "Bomber"**, side-on, 2026-10-24: a bomber swelling well over half a unit short of the wall took the wall from its feet up and the path under itself, leaving the wall's top floating; ours, which then took only the cell just ahead, made the level need a bomber timed to a fourteenth of a second, and the owner found the original much more forgiving) (**verified**, face-on to a 2-cell wall: a bomber pressed against it took the wall cell from 1¾ to 2½ and left the neighbouring wall cell whole; climbers with their feet at about 2¼ and 3¼ took their wall cell from 2 to 3 and 3 to 4 and the neighbouring one from 2¼ to 3 and 3¼ to 4; a climber just below the second stayed on the wall and walked on from the ledge left in the hole) (**verified**, side-on with a stone wall beside the path: a bomber on the floor took the floor's top quarter and the stone's lower half; one on a quarter-unit slab took the slab and the stone from 2¼ to 2¾, leaving the stone's bottom quarter). **Verified with changed levels** (Taxing 12 "Team Work", 2026-10-23, side-on; bombers exploding about two thirds of the way through a cell): walking along X with cubes beside the path and a slab along it, the blast took the cubes on both sides level with it and the slab cell under it, not the slab cell ahead nor the cubes diagonally beyond; walking along Z it took a row across X. The owner saw the same on Mayhem 1: a bomber on the path just before a crate's supporting cube left the cube whole (ours, then a 1-unit circle, had taken it). **Verified with changed levels**: on Taxing 12 "Team Work" (2026-10-23) a climber made a bomber on a 1-unit platform left a hole one cell long and ¼ unit deep (one segment) under it; on Practice "One Way" (2026-10-16) a wall beside a bomber lost roughly its lower half, the top half staying above, and the path under the bomber was not holed through). A shaped block whose top lies in the band is shaved flat there and keeps its slopes below the cut, as for the digger. One whose bottom lies in the band, with its top above it, keeps its shape above the band, cut off flat underneath (ours, **unverified**: it had been squeezed into the segments left, a ramp blasted at its foot turning shallower, owner's report from LEVEL.000 "Take a Dive"). **Verified with a changed level** (Practice "Trampoline" with a stone hill of 45° ramps and cubes on a lane without pads, bombers clicked onto lemmings on the hill, seen side-on): the blasts left flat steps with vertical faces and never a shallower slope; ours had squeezed what was left of a ramp into a slope of the remaining height (owner's report from Fun 6 "It's a Blast")). Blasts never break one-way blocks, not even from the side they can be bashed through: **verified with a changed level** (Practice "One Way" with walkers boxed into one cell between a one-way block and an ordinary cube). There the cube lost only its lower half, about from the bomber's feet to ½ unit above, and the stone path under the bomber was not holed; ours removes the whole cube (open question). Half-unit-high 45° prisms (shape 7) beside a bomber on the floor go whole, whichever way they are turned, even one whose solid half only touches the bomber's cell at a corner; those diagonal to it stay (**verified with a changed level**, 2026-12-17: Practice "Bomber" with its lane lowered to the floor and lined on both sides with such prisms, camera 1 moved to look down the lane, a bomber given through Hi-Light; the original and ours left the same gap, the two prisms beside the bomber's cell, after the owner saw a crate run of The Arena blown away so) |
| Builder | Lays thin bricks, each **½ unit** long in the walking direction and **¼ unit** higher than the last, end to end, the first starting at its feet, climbing onto each. One assignment laid **6 bricks**, one every **25 ± 1 ticks** (1.8 s). After the last brick the builder stands on it for about 15 ticks (1.1 s), then walks along it and off its end, falling about 33 ticks after it stepped onto it. A builder given more bricks before it falls, while it stands there or walks along that brick, walks on to the brick's end and builds the next staircase from there; once falling it takes none. **Verified with a changed level** (Taxing 12 "Team Work" copied into a Practice slot, its lane cleared, one lemming, two builders, the lemming highlighted and the builder icon clicked at chosen times, its position tracked by the highlight arrow, 2026-10-22): second builders at 0.9 s and 2.1 s after the last step up gave a second staircase from the first one's end; one at 2.5 s, as it fell, gave none. Brick width across the path is not measured. **Measured with a changed level** (the same lane, a column of three cubes at x = 19 as a reference in the lemmings' plane, a side-on camera at 46 px a unit there, 2026-10-23): a builder given at x = 13.2 walked to 13.5 and stood 8 ticks; twelve bricks (one re-arm) ran from 13.49 to 18.50 over the first ten, 0.50 a brick, rising 0.249 a brick; the eleventh ended at the column, and at the twelfth the builder stepped onto the column's top, level with that brick's, and stood there before walking on. With the column ¼ higher (½ above the eleventh brick) it stood about a second at the column, then turned and walked back down. Under a ceiling (cubes at y = 4 over the staircase's end, 2026-10-23) the last brick laid lay half a unit below the ceiling; the next, which would have left a quarter unit, was not laid, and the builder stood under the ceiling about two seconds, then turned and walked back down. | **verified: count, timing, rise, run and start** (implemented: 6 bricks, 25 ticks each, ¼ up and ½ forward; a builder standing less than 1/16 above a segment line (the thin edge of a ramp) lays its bricks from the line, so that walkers can step onto the first (Fun 10's published staircase starts at a ramp's foot). No brick ever lies on another (ours; owner's report of a step two bricks high): a builder given more while it still has bricks carries on with the same staircase, its bricks topped up; one given more on its last brick walks, as a walker, to that brick's end even from the brick's back edge, where it stands after stepping onto it. Each brick starts at the builder's feet, so a builder at a block's edge leaves no gap that walkers drop through (the published routes of Taxing 19 "Lemmtris" and Tricky 14 "Chocolate Drop" have followers cross that way; ours started ⅛ unit ahead and they all fell). Bricks are free-standing slabs, not grid segments: ½ unit long, ¼ thick, 1 unit wide (width unmeasured), drawn as thin horizontal planes at their tops with nothing vertical, as the original draws them (owner's observation), showing tile 40 of the level's texture set (wooden planks in a light frame) with the planks lying across the way the builder went (owner's comparison; seen best from the lemming view). Bricks are floors only: a walker meeting one side-on steps onto it if its top is within a step's height, otherwise passes under it, and never turns round at a staircase (owner's recollection: from the wrong side, walkers step onto the lowest step and off again). A walker whose next step would take it up onto a brick with too little headroom over it does not take the step: it walks on at its own height, under that brick, and falls off the end of the brick it is on (**observed** by the owner on Mayhem 1, the original beside ours, 2026-10-24: lemmings coming up a staircase whose last brick lay under a stone overhang refused that brick and fell, every time; ours had turned them back). A brick over terrain that reaches no higher than its top (a brick level with a crate's lid) is laid at full length, and the builder climbs onto it and builds on (**observed** by the owner on Mayhem 1, the original beside ours, 2026-10-23: the brick lay visibly on the crate and the builder laid one more from it; ours had stopped). A brick that would run into terrain rising above its top is cut short at it and laid, even where the builder's head would not fit on it, and the builder stops; Practice "Builder" relies on the last brick meeting the platform edge. **Seen with a changed level** (Practice "Builder" with a wall across its bridge, the original's demo): the brick running into the wall was laid and the builder then walked back; whether it is exactly flush was not seen side-on) |
| Basher | Until it reaches a wall, before the first block and across gaps between blocks, the basher walks with the walking animation (owner's observation). About 7 ticks after the basher reaches a block, black cracks appear on the sides of the lower ½ unit (the two segments from its feet up): frames 0–15 of `OVERLAY.000`, mapped 1:1 onto each 64×64 face, one frame every 2 ticks, drawn only on the segments being removed, so they start by the basher's corner and spread. Exactly 32 ticks after the first crack the two segments vanish at once, leaving the top half hanging, and the next stroke's cracks begin. Bursts of 25–30 pieces of the block's texture fly out of the hole at about 1, 9, 18 and 25 ticks into a stroke: a kick upwards, out away from the block, then falling faster, gone after 6–7 ticks. Walkers then walked through the gap; the basher went back to walking after the crate. The digger shows the same cracks and pieces on the top face. | **measured** in the Practice "Basher" demo (crack timing to ±0.5 tick; the pieces' motion rough; where their shapes come from unknown: ours are small squares cut from the block's +X face tile). Implemented as measured for the basher; not yet for the digger. After its last stroke the basher walks on at once: on the tick the stroke's segments vanish it is already in the walking pose and moving into the gap (**verified**, Practice "Basher" demo recorded at 70 fps, 2026-11-26, ±1 tick); ours does the same. With more breakable wall in the next cell it walks on through its hole to that wall and bashes on, so walls thicker than a cell are bashed through; after a gap it stops: **verified with a changed level** (Taxing 12 "Team Work" copied into a Practice slot, its lane walls replaced by cubes, one basher given to the first lemming walking +X, seen side-on, 2026-10-22): two cubes in a row were both bashed and the walkers went through; with a one-cell gap between two cubes only the first was bashed, and the walkers piled up at the second; ours does the same. A stroke that leaves the top and bottom of a cell leaves a gap walkers pass through. **Verified with a changed level** (Practice "Basher" with a 45° ramp up to the crate's top in the cell before it, played by the original's own demo): the basher given on the ramp walked up it and over the crate, cutting neither; ours does the same. With a **22.5° ramp** instead (same test), the basher cut level into the ramp at its feet: a notch with a vertical face, the basher standing in it, then on into the crate at that height; ours shaves the ramp cell flat at the basher's feet, keeping its slope below; where more of the ramp lies above the stroke (a ramp's sloped top against a wall, bashed into at its foot), that stays, cut off flat underneath (ours; owner's report from Fun 15 "The M-A-Z-E": the cracks showed only the lower half, then the whole ramp went) A shaped block keeps its shape where the bash leaves part of it: a 45° ramp bashed through at its foot keeps its sloped top hanging over the gap, lemmings walking under it (**verified with a changed level**, Practice "Basher" with a 45° ramp for the crate, its high side towards the lemmings, 2026-11-01; ours had grown a new ramp up from the cut, sticking out past the old slope; the same for miners) |
| Miner | Mines a blocky tunnel, a block at a time, each block a quarter unit lower than the last: standing at the end of its block it swings while cracks spread over the block ahead (the "tile breaking" animation) and pieces of it fly out; the block then breaks, and the miner walks to its far end and mines again. Material above the tunnel at the end can stay floating in the air. Started under the "MINE HERE" sign of Practice "Miner" it mines four blocks and comes out of the tower's west side, the lemmings falling to the ground stunned (owner's observation, with screenshots; the tunnel is blocky, not a slope, with long flat treads and low risers: a side-by-side comparison showed half a unit per block far too deep) | **observed** (owner). Implemented: a stroke of 40 ticks of cracks then the walk across the block (32 ticks), 72 ticks in all (**verified with a changed level**, Taxing 12 "Team Work" copied into a Practice slot with a 5×2-cell platform 2 high on the lane, a climber given a miner on top, 2026-10-23: four blocks broke 5.10, 5.13 and 5.18 s apart, the walk across each about 2.2 s, debris bursts about 0.6 s apart; a quarter unit down and about a cell on per block, as ours; an earlier rough measurement of one block about every 3.5 s is superseded). The block ahead is cleared from a quarter unit below the feet (feet rounded to a quarter unit) up to half a unit above the feet (a walker's headroom: from the plank on the tower in Practice "Miner" the fourth block leaves ground above the tunnel, owner's observation); the miner steps the quarter unit down into it and walks to its far edge. It stops at steel, at a one-way block facing the other way, when nothing is left to remove, and at the level bottom; out in the open it falls. The miner stands a quarter unit before the end of its block (about half its width, so that it is in front of the block it mines; owner's observation), and after each break walks exactly a unit on, to the same place in the broken block. A miner set to work further back walks there first. A miner given halfway up a slope rising into a block mines on from the slope's top, block after block (**verified with a changed level**, the Team Work lane with a ramp at x = 15 rising into a 1-high platform, 2026-10-23); ours steps down into each broken block from up to half a unit above its floor (its feet raised on the slope) and falls only from higher. From the sign in Practice "Miner" ours mines four blocks (5¼ → 4¼) and falls 3¼ units to the ground; after two blocks 3¾, after one 4. In the original the first two of these stun and the last kills (owner's observation), which puts the splat height at about 4 units (Fun 2's published route needs a 4-unit drop survived, so ours splats above 4). An earlier reading of the Practice demo, "about 1:1 on average", is superseded |
| Digger | A digger given where it can dig nothing (steel) walks straight on, the skill used up (**verified with a changed level**, 2026-10-24: on a steel lane the count dropped and stayed down, and the lemming never stopped). Removes the top ¼-unit segment of the **whole cell** under it at once, after a crack animation, every 3.0 s (± 0.1 s; 42 ticks), the first one period after the assignment: through Practice "Digger"'s bridge seen side-on, quarters went at 2.9, 5.6, 8.6 and 11.9 s, then it fell; the level clock ran at real time. Lemmings walking onto the hole dropped into the pit and went down with the digger. | **measured** (implemented: one segment every 42 ticks; the cracks spread over the segment's sides and top over those 40 ticks, and four bursts of pieces of the block's top texture fly up and out around the digger's feet (owner: it throws debris; ours, after the basher's). A shaped block is shaved off flat and keeps its slopes below the cut: digging never adds material. **Observed** in Fun 2 "That's Right" (its ramp is a beam of a ramp over an upside-down wedge in each column; owner's comparison with ours): a dug ramp keeps its slope below a flat cut, and in the wedge under it the cut lowers its flat top while the sloped underside stays; where the underside leaves nothing under the digger, about halfway through, it falls, and the rest stays as a ledge that shortens the followers' fall. Ours cuts a ramp level with the digger's feet first (to the quarter), then a quarter per dig) |
| Climber | Climbs vertical walls at about 0.6 units/s, then walks over the top and drops off the far side like a walker (2-unit drops survived). A climber reaching the top of a wall with no room there for its body (a block ¼ unit above the top) lets go and falls back on its own side, never climbing the wall above the gap (**verified with a changed level**, 2026-10-25: Practice "Climber" with such a block on its first wall, played by the original's own demo; ours had climbed straight past the gap). A climber whose head meets a ceiling on the way up lets go and falls back, turned round (**verified with a changed level**, 2026-11-26: Practice "Climber" with a ¼-unit slab jutting from the top of its second wall over the climbers' side, played by the original's own demo; the climbers came off the wall under it one after another and none reached the exit before the demo's nuke; which way they walked off was not seen; ours drops them and none are saved). The skill is permanent: one climber climbed both walls on Practice "Climber". A climbing lemming takes no digger: nothing happens and the skill is not used up (owner, "Candyland Climber", whose way through is a climber blown up on the cane, opening it for the next). Bomber and floater can be given while climbing. | **verified** (speed rough; bomber and floater while climbing implemented, not checked). Implemented as well (provisional): no other skill while climbing; a climber reaches the top only once its whole body has room there; climbers climb only walls reaching down to their feet and turn like walkers at an overhang (terrain only: bricks are no ceiling, **verified with a changed level**, Practice "Climber" with a raised start platform: a builder at the platform's edge laid its first brick out over the lane, and a climber climbed the platform's face straight past it onto the top; ours had let go under the brick, which blocked Taxing 12 "Team Work"); a climber with a skill pending (basher, miner, blocker, turner) takes the skill up at a wall instead of climbing it (inferred: Tricky 3 "This Is the Army" [LU3DWalk] has a climber mine through a wall it walks up to) |
| Floater | Falls normally at first; the umbrella opened about 7 ticks (0.5 s) and about 1½ units into the fall. It then falls at **1/32 unit per tick** (0.45 units/s, the walking speed) and survived a 6¼-unit fall that kills non-floaters. | **float speed verified ±5%; survival verified for 6¼ units; opening point rough** (implemented: opens after 1½ units, then 1/32 unit per tick) |
| Nuke | Stops releases and gives every lemming a fuse, staggered by one tick each. | provisional |

### How the skills were measured

All on the Practice levels, with timed screenshot series (`burst.ps1`,
100 ms apart unless noted) started just before the assigning click. Screen
distances use the focal length of about 503 px; the depth is the distance
from the preset camera to the lemmings' row.

- **Blocker** (`LEVEL.080`, camera 1 facing −Z, path 7.5 units away, so
  67 px per unit; 150 ms frames). The blocker's sprite centre stayed at
  screen x = 426.3. Walkers coming from the hatch reversed with their
  centre at x = 388.5–394.0 (four approaches), 32–38 px short of it:
  0.48–0.56 unit. With the 2 px walking step per tick and the sprites'
  different shapes, that is 0.5 ± 0.05.
- **Turner** (`LEVEL.081`). Camera 3 sits at the +Z end of the x = 19 path
  looking −Z. The turner, assigned to a walker heading +Z, faced the camera
  with its arm out to screen right (+X). The next walkers left the path
  towards screen right. Camera 2 (looking −X) showed the same walkers turning
  at the junction towards the camera (+X) while the turner stayed put for
  more than 10 s and at least three turned walkers.
- **Builder** (`LEVEL.083`, camera 1 facing −Z, 7.5 units, 67 px per unit).
  Thin brown bricks were found by differencing against the frame before the
  click. Their tops are at screen y = 262, 239, 223, 203, 187 and 167
  (spacing 16–23 px, mean 19 px ≈ 0.28 unit) and they are 35–40 px
  (≈ 0.55 unit) long, stepping 37 px sideways each. Bricks 1–5 first
  appeared 4.4, 6.3, 8.1, 9.9 and 11.6 s after the start of the series:
  1.80 s apart, 25 ticks. The sixth brick is hidden by the builder until it
  walks off at 14.9 s. No seventh brick appeared in the next 25 s. A first
  run gave the same staircase. (The scale here was taken at the wrong depth:
  the side-on measurement against a reference column in the lemmings' own
  plane gives ½ and ¼, see the builder row.)
- **Basher** (`LEVEL.084`, camera 2, the crate at 3.5 units). The crate
  (one full cube at (20,1,13)) cracked for about 2.1–2.4 s, then its lower
  part vanished in one frame. The remaining bottom edge projects to
  y ≈ 1.4, close to the 1.5 expected for two removed segments.
- **Digger** (`LEVEL.086`, camera 1, 8.5 units, 59 px per unit). The bottom
  of the hole dropped in steps of 15–17 px (≈ ¼ unit) at about 5.7, 9.6,
  13.0 and 14.2 s into the series; the irregular spacing (crack animation,
  occlusion by the digger) gives the ±20%.
- **Miner** (`LEVEL.085`, camera 2 from the side). Two chunks were removed,
  about 3.5 s apart, each about one unit long. The near-side blocks along the
  path hide the floor of the cut, so slope and depth are not measured.
- **Floater** (`LEVEL.088`, camera 3 facing +X, the tower 10.5 units away,
  48 px per unit). A floater stepped off the slab at y = 7¼. Its feet fell
  97 → 148 px in four frames (full falling speed), and the umbrella canopy
  was first visible 0.6 s after leaving the edge, about 75 px (1½ units)
  down. The canopy top then moved from y = 110 at 6.01 s to y = 300 at
  14.80 s: 21.6 px/s, 0.45 units/s, 0.032 unit per tick. The OUT counter
  dropped only at the regular deaths of the non-floaters that followed it.

## Terrain and objects

| Feature | Behaviour | Status |
|---|---|---|
| Deflector (shape 7) | A walker meeting the diagonal face turns a quarter, as if reflected, once its centre reaches the face, wherever the face crosses its body, and leaves along the middle of the deflector's cell (ours snaps it there, as the original's walkers keep to the middle of cells: the owner, 2026-10-24) (a deflector hanging ¼ unit above the floor in "Team Work" still turns walkers: **verified** in the original, 2026-10-23 and 25, where every walker coming down that lane was turned +X by it); the square backs are ordinary walls. A walker stepping up onto a brick laid over a deflector is not turned by the face under the brick (**verified** with a changed level, 2026-12-02: Practice "Builder" with a one-segment deflector, rotation 0, under its demo's last two bricks, the brick tops level with and above the deflector's; the followers climbed on and 7 were saved before the demo's nuke, where ours had turned them all and saved only the builder). A climber climbs the diagonal face instead of turning, if the face reaches down to its feet; one hanging ¼ unit above the floor turns it like a walker, as at an overhang (inferred: with that, the stored solutions of five levels whose climbers meet such deflectors keep working) (**verified in the original**: on Taxing 20 "Death Slide", copied into a Practice slot, a climber given as it landed from the hatch climbed the 3-high deflector column the walkers are turned at, and walked off along its top). Practice "Deflector" is a square track with deflectors at the corners. A basher bashes a diagonal face only when given inside the deflector's cell, in the half unit before the face; a basher taking the skill up at the edge of the cell, or walking on towards the face after bashing the cell before it, is turned by the face like a walker and leaves the deflector whole. A square back is bashed like any wall. The cracks spread over the diagonal face and the square backs, not the cube's open sides. | **verified with a changed level** (Taxing 12 "Team Work" copied into a Practice slot, its lane walls replaced by test blocks, one basher given to the first lemming walking +X, 2026-10-22): with a deflector (rotation 2, its diagonal towards the lemmings) at the lane's end, the basher took the skill up and the deflector stayed whole while the walkers were turned into the water; with a cube before the deflector, the basher bashed the cube and left the deflector whole. Given inside the cell, the bashing is inferred: Practice "Deflector" marks its one breakable deflector "BASH HERE!!" (the other three are steel), on the walkers' way to the exit, and the published routes of Mayhem 15 and 17 bash through deflector blocks. Ours: such a basher takes the skill up at the face and stands an eighth of a unit before it; the cracks are ours |
| Splitter (block 2, non-solid) | Walkers crossing the cell's centre are turned a quarter turn to their own left or right. Each of the four headings in keeps its own turn, alternating left and right from its first use: walkers heading +X or −X start left, walkers heading +Z or −Z start right. The turns start afresh with each attempt at the level, and the block's rotation makes no difference. | **verified** with one lemming in Practice "Splitter" changed to a diverter with bricks on two sides, the exit on the third and the hatch, with a brick behind it, on the fourth (2026-10-22). Hatch to the south (heading −Z), block rotation 2 and again rotation 1: the lemming went +X (right), came back heading −X and went +Z (left) to the hatch, came back heading −Z and went −X (left, that heading's second use), came back heading +X and went −Z (left) into the exit. Hatch to the east (heading −X): it went +Z (left), came back heading −Z and went +X (right), came back heading −X and went −Z (right, second use) into the exit. With two hatches on opposite sides, each heading's turn went its own way. Same-level restarts repeated the first run. In Mayhem 11 (`LEVEL.070`) the hatch lemmings (heading +X) go −Z, +Z, −Z: left first (seen in a practice-slot copy and confirmed by the owner in the real level). A single toggle shared by all headings sends the lone lemming between the same two exits forever |
| Liquid top (block flag `0x04`) | Walkers that step onto it drown, as well as lemmings that land on it (Practice "Mud"). | provisional (implemented) |
| Slippery top (block flag `0x40`) | Lemmings on it are in a "Sliding" state (shown when hovering) at about **3.1× walking speed** (2.9–3.4, from bursts scaled by sprite height), drawn with both arms spread; deflectors turn them and they keep sliding; off the ice they walk again. The ground plane is slippery too where header byte `0x157` says so (bit 0: the level bottom, bit 1: the land) ([L3DEdit]; inferred: only the three ice levels set it, and Fun 14 "Slippery Maze" works as published only with it). A sliding lemming cannot be given a turner or blocker (owner, in the original). | speed, state and that refusal **observed** (Practice "Slippery"); implemented: 3× walking speed, and no standing skills (blocker, turner, builder, basher, miner, digger) can be given while sliding (for the other four, provisional) |
| Killing traps (types 0, 1, 2, 6, 7) | Take a lemming that reaches the middle of their cell, then stay busy for a while, letting others pass: the weird trap and the laser 10 ticks, the bear trap and the squasher 20, the flame-blower 30. | busy times **measured** by deaths at several release rates (the constants in `l3d-sim`); where in the cell they take a lemming is provisional (implemented). Taking lemmings anywhere in the cell would let none pass on foot (crossing a cell takes 32 ticks, longer than the 28 busy ticks), yet Taxing 5 "3D - A Lemming Odyssey" lines the way to its exit with traps |
| Teleporter (type 5) | A walker reaching the centre of a pad stops there, turns to face the camera and stands about 0.3 s; it is squeezed to a thin vertical sliver and then a dot (about 0.2 s); a light-blue sparkle (zig-zag lines and stars) shows above the pad for about 0.5 s, then one at the partner (same value; with more, the last two pair [L3DEdit]) for about 0.5 s; the lemming stretches out again there (about 0.3 s), stands about 0.3 s and walks on along the path leading away. From vanishing to reappearing on the minimap took 0.80–0.88 s; about 2.1 s in all from reaching the pad centre. The pads work both ways. | **observed** (Practice "Teleporter" demo, bursts about 47 ms apart); implemented: stand 4 ticks, squeeze 3, away 12, stretch 4, stand 4 (about 1.9 s), facing the camera; the pad flat on its block (`TRAPS` frame 0), the sparkle from `TRAPS` frames 4–7, one per tick, over the pad left for the first 6 ticks away, then over the other |
| Rope slide (type 8) | A lemming reaching the middle of a sender's cell (even value) jumps up to the rope and slides off within a tick or two (recorded in the original, 2026-10-25; the 0.6 s hang noted before was not seen), hanging from a pulley by one raised hand, to its receiver. The rider is drawn from the rope slide's `TRAPS` sheet, five views of the lemming on its pulley from the front round its left to the back, as a walker's (ours drew the floater's pose, facing the wrong way and without the pulley). Only one lemming rides a rope at a time: at release rate 11 in Practice "Rope Slide" every other lemming is lost, at 7 none (owner's observation; that the rope is busy is the owner's reading). The rider hangs by one raised hand from the rope (owner's picture), the floater's pose (value + 1; the last of each value works [L3DEdit]). In Practice "Rope Slide" it took **6.35 ± 0.1 s from grab to release**; it lets go at the low anchor, shows a landing pose for about 0.3 s, then walks on in the direction of the slide. Whether it accelerates is not known. | timing **observed**; implemented: a 1-tick hang, then a straight line at 35/256 unit per tick; a lemming reaching the sender while another rides walks on. The feet follow the line from floor to floor; the sprite is drawn with its hand on the rope, the top of the solid blocks within two units above (in Practice "Rope Slide" a run of 22.5° ramps, ¾–1 unit above the line). A rope's far end needs no block in its cell, unlike other objects (ours: Taxing 20 "Death Slide" anchors its rope in an empty cell, and both published routes ride it) |
| Spring (type 4) | A walker stepping onto the red sender pad is thrown upwards in a high, flailing arc onto its receiver (the blue pad), about **3.3 s** for about 18 units in Practice "Catapults" (recorded in its demo, 2026-10-25: the launch sound and landing thud 46 ticks apart on every throw, as long as the sender rests; an earlier 1.6 s estimate was too short), appears standing on the pad and walks on in its flight direction. After a throw the sender is not ready for a while: walkers released 46 ticks apart (rate 55) walk straight over it every other time, 49 apart (rate 52) are all thrown (owner's observation, Practice "Catapults"). | **observed**; implemented: 1.4 ticks per unit, arc peak 0.3 of the distance (unmeasured); the sender rests 2.65 ticks per unit thrown after a throw (Practice "Catapults", 18 units: 46–49 ticks, owner; Mayhem 15 "Hole in One, Two, Three!", 7 units: 17–25 ticks, observed: walkers 31 ticks apart were all thrown, 17 apart every other one; proportional to the distance is ours), and a walker reaching it meanwhile walks across it; one that turns round on it is thrown once it is ready (ours, unverified) |
| Trampoline (type 3) | **Measured tick by tick** (Practice "Trampoline", side view with the preset camera back-projected; 14 lemmings, pixel-identical paths). In the air a lemming moves forward exactly 32 sub-units (1/8 unit) per tick; on the tick it touches a pad it does not move on. Hop *n* (from 1) lasts 8*n* + 6 ticks from pad to pad (14, 22, 30), so it is *n* + 0.625 units long (1.625, 2.625, 3.625: each one a unit longer), and *k* ticks in it is 120·*k*·(*N* − *k*)/(*N* + 1) sub-units above the take-off height (apexes 1.54, 2.50, 3.33 units). There is no snapping: each hop starts where the last landed. A walker stepping down onto the first pad stands on it two ticks (drifting on at walking speed), then takes hop 1. A lemming dropping farther onto a pad stands on it only the touching tick, as after a hop (observed in the lemming view on Tricky 2 "Which Exit?": after the 1¾-unit drop onto the first pad the view rests at the bottom for one tick, then rises; ours takes a drop of more than ½ unit as farther). Hop 6's descent onto the floating cube also fits. Pads are red (objects 0x60–0x63) or blue (0x64–0x67). | **measured** (red pads, hops 1–3 directly, 4–6 by extrapolation and hop 6's descent); implemented exactly. **Counted** tick by tick (2026-10-25, recordings at 70 frames a second, in which the original moves lemmings every fifth frame; pad touch to pad touch): the red row of Practice "Trampoline" hops 14, 22, 30, 38, 45 and 52 ticks, the sixth coming down on the floating cube 40 ticks in. On test levels (Practice "Trampoline" changed with `cdcopy`, side-on): a row of red pads level with a path gave 9, 17, 24, 32 and 40; a red pad after a 49-tick hop (off a 5-unit drop) 55; after a 90-tick hop about 95 (fitted). So a red pad lengthens a short hop by 8 ticks and a long one by less. The hop heights follow the curve above throughout (apexes within 2 %). Ours counts 8.085 ticks for each unit fallen from the hop's apex, plus 10, but at most 8 more than the hop (fitted: it gives all these hops but two exactly, and those, 25 and 33 on the path row, one tick long). A hop landing on a pad lower than its take-off counts the extra drop: a 41-tick hop onto pads 2 units lower gave 49 ticks off a blue pad (counted) and about 65 off a red one (fitted); ours gives 49 and 64. **Fitted** on a test level (ledges 2, 3, 4 and 5 units above a red pad, a blue pad where its hop comes down, open water beyond; parabolas fitted to the lemmings tracked frame by frame): red hops of about 26, 34, 42 and 50 ticks landing on the blue pad gave hops of 18, 26, 33 and 40 ticks; ours counts a blue pad 5½ ticks short of the same fall rule, rounded down, and off a blue pad after hop 1 the lemming walks on (with this, as in the demo, lemmings turned on the cube bounce down the column's blue pads and the blue back row and walk into the exit; one turner saves 19). **Measured** on Fun 5 "Bounce Bounce" (screenshot bursts at about 60 ms, pad touch to landing, read against the pad's width; three red pads, each one water cell short of the path): a lemming reaching a red pad makes a hop of 10 ticks plus 8 per unit it dropped onto it, to the nearest tick. A walker arriving level with the pad walks to its middle, then hops 1 unit in 9 ticks (counted on a test level; about 10 read on Fun 5) and comes down a little past the middle of the water cell. After a ½-unit drop it bounces about a quarter of the way into the pad, flies about 14 ticks and 1½ units, and drowns. After a 1-unit drop it bounces before the pad's middle, flies about 18 ticks, and lands before the middle of the cell beyond the water. This also gives 14 ticks (hop 1) after the ½-unit step down onto the first pad of Practice "Trampoline". It fits Fun 1 "Take a Dive" [LU3DWalk], where a 10-unit drop from the third platform must carry lemmings into the exit house (90 ticks, about 11 units). **Measured** on the same test level: a 10½-unit drop from a ledge onto a red pad gave a hop of 93–94 ticks (ours 94), landing at the same place as ours; no cap on the hop up to there. It also fits Tricky 2 "Which Exit?" [LemWiki] [LU3DWalk], where a 1¼–1¾-unit drop onto the first of a row of pads must end in the exit door. A blue pad gives 7 ticks per unit dropped, to the nearest tick, less 4, and a lemming it would give less than 10 walks on across it. **Checked on a test level** (Practice "Trampoline" changed with `cdcopy`: four hatches on stands, each dropping lemmings onto one pad with open water beyond and marker stones beside it, release rate 99, a preset camera side-on to each lane; splash points read against the stones): red pads after drops of 1 and 3¼ units, splashing down at x ≈ 8.7 and 22.1 (ours 8.6 and 22.0); blue pads after drops of 3 and 4¼ units, at x ≈ 24.4 and 14.1 (ours 24.3 and 14.2). The blue rule is **fitted** to that and to the same level's blue pads after drops of 3, 2 and 1 units: a hop of about 16 ticks and 1.6–1.75 units, landing before the middle of the cell beyond the water (seen at release rate 99, where the lemmings trace the path as one arc, against the pad's width); a hop of about 10 ticks and 1 unit into the water; and no bounce at all, the lemming walking off the far side into the water. The touching tick is decided under the lemming as well as just ahead: a hop that comes down at the far edge of a pad bounces off that pad (follows from "does not move on" on that tick; needed for Tricky 2 "Which Exit?", whose second hop comes down 0.06 unit before the pad edge). A hop carrying a lemming into an exit block through its doorway saves it (inferred: Tricky 2 "Which Exit?" is solved by bouncing into a door 2¾ units above the pads). Pads show their dip (frames 1–3 of their colour, one per tick) only when touched (observed: untouched pads never change). |


The interactive-object type of a level is its trap file number
([L3DEdit]); the Practice levels "Rope Slide", "Catapults", "Trampoline"
and "Teleporter" use 8, 4, 3 and 5, which agrees.

## Deaths

| Cause | Result |
|---|---|
| Landing in water outside land polygons, or on a block flagged liquid | Drowning: the lemming sinks with its arms up and is gone about 11 ticks after it steps in; `VOXFX/DROWN1` plays, not `SPLASH` (recorded, mud and sea). On levels with header flag `0x8000` liquid electrocutes instead, the sea and liquid block tops alike (recorded on a changed Practice "Mud", 2026-10-24, the mud and, with the land cut back, the sea; the owner saw it on Mayhem 11 "Across the Network" and in the mud of Fun 15 "The M-A-Z-E"): an X-ray skeleton flash of about 4 ticks, then a grey smoke puff that shrinks away over about 8 ticks, no storm cloud; `SPOTFX/CRACKLE2` plays |
| Landing after a fall longer than the splat height | Splat, unless the block is flagged "no splat". The lemming bursts and leaves no body (verified; the owner too). Recorded (a changed Practice "Mud" with the hatch at layer 6, 2026-10-24): the landed lemming swells and bursts into about eight swollen lemmings (like the bomber's swollen frames) that fly up and out in arcs and fall back; `VOXFX/FALLER3` (a scream) starts once the lemming has fallen about 3½ units, 17 ticks (the same moment for falls of 5½ and 4½ units, so it does not depend on where it will land), and `VOXFX/WOUNDED1` plays on landing. Ours bursts it like a bomber, into 8 bigger pieces spreading wider (counts and speeds read from the recording) |
| Leaving the kill boundary (header `0x153`) or rising above the kill ceiling | Zapped: a storm cloud about three lemmings wide gathers over it, yellow bolts strike several times over about 1.5 s with an X-ray skeleton flash at each, then the same smoke puff as electrocution; `SPOTFX/LIGHTNG` plays (recorded at the boundary) |
| A killing trap (header `0x114`; recorded on a changed Practice "Mud", 2026-10-24) | Flame blower (0): a jet of flame shoots across the cell at knee height, side-on in the owner's pictures of Mayhem 12 "Raiders of the Lost Lemming" (from a nozzle in the corridor wall), end-on in recordings looking along it; the lemming spins and rises on it into the block above and is gone, the jet shrinking back over about 18 ticks, `SPOTFX/FLAMETHR`. Squasher (1): it slams down within a tick and rises over about 8, leaving a flattened lemming that shrinks away, `SPOTFX/MANTRAP1`. Bear trap (2): the jaws snap shut within a tick and open over about 8, the same remnant, `SPOTFX/MANTRAP1`. Weird trap (6): the lemming sinks into the ground beside a small black object over about 10 ticks, silently. Laser (7): a thick white-blue beam across the cell at waist height (side-on in the owner's picture of Tricky 16 "Lemlab", end-on in recordings), the lemming electrocuted in it: skeleton flash then smoke, `SPOTFX/CRACKLE2`. Both beams ran along Z in every case seen; that they always do is inferred. A flame-blower or laser in a cell whose block hangs overhead (no bottom segment) catches lemmings on the floor below, as both levels place them (recorded under a half and a quarter block, the object cell's second byte 0 or 5 alike; the owner saw both kill there); a squasher in such a cell never fired |

Each death animation lasts about 1 s (provisional).

The original plays its samples at the Sound Blaster's rates, 1 MHz / *n*:
22050 Hz samples play at 22222 Hz. Recordings of the original match the
samples only when resampled that way (`DROWN1` correlates at 0.99–1.00;
without it, 0.5).

## When a skill starts (measured)

From the original's Practice demos (raw grabs about 37 frames/s; the
assignment tick is the one where the panel's count drops; one demo per
skill, positions ±0.05–0.1 unit):

| Skill | After assignment | Evidence |
|---|---|---|
| Digger | Starts in the middle of its cell (owner's observation); digs out exactly the cell it stands in | "Digger": given at 0.42 across its cell, crouched the next tick (a "walk to the middle" rule, 2–3 ticks away, can't be fully excluded). Implemented as for the builder: it walks on to the middle of its cell, or digs where it stands if switched from another terrain skill |
| Builder | Takes the sack at once and walks on with it to the middle of its cell or to its edge, whichever comes first, then stops; the first brick appears 8 ticks later at its feet, then one every 25 ticks | "Builder": bag and pose in the same frame as the count drop; stood still within 0.01 unit for the 8 ticks; first brick starting 0–0.08 unit from its centre at x ≈ 19.6 (±0.2), mid-cell. The owner saw a builder walk on with the sack before building. Middle or edge, whichever first, is [LOAP]'s rule; middle only (the owner's first guess) left the published routes of Fun 3, Fun 16, Fun 20 and Tricky 3 short by 0.03–0.3 unit, and with this rule they work (inferred) |
| Blocker | Walks on to the edge of its cell along its heading, then blocks there | "Blocker": 21–22 ticks from 0.23 across to the edge |
| Turner | The same, then points | "Turner": 16 ticks from 0.41 across to the edge |
| Miner | The same, then mines | "Miner": 14 ticks from mid-cell to the edge. The owner sees the miner stop a little before the block it mines, in front of it; ours stops a quarter unit before the edge, which supersedes this |
| Basher | The same (here the edge was a crate face) | "Basher": 11 ticks to the crate face |
| Bomber | Walks on until its countdown ends (time, not position) | "Bomber": stopped about 40 ticks on, not at an edge |

Implemented: builders keep the skill pending (carrying the sack) and take
it up on the step that reaches or passes the middle of the cell, standing
there, or on the step that would carry them into the next cell, standing
on the edge, whichever comes first; at a wall they turn and walk on (ours).
Diggers do the same but for the edge: they dig at the middle of the cell
(owner's observation). A builder
already at work as another terrain skill, or out of bricks, builds where it
stands (standing on a brick that goes on ahead, at that brick's end; see
Builder). Blockers, turners, miners and bashers keep the skill pending
and take it up on the step that would carry them into the next cell,
standing on the edge (before any fall beyond it), or at a wall that would
turn them round, facing it; a miner there steps up to the edge of its cell
when the wall starts at the edge (the measured "walks on to the edge of
its cell"; bashers stay where the wall turned them, their stroke reaching
the wall either way). A deflector turning a lemming in the air puts
it at the centre of the deflector's cell (inferred: with turners now
standing at a cell edge, the Trampoline demo's lemmings land on the
one-cell back row only with this).
