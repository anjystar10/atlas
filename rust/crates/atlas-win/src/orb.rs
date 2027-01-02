//! # The orb, drawn on the CPU
//!
//! Atlas's orb on the phone and in the Electron app is a GLSL fragment shader (`desktop/renderer/orb.frag`): a drop
//! of dark glass with streams of blue light flowing inside, silver ribs on the shell, a warm thin-film edge and a soft
//! halo. Slint draws with its own element tree, so a shader doesn't drop in (ARCHITECTURE.md §4.4). Rebuilding it from
//! gradients would flatten it (the phase-0 spike's orb was a plain gradient ball), so this module is a line-by-line
//! port of the shader to Rust that renders **frames into pictures**:
//!
//! - At start-up a background thread renders a handful of frames a second or so apart in the shader's own time. The
//!   UI cross-fades between them, back and forth, so the light inside drifts as it does in the shader, while each
//!   frame on screen costs one picture blend instead of a full shader run.
//! - A second set of frames with the shader's `energy` at 1 (brighter, faster streams, a stronger halo) is rendered
//!   the first time Atlas listens or works, and the UI fades between the calm and busy sets.
//! - The voice's loudness (the shader's `level`) is applied by the UI as a small swell and a brighter halo, which is
//!   what it mostly does in the shader.
//!
//! The port keeps the shader's integer hashing, so a frame here matches what a GPU draws for the same inputs, pixel
//! for pixel up to rounding (the tests check the shape, the transparency outside and the colours that matter).
//!
//! Nothing here touches the UI toolkit: it returns plain premultiplied RGBA bytes, so it is tested without a window.

use std::f32::consts::PI;

/// What the shader is given for one frame (its uniforms).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrbInputs {
    /// Seconds of the shader's clock (drives the shape's slow wobble and the drifting notch).
    pub time: f32,
    /// 0 resting .. 1 listening or working.
    pub energy: f32,
    /// 0..1 loudness of the voice it hears.
    pub level: f32,
    /// How far the inner light has flowed.
    pub flow: f32,
}

/// One rendered frame: `size` × `size` pixels, premultiplied RGBA, rows top to bottom.
#[derive(Clone, Debug)]
pub struct OrbFrame {
    /// Width and height in pixels.
    pub size: u32,
    /// `size * size * 4` bytes, premultiplied alpha.
    pub rgba: Vec<u8>,
}

// ---------------------------------------------------------------- noise (integer hashing: identical on every GPU)

#[inline]
fn hash_u(x: u32, y: u32) -> u32 {
    let mut h = x.wrapping_mul(1_664_525).wrapping_add(y.wrapping_mul(1_013_904_223));
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^= h >> 16;
    h
}

/// The shader's `ivec2 + 4096` then `uvec2(...)`: a two's-complement wrap, which `as u32` reproduces.
#[inline]
#[allow(clippy::cast_sign_loss, clippy::cast_precision_loss)]
fn h01(ix: i32, iy: i32) -> f32 {
    (hash_u(ix.wrapping_add(4096) as u32, iy.wrapping_add(4096) as u32) & 0x00FF_FFFF) as f32 / 16_777_215.0
}

/// Value noise with a smooth (quintic) fade, -0.5..0.5.
#[inline]
#[allow(clippy::cast_possible_truncation)]
fn vnoise(px: f32, py: f32) -> f32 {
    let fx0 = px.floor();
    let fy0 = py.floor();
    let (ix, iy) = (fx0 as i32, fy0 as i32);
    let (fx, fy) = (px - fx0, py - fy0);
    let ux = fx * fx * fx * (fx * (fx * 6.0 - 15.0) + 10.0);
    let uy = fy * fy * fy * (fy * (fy * 6.0 - 15.0) + 10.0);
    let a = h01(ix, iy);
    let b = h01(ix + 1, iy);
    let c = h01(ix, iy + 1);
    let d = h01(ix + 1, iy + 1);
    let top = a + (b - a) * ux;
    let bottom = c + (d - c) * ux;
    top + (bottom - top) * uy - 0.5
}

