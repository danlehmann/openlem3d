//! Assembles a level's renderable content (blocks, sea, land, sky, sprite
//! objects) from the game data. Formats and conventions: `docs/spec/`.

use l3d_formats::blk::{BlockSet, FaceDir};
use l3d_formats::gamedata::{GameData, Palette};
use l3d_formats::level::{BlockCell, LandVertex, Level, SIZE_X, SIZE_Z};

use crate::glow;
use crate::level_mesh::{self, LevelMesh};
use crate::light::{self, Light};
use crate::scene_render::{LayerKind, RgbaImage, SceneData, SceneLayer, VERTEX_FLOATS};

/// Height of the ground plane (sea and land): the top of grid layer 0.
pub const GROUND_Y: f32 = 1.0;
/// The sea's height, just under the ground.
const SEA_Y: f32 = GROUND_Y - 0.01;
/// How far below the ground the lowest land polygon lies, just above the
/// sea; later ones lie a little higher.
const LAND_BELOW_GROUND: f32 = 0.008;

/// Texels per grid unit for sprites (same density as block faces).
const SPRITE_TEXELS_PER_UNIT: f32 = 64.0;

/// Level header flag bits (`docs/spec/level.md`).
pub(crate) mod level_flags {
    pub const SEA_SOLID_COLOUR: u16 = 0x0001;
    pub const LAND_INVISIBLE: u16 = 0x0004;
    pub const SEA_STILL: u16 = 0x0010;
    pub const SEA_128: u16 = 0x0020;
    pub const LAND_128: u16 = 0x0100;
    pub const SURROUND_SKY: u16 = 0x0200;
    pub const DECALS_SHOW_SCREEN: u16 = 0x0400;
    pub const LAND_HALF_SCALE: u16 = 0x0800;
    pub const NO_HORIZON_BAND: u16 = 0x2000;
    pub const SEA_DOUBLE_SCALE: u16 = 0x4000;
}

/// The shades a banded sea's texture holds (`scene.wgsl`'s
/// `HORIZON_BAND_SHADES`): the sea itself and its four band rows.
const HORIZON_BAND_SHADES: u8 = 5;

/// How far the sea plane extends beyond the grid, in grid units.
const SEA_MARGIN: f32 = 4000.0;
/// How much further the sea plane reaches in a few large quads beyond
/// [`SEA_MARGIN`], in grid units: far enough that it stops less than a
/// pixel below the horizon from any camera.
pub(crate) const SEA_HORIZON: f32 = 40000.0;
/// How much bigger the original draws a 128×128 sea, and land drawn at
/// half scale, than whole grid units: 75/64 (measured with marked textures
/// in the original, 2026-10-25: 2.34–2.36 times our old 2-unit sea on Fun 1, 1.17 times the
/// Practice grass; half the sky's vertical stretch of 150/64).
const FLOOR_SCALE: f32 = 75.0 / 64.0;

/// How often per second the sea moves by its header water speed in texels:
/// 17.5, a quarter of the 70 Hz display (measured with a marked 128×128 sea
/// on Fun 1, 2026-10-25: at speed 4 on either axis it moved 3 tiles in 5.5 s).
const SEA_DRIFT_STEPS_PER_SECOND: f32 = 17.5;

/// Converts indexed pixels to RGBA; palette index 0 becomes transparent.
pub fn indexed_to_rgba(pixels: &[u8], width: u32, pal: &Palette) -> RgbaImage {
    glowing_rgba(pixels, width, pal, |_| 0.0)
}

/// [`indexed_to_rgba`], with pixel `p` glowing by `glow(p)` (see
/// [`crate::glow`]).
fn glowing_rgba(
    pixels: &[u8],
    width: u32,
    pal: &Palette,
    glow: impl Fn(usize) -> f32,
) -> RgbaImage {
    let texels = pixels
        .iter()
        .enumerate()
        .flat_map(|(p, &i)| {
            let [r, g, b] = pal[i as usize];
            [r, g, b, glow::alpha(i, glow(p))]
        })
        .collect();
    RgbaImage {
        width,
        height: pixels.len() as u32 / width,
        texels,
    }
}

/// One vertex in the scene renderer's layout.
#[derive(Clone, Copy)]
struct Vertex {
    pos: [f32; 3],
    uv: [f32; 2],
    /// How much darker than its texture ([`crate::level_mesh::SHADE_STEP`]).
    shade: f32,
    cutout: bool,
    /// Billboard offset along camera-right and up.
    offset: [f32; 2],
    /// Animation frame count and uv stride between frames.
    anim: [f32; 2],
    /// Light from glowing things nearby (`crate::light`), linear RGB.
    light: [f32; 3],
    /// On the top of a slippery block (`scene.wgsl`'s `glossy`).
    slippery: bool,
    /// On a face showing a whole window tile (that tile), whose glass looks
    /// out on space where nothing of the level is behind it
    /// (`scene.wgsl`'s `space`).
    window: Option<u32>,
}

impl Vertex {
    fn fixed(pos: [f32; 3], uv: [f32; 2], shade: f32, cutout: bool) -> Self {
        Vertex {
            pos,
            uv,
            shade,
            cutout,
            offset: [0.0; 2],
            anim: [1.0, 0.0],
            light: [0.0; 3],
            slippery: false,
            window: None,
        }
    }

    fn push(&self, out: &mut Vec<f32>) {
        out.extend(self.pos);
        out.extend(self.uv);
        // `scene.wgsl`'s `VIn::params`: 1 with palette index 0 see-through,
        // −1 on a slippery top, −2 less a thousandth of the tile on a whole
        // window.
        let marker = match (self.cutout, self.slippery, self.window) {
            (true, ..) => 1.0,
            (false, _, Some(tile)) => -2.0 - tile as f32 / 1000.0,
            (false, true, None) => -1.0,
            (false, false, None) => 0.0,
        };
        out.extend([self.shade, marker]);
        out.extend(self.offset);
        out.extend(self.anim);
        out.extend(self.light);
    }
}

/// Accumulates vertices and indices for one layer.
#[derive(Default)]
pub struct LayerBuilder {
    pub vertices: Vec<f32>,
    pub indices: Vec<u32>,
}

impl LayerBuilder {
    fn base(&self) -> u32 {
        (self.vertices.len() / VERTEX_FLOATS) as u32
    }

    /// Adds a camera-facing sprite whose bottom centre sits at `anchor`.
    /// `rect` is the sprite's texel rectangle `[x, y, w, h]` in a texture of
    /// `tex_size`; `frames` > 1 animates by stepping down `frame_stride` texels.
    fn sprite(
        &mut self,
        anchor: [f32; 3],
        rect: [f32; 4],
        tex_size: [f32; 2],
        frames: u32,
        frame_stride: f32,
    ) {
        self.sprite_scaled(
            anchor,
            rect,
            tex_size,
            frames,
            frame_stride,
            SPRITE_TEXELS_PER_UNIT,
        );
    }

    /// Like [`Self::sprite`] with an explicit texel density.
    pub fn sprite_scaled(
        &mut self,
        anchor: [f32; 3],
        rect: [f32; 4],
        tex_size: [f32; 2],
        frames: u32,
        frame_stride: f32,
        texels_per_unit: f32,
    ) {
        self.sprite_squeezed(
            anchor,
            rect,
            tex_size,
            frames,
            frame_stride,
            texels_per_unit,
            1.0,
        );
    }