/// Three octaves of `vnoise`, each turned by the shader's `mat2(0.8, 0.6, -0.6, 0.8)` (column-major in GLSL).
#[inline]
fn fbm3(mut px: f32, mut py: f32) -> f32 {
    let mut v = 0.0;
    let mut a = 0.55;
    for _ in 0..3 {
        let rx = 0.8 * px - 0.6 * py;
        let ry = 0.6 * px + 0.8 * py;
        v += a * vnoise(rx, ry);
        px = rx * 2.03 + 7.3;
        py = ry * 2.03 + 7.3;
        a *= 0.45;
    }
    v
}

#[inline]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
fn hash1(px: f32, py: f32) -> f32 {
    let ix = (px.floor() as i32).wrapping_add(65536) as u32;
    let iy = (py.floor() as i32).wrapping_add(65536) as u32;
    (hash_u(ix, iy) & 0x00FF_FFFF) as f32 / 16_777_215.0
}

#[inline]
fn wrap_a(x: f32) -> f32 {
    x.sin().atan2(x.cos())
}

#[inline]
fn bump(th: f32, at: f32, w: f32) -> f32 {
    let d = wrap_a(th - at);
    (-d * d / w).exp()
}

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)]
}

/// The drop's radius at angle `th` (0 = right, counter-clockwise): a wobbling circle with the signature notch on the
/// right, the lobe that curls over it, and ripples while a voice is heard.
fn radius_at(th: f32, t: f32, e: f32, lvl: f32) -> f32 {
    let mut r = 1.0
        + 0.045 * (2.0 * th + 0.6 + t * 0.21).sin()
        + 0.030 * (3.0 * th + 2.1 - t * 0.16).sin()
        + 0.015 * (5.0 * th + 4.0 + t * 0.27).sin();
    let notch = 0.08 + 0.14 * (t * 0.09).sin();
    r -= 0.32 * bump(th, notch, 0.045);
    r += 0.13 * bump(th, notch + 0.55, 0.07);
    r += 0.05 * bump(th, notch - 0.75, 0.10);
    r += 0.05 * bump(th, notch + 2.9, 0.40);
    r += (0.010 * e + 0.030 * lvl) * (6.0 * th - t * 3.1).sin() + 0.018 * lvl * (9.0 * th + t * 4.3).sin();
    r
}

/// The shader's `main()` for one pixel. `fx, fy` are `gl_FragCoord` (pixel centres, y up); returns premultiplied
/// RGBA in 0..1.
#[allow(clippy::many_single_char_names, clippy::needless_range_loop)]
fn shade(fx: f32, fy: f32, res: f32, inp: &OrbInputs) -> [f32; 4] {
    let (t, e, lvl) = (inp.time, inp.energy, inp.level);
    let side = res;
    let s = side * 0.33 * (1.0 + 0.06 * lvl + 0.03 * e);
    let mut px = (fx - 0.5 * res) / s;
    let mut py = (fy - 0.5 * res) / s;
    // a slow sway of the whole drop (GLSL mat2(c, -s, s, c) is column-major)
    let sway = 0.07 * (t * 0.13).sin();
    let (cs, sn) = (sway.cos(), sway.sin());
    let (rx, ry) = (cs * px + sn * py, -sn * px + cs * py);
    px = rx;
    py = ry / 1.16;

    let rad = (px * px + py * py).sqrt();
    let th = py.atan2(px);
    let big_r = radius_at(th, t, e, lvl);
    let d = rad / big_r;
    // fwidth(d) on the GPU: d grows by about 1/(S·R) per pixel along the radius
    let aa = (1.25 / (s * big_r)).max(1e-4) * 0.9;
    let inside = 1.0 - smoothstep(1.0 - aa, 1.0 + aa, d);

    // outside: a soft halo
    let g = (-(d - 1.0).max(0.0) * 6.0).exp() * (1.0 - inside);
    let glow_col = mix3([0.12, 0.32, 1.0], [0.40, 0.28, 1.0], 0.5 + 0.5 * (t * 0.21 + th).sin());
    // The frame is a square picture: fade the halo out before its edge, so no square shows on a lit background.
    // (The GPU shader draws into a canvas the HUD clips to a circle; this does the same job without a clip.)
    let edge = ((fx - 0.5 * res).hypot(fy - 0.5 * res) / (0.5 * res)).min(2.0);
    let glow_a = g * (0.10 + 0.32 * e + 0.25 * lvl) * (1.0 - smoothstep(0.72, 0.98, edge));

    let mut col = [0.0f32; 3];
    if inside > 0.0 {
        let dd = d.clamp(0.0, 0.999);
        let (dirx, diry) = if rad > 1e-4 { (px / rad, py / rad) } else { (0.0, 0.0) };
        // the drop as a dome: a surface direction for lighting
        let (nx, ny, nz) = (dirx * dd * 1.25, diry * dd * 1.25, (1.0 - dd * dd).sqrt());
        let nl = (nx * nx + ny * ny + nz * nz).sqrt();
        let fres = (1.0 - nz / nl).powf(1.8);

        // light inside: a few broad streams, flowing
        let flow = inp.flow;
        let (qx, qy) = (px * 0.95, py * 0.95);
        let wx = fbm3(qx + 1.7 + flow, qy + 9.2 - flow * 0.7);
        let wy = fbm3(qx + 8.3 - flow * 0.8, qy + 2.8 + flow * 0.5);
        let f = fbm3(qx * 0.9 + 1.6 * wx + 3.1, qy * 0.9 + 1.6 * wy + 1.3);
        // streams are contour lines of the field: there are always a few, spread through the drop
        let wave = 0.5 + 0.5 * (f * 30.0 + flow * 1.5).cos();
        let mut stream = wave * wave * wave;
        let mut core = wave.powi(16);
        let strength = 0.35
            + 0.65
                * smoothstep(
                    -0.12,
                    0.18,
                    fbm3(qx * 1.3 + wx * 0.8 - 4.0 + flow * 0.5, qy * 1.3 + wy * 0.8 + 6.0 + flow * 0.5),
                );
        stream *= strength;
        core *= strength;

        // streams live near the glass; the heart of the drop stays deep and dark
        let rim_band = smoothstep(0.40, 0.88, d);
        let hollow = smoothstep(0.62, 0.0, d);
        // a band of light that always hugs the inside of the shell
        let hug_n = fbm3(th.cos() * 1.8 + t * 0.05 + wx * 1.5, th.sin() * 1.8 - t * 0.04 + wy * 1.5);
        let hug = (-((d - 0.88) / 0.065).powi(2)).exp() * smoothstep(-0.05, 0.25, hug_n);

        // particle texture: light made of fine glitter
        let grain = hash1(fx + (t * 8.0).floor() * 37.0, fy + (t * 8.0).floor() * 11.0);
        let glitter = mix(0.55, 1.45, grain);
        let stip = if grain >= 0.62 { 1.0 } else { 0.0 };

        let mut l1 = (stream + core * 1.3) * mix(0.30, 1.0, rim_band) + hug * 0.9;
        l1 *= 1.0 - 0.6 * hollow;
        l1 *= 0.9 + 0.35 * e + 0.30 * lvl;

        let deep = [0.006, 0.010, 0.035];
        let blue = [0.03, 0.26, 1.00];
        let cyan = [0.50, 0.82, 1.00];
        let violet = [0.42, 0.30, 1.00];
        let tint = smoothstep(0.1, 0.5, fbm3(qx * 0.5 + 5.0 + t * 0.02, qy * 0.5 - 2.0 + t * 0.02));
        let lc = mix3(blue, violet, tint * 0.55);

        let haze = 1.0 - hollow;
        let l3 = l1 * l1 * l1;
        let core_k = core * rim_band * 0.30 * (0.5 + 0.9 * stip);
        for k in 0..3 {
            col[k] = deep[k] + [0.0, 0.01, 0.04][k] * haze;
            col[k] += lc[k] * l1 * glitter;
            col[k] += cyan[k] * core_k;
            col[k] += cyan[k] * l3 * 0.12;
        }

        // the glass shell: silver ribs, lit from the top left
        let rib = 0.5 + 0.5 * (d * s * 2.7).sin();
        let shell = smoothstep(0.80, 0.99, d) * (1.0 - 0.35 * smoothstep(0.985, 1.0, d));
        let lit = smoothstep(-0.25, 0.85, dirx * -0.722_0 + diry * 0.691_9);
        let silver = mix3([0.30, 0.50, 1.0], [0.80, 0.90, 1.0], lit);
        let shell_k = shell * (0.06 + 0.94 * lit * lit) * mix(0.30, 1.0, rib) * (0.55 + 0.45 * fres) * 0.85;
        // a soft window reflection: a long highlight along the top-left glass
        let win = smoothstep(0.55, 0.92, d) * (1.0 - smoothstep(0.92, 1.0, d)) * lit * lit * lit;
        // thin-film colour on the far edge: warm at the lower right
        let warm = smoothstep(0.0, 0.85, dirx * 0.702_1 + diry * -0.712_1);
        let edge_warm = smoothstep(0.88, 1.0, d) * warm * 0.75;
        let edge_cool = smoothstep(0.93, 1.0, d) * (1.0 - warm) * 0.25;
        let warm_c = [1.0, 0.50, 0.36];
        let cool_c = [0.35, 0.65, 1.0];
        let win_c = [0.55, 0.75, 1.0];
        for k in 0..3 {
            col[k] += silver[k] * shell_k + win_c[k] * win * 0.12 + warm_c[k] * edge_warm + cool_c[k] * edge_cool;
            // soft roll-off: bright light keeps its colour
            col[k] = 1.0 - (-col[k] * 1.9).exp();
        }
    }

    let a = (inside + glow_a).clamp(0.0, 1.0);
    [
        col[0] * inside + glow_col[0] * glow_a,
        col[1] * inside + glow_col[1] * glow_a,
        col[2] * inside + glow_col[2] * glow_a,
        a,
    ]
}