    /// Like [`Self::sprite_scaled`], drawn `width` times as wide.
    #[allow(clippy::too_many_arguments)]
    pub fn sprite_squeezed(
        &mut self,
        anchor: [f32; 3],
        rect: [f32; 4],
        tex_size: [f32; 2],
        frames: u32,
        frame_stride: f32,
        texels_per_unit: f32,
        width: f32,
    ) {
        let [x, y, w, h] = rect;
        // A negative width mirrors the image horizontally.
        let (hw, hh) = (w.abs() / texels_per_unit / 2.0 * width, h / texels_per_unit);
        let (u0, u1) = (x / tex_size[0], (x + w) / tex_size[0]);
        let (v0, v1) = (y / tex_size[1], (y + h) / tex_size[1]);
        let anim = [frames as f32, frame_stride / tex_size[1]];
        let base = self.base();
        // Counter-clockwise as seen from the camera: right is +offset.x.
        for (off, uv) in [
            ([-hw, 0.0], [u0, v1]),
            ([hw, 0.0], [u1, v1]),
            ([hw, hh], [u1, v0]),
            ([-hw, hh], [u0, v0]),
        ] {
            Vertex {
                pos: anchor,
                uv,
                shade: 0.0,
                cutout: true,
                offset: off,
                anim,
                light: [0.0; 3],
                slippery: false,
                window: None,
            }
            .push(&mut self.vertices);
        }
        self.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// Adds a fixed quad with corners bottom-left, bottom-right, top-right,
    /// top-left as seen from its front, showing texel rectangle `rect`
    /// (`[x, y, w, h]`) of a texture of `tex_size`.
    pub fn quad(&mut self, corners: [[f32; 3]; 4], rect: [f32; 4], tex_size: [f32; 2], shade: f32) {
        let [x, y, w, h] = rect;
        let (u0, u1) = (x / tex_size[0], (x + w) / tex_size[0]);
        let (v0, v1) = (y / tex_size[1], (y + h) / tex_size[1]);
        let base = self.base();
        for (p, uv) in corners.iter().zip([[u0, v1], [u1, v1], [u1, v0], [u0, v0]]) {
            Vertex::fixed(*p, uv, shade, true).push(&mut self.vertices);
        }
        self.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// A vertical quad whose bottom edge is centred on `centre`, facing
    /// horizontal direction `normal`, `width` × `height` units.
    #[allow(clippy::too_many_arguments)]
    pub fn vertical_quad(
        &mut self,
        centre: [f32; 3],
        normal: [f32; 2],
        width: f32,
        height: f32,
        rect: [f32; 4],
        tex: [f32; 2],
        shade: f32,
    ) {
        // Right as seen from the front: +Y × normal.
        let right = [normal[1], -normal[0]];
        let (hw, [cx, cy, cz]) = (width / 2.0, centre);
        let bl = [cx - right[0] * hw, cy, cz - right[1] * hw];
        let br = [cx + right[0] * hw, cy, cz + right[1] * hw];
        let up = |p: [f32; 3]| [p[0], p[1] + height, p[2]];
        self.quad([bl, br, up(br), up(bl)], rect, tex, shade);
    }

    fn finish(self, texture: RgbaImage) -> SceneLayer {
        SceneLayer {
            vertices: self.vertices,
            indices: self.indices,
            texture,
            smooth: false,
            screen: false,
            kind: LayerKind::Blocks,
        }
    }
}

/// Interleaves the block mesh (opaque and cutout parts) into one layer, the
/// tops of slippery blocks and the faces showing whole windows marked.
fn block_layer(
    mesh: &LevelMesh,
    texture: RgbaImage,
    lights: &[Light],
    level: &Level,
    blocks: &BlockSet,
) -> SceneLayer {
    let mut b = LayerBuilder::default();
    let reach = Reach::of(level, blocks);
    for (part, cutout) in [(&mesh.opaque, false), (&mesh.cutout, true)] {
        let base = b.base();
        // A face's vertices are its own, so its triangles mark them.
        let mut slippery = vec![false; part.positions.len()];
        let mut window = vec![None; part.positions.len()];
        for t in part.indices.as_chunks::<3>().0 {
            let [a, bb, c] = t.map(|i| i as usize);
            // An upright face showing a window tile whole (not a sliver of
            // one on a cut or thin face, nor a box's top).
            let tiles = [a, bb, c].map(|i| part.uvs[i][1] * level_mesh::TILES as f32);
            let (low, high) = (
                tiles.iter().cloned().fold(f32::MAX, f32::min),
                tiles.iter().cloned().fold(f32::MIN, f32::max),
            );
            let across = [a, bb, c].map(|i| part.uvs[i][0]);
            let wide = across.iter().cloned().fold(f32::MIN, f32::max)
                - across.iter().cloned().fold(f32::MAX, f32::min);
            if glow::window_tile(level.texture_set, (low + 1e-3) as usize)
                && high - low > 0.9
                && wide > 0.9
                && part.normals[a][1].abs() < 0.5
                && reach.nothing_behind(part.positions[a], part.normals[a])
            {
                // Whether a pixel of its glass looks out on space or onto more
                // of the level is for the shader to see (`scene.wgsl`'s
                // `sees_level`).
                for i in [a, bb, c] {
                    window[i] = Some((low + 1e-3) as u32);
                }
            }
            if part.normals[a][1] < 0.98 {
                continue;
            }
            let centre = [0, 1, 2].map(|k| {
                (part.positions[a][k] + part.positions[bb][k] + part.positions[c][k]) / 3.0
            });
            let (x, y, z) = (
                centre[0].floor(),
                (centre[1] - 0.01).floor(),
                centre[2].floor(),
            );
            if x < 0.0 || y < 0.0 || z < 0.0 {
                continue;
            }
            let (x, y, z) = (x as usize, y as usize, z as usize);
            if x >= SIZE_X || z >= SIZE_Z || y >= l3d_formats::level::SIZE_Y {
                continue;
            }
            let cell = level.block(x, y, z);
            if !cell.is_empty()
                && blocks.defs[cell.id as usize].flags & l3d_formats::blk::flags::SLIPPERY != 0
            {
                for i in [a, bb, c] {
                    slippery[i] = true;
                }
            }
        }
        for i in 0..part.positions.len() {
            let mut v = Vertex::fixed(part.positions[i], part.uvs[i], part.shades[i], cutout);
            v.anim = part.anims[i];
            v.light = light::shine(lights, level, part.positions[i], part.normals[i]);
            v.slippery = slippery[i];
            v.window = window[i];
            v.push(&mut b.vertices);
        }
        b.indices.extend(part.indices.iter().map(|i| i + base));
    }
    b.finish(texture)
}

/// A large horizontal quad at `y` textured with `tile` world units per
/// texture repeat. Wound counter-clockwise seen from above.
///
/// The plane is split into tiles, small near the level and large far away:
/// a single huge quad loses so much depth precision when rasterised that the
/// sea showed through the land at some window sizes (seen at exactly
/// 1280×720 on Adreno/DX12).
/// `frames` stacked frames animate the texture and `drift` scrolls it (uv
/// per second). The texture is [`SceneLayer::smooth`], against the shimmer
/// of the far plane.
/// The sea graphics that are water (the others are sand, grass, ice, earth
/// and a red logo): the ones that get waves.
const WATER_SEAS: [u8; 3] = [1, 2, 4];

/// How far around the grid the sea is finely divided so waves can lift
/// it, in units (a multiple of the fine tiles' 16), and how far in from
/// that edge the lift fades in, so the divided sea meets the flat sea
/// beyond without a gap.
const WAVE_NEAR: f32 = 32.0;
const WAVE_FADE: f32 = 16.0;
/// How far from the scenery the waves reach their full height: calm at
/// the shore, growing over this many units.
const WAVE_CALM: f32 = 14.0;
/// How far surf reaches out from the scenery, in units.
const FOAM_REACH: f32 = 2.5;

/// How strongly waves move the sea around a level (ours, enhanced mode):
/// per unit square around the grid, the distance to the nearest scenery
/// (a block standing in the sea, or land), from which
/// the sea is calm at the shore and rough further out.
pub(crate) struct Waves {
    /// Distances in units, `SIDE` × `SIDE` squares from `-WAVE_NEAR` on x
    /// and z, x-major.
    distance: Vec<f32>,
}

impl Waves {
    const SIDE: usize = SIZE_X + 2 * WAVE_NEAR as usize;

    /// The distances for `level`, its land polygons counted as scenery when
    /// `land` (they are drawn).
    fn new(level: &Level, land: bool) -> Self {
        let n = Self::SIDE;
        let far = f32::MAX / 4.0;
        let mut d = vec![far; n * n];
        for i in 0..n {
            for k in 0..n {
                let (x, z) = (i as f32 - WAVE_NEAR, k as f32 - WAVE_NEAR);
                let (cx, cz) = (x + 0.5, z + 0.5);
                let in_grid =
                    (0.0..SIZE_X as f32).contains(&x) && (0.0..SIZE_Z as f32).contains(&z);
                // The bottom layer lies in the sea, its tops at the water,
                // and the layer on it stands in the sea where its lowest
                // quarter is there (Taxing 6 "Ricochet"'s exit island and
                // tower); blocks higher up float clear of the water.
                let stands = |y: usize, low: u8| {
                    let b = level.block(x as usize, y, z as usize);
                    !b.is_empty() && !matches!(b.id, 3 | 4) && b.segments & low != 0
                };
                let blocks = in_grid && (stands(0, 0xF) || stands(1, 1));
                let on_land = land && level.land_polygons.iter().any(|p| inside(p, cx, cz));
                if blocks || on_land {
                    d[i * n + k] = 0.0;
                }
            }
        }
        // Two passes of a chamfer distance (steps of 1 and √2).
        let s2 = std::f32::consts::SQRT_2;
        let idx = |i: usize, k: usize| i * n + k;
        for i in 0..n {
            for k in 0..n {
                let mut v = d[idx(i, k)];
                if i > 0 {
                    v = v.min(d[idx(i - 1, k)] + 1.0);
                    if k > 0 {
                        v = v.min(d[idx(i - 1, k - 1)] + s2);
                    }
                    if k + 1 < n {
                        v = v.min(d[idx(i - 1, k + 1)] + s2);
                    }
                }
                if k > 0 {
                    v = v.min(d[idx(i, k - 1)] + 1.0);
                }
                d[idx(i, k)] = v;
            }
        }
        for i in (0..n).rev() {
            for k in (0..n).rev() {
                let mut v = d[idx(i, k)];
                if i + 1 < n {
                    v = v.min(d[idx(i + 1, k)] + 1.0);
                    if k > 0 {
                        v = v.min(d[idx(i + 1, k - 1)] + s2);
                    }
                    if k + 1 < n {
                        v = v.min(d[idx(i + 1, k + 1)] + s2);
                    }
                }
                if k + 1 < n {
                    v = v.min(d[idx(i, k + 1)] + 1.0);
                }
                d[idx(i, k)] = v;
            }
        }
        Self { distance: d }
    }

    /// How strongly the waves move the sea at `(x, z)`: 0 at the scenery,
    /// 1 from [`WAVE_CALM`] away (and everywhere off the measured squares).
    fn strength(&self, x: f32, z: f32) -> f32 {
        let Some(d) = self.shore(x, z) else {
            return 1.0;
        };
        let s = ((d - 0.5) / WAVE_CALM).clamp(0.0, 1.0);
        s * s * (3.0 - 2.0 * s)
    }

    /// How much surf there is at `(x, z)`: 1 at the scenery, falling
    /// evenly to 0 at [`FOAM_REACH`] away, by the straight distance from
    /// the point to the nearest scenery square (smooth along the shore,
    /// where the distances between squares go in steps).
    fn surf(&self, x: f32, z: f32) -> f32 {
        let n = Self::SIDE as i32;
        let reach = FOAM_REACH.ceil() as i32 + 1;
        let (i0, k0) = (
            (x + WAVE_NEAR).floor() as i32,
            (z + WAVE_NEAR).floor() as i32,
        );
        let mut nearest = f32::MAX;
        for a in i0 - reach..=i0 + reach {
            for b in k0 - reach..=k0 + reach {
                if !(0..n).contains(&a)
                    || !(0..n).contains(&b)
                    || self.distance[(a * n + b) as usize] != 0.0
                {
                    continue;
                }
                // From the point to the square [a, a + 1] × [b, b + 1].
                let (sx, sz) = (a as f32 - WAVE_NEAR, b as f32 - WAVE_NEAR);
                let dx = (sx - x).max(x - sx - 1.0).max(0.0);
                let dz = (sz - z).max(z - sz - 1.0).max(0.0);
                nearest = nearest.min(dx.hypot(dz));
            }
        }
        (1.0 - nearest / FOAM_REACH).max(0.0)
    }

    /// The distance from the corner `(x, z)` to the scenery: that of the
    /// nearest of the four squares meeting there, or `None` off the
    /// measured squares.
    fn shore(&self, x: f32, z: f32) -> Option<f32> {
        let n = Self::SIDE as i32;
        let (i, k) = ((x + WAVE_NEAR) as i32, (z + WAVE_NEAR) as i32);
        let mut d = f32::MAX;
        for (di, dk) in [(0, 0), (-1, 0), (0, -1), (-1, -1)] {
            let (a, b) = (i + di, k + dk);
            if (0..n).contains(&a) && (0..n).contains(&b) {
                d = d.min(self.distance[(a * n + b) as usize]);
            }
        }
        (d != f32::MAX).then_some(d)
    }

    /// How far the waves may lift the sea at `(x, z)`: fully up to
    /// [`WAVE_FADE`] inside the finely divided sea's edge, nothing at it.
    fn lift(x: f32, z: f32) -> f32 {
        let out = |v: f32, size: usize| (-v).max(v - size as f32).max(0.0);
        let beyond = out(x, SIZE_X).max(out(z, SIZE_Z));
        ((WAVE_NEAR - beyond) / WAVE_FADE).clamp(0.0, 1.0)
    }
}

/// Whether `(x, z)` is inside land polygon `p` (even–odd).
fn inside(p: &[LandVertex], x: f32, z: f32) -> bool {
    let mut odd = false;
    for (i, a) in p.iter().enumerate() {
        let b = &p[(i + 1) % p.len()];
        let (ax, az, bx, bz) = (a.x as f32, a.z as f32, b.x as f32, b.z as f32);
        if (az > z) != (bz > z) && x < ax + (z - az) / (bz - az) * (bx - ax) {
            odd = !odd;
        }
    }
    odd
}

fn plane_layer(
    y: f32,
    tile: f32,
    texture: RgbaImage,
    frames: u32,
    banded: bool,
    drift: [f32; 2],
    waves: Option<&Waves>,
) -> SceneLayer {
    /// Size of the coarse tiles.
    const COARSE: f32 = 512.0;
    /// Size of the fine tiles used near the level.
    const FINE: f32 = 16.0;
    /// The region around the grid that gets fine tiles.
    const NEAR: f32 = 64.0;
    let near = (-NEAR, SIZE_X.max(SIZE_Z) as f32 + NEAR);
    let divided = (-WAVE_NEAR, SIZE_X.max(SIZE_Z) as f32 + WAVE_NEAR);
    let mut b = LayerBuilder::default();
    let quad = |b: &mut LayerBuilder, x0: f32, z0: f32, size: f32| {
        let base = b.base();
        for (x, z) in [
            (x0, z0),
            (x0, z0 + size),
            (x0 + size, z0 + size),
            (x0 + size, z0),
        ] {
            let mut v = Vertex::fixed([x, y, z], [x / tile, z / tile], 0.0, false);
            // A tiled surface (see `scene.wgsl`): frames, whether its
            // texture holds the horizon band's shades, and the drift; with
            // waves, how strongly they shade and lift it, and that it is
            // water, with its surf.
            v.anim = [frames as f32, if banded { -2.0 } else { -1.0 }];
            v.offset = drift;
            if let Some(w) = waves {
                let s = w.strength(x, z);
                v.light = [s, s * Waves::lift(x, z), 1.0 + w.surf(x, z)];
            }
            v.push(&mut b.vertices);
        }
        b.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    };
    // A fine tile, divided into unit squares where waves lift the sea.
    let fine = |b: &mut LayerBuilder, x0: f32, z0: f32| {
        let inside = |v: f32| v >= divided.0 && v + FINE <= divided.1;
        if waves.is_some() && inside(x0) && inside(z0) {
            for i in 0..FINE as i32 {
                for k in 0..FINE as i32 {
                    quad(b, x0 + i as f32, z0 + k as f32, 1.0);
                }
            }
        } else {
            quad(b, x0, z0, FINE);
        }
    };
    let start = -(SEA_MARGIN / COARSE).floor() * COARSE;
    let steps = ((SEA_MARGIN * 2.0 + SIZE_X.max(SIZE_Z) as f32) / COARSE).ceil() as i32 + 1;
    for i in 0..steps {
        for j in 0..steps {
            let (x0, z0) = (start + i as f32 * COARSE, start + j as f32 * COARSE);
            let overlaps_near =
                x0 < near.1 && x0 + COARSE > near.0 && z0 < near.1 && z0 + COARSE > near.0;
            if overlaps_near {
                let n = (COARSE / FINE) as i32;
                for fi in 0..n {
                    for fj in 0..n {
                        fine(&mut b, x0 + fi as f32 * FINE, z0 + fj as f32 * FINE);
                    }
                }
            } else {
                quad(&mut b, x0, z0, COARSE);
            }
        }
    }
    // Beyond, out to [`SEA_HORIZON`], a ring of four large quads, so that
    // the sea reaches the horizon within a fraction of a pixel, as the
    // original's does (its last rows hold the horizon band).
    let (lo, hi) = (start, start + steps as f32 * COARSE);
    let (far_lo, far_hi) = (lo - SEA_HORIZON, hi + SEA_HORIZON);
    for (x0, z0, x1, z1) in [
        (far_lo, far_lo, far_hi, lo),
        (far_lo, hi, far_hi, far_hi),
        (far_lo, lo, lo, hi),
        (hi, lo, far_hi, hi),
    ] {
        let base = b.base();
        for (x, z) in [(x0, z0), (x0, z1), (x1, z1), (x1, z0)] {
            let mut v = Vertex::fixed([x, y, z], [x / tile, z / tile], 0.0, false);
            v.anim = [frames as f32, if banded { -2.0 } else { -1.0 }];
            v.offset = drift;
            v.push(&mut b.vertices);
        }
        b.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    SceneLayer {
        smooth: true,
        kind: LayerKind::Sea,
        ..b.finish(texture)
    }
}

/// Which texture of a multi-texture `LAND` file a polygon shows: the low
/// three bits of its options byte. Unverified: inferred from LEMLAB and The
/// Catacombs, whose polygons use 1 with two-texture files, while every
/// single-texture level uses 0.
fn land_texture(poly: &[LandVertex]) -> usize {
    poly.first().map_or(0, |v| (v.options & 7) as usize)
}

/// Land polygons at ground height, given with their places in the level's
/// list of `count`. Later ones lie over earlier ones (inferred: the nested
/// diamonds of Tricky 2 "Which Exit?" brighten towards the middle), so each
/// is drawn a little higher, all between the sea and ground height.
fn land_layer(
    polygons: &[(usize, &Vec<LandVertex>)],
    count: usize,
    texture: RgbaImage,
    tile: f32,
) -> SceneLayer {
    let mut b = LayerBuilder::default();
    for &(i, poly) in polygons {
        if poly.len() < 3 {
            continue;
        }
        let base = b.base();
        // The top 3 bits of the options byte shade the texture (unverified),
        // taken as a flat top's shading.
        let shade = crate::level_mesh::face_shade(poly[0].options >> 5, true);
        let y = GROUND_Y - LAND_BELOW_GROUND + 0.006 * i as f32 / (count - 1).max(1) as f32;
        let pts: Vec<[f32; 3]> = poly.iter().map(|v| [v.x as f32, y, v.z as f32]).collect();
        for p in &pts {
            Vertex::fixed(*p, [p[0] / tile, p[2] / tile], shade, false).push(&mut b.vertices);
        }
        // Fan triangulation, wound so the face points up (+Y).
        let up = {
            let (a, c1, c2) = (pts[0], pts[1], pts[2]);
            let (u, v) = ([c1[0] - a[0], c1[2] - a[2]], [c2[0] - a[0], c2[2] - a[2]]);
            // y component of (c1 − a) × (c2 − a)
            u[1] * v[0] - u[0] * v[1] > 0.0
        };
        for i in 1..pts.len() as u32 - 1 {
            if up {
                b.indices.extend([base, base + i, base + i + 1]);
            } else {
                b.indices.extend([base, base + i + 1, base + i]);
            }
        }
    }
    SceneLayer {
        smooth: true,
        kind: LayerKind::Land,
        ..b.finish(texture)
    }
}

/// Texel rectangle `[x, y, w, h]` of static object `n` (1-based) in a
/// 64×704 `OBJ` sheet (`docs/spec/graphics.md`).
fn obj_rect(n: u8) -> [f32; 4] {
    let n = if (1..=20).contains(&n) { n } else { 1 };
    let i = (n - 1) % 4;
    let (half_x, half_y) = ((i % 2) as f32 * 32.0, (i / 2) as f32);
    match n {
        1..=4 => [half_x, half_y * 64.0, 32.0, 64.0],
        5..=8 => [0.0, 128.0 + i as f32 * 64.0, 64.0, 64.0],
        9..=12 => [half_x, 384.0 + half_y * 64.0, 32.0, 64.0],
        13..=16 => [0.0, 512.0 + i as f32 * 32.0, 64.0, 32.0],
        _ => [half_x, 640.0 + half_y * 32.0, 32.0, 32.0],
    }
}

/// Height at which an object in a cell stands: the top of the block's highest
/// quarter when the top quarter is empty, otherwise the bottom of the cell
/// (**verified** on a test level in the original: an object stands on a slab
/// in the second or third quarter, as the jugglers of Taxing 2 "Picky
/// Platform" do, but under a slab in the top quarter).
fn object_base_y(y: usize, block: BlockCell) -> f32 {
    if block.segments != 0 && block.segments & 0b1000 == 0 {
        y as f32 + (8 - block.segments.leading_zeros()) as f32 / 4.0
    } else {
        y as f32
    }
}

/// Interactive-object type values (header `0x114`, [L3DEdit]).
const TRAP_TRAMPOLINE: u8 = 3;
const TRAP_SPRING: u8 = 4;
const TRAP_TELEPORTER: u8 = 5;

/// Height of the top of the block in a cell, if the cell holds one.
fn block_top(y: usize, block: BlockCell) -> Option<f32> {
    (block.segments != 0).then(|| y as f32 + (8 - block.segments.leading_zeros()) as f32 / 4.0)
}

/// Trampoline, spring and teleporter pads (`0x60`–`0x67` on such a level) from the
/// level's `TRAPS` sheet of 64×64 frames, flat on top of their block
/// ([L3DEdit]; teleporter pads observed flat on the path in the Practice
/// "Teleporter" demo). Other interactive objects are sprites drawn each frame with
/// the lemmings (`lemming_render`), so they can animate.
fn trap_layer(data: &mut GameData, level: &Level, pal: &Palette) -> Option<SceneLayer> {
    if ![TRAP_TRAMPOLINE, TRAP_SPRING, TRAP_TELEPORTER].contains(&level.trap_type) {
        return None;
    }
    let traps = data.gfx("TRAPS", level.trap_type).ok()?;
    let tex = [64.0, (traps.len() / 64) as f32];
    let mut b = LayerBuilder::default();
    for (x, y, z, block, o) in level.cells() {
        if !(0x60..=0x67).contains(&o.kind) {
            continue;
        }
        // A spring's sender (even value) is the spring itself, drawn with
        // the lemmings; only its receiver is the flat target.
        if level.trap_type == TRAP_SPRING && o.kind % 2 == 0 {
            continue;
        }
        // Pads need a block to lie on ([L3DEdit]).
        let Some(top) = block_top(y, block) else {
            continue;
        };
        // Red trampolines use frames 0–3, blue ones frames 4–7; teleporter
        // pads are frames 0–3 (4–7 are the sparkle), spring pads frame 0 (the
        // target seen from above, flat on the golf greens of "Fore!").
        let frame = if o.kind >= 0x64 && level.trap_type == TRAP_TRAMPOLINE {
            4.0
        } else {
            0.0
        };
        let y = top + DECAL_OFFSET;
        let (x0, z0, x1, z1) = (x as f32, z as f32, x as f32 + 1.0, z as f32 + 1.0);
        b.quad(
            [[x0, y, z1], [x1, y, z1], [x1, y, z0], [x0, y, z0]],
            [0.0, frame * 64.0, 64.0, 64.0],
            tex,
            0.0,
        );
    }
    let trap = level.trap_type;
    (!b.indices.is_empty()).then(|| SceneLayer {
        kind: LayerKind::Objects,
        ..b.finish(glowing_rgba(&traps, 64, pal, |p| {
            glow::trap(trap, traps[p], pal)
        }))
    })
}

/// Where in its cell an animated object (`0x50`–`0x5B`) stands, from the
/// cell's centre, and which half of its frames it shows (the left or right
/// 32 texels), if only one.
fn anim_object_spot(kind: u8) -> (f32, f32, Option<f32>) {
    match kind {
        0x52 => (0.5, 0.5, None),
        0x53 => (0.5, -0.5, None),
        0x54..=0x5B => {
            let corner =
                [(-0.5, -0.5), (-0.5, 0.5), (0.5, 0.5), (0.5, -0.5)][(kind as usize - 0x54) % 4];
            (
                corner.0,
                corner.1,
                Some(if kind < 0x58 { 0.0 } else { 32.0 }),
            )
        }
        _ => (0.0, 0.0, None),
    }
}

/// How much light an electric light's face throws, against a torch's (ours,
/// by eye: a spaceship's rooms have rows of them).
const ELECTRIC_LIGHT: f32 = 0.3;

/// The level's lights (`crate::light`): its glowing animated objects, where
/// their flame or lamp is (near the top of the sprite), and the flames of
/// its wall torches and its electric lights, just in front of the face
/// showing them.
fn level_lights(
    data: &mut GameData,
    level: &Level,
    tex: &[u8],
    mesh: &LevelMesh,
    pal: &Palette,
) -> Vec<Light> {
    let mut lights = Vec::new();
    let anim = (level.anim_object != 0xFF)
        .then(|| data.gfx("ANIMOBJ", level.anim_object).ok())
        .flatten();
    if let Some(anim) = anim
        && let Some(colour) = light::glow_colour(
            &anim,
            &glow::anim_object(level.anim_object, &anim, pal),
            pal,
        )
    {
        for (x, y, z, block, o) in level.cells() {
            if !(0x50..=0x5B).contains(&o.kind) || o.kind == 0x51 {
                continue;
            }
            let (dx, dz, _) = anim_object_spot(o.kind);
            let pos = [
                x as f32 + 0.5 + dx,
                object_base_y(y, block) + 0.8,
                z as f32 + 0.5 + dz,
            ];
            lights.push(Light { pos, colour });
        }
    }
    let lit = glow::texture(level.texture_set, tex, pal);
    if let Some(colour) = light::glow_colour(tex, &lit, pal) {
        for part in [&mesh.opaque, &mesh.cutout] {
            for t in part.indices.as_chunks::<3>().0 {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| i as usize);
                let tile = ([a, b, c]
                    .map(|i| part.uvs[i][1])
                    .into_iter()
                    .fold(f32::MAX, f32::min)
                    * level_mesh::TILES as f32
                    + 1e-3) as usize;
                let electric = glow::light_tile(level.texture_set, tile);
                if !glow::torch_tile(level.texture_set, tile) && !electric {
                    continue;
                }
                let n = part.normals[a];
                let centre = [0, 1, 2].map(|k| {
                    (part.positions[a][k] + part.positions[b][k] + part.positions[c][k]) / 3.0
                        + n[k] * 0.35
                });
                // A face's two triangles give one light.
                if lights.iter().any(|l: &Light| {
                    (0..3).map(|k| (l.pos[k] - centre[k]).powi(2)).sum::<f32>() < 0.5
                }) {
                    continue;
                }
                // Electric lights come many to a room: each throws less.
                let scale = if electric { ELECTRIC_LIGHT } else { 1.0 };
                lights.push(Light {
                    pos: centre,
                    colour: colour.map(|c| c * scale),
                });
            }
        }
    }
    lights
}

/// Sprite layers for static (`OBJ`) and animated (`ANIMOBJ`) objects.
fn object_layers(data: &mut GameData, level: &Level, pal: &Palette) -> Vec<SceneLayer> {
    let mut layers = Vec::new();
    let mut statics = LayerBuilder::default();
    let mut animated = LayerBuilder::default();
    let obj = (level.object_set != 0xFF)
        .then(|| data.gfx("OBJ", level.object_set).ok())
        .flatten();
    let anim = (level.anim_object != 0xFF)
        .then(|| data.gfx("ANIMOBJ", level.anim_object).ok())
        .flatten();
    let obj_size = [64.0, obj.as_ref().map_or(704, |o| o.len() / 64) as f32];
    let anim_size = [64.0, anim.as_ref().map_or(256, |a| a.len() / 64) as f32];
    for (x, y, z, block, o) in level.cells() {
        let (cx, cz) = (x as f32 + 0.5, z as f32 + 0.5);
        let base_y = object_base_y(y, block);
        match o.kind {
            0x01..=0x1F if obj.is_some() => {
                let n = if o.kind > 0x14 { 1 } else { o.kind };
                statics.sprite([cx, base_y, cz], obj_rect(n), obj_size, 1, 0.0);
            }
            0x50..=0x5B => {
                // 0x51 animates the four 64×64 OBJ frames; the rest use ANIMOBJ.
                let (dx, dz, half) = anim_object_spot(o.kind);
                let anchor = [cx + dx, base_y, cz + dz];
                if o.kind == 0x51 {
                    if obj.is_some() {
                        statics.sprite(anchor, [0.0, 128.0, 64.0, 64.0], obj_size, 4, 64.0);
                    }
                } else if anim.is_some() {
                    let rect = match half {
                        Some(hx) => [hx, 0.0, 32.0, 64.0],
                        None => [0.0, 0.0, 64.0, 64.0],
                    };
                    animated.sprite(anchor, rect, anim_size, (anim_size[1] / 64.0) as u32, 64.0);
                }
            }
            _ => {}
        }
    }
    if let Some(obj) = obj
        && !statics.indices.is_empty()
    {
        let lit = glow::static_objects(level.object_set, &obj, pal, obj_rect);
        layers.push(SceneLayer {
            kind: LayerKind::Objects,
            ..statics.finish(glowing_rgba(&obj, 64, pal, |p| lit[p]))
        });
    }
    if let Some(anim) = anim
        && !animated.indices.is_empty()
    {
        let lit = glow::anim_object(level.anim_object, &anim, pal);
        layers.push(SceneLayer {
            kind: LayerKind::Objects,
            ..animated.finish(glowing_rgba(&anim, 64, pal, |p| lit[p]))
        });
    }
    layers
}

/// Gap between a decal and the cell face it is painted on.
const DECAL_OFFSET: f32 = 0.004;

/// A wall decal on a side or an underside is shaded as the faces there are
/// (`crate::level_mesh::SIDE_SHADE`; unverified for decals).
const SIDE_DECAL_SHADE: f32 = crate::level_mesh::SIDE_SHADE as f32 * crate::level_mesh::SHADE_STEP;

/// The half-height panels' darkening (ours).
const PANEL_SHADE: f32 = SIDE_DECAL_SHADE + 0.1;

/// Horizontal outward normals of a cell's sides in the order signs and walls
/// number them: +X, −Z, −X, +Z.
const SIDE_NORMALS: [[f32; 2]; 4] = [[1.0, 0.0], [0.0, -1.0], [-1.0, 0.0], [0.0, 1.0]];

/// Where the screen is inside the bezel of a monitor of 5 × 3 wall
/// graphics (`level_flags::DECALS_SHOW_SCREEN`), in the monitor's pixels
/// (64 per graphic): x, y, width, height (measured in the graphics of
/// "Lemmings Inside", where the bezel surrounds a still of the screen on
/// three sides and the screen runs to the bottom edge).
const MONITOR_SCREEN: [f32; 4] = [30.0, 30.0, 260.0, 162.0];

/// Texel rectangle of sign graphic `g` (0–15) in a 64×768 `SIGNS` sheet:
/// graphics 0–7 are 64×32, 8–15 are 64×64.
fn sign_rect(g: u8) -> [f32; 4] {
    if g < 8 {
        [0.0, g as f32 * 32.0, 64.0, 32.0]
    } else {
        [0.0, 256.0 + (g - 8) as f32 * 64.0, 64.0, 64.0]
    }
}

/// Sign (`0x20`–`0x3F`) and wall-decal (`0x70`–`0xEF`) layers
/// ([L3DEdit] semantics, unverified).
fn decal_layers(
    data: &mut GameData,
    level: &Level,
    blocks: &BlockSet,
    pal: &Palette,
) -> Vec<SceneLayer> {
    let signs = (level.sign_set != 0xFF)
        .then(|| data.gfx("SIGNS", level.sign_set).ok())
        .flatten();
    let walls = (level.walls_set != 0xFF)
        .then(|| data.gfx("WALLS", level.walls_set).ok())
        .flatten();
    let sign_tex = [64.0, signs.as_ref().map_or(768, |s| s.len() / 64) as f32];
    let wall_tex = [64.0, walls.as_ref().map_or(1024, |w| w.len() / 64) as f32];
    let (mut sign_b, mut wall_b) = (LayerBuilder::default(), LayerBuilder::default());
    let mut screen_b = LayerBuilder::default();
    for (x, y, z, block, o) in level.cells() {
        let base_y = object_base_y(y, block);
        let (cx, cz) = (x as f32 + 0.5, z as f32 + 0.5);
        match o.kind {
            0x20..=0x3F if signs.is_some() => {
                // Low 2 bits: the edge; bits 2–3: the graphic pair. The front
                // graphic faces out of the cell, the back one into it.
                let n = SIDE_NORMALS[(o.kind & 3) as usize];
                let pair = (o.kind >> 2) & 3;
                let (front, back) = if o.kind < 0x30 {
                    (8 + pair, 12 + pair)
                } else {
                    [(0, 2), (1, 3), (4, 6), (5, 7)][pair as usize]
                };
                let at = |d: f32| [cx + n[0] * d, base_y, cz + n[1] * d];
                let (fr, br) = (sign_rect(front), sign_rect(back));
                sign_b.vertical_quad(
                    at(0.5 + DECAL_OFFSET),
                    n,
                    1.0,
                    fr[3] / 64.0,
                    fr,
                    sign_tex,
                    0.0,
                );
                sign_b.vertical_quad(
                    at(0.5 - DECAL_OFFSET),
                    [-n[0], -n[1]],
                    1.0,
                    br[3] / 64.0,
                    br,
                    sign_tex,
                    0.0,
                );
            }
            0x70..=0xEF if walls.is_some() => {
                let rect = [0.0, (o.kind & 0xF) as f32 * 64.0, 64.0, 64.0];
                let (x0, z0, x1, z1) = (x as f32, z as f32, x as f32 + 1.0, z as f32 + 1.0);
                match o.kind >> 4 {
                    side @ 0x7..=0xA => {
                        // On the face between the cell and its neighbour on
                        // that side, facing whichever of the two is open:
                        // decals in an empty cell face into it (the 5×3
                        // monitor screen on "Lemmings Inside" only reads left
                        // to right that way), and one between two empty
                        // cells shows on both sides. A block drawing nothing
                        // counts as open: the outer walls of Fun 10 "Castle
                        // Lemmalot" are decals between its courtyard's cells
                        // and invisible blocks, and show from outside too.
                        let n = SIDE_NORMALS[(side - 0x7) as usize];
                        let solid = |dx: i32, dz: i32| {
                            let (nx, nz) = (x as i32 + dx, z as i32 + dz);
                            if !(0..SIZE_X as i32).contains(&nx)
                                || !(0..SIZE_Z as i32).contains(&nz)
                            {
                                return false;
                            }
                            let c = level.block(nx as usize, y, nz as usize);
                            !c.is_empty()
                                && !level_mesh::INVISIBLE_IDS.contains(&c.id)
                                && !blocks.defs[c.id as usize].is_placeholder()
                        };
                        let (own, next) = (solid(0, 0), solid(n[0] as i32, n[1] as i32));
                        let face = |d: f32| [cx + n[0] * (0.5 + d), base_y, cz + n[1] * (0.5 + d)];
                        let sides = [(own || !next, 1.0), (!own, -1.0)];
                        for (shown, s) in sides {
                            if shown {
                                let normal = [n[0] * s, n[1] * s];
                                let at = face(DECAL_OFFSET * s);
                                wall_b.vertical_quad(
                                    at,
                                    normal,
                                    1.0,
                                    1.0,
                                    rect,
                                    wall_tex,
                                    SIDE_DECAL_SHADE,
                                );
                            }
                        }
                        // With the level's flag, the first 15 graphics are
                        // a monitor of 5 × 3, and the game screen shows in
                        // its bezel, the whole screen stretched over the
                        // still there (verified on "Lemmings Inside",
                        // 2026-11-17: the original shows the live screen,
                        // panel and all, endlessly within itself; the still
                        // is of another level, never seen).
                        let tile = (o.kind & 0xF) as u32;
                        if level.flags & level_flags::DECALS_SHOW_SCREEN == 0 || tile >= 15 {
                            continue;
                        }
                        // The part of the screen on this graphic, in the
                        // monitor's pixels.
                        let (gx, gy) = ((tile % 5) as f32 * 64.0, (tile / 5) as f32 * 64.0);
                        let [sx, sy, sw, sh] = MONITOR_SCREEN;
                        let (x0, x1) = (sx.max(gx), (sx + sw).min(gx + 64.0));
                        let (y0, y1) = (sy.max(gy), (sy + sh).min(gy + 64.0));
                        if x0 >= x1 || y0 >= y1 {
                            continue;
                        }
                        let rect = [x0 - sx, y0 - sy, x1 - x0, y1 - y0];
                        // How far across the face from its middle towards
                        // the graphic's right edge, and up.
                        let along = ((x0 + x1) / 2.0 - gx) / 64.0 - 0.5;
                        let up = (gy + 64.0 - y1) / 64.0;
                        for (shown, s) in sides {
                            if shown {
                                let normal = [n[0] * s, n[1] * s];
                                // The graphic's right on this side, as
                                // `vertical_quad` lays it out.
                                let right = [normal[1], -normal[0]];
                                let p = face(2.0 * DECAL_OFFSET * s);
                                let at =
                                    [p[0] + right[0] * along, p[1] + up, p[2] + right[1] * along];
                                screen_b.vertical_quad(
                                    at,
                                    normal,
                                    (x1 - x0) / 64.0,
                                    (y1 - y0) / 64.0,
                                    rect,
                                    [sw, sh],
                                    0.0,
                                );
                            }
                        }
                    }
                    flat @ (0xB | 0xC) => {
                        // Underside (0xB) or top (0xC) of the cell, facing
                        // whichever of the cell and its neighbour below or
                        // above is open, as side decals do: the corridor
                        // ceilings of "Alilemm's" (`LEVEL.019`) are top
                        // decals in empty cells under invisible blocks,
                        // seen from below. The image's bottom edge faces −X.
                        let up = flat == 0xC;
                        let ny = if up { y as i32 + 1 } else { y as i32 - 1 };
                        let next =
                            (0..16).contains(&ny) && !level.block(x, ny as usize, z).is_empty();
                        let own = !block.is_empty();
                        let plane = if up { base_y + 1.0 } else { base_y };
                        let face = |b: &mut LayerBuilder, y: f32, facing_up: bool| {
                            if facing_up {
                                b.quad(
                                    [[x0, y, z0], [x0, y, z1], [x1, y, z1], [x1, y, z0]],
                                    rect,
                                    wall_tex,
                                    crate::level_mesh::face_shade(0, true),
                                );
                            } else {
                                b.quad(
                                    [[x0, y, z1], [x0, y, z0], [x1, y, z0], [x1, y, z1]],
                                    rect,
                                    wall_tex,
                                    SIDE_DECAL_SHADE,
                                );
                            }
                        };
                        // Outwards (away from the cell), then inwards.
                        let out = if up { DECAL_OFFSET } else { -DECAL_OFFSET };
                        if own || !next {
                            face(&mut wall_b, plane + out, up);
                        }
                        if !own {
                            face(&mut wall_b, plane - out, !up);
                        }
                    }
                    half @ (0xD | 0xE) => {
                        // Half-height, darkened panel through the middle of the
                        // cell: along Z (0xD) or along X (0xE), seen from both sides.
                        let n = if half == 0xD { [1.0, 0.0] } else { [0.0, 1.0] };
                        let c = [cx, base_y, cz];
                        wall_b.vertical_quad(c, n, 1.0, 0.5, rect, wall_tex, PANEL_SHADE);
                        wall_b.vertical_quad(
                            c,
                            [-n[0], -n[1]],
                            1.0,
                            0.5,
                            rect,
                            wall_tex,
                            PANEL_SHADE,
                        );
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    let mut layers = Vec::new();
    if let Some(s) = signs
        && !sign_b.indices.is_empty()
    {
        layers.push(sign_b.finish(indexed_to_rgba(&s, 64, pal)));
    }
    if let Some(w) = walls
        && !wall_b.indices.is_empty()
    {
        layers.push(wall_b.finish(indexed_to_rgba(&w, 64, pal)));
    }
    if !screen_b.indices.is_empty() {
        // Black until the first frame is drawn.
        let black = RgbaImage {
            width: 1,
            height: 1,
            texels: vec![0, 0, 0, 255].into(),
        };
        // Marked as a screen for the shader (`scene.wgsl`): a negative
        // light's z.
        for v in screen_b
            .vertices
            .chunks_mut(crate::scene_render::VERTEX_FLOATS)
        {
            v[crate::scene_render::VERTEX_FLOATS - 1] = -1.0;
        }
        layers.push(SceneLayer {
            screen: true,
            kind: LayerKind::Screen,
            ..screen_b.finish(black)
        });
    }
    layers
}

/// The first atlas cell holding the level's `TRAPS` frames (64×64 each),
/// after the lemming cells; [`TRAP_ATLAS_CELLS`] are reserved.
pub const TRAP_ATLAS_FIRST: u32 =
    (l3d_formats::mhc::MANIFEST_ENTRIES as u32).div_ceil(ATLAS_COLUMNS) * ATLAS_COLUMNS;
pub const TRAP_ATLAS_CELLS: u32 = 8;
/// The first atlas cell holding `BOMBNUMB.GFX` (32×32 each, in the top-left
/// of their cells): the countdown digits 1–5, then `?`, an arrow, a blank.
pub const BOMBNUMB_ATLAS_FIRST: u32 = TRAP_ATLAS_FIRST + TRAP_ATLAS_CELLS;
/// The exit block's id (`docs/spec/blk.md`).
pub const EXIT_ID: usize = 1;

/// The first atlas cell holding the exit door's four pictures (64×64 each,
/// from the level's texture set): closed, three-quarters closed, half open,
/// open.
pub const DOOR_ATLAS_FIRST: u32 = BOMBNUMB_ATLAS_FIRST + 8;
pub const DOOR_FRAMES: u32 = 4;
/// The first atlas cell holding the crack frames of `GFX/OVERLAY.000`
/// (64×64 each, black where set, clear elsewhere): a crack network growing
/// over [`CRACK_FRAMES`] frames, drawn over blocks being bashed.
pub const CRACK_ATLAS_FIRST: u32 = DOOR_ATLAS_FIRST + DOOR_FRAMES;
pub const CRACK_FRAMES: u32 = 16;
/// The first atlas cell holding the level's texture set, four 64×64 tiles
/// per cell (tile `t` in cell `TILE_ATLAS_FIRST + t / 4`, at x `(t % 2) · 64`,
/// y `(t / 2 % 2) · 64`): the pieces flying off a bashed block.
pub const TILE_ATLAS_FIRST: u32 = CRACK_ATLAS_FIRST + CRACK_FRAMES;
pub const TILE_ATLAS_CELLS: u32 = 25;
/// Rows in the sprite atlas.
pub const ATLAS_ROWS: u32 = (TILE_ATLAS_FIRST + TILE_ATLAS_CELLS).div_ceil(ATLAS_COLUMNS);

/// Cells per row in the lemming atlas.
pub const ATLAS_COLUMNS: u32 = 32;
/// Size of one lemming cell in `LEMM.MHC`.
pub const LEMMING_CELL: u32 = 128;
/// Size of a `TRAPS` frame.
pub const TRAP_FRAME: u32 = 64;

/// All `LEMM.MHC` cells packed into one texture, [`ATLAS_COLUMNS`] per row
/// (cell `i` at column `i % ATLAS_COLUMNS`, row `i / ATLAS_COLUMNS`), then
/// the level's `TRAPS` frames from [`TRAP_ATLAS_FIRST`] and the further
/// pictures listed with the other `*_ATLAS_FIRST` constants.
///
/// What every level shares (the lemmings, the countdown digits, the crack
/// frames) is made once (`ATLAS_BASE`; a second each time on a slow TV);
/// each level copies it and adds its own: the trap's frames, the exit door
/// and its texture set's tiles.
fn lemming_atlas(
    data: &mut GameData,
    pal: &Palette,
    traps: Option<(u8, &[u8])>,
    door: &[u8],
    tiles: &[u8],
) -> Result<RgbaImage, l3d_formats::Error> {
    let base = match ATLAS_BASE.get() {
        Some(b) => b,
        None => {
            // Made in the background since the start (`prepare_atlas`)
            // unless that failed: waiting for it, or making it here.
            let _making = ATLAS_MAKING.lock();
            match ATLAS_BASE.get() {
                Some(b) => b,
                None => {
                    let b = atlas_base(data, pal)?;
                    ATLAS_BASE.get_or_init(|| b)
                }
            }
        }
    };
    let w = ATLAS_COLUMNS * LEMMING_CELL;
    let mut texels = base.to_vec();
    // Writes a `size`-wide square of palette indices into cell `cell` at
    // (`ox`, `oy`) within it, glowing by `glow` of each index.
    let mut put = |cell: u32, ox: u32, oy: u32, src: &[u8], size: u32, glow: &dyn Fn(u8) -> f32| {
        let (cx, cy) = (
            (cell % ATLAS_COLUMNS) * LEMMING_CELL + ox,
            (cell / ATLAS_COLUMNS) * LEMMING_CELL + oy,
        );
        for y in 0..size {
            for x in 0..size {
                let i = src[(y * size + x) as usize];
                let [r, g, b] = pal[i as usize];
                let at = (((cy + y) * w + cx + x) * 4) as usize;
                texels[at..at + 4].copy_from_slice(&[r, g, b, glow::alpha(i, glow(i))]);
            }
        }
    };
    let frame = (TRAP_FRAME * TRAP_FRAME) as usize;
    let (trap, trap_pixels) = traps.unwrap_or_default();
    for (k, f) in trap_pixels
        .chunks_exact(frame)
        .take(TRAP_ATLAS_CELLS as usize)
        .enumerate()
    {
        // Only the trap frames (and some lemming cells) glow.
        put(TRAP_ATLAS_FIRST + k as u32, 0, 0, f, TRAP_FRAME, &|i| {
            glow::trap(trap, i, pal)
        });
    }
    for (k, f) in door
        .as_chunks::<{ 64 * 64 }>()
        .0
        .iter()
        .take(DOOR_FRAMES as usize)
        .enumerate()
    {
        put(DOOR_ATLAS_FIRST + k as u32, 0, 0, f, 64, &|_| 0.0);
    }
    for (t, f) in tiles
        .as_chunks::<{ 64 * 64 }>()
        .0
        .iter()
        .take(4 * TILE_ATLAS_CELLS as usize)
        .enumerate()
    {
        let (ox, oy) = ((t as u32 % 2) * 64, (t as u32 / 2 % 2) * 64);
        put(TILE_ATLAS_FIRST + t as u32 / 4, ox, oy, f, 64, &|_| 0.0);
    }
    Ok(RgbaImage {
        width: w,
        height: ATLAS_ROWS * LEMMING_CELL,
        texels: texels.into(),
    })
}

/// The atlas's texels every level shares, made once ([`atlas_base`]), and
/// held while it is being made.
static ATLAS_BASE: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
static ATLAS_MAKING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Makes the atlas's shared part in the background, from the game data in
/// `dir`, while the title shows (a second on a slow TV), so that the first
/// level needn't.
pub fn prepare_atlas(dir: std::path::PathBuf) {
    std::thread::spawn(move || {
        let _making = ATLAS_MAKING.lock();
        if ATLAS_BASE.get().is_some() {
            return;
        }
        let made = GameData::open(&dir).and_then(|mut data| {
            let pal = data.palette("GFX/LM3D.PAL")?;
            atlas_base(&mut data, &pal)
        });
        match made {
            Ok(b) => {
                let _ = ATLAS_BASE.set(b);
            }
            Err(e) => l3d_engine::log::warn!("sprite atlas: {e}"),
        }
    });
}

/// The atlas without a level's own cells (left clear): the lemming cells,
/// the countdown digits and the crack frames.
fn atlas_base(data: &mut GameData, pal: &Palette) -> Result<Vec<u8>, l3d_formats::Error> {
    // The 128-pixel sprites; the 64-pixel set (same cells) doubled if missing.
    let (raw, scale) = match data.read("LEMM/LEMM128.MHC") {
        Ok(raw) => (raw, 1),
        Err(_) => (data.read("LEMM/LEMM.MHC")?, 2),
    };
    let mhc = l3d_formats::mhc::MhcFile::parse(&raw, (LEMMING_CELL / scale) as usize)?;
    let n = mhc.entries.len() as u32;
    let (w, h) = (ATLAS_COLUMNS * LEMMING_CELL, ATLAS_ROWS * LEMMING_CELL);
    let mut pixels = vec![0u8; (w * h) as usize];
    // Copies a `size`-wide square image into the top-left of cell `i`.
    let mut put_sized = |i: u32, cell: &[u8], size: u32| {
        let (ox, oy) = (
            (i % ATLAS_COLUMNS) * LEMMING_CELL,
            (i / ATLAS_COLUMNS) * LEMMING_CELL,
        );
        for y in 0..size {
            let dst = ((oy + y) * w + ox) as usize;
            let src = (y * size) as usize;
            pixels[dst..dst + size as usize].copy_from_slice(&cell[src..src + size as usize]);
        }
    };
    let mut put = |i: u32, cell: &[u8]| put_sized(i, cell, LEMMING_CELL);
    for i in 0..n {
        let cell = mhc.cell(i as usize)?;
        if scale == 1 {
            put(i, &cell.pixels);
        } else {
            let s = cell.size;
            let doubled: Vec<u8> = (0..s * 2)
                .flat_map(|y| (0..s * 2).map(move |x| (x, y)))
                .map(|(x, y)| cell.pixels[(y / 2) * s + x / 2])
                .collect();
            put(i, &doubled);
        }
    }
    let cell_of = |p: usize| {
        let (x, y) = (p as u32 % w, p as u32 / w);
        y / LEMMING_CELL * ATLAS_COLUMNS + x / LEMMING_CELL
    };
    let sheet = &l3d_formats::sheets::BOMBNUMB;
    if let Ok(digits) = data.read(sheet.path).and_then(|raw| sheet.cut(&raw)) {
        for (k, d) in digits.iter().take(8).enumerate() {
            put_sized(BOMBNUMB_ATLAS_FIRST + k as u32, &d.pixels, d.width as u32);
        }
    }
    let image = glowing_rgba(&pixels, w, pal, |p| {
        let cell = cell_of(p);
        if cell < n {
            glow::lemming(cell, pixels[p], pal)
        } else {
            0.0
        }
    });
    let mut texels = image.texels.to_vec();
    // The crack frames: `OVERLAY.000` holds 1-bit 64×64 frames, 8 bytes per
    // row, the most significant bit leftmost (`docs/spec/graphics.md`).
    if let Ok(overlay) = data.read("GFX/OVERLAY.000") {
        for (k, frame) in overlay
            .as_chunks::<{ 64 * 8 }>()
            .0
            .iter()
            .take(CRACK_FRAMES as usize)
            .enumerate()
        {
            let cell = CRACK_ATLAS_FIRST + k as u32;
            let (cx, cy) = (
                (cell % ATLAS_COLUMNS) * LEMMING_CELL,
                (cell / ATLAS_COLUMNS) * LEMMING_CELL,
            );
            for (y, row) in frame.as_chunks::<8>().0.iter().enumerate() {
                for x in 0..64 {
                    if row[x / 8] & (0x80 >> (x % 8)) != 0 {
                        let i = (((cy + y as u32) * w + cx + x as u32) * 4) as usize;
                        texels[i..i + 4].copy_from_slice(&[0, 0, 0, 255]);
                    }
                }
            }
        }
    }
    Ok(texels)
}

/// A loaded level with its renderable content.
pub struct BuiltLevel {
    pub level: Level,
    pub blocks: BlockSet,
    pub scene: SceneData,
    pub mesh: LevelMesh,
    /// Index in `scene.layers` of the block geometry.
    pub block_layer: usize,
}

/// Whether tile `tile` of a 64-wide strip of 64×64 tiles has more opaque
/// pixels in its top half than its bottom half; `opaque(i)` says whether
/// pixel `i` of the strip is.
fn art_on_top(opaque: impl Fn(usize) -> bool, tile: u32) -> bool {
    let count = |rows: std::ops::Range<usize>| {
        let base = tile as usize * 64 * 64;
        rows.flat_map(|y| (0..64).map(move |x| base + y * 64 + x))
            .filter(|&i| opaque(i))
            .count()
    };
    count(0..32) > count(32..64)
}

/// How far the hatches' doors are open `tick` ticks into a level (0–1).
pub fn hatch_open(tick: u64) -> f32 {
    (tick as f32 / l3d_sim::HATCH_OPEN_TICKS as f32).min(1.0)
}

/// Replaces the block geometry of `scene` with a mesh of the current grid,
/// the hatches as far open as `sim` has got and its bricks drawn.
pub fn rebuild_blocks(
    scene: &SceneData,
    layer: usize,
    level: &Level,
    blocks: &BlockSet,
    sim: &l3d_sim::Simulation,
) -> SceneData {
    let mut out = scene.clone();
    let texture = out.layers[layer].texture.clone();
    let on_top = |tile: u32| {
        art_on_top(
            |i| texture.texels.get(i * 4 + 3).is_some_and(|&a| a > 0),
            tile,
        )
    };
    out.layers[layer] = block_layer(
        &level_mesh::build(
            level,
            blocks,
            &on_top,
            hatch_open(sim.tick),
            &|x, y, z| world_cut(level, &sim.world, x, y, z),
            scene.bottom_sides,
        ),
        texture,
        &scene.lights,
        level,
        blocks,
    );
    let brick_texture = out.layers[layer + 1].texture.clone();
    out.layers[layer + 1] = brick_layer(&sim.world.bricks, brick_texture);
    // The sand grains' lee, gone with what was dug away.
    if scene.solid.is_some() {
        out.solid = Some(solid_cells(&|x, y, z| {
            sim.world
                .block([x as i32, y as i32, z as i32])
                .is_some_and(|(b, _)| shows(blocks, b))
        }));
    }
    // The snow lying on the blocks, gone with what was dug away.
    if let Some(tiles) = &scene.snow_tiles
        && let Some(at) = out
            .layers
            .iter()
            .position(|l| l.vertices.get(VERTEX_FLOATS - 1) == Some(&SNOW_MARKER))
    {
        let cover = snow_cover(level, blocks, &|t| tiles[t as usize], &|x, y, z| {
            world_cut(level, &sim.world, x, y, z)
        });
        match cover {
            Some(cover) => out.layers[at] = cover,
            None => {
                out.layers.remove(at);
            }
        }
    }
    out
}

/// The cut of cell `(x, y, z)` as [`level_mesh::build`] takes it, for the
/// level as it stands in `world`.
fn world_cut(
    level: &Level,
    world: &l3d_sim::World,
    x: usize,
    y: usize,
    z: usize,
) -> (f32, f32, u8) {
    let c = [x, y, z].map(|v| v as i32);
    // Blocks lemmings pass through (the splitter's arch) are not in the
    // world and never change: whole, as the level placed them.
    if world.placed(c) == 0 {
        return level_cut(level, x, y, z);
    }
    (
        world.base(c) as f32 / 4.0,
        world.cut(c) as f32 / 4.0,
        world.placed(c),
    )
}

/// The cut of cell `(x, y, z)` as [`level_mesh::build`] takes it, for the
/// level as loaded: every block whole.
fn level_cut(level: &Level, x: usize, y: usize, z: usize) -> (f32, f32, u8) {
    (0.0, 1.0, level.block(x, y, z).segments)
}

/// How far a brick's underside lies below its top, in units: the original
/// draws bricks as thin horizontal planes with nothing vertical (owner's
/// observation); ours gets an underside a hair below so it shows from below.
const BRICK_DRAWN_THICKNESS: f32 = 0.02;

/// How far a brick's top is drawn above the simulated one, in units: a brick
/// laid level with terrain shares that terrain's top plane, and the two
/// would fight in the depth buffer.
const BRICK_DRAWN_LIFT: f32 = 1.0 / 1024.0;

/// The texture-set tile bricks show: wooden planks in a light frame, the
/// planks lying across the way the builder went (the owner's comparison
/// with the original; seen best from the lemming view).
const BRICK_TILE: usize = 40;

/// Builders' bricks as thin planks at the top of each simulated brick, each
/// face showing `texture` (the level's [`BRICK_TILE`]) once.
fn brick_layer(bricks: &[l3d_sim::Brick], texture: RgbaImage) -> SceneLayer {
    let mut b = LayerBuilder::default();
    let sub = l3d_sim::SUB as f32;
    for brick in bricks {
        let (mut lo, mut hi) = (
            brick.min.map(|v| v as f32 / sub),
            brick.max.map(|v| v as f32 / sub),
        );
        hi[1] += BRICK_DRAWN_LIFT;
        lo[1] = hi[1] - BRICK_DRAWN_THICKNESS;
        let p = |x: usize, y: usize, z: usize| {
            [[lo[0], hi[0]][x], [lo[1], hi[1]][y], [lo[2], hi[2]][z]]
        };
        // A brick is shorter along the way it was laid than across it; the
        // tile's rows (its planks) run across.
        let along_x = hi[0] - lo[0] < hi[2] - lo[2];
        let uv = |c: [f32; 3]| {
            let (fx, fz) = (
                (c[0] - lo[0]) / (hi[0] - lo[0]),
                (c[2] - lo[2]) / (hi[2] - lo[2]),
            );
            if along_x {
                [fz, 1.0 - fx]
            } else {
                [fx, 1.0 - fz]
            }
        };
        // The top and the underside, each counter-clockwise from outside,
        // shaded as tops and undersides are.
        let faces = [
            ([p(0, 1, 0), p(0, 1, 1), p(1, 1, 1), p(1, 1, 0)], true),
            ([p(0, 0, 0), p(1, 0, 0), p(1, 0, 1), p(0, 0, 1)], false),
        ];
        for (corners, top) in faces {
            let shade = crate::level_mesh::face_shade(0, top);
            let base = b.base();
            for c in corners {
                Vertex::fixed(c, uv(c), shade, false).push(&mut b.vertices);
            }
            b.indices
                .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
    b.finish(texture)
}

/// Which optional parts of the scene to draw (the options screen's Land,
/// Sea and Sky).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Show {
    pub land: bool,
    pub sea: bool,
    pub sky: bool,
    /// The bottom layer's blocks show their sides and undersides (ours, in
    /// enhanced mode). The original shows only their tops: on "Motherboard"
    /// the transistors hanging under the board in the bottom layer are not
    /// drawn (owner's comparison), as the floor plane level with the
    /// layer's top would hide them on a level with a sea.
    pub bottom_sides: bool,
    /// A sea of water has waves (ours, in enhanced mode; see [`Waves`]).
    pub waves: bool,
    /// A sea of water with waves mirrors the level (ours, in Ultra mode).
    pub mirror: bool,
    /// Signals run along a circuit board's traces (ours, in Enhanced and
    /// Ultra modes; see [`CIRCUIT_LANDS`]).
    pub signals: bool,
    /// Weather (ours, in Ultra mode): a desert (a sea of sand) has a
    /// sandstorm; on an icy level (a sea of ice) the lemmings leave marks.
    pub storm: bool,
    /// Snow falls gently on an icy level (a sea of ice; ours, in Enhanced
    /// and Ultra modes).
    pub snow: bool,
    /// A spaceship's windows look out on space (ours, in Enhanced and Ultra
    /// modes; see [`glow::window_tile`]).
    pub windows: bool,
    /// The four rows of a textured sea just below the horizon are drawn a
    /// palette entry further down its ramp each, darker towards the
    /// horizon, unless the level's flag `0x2000` says not (the original,
    /// measured 2026-11-26: `docs/spec/level.md`).
    pub horizon_band: bool,
}

/// The sea graphics that are sand.
const SAND_SEAS: [u8; 1] = [0];
/// The sea graphics that are ice: "Alpine Assault Course", "Slippery Maze"
/// and "Ski Jump".
const SNOW_SEAS: [u8; 1] = [6];

/// The land graphics that are circuit boards, whose traces carry signals the
/// lemmings set off (ours, Enhanced and Ultra; `crate::signals`): `LAND.008`,
/// the board of "Motherboard", "Family Tree", "Across the Network" and
/// "Critical Path"; and its traces' palette colour (the board is index 127).
const CIRCUIT_LANDS: [u8; 1] = [8];
const CIRCUIT_TRACE: u8 = 125;

/// Levels whose floor shines (ours, Ultra mode): "Breakout" (`LEVEL.024`),
/// its floor glossy like an arcade game's.
const GLOSSY_LEVELS: [u32; 1] = [24];
/// How much a sea of ice shines with the level, against a polished floor's 1.
const ICE_GLOSS: f32 = 0.6;

/// The alpha marking a texel of a window's glass in the block texture (ours,
/// Enhanced and Ultra modes): below the glow's range and above the
/// see-through texels' (`scene.wgsl`'s `fs` reads 0.15–0.4 as glass).
const WINDOW_ALPHA: u8 = 64;

/// How far the level reaches along X and Z, for [`Reach::nothing_behind`]:
/// the lowest and highest cell holding a drawn block or an object, and the
/// lowest and highest land corner (land corners lie on cell corners).
struct Reach {
    cells: [(i32, i32); 2],
    land: [(i32, i32); 2],
}

impl Reach {
    fn of(level: &Level, blocks: &BlockSet) -> Self {
        let none = [(i32::MAX, i32::MIN); 2];
        let widen = |r: &mut [(i32, i32); 2], x: i32, z: i32| {
            for (k, c) in [x, z].into_iter().enumerate() {
                r[k] = (r[k].0.min(c), r[k].1.max(c));
            }
        };
        let mut reach = Reach {
            cells: none,
            land: none,
        };
        for (x, _, z, b, o) in level.cells() {
            if shows(blocks, b) || o.kind != 0 {
                widen(&mut reach.cells, x as i32, z as i32);
            }
        }
        for v in level.land_polygons.iter().flatten() {
            widen(&mut reach.land, v.x as i32, v.z as i32);
        }
        reach
    }

    /// Whether nothing of the level lies behind an upright face at `at`
    /// facing `normal`: no block, object or land beyond the block the face
    /// belongs to. Only such a window looks out on space; one in a wall with
    /// more of the level past it hid that (owner: on "Lemlab", things
    /// behind a window vanished, seen close up), which the shader's line of
    /// sight through the blocks alone missed. It keeps the black glass of
    /// "3D - A Lemming Odyssey" (`LEVEL.044`) too, where a tunnel leaves
    /// through the window wall.
    fn nothing_behind(&self, at: [f32; 3], normal: [f32; 3]) -> bool {
        let k = (normal[2].abs() > normal[0].abs()) as usize;
        let plane = at[k * 2].round() as i32;
        let (cells, land) = (self.cells[k], self.land[k]);
        if normal[k * 2] > 0.0 {
            // Its block spans `plane - 1..plane`.
            cells.0 >= plane - 1 && land.0 >= plane - 1
        } else {
            // Its block spans `plane..plane + 1`.
            cells.1 <= plane && land.1 <= plane + 1
        }
    }
}

/// Whether block `b` is drawn: not empty, invisible or a placeholder.
fn shows(blocks: &BlockSet, b: BlockCell) -> bool {
    !b.is_empty()
        && !level_mesh::INVISIBLE_IDS.contains(&b.id)
        && !blocks.defs[b.id as usize].is_placeholder()
}

/// The grid's cells for which `solid(x, y, z)`, a bit each, as
/// [`SceneData::solid`].
fn solid_cells(solid: &dyn Fn(usize, usize, usize) -> bool) -> std::sync::Arc<[u32]> {
    (0..crate::scene_render::SOLID_WORDS)
        .map(|w| {
            let (y, z) = (w / SIZE_Z, w % SIZE_Z);
            (0..SIZE_X).fold(0u32, |bits, x| bits | (solid(x, y, z) as u32) << x)
        })
        .collect()
}

/// Whether any slippery block of `level` has its top open at height `y`
/// (within the gloss shader's reach of it).
fn slippery_tops_at(level: &Level, blocks: &BlockSet, y: f32) -> bool {
    level.cells().any(|(x, cy, z, b, _)| {
        let top = cy as f32 + (8 - b.segments.leading_zeros()) as f32 / 4.0;
        let open = cy + 1 >= l3d_formats::level::SIZE_Y || level.block(x, cy + 1, z).is_empty();
        !b.is_empty()
            && blocks.defs[b.id as usize].flags & l3d_formats::blk::flags::SLIPPERY != 0
            && open
            && (top - y).abs() < 0.02
    })
}

/// The height of the mirror for a glossy level's floor: the ground where it
/// draws land, which lies just under it, so that the blocks standing there
/// meet their reflections; else the commonest top of its blocks.
fn glossy_floor(level: &Level, show: Show) -> Option<f32> {
    let land = show.land
        && level.land_gfx != 0xFF
        && level.flags & level_flags::LAND_INVISIBLE == 0
        && !level.land_polygons.is_empty();
    if land {
        return Some(GROUND_Y);
    }
    floor_height(level)
}

/// The height of `level`'s floor: the commonest top of a column's highest
/// block, if there are blocks.
fn floor_height(level: &Level) -> Option<f32> {
    let mut counts = std::collections::BTreeMap::<u32, u32>::new();
    for x in 0..SIZE_X {
        for z in 0..SIZE_Z {
            let top = (0..l3d_formats::level::SIZE_Y).rev().find_map(|y| {
                let b = level.block(x, y, z);
                (!b.is_empty()).then(|| y as u32 * 4 + (8 - b.segments.leading_zeros()))
            });
            if let Some(t) = top {
                *counts.entry(t).or_default() += 1;
            }
        }
    }
    let (top, _) = counts.into_iter().max_by_key(|&(_, c)| c)?;
    Some(top as f32 / 4.0)
}

/// The average brightness (0–255) below which an all-round sky is a night
/// sky of stars: the starry and nebula skies are far below it, the
/// candy-floss one far above (ours, by eye).
const STARRY_MEAN: f32 = 100.0;

/// Snow lying on an icy level (ours, Ultra mode): a layer `SNOW_DEPTH` deep
/// over the flat tops of whole blocks and the slopes of whole ramps whose
/// surface tile is snow, open above, thinning to nothing towards edges with
/// no snow beyond. Finely divided, `SNOW_DIVISIONS` a side per cell, so that
/// the lemmings' marks (`crate::marks`) press into it (`scene.wgsl`).
pub const SNOW_DEPTH: f32 = 0.12;
const SNOW_DIVISIONS: usize = 20;
/// How far in from an open edge the snow takes to reach its depth, in units.
const SNOW_TAPER: f32 = 0.2;

/// Whether texture-set tile `tile` (64×64 indexed texels in `tex`) shows
/// snow: on average near white and barely tinted.
fn snowy_tile(tex: &[u8], pal: &Palette, tile: u8) -> bool {
    let Some(px) = tex.get(tile as usize * 64 * 64..(tile as usize + 1) * 64 * 64) else {
        return false;
    };
    let mut sum = [0u32; 3];
    for &p in px {
        let c = pal[p as usize];
        (0..3).for_each(|k| sum[k] += c[k] as u32);
    }
    let mean = sum.map(|s| s as f32 / px.len() as f32 / 255.0);
    let low = mean.iter().cloned().fold(1.0, f32::min);
    let high = mean.iter().cloned().fold(0.0, f32::max);
    low > 0.72 && high - low < 0.15
}

/// The snow lying on `level` (see [`SNOW_DEPTH`]), as left by `cut` (as
/// [`level_mesh::build`] takes it), `snowy(tile)` saying which top tiles are
/// snow; `None` with none.
fn snow_cover(
    level: &Level,
    blocks: &BlockSet,
    snowy: &dyn Fn(u8) -> bool,
    cut: &dyn Fn(usize, usize, usize) -> (f32, f32, u8),
) -> Option<SceneLayer> {
    let open = |x: usize, y: usize, z: usize| {
        y + 1 >= l3d_formats::level::SIZE_Y || level.block(x, y + 1, z).is_empty()
    };
    // The height of the surface snow lies on in cell (x, y, z) at world x
    // and z, when snow lies there.
    let surface = |x: i32, y: i32, z: i32| -> Option<Box<dyn Fn(f32, f32) -> f32>> {
        if x < 0 || y < 0 || z < 0 || x >= SIZE_X as i32 || z >= SIZE_Z as i32 {
            return None;
        }
        let (xu, yu, zu) = (x as usize, y as usize, z as usize);
        if yu >= l3d_formats::level::SIZE_Y {
            return None;
        }
        let cell = level.block(xu, yu, zu);
        if cell.is_empty() || level_mesh::INVISIBLE_IDS.contains(&cell.id) {
            return None;
        }
        let def = &blocks.defs[cell.id as usize];
        let (base, top, _) = cut(xu, yu, zu);
        if def.is_placeholder() || base > 0.0 || top < 1.0 || !open(xu, yu, zu) {
            return None;
        }
        // The local height over a cell at rotation 0 (`level_mesh`'s
        // shapes): a flat top, a 45° ramp rising towards −Z, a 22.5° one
        // over the upper half.
        let (face, rise): (FaceDir, fn(f32) -> f32) = match cell.shape {
            0 if cell.segments & 0b1000 != 0 => (FaceDir::PosY, |_| 1.0),
            5 if cell.segments == 0b1111 => (FaceDir::PosZ, |lz| 1.0 - lz),
            8 if cell.segments == 0b1111 => (FaceDir::PosZ, |lz| 1.0 - 0.5 * lz),
            _ => return None,
        };
        if !snowy(def.face(face).texture) {
            return None;
        }
        let back = (4 - level_mesh::effective_rotation(cell.shape, cell.rotation)) % 4;
        Some(Box::new(move |wx, wz| {
            let local = level_mesh::rotate_point([wx - x as f32, 0.0, wz - z as f32], back);
            y as f32 + rise(local[2].clamp(0.0, 1.0))
        }))
    };
    let mut b = LayerBuilder::default();
    let n = SNOW_DIVISIONS;
    for (x, y, z, _, _) in level.cells() {
        let (xi, yi, zi) = (x as i32, y as i32, z as i32);
        let Some(height) = surface(xi, yi, zi) else {
            continue;
        };
        // Whether snow carries on over each side (−x, +x, −z, +z): on a
        // neighbour, level with or a step either side of this cell, whose
        // snow meets this cell's halfway along that side.
        let mids = [(0.0, 0.5), (1.0, 0.5), (0.5, 0.0), (0.5, 1.0)];
        let steps = [(-1, 0), (1, 0), (0, -1), (0, 1)];
        let sides: [bool; 4] = std::array::from_fn(|k| {
            let (mx, mz) = (x as f32 + mids[k].0, z as f32 + mids[k].1);
            let here = height(mx, mz);
            !(-1..=1).any(|dy| {
                surface(xi + steps[k].0, yi + dy, zi + steps[k].1)
                    .is_some_and(|there| (there(mx, mz) - here).abs() < 0.01)
            })
        });
        let base = b.base();
        for j in 0..=n {
            for i in 0..=n {
                let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
                let mut edge = f32::INFINITY;
                for (open, d) in sides.iter().zip([u, 1.0 - u, v, 1.0 - v]) {
                    if *open {
                        edge = edge.min(d);
                    }
                }
                let depth = SNOW_DEPTH * (edge / SNOW_TAPER).min(1.0);
                let (wx, wz) = (x as f32 + u, z as f32 + v);
                let ground = height(wx, wz);
                b.vertices.extend([
                    wx,
                    ground + depth,
                    wz,
                    wx,
                    wz,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    depth,
                    ground,
                    SNOW_MARKER,
                ]);
            }
        }
        let at = |i: usize, j: usize| base + (j * (n + 1) + i) as u32;
        for j in 0..n {
            for i in 0..n {
                let (a, bb, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                b.indices.extend([a, bb, c, a, c, d]);
            }
        }
    }
    if b.indices.is_empty() {
        return None;
    }
    Some(SceneLayer {
        vertices: b.vertices,
        indices: b.indices,
        texture: snow_texture(),
        smooth: true,
        screen: false,
        kind: LayerKind::Snow,
    })
}

/// The vertex light's z marking snow lying on the level (`scene.wgsl`'s
/// `VIn::light`).
const SNOW_MARKER: f32 = -3.0;

/// A tile of fresh snow: near white, faintly grained.
fn snow_texture() -> RgbaImage {
    let size = 64u32;
    let texels = (0..size * size)
        .flat_map(|i| {
            let h = (i.wrapping_mul(2_654_435_761) >> 24) as i32 % 9 - 4;
            let c = |v: i32| (v + h).clamp(0, 255) as u8;
            [c(232), c(240), c(246), 255]
        })
        .collect();
    RgbaImage {
        width: size,
        height: size,
        texels,
    }
}

/// Builds everything drawn for level `n`.
pub fn build(data: &mut GameData, n: u32, show: Show) -> Result<BuiltLevel, l3d_formats::Error> {
    let level = data.level(n)?;
    let blocks = data.blocks(n)?;
    let pal = data.palette("GFX/LM3D.PAL")?;
    let tex = data.gfx("TEXTURE", level.texture_set)?;
    let mesh = level_mesh::build(
        &level,
        &blocks,
        &|tile| art_on_top(|i| tex.get(i).is_some_and(|&p| p != 0), tile),
        0.0,
        &|x, y, z| level_cut(&level, x, y, z),
        show.bottom_sides,
    );
    let mut scene = SceneData {
        bottom_sides: show.bottom_sides,
        ..SceneData::default()
    };

    let flags = level.flags;
    let surround = flags & level_flags::SURROUND_SKY != 0;
    scene.storm = show.storm && !surround && SAND_SEAS.contains(&level.sea_gfx);
    if scene.storm {
        scene.solid = Some(solid_cells(&|x, y, z| shows(&blocks, level.block(x, y, z))));
    }
    scene.snow = show.snow && !surround && SNOW_SEAS.contains(&level.sea_gfx);
    scene.marks = show.storm && SNOW_SEAS.contains(&level.sea_gfx);
    if show.mirror
        && GLOSSY_LEVELS.contains(&n)
        && let Some(floor) = glossy_floor(&level, show)
    {
        scene.mirror = Some(floor);
        scene.glossy = 1.0;
    } else if show.mirror
        && show.sea
        && !surround
        && SNOW_SEAS.contains(&level.sea_gfx)
        && flags & level_flags::SEA_SOLID_COLOUR == 0
    {
        // A sea of ice shines faintly with the level.
        scene.mirror = Some(SEA_Y);
        scene.glossy = ICE_GLOSS;
    }

    if show.sea
        && level.sea_gfx != 0xFF
        && !surround
        && flags & level_flags::SEA_SOLID_COLOUR == 0
        && let Ok(sea) = data.gfx("SEA", level.sea_gfx)
    {
        // With the "128×128" flag the 16 KB file is one 128×128 texture;
        // otherwise it is a 64-wide strip of 64×64 frames, which animate (one
        // per frame the original draws, `scene.wgsl`) unless the level says
        // the sea is still. A 128×128 sea spans 4 units times [`FLOOR_SCALE`]
        // (Fun 1), a 64×64 frame 4 units (Fun 2 and Tricky 11), whatever the
        // half-scale flag (measured with marked textures, `docs/spec/camera.md`).
        let (pixels, tile, size, frames) = if flags & level_flags::SEA_128 != 0 {
            (
                &sea[..(128 * 128).min(sea.len())],
                4.0 * FLOOR_SCALE,
                128.0,
                1,
            )
        } else {
            let frames = if flags & level_flags::SEA_STILL != 0 {
                1
            } else {
                (sea.len() / (64 * 64)).max(1) as u32
            };
            (
                &sea[..(64 * 64 * frames as usize).min(sea.len())],
                4.0,
                64.0,
                frames,
            )
        };
        // With the horizon band, the frames again for each of its rows'
        // shades, each a palette entry further on than the last.
        let banded = show.horizon_band && flags & level_flags::NO_HORIZON_BAND == 0;
        let img = if banded {
            let shaded: Vec<u8> = (0..HORIZON_BAND_SHADES)
                .flat_map(|k| pixels.iter().map(move |&p| p.saturating_add(k)))
                .collect();
            indexed_to_rgba(&shaded, size as u32, &pal)
        } else {
            indexed_to_rgba(pixels, size as u32, &pal)
        };
        // The flag `0x4000` draws it at twice that scale (measured with a
        // marked sea on Tricky 11 "A Head Above the Rest", `docs/spec/camera.md`).
        let tile = if flags & level_flags::SEA_DOUBLE_SCALE != 0 {
            tile * 2.0
        } else {
            tile
        };
        // The header's water speeds, in texels per 1/17.5 s (measured with
        // a marked sea, `docs/spec/camera.md`).
        let per_second = SEA_DRIFT_STEPS_PER_SECOND / size;
        let drift = [
            level.water_speed_x as f32 * per_second,
            level.water_speed_z as f32 * per_second,
        ];
        let waves = (show.waves && WATER_SEAS.contains(&level.sea_gfx)).then(|| {
            Waves::new(
                &level,
                flags & level_flags::LAND_INVISIBLE == 0 && show.land,
            )
        });
        scene.waves = waves.is_some();
        // The sea's finely divided area, which the waves lift.
        let extent = SIZE_X.max(SIZE_Z) as f32 + 2.0 * WAVE_NEAR;
        scene.wave_area = waves.is_some().then_some([-WAVE_NEAR, -WAVE_NEAR, extent]);
        if waves.is_some() && show.mirror {
            scene.mirror = Some(SEA_Y);
        }
        scene.layers.push(plane_layer(
            SEA_Y,
            tile,
            img,
            frames,
            banded,
            drift,
            waves.as_ref(),
        ));
    }
    // Ice on a level mirrored in its sea shines with it, where its top lies
    // at the sea (Practice "Slippery").
    if scene.glossy == 0.0
        && let Some(sea) = scene.mirror
        && slippery_tops_at(&level, &blocks, sea)
    {
        scene.glossy = ICE_GLOSS;
        scene.glossy_slippery = true;
    }
    if show.land
        && level.land_gfx != 0xFF
        && flags & level_flags::LAND_INVISIBLE == 0
        && !level.land_polygons.is_empty()
        && let Ok(land) = data.gfx("LAND", level.land_gfx)
    {
        // With the "128" flag the file is one 128×128 texture spanning 4 grid
        // units; without it, a strip of 64×64 textures, each spanning 2 units,
        // chosen per polygon (`docs/spec/graphics.md`). Drawn at half scale,
        // it spans half that times [`FLOOR_SCALE`] (measured with marked
        // textures on levels cleared of blocks, 2026-11-02: 4 units on Fun 1
        // and Tricky 11, 2.34 on Fun 3, 1.17 for the Practice grass).
        let (size, mut tile) = if flags & level_flags::LAND_128 != 0 {
            (128, 4.0)
        } else {
            (64, 2.0)
        };
        if flags & level_flags::LAND_HALF_SCALE != 0 {
            tile *= FLOOR_SCALE / 2.0;
        }
        let count = (land.len() / (size * size)).max(1);
        for index in 0..count {
            let polys: Vec<_> = level
                .land_polygons
                .iter()
                .enumerate()
                .filter(|(_, p)| land_texture(p) % count == index)
                .collect();
            if polys.is_empty() {
                continue;
            }
            let pixels = &land[index * size * size..((index + 1) * size * size).min(land.len())];
            let img = indexed_to_rgba(pixels, size as u32, &pal);
            let circuit = show.signals && CIRCUIT_LANDS.contains(&level.land_gfx);
            if circuit {
                scene.circuit = Some(crate::signals::CircuitBoard {
                    trace: pixels.iter().map(|&p| p == CIRCUIT_TRACE).collect(),
                    texels: size,
                    per_unit: size as f32 / tile,
                });
            }
            let mut layer = land_layer(&polys, level.land_polygons.len(), img, tile);
            if circuit {
                // Marked as a circuit board for the shader (`scene.wgsl`).
                for v in layer
                    .vertices
                    .chunks_mut(crate::scene_render::VERTEX_FLOATS)
                {
                    v[crate::scene_render::VERTEX_FLOATS - 1] = -2.0;
                }
            }
            scene.layers.push(layer);
        }
    }
    let block_layer_index = scene.layers.len();
    scene.lights = level_lights(data, &level, &tex, &mesh, &pal);
    scene.layers.push(block_layer(
        &mesh,
        {
            let torches = glow::texture(level.texture_set, &tex, &pal);
            let current = glow::electric(&tex, &glow::electric_runs(&level, &blocks), &pal);
            let ice = glow::ice(&tex, &glow::ice_tiles(&blocks), &pal);
            let mut img = glowing_rgba(&tex, 64, &pal, |p| torches[p].max(current[p]).max(ice[p]));
            if show.windows {
                let mut texels = img.texels.to_vec();
                const TILE: usize = 64 * 64;
                for t in (0..tex.len() / TILE).filter(|&t| glow::window_tile(level.texture_set, t))
                {
                    let glass = glow::window_glass(&tex[t * TILE..(t + 1) * TILE], &pal);
                    let edge = glow::glass_edge(&glass);
                    for k in (0..TILE).filter(|&k| glass[k] && !edge[k]) {
                        texels[(t * TILE + k) * 4 + 3] = WINDOW_ALPHA;
                        scene.windows = true;
                    }
                }
                img.texels = texels.into();
            }
            img
        },
        &scene.lights,
        &level,
        &blocks,
    ));
    // The cells a window's view meets the level in (`scene.wgsl`'s
    // `sees_level`).
    if scene.windows && scene.solid.is_none() {
        scene.solid = Some(solid_cells(&|x, y, z| shows(&blocks, level.block(x, y, z))));
    }
    // Builders' bricks, right after the blocks (see rebuild_blocks).
    let brick_tile = tex
        .get(BRICK_TILE * 64 * 64..(BRICK_TILE + 1) * 64 * 64)
        .unwrap_or_default();
    scene
        .layers
        .push(brick_layer(&[], indexed_to_rgba(brick_tile, 64, &pal)));
    scene.layers.extend(object_layers(data, &level, &pal));
    scene
        .layers
        .extend(decal_layers(data, &level, &blocks, &pal));
    scene.layers.extend(trap_layer(data, &level, &pal));
    // Snow lying where the lemmings leave marks (see rebuild_blocks).
    if scene.marks {
        let tiles: std::sync::Arc<[bool]> =
            (0..=255u8).map(|t| snowy_tile(&tex, &pal, t)).collect();
        if let Some(layer) = snow_cover(&level, &blocks, &|t| tiles[t as usize], &|x, y, z| {
            level_cut(&level, x, y, z)
        }) {
            scene.layers.push(layer);
        }
        scene.snow_tiles = Some(tiles);
    }

    let traps = (level.trap_type != 0xFF)
        .then(|| data.gfx("TRAPS", level.trap_type).ok())
        .flatten();
    // The exit's doorway tile and the three after it: the door opening
    // (verified for `TEXTURE.095`, tiles 8–11; [L3DEdit]).
    let door = blocks
        .defs
        .get(EXIT_ID)
        .map_or(0, |d| d.face(FaceDir::PosZ).texture as usize)
        * 64
        * 64;
    let door = tex
        .get(door..(door + 4 * 64 * 64).min(tex.len()))
        .unwrap_or_default();
    let traps = traps.as_deref().map(|t| (level.trap_type, t));
    scene.sprite_atlas = lemming_atlas(data, &pal, traps, door, &tex).ok();

    if show.sky
        && level.sky_gfx != 0xFF
        && let Ok(sky) = data.gfx("SKY", level.sky_gfx)
    {
        match sky.len() {
            // 1024×64 panorama above the horizon (verified).
            65536 => {
                scene.sky = Some(indexed_to_rgba(&sky, 1024, &pal));
                // Clouds alone (ours): the bottom 16 rows, where any scenery
                // stands, are all bluish (blue above red, not below green),
                // as clouds in a blue sky are. Only sky 7 is; the
                // others' horizons hold at least 900 other pixels.
                scene.sky_bare = sky[48 * 1024..].iter().all(|&i| {
                    let [r, g, b] = pal[i as usize];
                    b > r && b >= g
                });
            }
            // All-round sky stored as 320 rows of 200 pixels: each stored row
            // is one screen column, so the image is transposed into a
            // 320×200 panorama that wraps horizontally (its stored top and
            // bottom rows join seamlessly; its sides don't). Verified from
            // the data; how the original scales and pans it is provisional.
            64000 => {
                let src = &sky;
                let transposed: Vec<u8> = (0..200)
                    .flat_map(|y| (0..320).map(move |x| src[x * 200 + y]))
                    .collect();
                let lit = glow::stars(&transposed, 320, &pal);
                scene.sky = Some(glowing_rgba(&transposed, 320, &pal, |p| lit[p]));
                scene.sky_surround = true;
                scene.sky_bare = true;
                // A night sky of stars (ours): dark on the whole, as the starry
                // and nebula skies are and the candy-floss one is not.
                let mean = transposed
                    .iter()
                    .map(|&i| pal[i as usize].iter().map(|&c| c as f32).sum::<f32>() / 3.0)
                    .sum::<f32>()
                    / transposed.len() as f32;
                scene.starry = mean < STARRY_MEAN;
            }
            _ => {}
        }
    }
    Ok(BuiltLevel {
        level,
        blocks,
        scene,
        mesh,
        block_layer: block_layer_index,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use l3d_formats::gamedata::DATA_ENV;

    /// At the start of play every level's mesh, built from the simulation's
    /// world, is the one built from the level as loaded (the briefing's).
    #[test]
    fn play_starts_with_the_loaded_level() {
        let dir = std::env::var_os(DATA_ENV)
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../gamedata")
            });
        if !dir.is_dir() {
            eprintln!("game data not found; skipping");
            return;
        }
        let mut data = GameData::open(&dir).expect("open game data");
        let on_top = |_: u32| false;
        for n in 0..100 {
            let level = data.level(n).expect("level");
            let blocks = data.blocks(n).expect("blocks");
            let sim = l3d_sim::Simulation::new(&level, &blocks);
            let loaded = level_mesh::build(
                &level,
                &blocks,
                &on_top,
                0.0,
                &|x, y, z| level_cut(&level, x, y, z),
                true,
            );
            let played = level_mesh::build(
                &level,
                &blocks,
                &on_top,
                hatch_open(sim.tick),
                &|x, y, z| world_cut(&level, &sim.world, x, y, z),
                true,
            );
            for (a, b) in [
                (&loaded.opaque, &played.opaque),
                (&loaded.cutout, &played.cutout),
            ] {
                assert_eq!(a.positions, b.positions, "LEVEL.{n:03}");
                assert_eq!(a.uvs, b.uvs, "LEVEL.{n:03}");
                assert_eq!(a.indices, b.indices, "LEVEL.{n:03}");
            }
        }
    }
}