/// Renders one frame of `size` × `size` pixels. Rows are split over `threads` scoped threads (1 = this thread).
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::many_single_char_names
)]
pub fn render(size: u32, inputs: &OrbInputs, threads: usize) -> OrbFrame {
    let n = size as usize;
    let mut rgba = vec![0u8; n * n * 4];
    let res = size as f32;
    let row_bytes = n * 4;
    let threads = threads.clamp(1, 16);
    let rows_per = n.div_ceil(threads).max(1);
    let to8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    std::thread::scope(|scope| {
        for (chunk_index, chunk) in rgba.chunks_mut(rows_per * row_bytes).enumerate() {
            let first_row = chunk_index * rows_per;
            let mut work = move || {
                for (r, row) in chunk.chunks_mut(row_bytes).enumerate() {
                    let y = first_row + r;
                    // gl_FragCoord has y going up from the bottom row
                    let fy = (n - y) as f32 - 0.5;
                    for x in 0..n {
                        let c = shade(x as f32 + 0.5, fy, res, inputs);
                        let o = x * 4;
                        // premultiplied: colour can't exceed alpha after rounding
                        let a = to8(c[3]);
                        row[o] = to8(c[0]).min(a);
                        row[o + 1] = to8(c[1]).min(a);
                        row[o + 2] = to8(c[2]).min(a);
                        row[o + 3] = a;
                    }
                }
            };
            if threads == 1 {
                work();
            } else {
                scope.spawn(work);
            }
        }
    });
    OrbFrame { size, rgba }
}

/// The frames the UI cross-fades through: `count` moments `step` seconds apart, with the flow advancing as fast as
/// the shader's does for that energy (`desktop/renderer/orb.js`: 0.045 + 0.09 × energy per second).
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn frame_inputs(count: usize, step: f32, energy: f32) -> Vec<OrbInputs> {
    let speed = 0.045 + 0.09 * energy;
    (0..count)
        .map(|i| {
            // start a few seconds in, where the shape has its characteristic notch and lobe
            let time = 4.0 + i as f32 * step;
            OrbInputs { time, energy, level: 0.0, flow: 0.2 + time * speed }
        })
        .collect()
}

/// A full turn in radians, for tests and callers that build angles.
pub const TAU: f32 = 2.0 * PI;

#[cfg(test)]
mod tests {
    use super::*;

    fn px(f: &OrbFrame, x: u32, y: u32) -> [u8; 4] {
        let o = ((y * f.size + x) * 4) as usize;
        [f.rgba[o], f.rgba[o + 1], f.rgba[o + 2], f.rgba[o + 3]]
    }

    #[test]
    fn hash_matches_the_glsl_bits() {
        // computed by hand from the GLSL: h = 0*1664525 + 0*1013904223 = 0 → stays 0
        assert_eq!(hash_u(0, 0), 0);
        // the hash spreads neighbours apart (no visible grid)
        assert_ne!(hash_u(4096, 4096), hash_u(4097, 4096));
        let v = h01(-5, 7);
        assert!((0.0..=1.0).contains(&v));
    }

    #[test]
    #[allow(clippy::cast_precision_loss)]
    fn noise_is_bounded_and_smooth() {
        let mut last = vnoise(0.0, 0.3);
        for i in 1..1000 {
            let v = vnoise(i as f32 * 0.01, 0.3);
            assert!((-0.5..=0.5).contains(&v));
            assert!((v - last).abs() < 0.05, "value noise jumps at step {i}");
            last = v;
        }
    }

    #[test]
    fn frame_is_a_dark_drop_with_a_halo_and_clear_corners() {
        let f = render(96, &frame_inputs(1, 1.0, 0.0)[0], 2);
        assert_eq!(f.rgba.len(), 96 * 96 * 4);
        // corners: nothing (the window behind shows through)
        assert_eq!(px(&f, 0, 0)[3], 0);
        assert_eq!(px(&f, 95, 95)[3], 0);
        // the centre is inside the glass: opaque and deep, dark blue (blue dominates, the heart stays dark)
        let c = px(&f, 48, 48);
        assert_eq!(c[3], 255);
        assert!(c[2] >= c[0] && c[2] >= c[1], "the heart is blue: {c:?}");
        // just outside the outline at the top: the halo, faint and blue
        let halo = px(&f, 48, 6);
        assert!(halo[3] > 0 && halo[3] < 80, "halo alpha {halo:?}");
        // premultiplied everywhere
        for p in f.rgba.chunks(4) {
            assert!(p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]);
        }
    }

    #[test]
    fn busy_frames_are_brighter_than_calm_ones() {
        let calm = render(64, &frame_inputs(1, 1.0, 0.0)[0], 1);
        let busy = render(64, &frame_inputs(1, 1.0, 1.0)[0], 1);
        let sum =
            |f: &OrbFrame| f.rgba.chunks(4).map(|p| u64::from(p[0]) + u64::from(p[1]) + u64::from(p[2])).sum::<u64>();
        assert!(sum(&busy) > sum(&calm));
    }

    #[test]
    fn threads_do_not_change_the_picture() {
        let i = frame_inputs(2, 1.5, 0.0)[1];
        assert_eq!(render(50, &i, 1).rgba, render(50, &i, 3).rgba);
    }
}
