//! A part drawn in 3D: the web client's `ui-src/scad/viewer.js` without
//! a graphics card. The same camera (a sphere about a target, Z up), the
//! same fit, orbit, pan and zoom, the same plate under the part and the
//! same light, worked out for each triangle and drawn into a picture
//! with a depth for every pixel.
//!
//! The picture's ground is clear, so it sits on either theme, and the
//! plate's lines are a grey that shows on both.

use crate::scadrun::Mesh;

/// The camera: where it looks, how far from there it stands, and the two angles it stands at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cam {
    pub th: f32,
    pub ph: f32,
    pub r: f32,
    pub t: [f32; 3],
}

impl Default for Cam {
    fn default() -> Cam {
        Cam { th: -std::f32::consts::FRAC_PI_4, ph: std::f32::consts::PI / 3.2, r: 100.0, t: [0.0; 3] }
    }
}

impl Cam {
    /// Looks at the middle of the part from far enough to hold all of it.
    pub fn fit(&mut self, m: &Mesh) {
        if m.tris == 0 {
            (self.t, self.r) = ([0.0; 3], 100.0);
            return;
        }
        let size = [m.max[0] - m.min[0], m.max[1] - m.min[1], m.max[2] - m.min[2]];
        let rad = (size[0] * size[0] + size[1] * size[1] + size[2] * size[2]).sqrt() / 2.0;
        self.t = [(m.min[0] + m.max[0]) / 2.0, (m.min[1] + m.max[1]) / 2.0, (m.min[2] + m.max[2]) / 2.0];
        self.r = if rad > 0.0 { rad } else { 10.0 } / (std::f32::consts::PI / 8.0).sin() * 1.05;
    }

    /// Turns about the target by a drag of so many points.
    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.th -= dx * 0.008;
        self.ph = (self.ph - dy * 0.008).clamp(0.01, std::f32::consts::PI - 0.01);
    }

    /// Slides the target across the view by a drag of so many points.
    pub fn pan(&mut self, dx: f32, dy: f32) {
        let s = self.r * 0.0016;
        let (rx, ry) = (-self.th.sin(), self.th.cos());
        let (ux, uy, uz) = (-self.ph.cos() * self.th.cos(), -self.ph.cos() * self.th.sin(), self.ph.sin());
        self.t = [self.t[0] - (dx * rx - dy * ux) * s, self.t[1] - (dx * ry - dy * uy) * s, self.t[2] + dy * uz * s];
    }

    /// Steps nearer (`dy` below nothing) or further, as the web client's wheel does.
    pub fn zoom(&mut self, dy: f32) {
        if !dy.is_nan() {
            self.r = (self.r * (dy * 0.0015).exp()).clamp(0.1, 1e6);
        }
    }

    fn eye(&self) -> [f32; 3] {
        [self.t[0] + self.r * self.ph.sin() * self.th.cos(), self.t[1] + self.r * self.ph.sin() * self.th.sin(), self.t[2] + self.r * self.ph.cos()]
    }
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(a: [f32; 3]) -> [f32; 3] {
    let l = dot(a, a).sqrt();
    if l > 0.0 { [a[0] / l, a[1] / l, a[2] / l] } else { a }
}

/// Smooth per-corner normals in world space: averages normals of triangles
/// meeting at the same position when their face normals are within 40 degrees,
/// keeping sharp edges crisp on cubes while smoothing cylinders and spheres.
/// Past `CROWD` corners at one vertex, normals are bucketed into spherical grid
/// cells so fan-capped cones stay O(N).
pub fn smooth_normals(m: &Mesh) -> Vec<f32> {
    const CROWD: usize = 64;
    const GRID: f32 = 4.0;
    let n = m.tris;
    let mut flat = vec![0.0f32; n * 9];
    let mut at: std::collections::HashMap<(i64, i64, i64), Vec<usize>> = std::collections::HashMap::new();
    for t in 0..n {
        let b = t * 9;
        let v0 = [m.pos[b], m.pos[b + 1], m.pos[b + 2]];
        let v1 = [m.pos[b + 3], m.pos[b + 4], m.pos[b + 5]];
        let v2 = [m.pos[b + 6], m.pos[b + 7], m.pos[b + 8]];
        let fnor = unit(cross(sub(v1, v0), sub(v2, v0)));
        for k in 0..3 {
            let c = t * 3 + k;
            flat[c * 3] = fnor[0];
            flat[c * 3 + 1] = fnor[1];
            flat[c * 3 + 2] = fnor[2];
            let p = c * 3;
            let key = (
                (f64::from(m.pos[p]) * 1e5).round() as i64,
                (f64::from(m.pos[p + 1]) * 1e5).round() as i64,
                (f64::from(m.pos[p + 2]) * 1e5).round() as i64,
            );
            at.entry(key).or_default().push(c);
        }
    }
    let cos_thresh = 40.0f32.to_radians().cos();
    let mut out = vec![0.0f32; n * 9];
    for l in at.values() {
        let (sums, dirs): (Vec<[f32; 3]>, Vec<[f32; 3]>) = if l.len() <= CROWD {
            let v: Vec<[f32; 3]> = l.iter().map(|&d| [flat[d * 3], flat[d * 3 + 1], flat[d * 3 + 2]]).collect();
            (v.clone(), v)
        } else {
            let mut cells: std::collections::HashMap<(i32, i32, i32), [f32; 3]> = std::collections::HashMap::new();
            for &d in l {
                let g = [flat[d * 3], flat[d * 3 + 1], flat[d * 3 + 2]];
                let key = ((g[0] * GRID).round() as i32, (g[1] * GRID).round() as i32, (g[2] * GRID).round() as i32);
                let cell = cells.entry(key).or_insert([0.0; 3]);
                cell[0] += g[0];
                cell[1] += g[1];
                cell[2] += g[2];
            }
            let mut s = Vec::with_capacity(cells.len());
            let mut d = Vec::with_capacity(cells.len());
            for cell in cells.into_values() {
                s.push(cell);
                d.push(unit(cell));
            }
            (s, d)
        };
        for &c in l {
            let f = [flat[c * 3], flat[c * 3 + 1], flat[c * 3 + 2]];
            let mut acc = [0.0f32; 3];
            for (sum, dir) in sums.iter().zip(&dirs) {
                if dot(f, *dir) >= cos_thresh {
                    acc[0] += sum[0];
                    acc[1] += sum[1];
                    acc[2] += sum[2];
                }
            }
            let res = if dot(acc, acc) > 0.0 { unit(acc) } else { f };
            out[c * 3] = res[0];
            out[c * 3 + 1] = res[1];
            out[c * 3 + 2] = res[2];
        }
    }
    out
}

/// Clips a 2D line segment against `[0, wf] x [0, hf]` using Liang-Barsky,
/// returning the visible `(t0, t1)` parameter range in `[0.0, 1.0]`.
fn clip_line_2d(x0: f32, y0: f32, x1: f32, y1: f32, wf: f32, hf: f32) -> Option<(f32, f32)> {
    if !(x0.is_finite() && y0.is_finite() && x1.is_finite() && y1.is_finite()) {
        return None;
    }
    let (dx, dy) = (x1 - x0, y1 - y0);
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for (p, q) in [(-dx, x0), (dx, wf - x0), (-dy, y0), (dy, hf - y0)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return None;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }
    (t0 <= t1).then_some((t0, t1))
}

/// Evaluates the two-sided Blinn-Phong lighting model for a view-space normal and view vector.
#[inline]
fn shade_rgb(base: [f32; 3], mut n: [f32; 3], toward: [f32; 3], light: [f32; 3], fill: [f32; 3]) -> [u8; 3] {
    if dot(n, toward) < 0.0 {
        n = [-n[0], -n[1], -n[2]];
    }
    let d = dot(n, light).max(0.0);
    let shine = dot(n, unit([light[0] + toward[0], light[1] + toward[1], light[2] + toward[2]])).max(0.0).powi(40) * 0.25;
    let rim = 0.35 + 0.65 * dot(n, fill).max(0.0) * 0.3;
    [
        ((base[0] * (0.32 + 0.68 * d) + base[0] * rim * 0.2 + shine).clamp(0.0, 1.0) * 255.0) as u8,
        ((base[1] * (0.32 + 0.68 * d) + base[1] * rim * 0.2 + shine).clamp(0.0, 1.0) * 255.0) as u8,
        ((base[2] * (0.32 + 0.68 * d) + base[2] * rim * 0.2 + shine).clamp(0.0, 1.0) * 255.0) as u8,
    ]
}

/// The plate's lines and the two axes, as the web client lays them: a
/// plate a bit past the part, in squares that grow tenfold with it.
/// Each is two ends and its colour with how strong it is.
fn plate(m: &Mesh) -> Vec<([f32; 3], [f32; 3], [f32; 4])> {
    let has = m.tris > 0;
    let span = if has { (m.max[0] - m.min[0]).max(m.max[1] - m.min[1]) } else { 50.0 }.max(10.0);
    let step = if span < 30.0 { 1.0 } else { 10f32.powf((span / 3.0).log10().floor()) };
    let half = ((span * 0.75 + step) / step).ceil() * step;
    let mid = |a: usize| if has { ((m.min[a] + m.max[a]) / 2.0 / step).round() * step } else { 0.0 };
    let (cx, cy) = (mid(0), mid(1));
    let grey = [0.5, 0.5, 0.5, 0.3];
    let mut out = Vec::new();
    // a part near the largest number there is makes the plate's own size overflow: no more lines than a plate has
    let n = if (half / step).is_finite() { ((half / step).round() as i32).clamp(0, 200) } else { 0 };
    let axis = half / 2.0;
    let eps = step * 0.001;
    for i in -n..=n {
        let at = i as f32 * step;
        let x = cx + at;
        if x.abs() < eps {
            // Omit the overlapping segment where the green Y axis sits (`[0, axis]`).
            if cy - half < 0.0 {
                out.push(([0.0, cy - half, 0.0], [0.0, 0.0f32.min(cy + half), 0.0], grey));
            }
            if cy + half > axis {
                out.push(([0.0, axis.max(cy - half), 0.0], [0.0, cy + half, 0.0], grey));
            }
        } else {
            out.push(([x, cy - half, 0.0], [x, cy + half, 0.0], grey));
        }
        let y = cy + at;
        if y.abs() < eps {
            // Omit the overlapping segment where the red X axis sits (`[0, axis]`).
            if cx - half < 0.0 {
                out.push(([cx - half, 0.0, 0.0], [0.0f32.min(cx + half), 0.0, 0.0], grey));
            }
            if cx + half > axis {
                out.push(([axis.max(cx - half), 0.0, 0.0], [cx + half, 0.0, 0.0], grey));
            }
        } else {
            out.push(([cx - half, y, 0.0], [cx + half, y, 0.0], grey));
        }
    }
    out.push(([0.0; 3], [axis, 0.0, 0.0], [0.85, 0.25, 0.2, 0.9]));
    out.push(([0.0; 3], [0.0, axis, 0.0], [0.25, 0.65, 0.3, 0.9]));
    out
}

/// How many times over the whole picture a frame may be tested, pixel by
/// pixel. A part of thousands of triangles that each fill the view was
/// thousands of whole pictures of work, ten seconds a frame. An ordinary
/// part, fitted or looked at closely, is a few pictures' worth: this many
/// faces one behind another all over the view is no ordinary part.
const LAYERS: f64 = 32.0;

/// A box narrower than this is tested whole: finding the part of a row a
/// triangle covers costs more than testing so few pixels.
const NARROW: usize = 8;

/// The pixels of row `py` that a triangle can cover, of those from `x0`
/// to `x1`, or nothing when it can cover none. A long thin triangle
/// lying aslant has a box round it many times its own size, and each row
/// of that box holds only a few of its pixels. The answer is wide by a
/// pixel or two each way, and every pixel in it is still tested as
/// before, so what is drawn is what was always drawn.
fn span(s: &[[f32; 3]; 3], py: usize, x0: usize, x1: usize) -> Option<(usize, usize)> {
    if x1 - x0 < NARROW {
        return Some((x0, x1));
    }
    let cy = py as f64 + 0.5;
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for (a, b) in [(0, 1), (1, 2), (2, 0)] {
        let ([ax, ay], [bx, by]) = ([f64::from(s[a][0]), f64::from(s[a][1])], [f64::from(s[b][0]), f64::from(s[b][1])]);
        // the piece of this side that lies within a pixel of the row, above or below
        if ay.max(by) < cy - 1.0 || ay.min(by) > cy + 1.0 {
            continue;
        }
        let ends = if ay == by { [ax, bx] } else { [cy - 1.0, cy + 1.0].map(|y| ax + ((y - ay) / (by - ay)).clamp(0.0, 1.0) * (bx - ax)) };
        (lo, hi) = (lo.min(ends[0]).min(ends[1]), hi.max(ends[0]).max(ends[1]));
    }
    // no side near the row, or sides that are not numbers: the whole row is tested
    if lo.is_nan() || hi.is_nan() || lo > hi {
        return Some((x0, x1));
    }
    let (from, to) = ((lo - 2.0).floor().max(x0 as f64), (hi + 2.0).ceil().min(x1 as f64));
    (from <= to).then_some((from as usize, to as usize))
}

/// How the camera sees a picture `w` by `h`: a place of the part as the
/// camera sees it, and that as a place in the picture with its nearness.
struct Lens {
    eye: [f32; 3],
    axes: [[f32; 3]; 3],
    f: f32,
    near: f32,
    wf: f32,
    hf: f32,
}

impl Lens {
    fn new(cam: &Cam, w: usize, h: usize) -> Lens {
        let eye = cam.eye();
        let z = unit(sub(eye, cam.t));
        let x = unit(cross([0.0, 0.0, 1.0], z));
        Lens { eye, axes: [x, cross(z, x), z], f: 1.0 / (std::f32::consts::PI / 8.0).tan(), near: (cam.r / 1000.0).max(0.01), wf: w as f32, hf: h as f32 }
    }

    fn view(&self, p: [f32; 3]) -> [f32; 3] {
        let d = sub(p, self.eye);
        [dot(self.axes[0], d), dot(self.axes[1], d), dot(self.axes[2], d)]
    }

    fn view_dir(&self, d: [f32; 3]) -> [f32; 3] {
        [dot(self.axes[0], d), dot(self.axes[1], d), dot(self.axes[2], d)]
    }

    fn screen(&self, v: [f32; 3]) -> [f32; 3] {
        [(v[0] * self.f / (self.wf / self.hf) / -v[2] + 1.0) / 2.0 * self.wf, (1.0 - v[1] * self.f / -v[2]) / 2.0 * self.hf, 1.0 / -v[2]]
    }

    /// Clips a view-space triangle (and its per-vertex normals) against the near
    /// plane `-v[2] >= self.near` using Sutherland-Hodgman, emitting 0, 1, or 2
    /// clipped triangles.
    #[allow(clippy::type_complexity)]
    fn clip_near(&self, v: [[f32; 3]; 3], n: [[f32; 3]; 3]) -> ([([[f32; 3]; 3], [[f32; 3]; 3]); 2], usize) {
        if v.iter().all(|p| -p[2] >= self.near) {
            return ([(v, n), Default::default()], 1);
        }
        if v.iter().all(|p| -p[2] < self.near) {
            return (Default::default(), 0);
        }
        let mut out_v = [[0.0f32; 3]; 4];
        let mut out_n = [[0.0f32; 3]; 4];
        let mut count = 0usize;
        for (ia, ib) in [(0, 1), (1, 2), (2, 0)] {
            let (va, vb) = (v[ia], v[ib]);
            let (na, nb) = (n[ia], n[ib]);
            let da = -va[2] - self.near;
            let db = -vb[2] - self.near;
            let a_in = da >= 0.0;
            let b_in = db >= 0.0;
            if a_in && count < 4 {
                out_v[count] = va;
                out_n[count] = na;
                count += 1;
            }
            if a_in != b_in && count < 4 {
                let denom = da - db;
                let t = if denom.abs() > 1e-12 { (da / denom).clamp(0.0, 1.0) } else { 0.5 };
                let cv = [va[0] + (vb[0] - va[0]) * t, va[1] + (vb[1] - va[1]) * t, -self.near];
                if !cv[0].is_finite() || !cv[1].is_finite() {
                    return (Default::default(), 0);
                }
                let cn = unit([na[0] + (nb[0] - na[0]) * t, na[1] + (nb[1] - na[1]) * t, na[2] + (nb[2] - na[2]) * t]);
                out_v[count] = cv;
                out_n[count] = cn;
                count += 1;
            }
        }
        match count {
            3 => ([([out_v[0], out_v[1], out_v[2]], [out_n[0], out_n[1], out_n[2]]), Default::default()], 1),
            4 => ([
                ([out_v[0], out_v[1], out_v[2]], [out_n[0], out_n[1], out_n[2]]),
                ([out_v[0], out_v[2], out_v[3]], [out_n[0], out_n[2], out_n[3]]),
            ], 2),
            _ => (Default::default(), 0),
        }
    }

    /// Projects a view-space triangle that is already in front of the near plane,
    /// returning its screen vertices, signed double area, and clipped pixel box.
    fn project(&self, v: [[f32; 3]; 3]) -> Option<([[f32; 3]; 3], f32, [usize; 4])> {
        let s = [self.screen(v[0]), self.screen(v[1]), self.screen(v[2])];
        let area = (s[1][0] - s[0][0]) * (s[2][1] - s[0][1]) - (s[2][0] - s[0][0]) * (s[1][1] - s[0][1]);
        if area == 0.0 || !area.is_finite() {
            return None;
        }
        let (x0, x1) = (s.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min).floor().max(0.0), s.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max).ceil().min(self.wf - 1.0));
        let (y0, y1) = (s.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min).floor().max(0.0), s.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max).ceil().min(self.hf - 1.0));
        if x0 > x1 || y0 > y1 {
            return None;
        }
        Some((s, area, [x0 as usize, x1 as usize, y0 as usize, y1 as usize]))
    }

    /// Projects a world-space triangle with near-plane clipping, returning 0, 1, or 2
    /// projected triangles.
    #[allow(clippy::type_complexity)]
    fn triangles(&self, t: &[f32]) -> ([([[f32; 3]; 3], [[f32; 3]; 3], f32, [usize; 4]); 2], usize) {
        let v = [self.view([t[0], t[1], t[2]]), self.view([t[3], t[4], t[5]]), self.view([t[6], t[7], t[8]])];
        let (clipped, n) = self.clip_near(v, [[0.0; 3]; 3]);
        let mut out = [([[0.0; 3]; 3], [[0.0; 3]; 3], 0.0, [0; 4]); 2];
        let mut k = 0usize;
        for (cv, _) in clipped.into_iter().take(n) {
            if let Some((s, area, b)) = self.project(cv) {
                out[k] = (cv, s, area, b);
                k += 1;
            }
        }
        (out, k)
    }
}

/// How coarsely a part is drawn in a picture `w` by `h` so that a frame
/// is bounded work: 1 for the picture as it is, which is every ordinary
/// part, and `n` for one drawn in dots `n` pixels a side. The pixels a
/// frame would test are counted first, a sum over the triangles, and a
/// part that asks for more than `LAYERS` pictures' worth is drawn small
/// enough to fit that and shown at full size.
pub fn coarse(m: &Mesh, cam: &Cam, w: usize, h: usize) -> usize {
    if w == 0 || h == 0 {
        return 1;
    }
    let lens = Lens::new(cam, w, h);
    // the box round each triangle, or for a wide one its own size and something for each of its rows (`span`)
    let mut tests = 0.0f64;
    for t in m.pos.as_chunks::<9>().0 {
        let (tris, n) = lens.triangles(t);
        for (_, _, area, b) in tris.into_iter().take(n) {
            let (wide, high) = ((b[1] - b[0] + 1) as f64, (b[3] - b[2] + 1) as f64);
            tests += if b[1] - b[0] < NARROW { wide * high } else { (wide * high).min(f64::from(area.abs()) / 2.0 + 8.0 * high) };
        }
    }
    let over = tests / (LAYERS * w as f64 * h as f64);
    // no dot is larger than the picture, and a picture of one pixel is one dot
    if over <= 1.0 { 1 } else { (over.sqrt().ceil() as usize).clamp(1, w.max(h)).max(1) }
}

/// The part as a picture `w` by `h`: straight RGBA, clear where nothing is.
/// A part too heavy to draw at that size in bounded work is drawn in
/// larger dots (`coarse` says how large, for a caller that would tell
/// the reader): all of it is still there, with every face before or
/// behind another as it should be.
#[cfg(test)]
pub fn render(m: &Mesh, cam: &Cam, w: usize, h: usize) -> Vec<u8> {
    render_with(m, cam, w, h, None)
}

/// Renders the part with optional precomputed world-space smooth vertex normals
/// (`smooth_normals(m)`). Passing `None` renders fast flat shading.
pub fn render_with(m: &Mesh, cam: &Cam, w: usize, h: usize, smooth_nor: Option<&[f32]>) -> Vec<u8> {
    let dot = coarse(m, cam, w, h);
    if dot <= 1 {
        return draw_with(m, cam, w, h, smooth_nor);
    }
    let (sw, sh) = (w.div_ceil(dot), h.div_ceil(dot));
    let small = draw_with(m, cam, sw, sh, smooth_nor);
    let mut px = vec![0u8; w * h * 4];
    for (y, row) in px.chunks_exact_mut(w * 4).enumerate() {
        for (x, p) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let at = ((y / dot) * sw + x / dot) * 4;
            p.copy_from_slice(&small[at..at + 4]);
        }
    }
    px
}

/// The part drawn pixel by pixel into a picture `w` by `h`.
#[cfg(test)]
fn draw(m: &Mesh, cam: &Cam, w: usize, h: usize) -> Vec<u8> {
    draw_with(m, cam, w, h, None)
}

/// The part drawn pixel by pixel into a picture `w` by `h`, with optional
/// smooth per-vertex normals.
fn draw_with(m: &Mesh, cam: &Cam, w: usize, h: usize, smooth_nor: Option<&[f32]>) -> Vec<u8> {
    let mut px = vec![0u8; w * h * 4];
    if w == 0 || h == 0 {
        return px;
    }
    // how near each pixel's surface is: one over its distance, so more is nearer
    let mut depth = vec![0f32; w * h];
    let lens = Lens::new(cam, w, h);
    let (view, screen) = (|p: [f32; 3]| lens.view(p), |v: [f32; 3]| lens.screen(v));
    let (near, wf, hf) = (lens.near, lens.wf, lens.hf);
    // Draw opaque mesh triangles first so translucent plate lines blend over submerged geometry
    // without punching depth holes through faces below `z = 0`.
    let base = [0.93f32, 0.72, 0.2];
    let (light, fill) = (unit([0.4, 0.6, 1.0]), unit([-0.5, -0.3, 0.4]));
    let smooth = smooth_nor.filter(|sn| sn.len() == m.pos.len());
    for (ti, t) in m.pos.as_chunks::<9>().0.iter().enumerate() {
        let v_orig = [lens.view([t[0], t[1], t[2]]), lens.view([t[3], t[4], t[5]]), lens.view([t[6], t[7], t[8]])];
        if let Some(sn) = smooth {
            let b = ti * 9;
            let vn_orig = [
                lens.view_dir([sn[b], sn[b + 1], sn[b + 2]]),
                lens.view_dir([sn[b + 3], sn[b + 4], sn[b + 5]]),
                lens.view_dir([sn[b + 6], sn[b + 7], sn[b + 8]]),
            ];
            let (clipped, count) = lens.clip_near(v_orig, vn_orig);
            for (cv, cn) in clipped.into_iter().take(count) {
                let Some((s, area, [x0, x1, y0, y1])) = lens.project(cv) else { continue };
                for py in y0..=y1 {
                    let Some((rx0, rx1)) = span(&s, py, x0, x1) else { continue };
                    for pxl in rx0..=rx1 {
                        let (cx, cy) = (pxl as f32 + 0.5, py as f32 + 0.5);
                        let w0 = ((s[1][0] - cx) * (s[2][1] - cy) - (s[2][0] - cx) * (s[1][1] - cy)) / area;
                        let w1 = ((s[2][0] - cx) * (s[0][1] - cy) - (s[0][0] - cx) * (s[2][1] - cy)) / area;
                        let w2 = 1.0 - w0 - w1;
                        if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                            continue;
                        }
                        let (p0, p1, p2) = (w0 * s[0][2], w1 * s[1][2], w2 * s[2][2]);
                        let dz = p0 + p1 + p2;
                        let at = py * w + pxl;
                        if dz > depth[at] {
                            depth[at] = dz;
                            let n = unit([
                                p0 * cn[0][0] + p1 * cn[1][0] + p2 * cn[2][0],
                                p0 * cn[0][1] + p1 * cn[1][1] + p2 * cn[2][1],
                                p0 * cn[0][2] + p1 * cn[1][2] + p2 * cn[2][2],
                            ]);
                            let inv = 1.0 / dz;
                            let vp = [
                                (p0 * cv[0][0] + p1 * cv[1][0] + p2 * cv[2][0]) * inv,
                                (p0 * cv[0][1] + p1 * cv[1][1] + p2 * cv[2][1]) * inv,
                                (p0 * cv[0][2] + p1 * cv[1][2] + p2 * cv[2][2]) * inv,
                            ];
                            let toward = unit([-vp[0], -vp[1], -vp[2]]);
                            let ink = shade_rgb(base, n, toward, light, fill);
                            px[at * 4..at * 4 + 4].copy_from_slice(&[ink[0], ink[1], ink[2], 255]);
                        }
                    }
                }
            }
        } else {
            let (clipped, count) = lens.clip_near(v_orig, [[0.0; 3]; 3]);
            if count == 0 {
                continue;
            }
            // Compute the flat face normal once from the unclipped triangle so clipped
            // sub-triangles share identical shading.
            let face_n = unit(cross(sub(v_orig[1], v_orig[0]), sub(v_orig[2], v_orig[0])));
            for (cv, _) in clipped.into_iter().take(count) {
                let Some((s, area, [x0, x1, y0, y1])) = lens.project(cv) else { continue };
                let centre = [(cv[0][0] + cv[1][0] + cv[2][0]) / 3.0, (cv[0][1] + cv[1][1] + cv[2][1]) / 3.0, (cv[0][2] + cv[1][2] + cv[2][2]) / 3.0];
                let toward = unit([-centre[0], -centre[1], -centre[2]]);
                let ink = shade_rgb(base, face_n, toward, light, fill);
                for py in y0..=y1 {
                    let Some((rx0, rx1)) = span(&s, py, x0, x1) else { continue };
                    for pxl in rx0..=rx1 {
                        let (cx, cy) = (pxl as f32 + 0.5, py as f32 + 0.5);
                        let w0 = ((s[1][0] - cx) * (s[2][1] - cy) - (s[2][0] - cx) * (s[1][1] - cy)) / area;
                        let w1 = ((s[2][0] - cx) * (s[0][1] - cy) - (s[0][0] - cx) * (s[2][1] - cy)) / area;
                        let w2 = 1.0 - w0 - w1;
                        if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                            continue;
                        }
                        let dz = w0 * s[0][2] + w1 * s[1][2] + w2 * s[2][2];
                        let at = py * w + pxl;
                        if dz > depth[at] {
                            depth[at] = dz;
                            px[at * 4..at * 4 + 4].copy_from_slice(&[ink[0], ink[1], ink[2], 255]);
                        }
                    }
                }
            }
        }
    }
    // Draw translucent build-plate grid and axes after opaque geometry without writing depth.
    for (a, b, col) in plate(m) {
        let (mut a, mut b) = (view(a), view(b));
        // a line that passes behind the camera is cut where it does
        if -a[2] < near && -b[2] < near {
            continue;
        }
        for p in [0, 1] {
            let (pv, qv) = if p == 0 { (a, b) } else { (b, a) };
            if -pv[2] < near {
                let t = (-near - pv[2]) / (qv[2] - pv[2]);
                let cut = [pv[0] + (qv[0] - pv[0]) * t, pv[1] + (qv[1] - pv[1]) * t, -near];
                if p == 0 { a = cut } else { b = cut }
            }
        }
        let (sa, sb) = (screen(a), screen(b));
        // Clip in 2D viewport space before stepping so zoomed-in lines never fragment or vanish.
        let Some((t0, t1)) = clip_line_2d(sa[0], sa[1], sb[0], sb[1], wf, hf) else { continue };
        let ca = [sa[0] + (sb[0] - sa[0]) * t0, sa[1] + (sb[1] - sa[1]) * t0, sa[2] + (sb[2] - sa[2]) * t0];
        let cb = [sa[0] + (sb[0] - sa[0]) * t1, sa[1] + (sb[1] - sa[1]) * t1, sa[2] + (sb[2] - sa[2]) * t1];
        let steps = (cb[0] - ca[0]).abs().max((cb[1] - ca[1]).abs()).ceil().clamp(1.0, 16_384.0) as usize;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let (sx, sy, d) = (ca[0] + (cb[0] - ca[0]) * t, ca[1] + (cb[1] - ca[1]) * t, ca[2] + (cb[2] - ca[2]) * t);
            if !(sx >= 0.0 && sy >= 0.0 && sx < wf && sy < hf) || !d.is_finite() {
                continue;
            }
            let at = sy as usize * w + sx as usize;
            // Depth bias avoids Z-fighting and silhouette bleed against coplanar geometry resting on `z = 0`.
            if d > depth[at] * 1.02 {
                let p = &mut px[at * 4..at * 4 + 4];
                if p[3] == 255 {
                    let sa = col[3];
                    let inv = 1.0 - sa;
                    p[0] = (col[0] * 255.0 * sa + f32::from(p[0]) * inv).round().clamp(0.0, 255.0) as u8;
                    p[1] = (col[1] * 255.0 * sa + f32::from(p[1]) * inv).round().clamp(0.0, 255.0) as u8;
                    p[2] = (col[2] * 255.0 * sa + f32::from(p[2]) * inv).round().clamp(0.0, 255.0) as u8;
                } else {
                    p.copy_from_slice(&[(col[0] * 255.0) as u8, (col[1] * 255.0) as u8, (col[2] * 255.0) as u8, (col[3] * 255.0) as u8]);
                }
            }
        }
    }
    px
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box from the origin, as twelve triangles.
    fn cube(sx: f32, sy: f32, sz: f32) -> Mesh {
        let c = |i: usize| [if i & 1 > 0 { sx } else { 0.0 }, if i & 2 > 0 { sy } else { 0.0 }, if i & 4 > 0 { sz } else { 0.0 }];
        let faces = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
        let mut pos = Vec::new();
        for f in faces {
            for tri in [[f[0], f[1], f[2]], [f[0], f[2], f[3]]] {
                pos.extend(tri.iter().flat_map(|i| c(*i)));
            }
        }
        Mesh { tris: 12, pos, min: [0.0; 3], max: [sx, sy, sz] }
    }

    /// How many pixels of a part's triangles pass the test of being inside one, with every pixel of each
    /// triangle's box tested, and how many of those `span` would leave out.
    fn covered(m: &Mesh, cam: &Cam, w: usize, h: usize) -> (usize, usize) {
        let lens = Lens::new(cam, w, h);
        let (mut inside, mut lost) = (0, 0);
        for t in m.pos.as_chunks::<9>().0 {
            let (tris, n) = lens.triangles(t);
            for (_, s, area, [x0, x1, y0, y1]) in tris.into_iter().take(n) {
                for py in y0..=y1 {
                    let row = span(&s, py, x0, x1);
                    for pxl in x0..=x1 {
                        let (cx, cy) = (pxl as f32 + 0.5, py as f32 + 0.5);
                        let w0 = ((s[1][0] - cx) * (s[2][1] - cy) - (s[2][0] - cx) * (s[1][1] - cy)) / area;
                        let w1 = ((s[2][0] - cx) * (s[0][1] - cy) - (s[0][0] - cx) * (s[2][1] - cy)) / area;
                        if w0 >= 0.0 && w1 >= 0.0 && 1.0 - w0 - w1 >= 0.0 {
                            inside += 1;
                            lost += usize::from(!row.is_some_and(|(a, z)| (a..=z).contains(&pxl)));
                        }
                    }
                }
            }
        }
        (inside, lost)
    }

    fn at(px: &[u8], w: usize, x: usize, y: usize) -> [u8; 4] {
        [px[(y * w + x) * 4], px[(y * w + x) * 4 + 1], px[(y * w + x) * 4 + 2], px[(y * w + x) * 4 + 3]]
    }

    #[test]
    fn a_fitted_part_fills_the_middle_and_leaves_the_corners_clear() {
        let m = cube(30.0, 20.0, 10.0);
        let mut cam = Cam::default();
        cam.fit(&m);
        assert_eq!(cam.t, [15.0, 10.0, 5.0]);
        assert!((cam.r - (1400f32.sqrt() / 2.0) / (std::f32::consts::PI / 8.0).sin() * 1.05).abs() < 1e-3);
        let (w, h) = (240, 160);
        let px = render(&m, &cam, w, h);
        assert_eq!(px.len(), w * h * 4);
        // the part is its own colour in the middle, solid, and three faces show three different lights
        let mid = at(&px, w, w / 2, h / 2);
        assert_eq!(mid[3], 255);
        assert!(mid[0] > mid[2], "the part is the warm colour: {mid:?}");
        let solid: std::collections::HashSet<[u8; 4]> = px.as_chunks::<4>().0.iter().filter(|p| p[3] == 255).map(|p| [p[0], p[1], p[2], p[3]]).collect();
        assert_eq!(solid.len(), 3, "three faces are seen from the corner it starts at");
        assert_eq!(at(&px, w, 0, 0)[3], 0);
        // all of it is in the picture: no solid pixel on the border
        assert!((0..w).all(|x| at(&px, w, x, 0)[3] != 255 && at(&px, w, x, h - 1)[3] != 255));
        assert!((0..h).all(|y| at(&px, w, 0, y)[3] != 255 && at(&px, w - 1, y, y.min(h - 1))[3] != 255));
        // the plate shows beside it
        assert!(px.as_chunks::<4>().0.iter().any(|p| p[3] > 0 && p[3] < 255));
    }

    #[test]
    fn turning_and_zooming_move_the_camera_as_the_web_client_does() {
        let mut cam = Cam::default();
        cam.orbit(100.0, 0.0);
        assert!((cam.th - (-std::f32::consts::FRAC_PI_4 - 0.8)).abs() < 1e-6);
        // it never goes over the top or under the plate's own axis
        cam.orbit(0.0, 10_000.0);
        assert_eq!(cam.ph, 0.01);
        cam.orbit(0.0, -100_000.0);
        assert_eq!(cam.ph, std::f32::consts::PI - 0.01);
        cam.zoom(-1000.0);
        assert!(cam.r < 100.0 * 0.23 && cam.r > 100.0 * 0.22);
        cam.zoom(-1e9);
        assert_eq!(cam.r, 0.1);
        let mut cam = Cam::default();
        cam.pan(10.0, 0.0);
        assert!(cam.t[2] == 0.0 && cam.t[0] != 0.0, "a slide sideways stays level");
        // nearer, the part is bigger in the picture
        let m = cube(10.0, 10.0, 10.0);
        let count = |cam: &Cam| render(&m, cam, 120, 80).as_chunks::<4>().0.iter().filter(|p| p[3] == 255).count();
        let mut near = Cam::default();
        near.fit(&m);
        let far = count(&near);
        near.zoom(-400.0);
        assert!(count(&near) > far * 2);
    }

    #[test]
    fn odd_parts_and_sizes_do_not_panic() {
        let m = cube(1.0, 1.0, 1.0);
        let empty = Mesh { tris: 0, pos: Vec::new(), min: [0.0; 3], max: [0.0; 3] };
        let inside = Cam { r: 0.1, ..Cam::default() };
        for (mesh, cam, w, h) in [(&m, Cam::default(), 0, 0), (&m, Cam::default(), 1, 1), (&empty, Cam::default(), 40, 30), (&m, inside, 40, 30), (&m, Cam { th: f32::NAN, ..Cam::default() }, 40, 30)] {
            assert_eq!(render(mesh, &cam, w, h).len(), w * h * 4);
        }
        let mut cam = Cam::default();
        cam.fit(&empty);
        assert_eq!((cam.t, cam.r), ([0.0; 3], 100.0));
        let flat = Mesh { tris: 1, pos: vec![0.0; 9], min: [0.0; 3], max: [0.0; 3] };
        cam.fit(&flat);
        assert!(cam.r.is_finite() && cam.r > 0.0);
    }

    #[test]
    fn a_part_of_thousands_of_faces_that_fill_the_view_is_drawn_in_bounded_work() {
        // 8,000 triangles, each wider than the view, one behind another: once 8,000 whole pictures of work
        let mut pos = Vec::new();
        for i in 0..8000 {
            let z = i as f32 * 0.001;
            pos.extend([-30.0, -30.0, z, 30.0, -30.0, z, 0.0, 45.0, z]);
        }
        let heavy = Mesh { tris: 8000, pos, min: [-30.0, -30.0, 0.0], max: [30.0, 45.0, 8.0] };
        let cam = Cam { r: 60.0, ..Cam::default() };
        let (w, h) = (320, 200);
        let t = std::time::Instant::now();
        let dot = coarse(&heavy, &cam, w, h);
        let px = render(&heavy, &cam, w, h);
        assert!(t.elapsed().as_millis() < 5000, "{:?}", t.elapsed());
        assert!((4..=20).contains(&dot), "drawn in dots {dot} a side");
        // the picture is whole and the part is in it, in dots that size
        assert_eq!(px.len(), w * h * 4);
        assert_eq!(at(&px, w, w / 2, h / 2)[3], 255);
        let (x, y) = ((w / 2 / dot) * dot, (h / 2 / dot) * dot);
        assert!((0..dot).all(|d| at(&px, w, x + d, y + d) == at(&px, w, x, y)));
        // an ordinary part is drawn pixel by pixel, as it always was, close up too
        let m = cube(30.0, 20.0, 10.0);
        let mut near = Cam::default();
        near.fit(&m);
        assert_eq!(coarse(&m, &near, w, h), 1);
        assert_eq!(render(&m, &near, w, h), draw(&m, &near, w, h));
        near.zoom(-1500.0);
        assert_eq!(coarse(&m, &near, w, h), 1);
        // finding the part of each row a triangle covers leaves no pixel out: long thin triangles lying
        // aslant, and a part seen from many sides, are drawn as they are when every pixel of the box is tested
        let mut pos = Vec::new();
        for i in 0..40 {
            let a = i as f32 * 0.7;
            pos.extend([a.cos() * 20.0, a.sin() * 20.0, a, -a.cos() * 20.0 + 0.3, -a.sin() * 20.0, 12.0 - a * 0.3, a.sin() * 3.0, a.cos() * 3.0, a * 0.5]);
        }
        let thin = Mesh { tris: 40, pos, min: [-20.0, -20.0, 0.0], max: [20.0, 20.0, 28.0] };
        let mut all = 0;
        let some = Mesh { tris: 20, pos: heavy.pos[..180].to_vec(), ..cube(1.0, 1.0, 1.0) };
        for mesh in [&thin, &m, &some] {
            let mut cam = Cam::default();
            cam.fit(mesh);
            for turn in 0..9 {
                cam.orbit(37.0, 11.0 * turn as f32 - 40.0);
                cam.zoom(-120.0);
                let (inside, lost) = covered(mesh, &cam, 200, 130);
                assert_eq!(lost, 0, "turn {turn}");
                all += inside;
            }
        }
        assert!(all > 100_000, "{all}");
        // a picture of one pixel, or one pixel wide, is drawn and not refused: once the dot's size could not be worked out for it
        for (pw, ph) in [(1, 1), (1, 2), (2, 1), (1, 300), (3, 3)] {
            assert!((1..=pw.max(ph)).contains(&coarse(&heavy, &cam, pw, ph)), "{pw} by {ph}");
            assert_eq!(render(&heavy, &cam, pw, ph).len(), pw * ph * 4);
        }
        // nothing to draw, or no picture to draw in, is no work
        assert_eq!((coarse(&m, &near, 0, 0), coarse(&Mesh { tris: 0, pos: Vec::new(), min: [0.0; 3], max: [0.0; 3] }, &near, w, h)), (1, 1));
    }

    #[test]
    fn zoom_clamps_upper_bound_and_plate_does_not_punch_holes_below_z0() {
        let mut cam = Cam::default();
        cam.zoom(1e9);
        assert!(cam.r.is_finite() && cam.r <= 1e6);
        cam.zoom(f32::NAN);
        assert!(cam.r.is_finite());

        // A box sitting below z = 0: translucent grid lines above it must blend without turning solid pixels transparent.
        let mut below = cube(20.0, 20.0, 10.0);
        for v in below.pos.as_chunks_mut::<3>().0 {
            v[0] -= 10.0;
            v[1] -= 10.0;
            v[2] -= 15.0;
        }
        below.min = [-10.0, -10.0, -15.0];
        below.max = [10.0, 10.0, -5.0];
        let mut cam = Cam::default();
        cam.fit(&below);
        let (w, h) = (160, 120);
        let px = render(&below, &cam, w, h);
        // Every pixel inside the central patch of the submerged box must remain fully opaque.
        for y in (h / 2 - 8)..=(h / 2 + 8) {
            for x in (w / 2 - 8)..=(w / 2 + 8) {
                assert_eq!(at(&px, w, x, y)[3], 255, "grid punched hole at ({x}, {y})");
            }
        }
    }

    #[test]
    fn near_plane_clipping_keeps_partial_triangles_visible() {
        // Camera at (0, -5, 0) looking along +Y at (0, 0, 0), near = 0.01.
        let cam = Cam { th: -std::f32::consts::FRAC_PI_2, ph: std::f32::consts::FRAC_PI_2, r: 5.0, t: [0.0, 0.0, 0.0] };
        let lens = Lens::new(&cam, 120, 80);
        // 2 vertices in front (-z >= near), 1 behind (-z < near) -> 2 clipped triangles.
        let (_, n2) = lens.clip_near([[-2.0, -2.0, -5.0], [2.0, -2.0, -5.0], [0.0, 2.0, 5.0]], [[0.0, 0.0, 1.0]; 3]);
        assert_eq!(n2, 2);
        // 1 vertex in front, 2 behind -> 1 clipped triangle.
        let (_, n1) = lens.clip_near([[0.0, 0.0, -5.0], [-2.0, 2.0, 5.0], [2.0, 2.0, 5.0]], [[0.0, 0.0, 1.0]; 3]);
        assert_eq!(n1, 1);
        // All 3 behind -> 0 clipped triangles.
        let (_, n0) = lens.clip_near([[0.0, 0.0, 2.0], [1.0, 0.0, 2.0], [0.0, 1.0, 2.0]], [[0.0, 0.0, 1.0]; 3]);
        assert_eq!(n0, 0);

        // Render a mesh whose single triangle has 2 vertices in front (y = 5) and 1 behind the camera (y = -10).
        let m = Mesh {
            tris: 1,
            pos: vec![-5.0, 5.0, -5.0, 5.0, 5.0, -5.0, 0.0, -10.0, 5.0],
            min: [-5.0, -10.0, -5.0],
            max: [5.0, 5.0, 5.0],
        };
        let px = render(&m, &cam, 120, 80);
        let solid = px.as_chunks::<4>().0.iter().filter(|p| p[3] == 255).count();
        assert!(solid > 1000, "near-clipped triangle must remain visible, got {solid} pixels");
    }

    #[test]
    fn zoomed_in_grid_lines_do_not_fragment() {
        // Large part offset away from y = 0 so the plate spans ~1000 mm (unclipped screen span > 200k px)
        // while leaving the red X axis at y = 0 completely unobstructed.
        let m = Mesh {
            tris: 1,
            pos: vec![0.0, 100.0, 0.0, 1000.0, 100.0, 0.0, 500.0, 1100.0, 10.0],
            min: [0.0, 100.0, 0.0],
            max: [1000.0, 1100.0, 10.0],
        };
        let cam = Cam { th: -std::f32::consts::FRAC_PI_2, ph: 0.35, r: 0.2, t: [5.0, 0.0, 0.0] };
        let (w, h) = (200, 120);
        let px = render(&m, &cam, w, h);
        // The red X axis runs horizontally across the viewport; every column must have a red-tinted pixel.
        let red_cols = (10..w - 10)
            .filter(|&x| (0..h).any(|y| {
                let p = at(&px, w, x, y);
                p[3] > 0 && p[0] > 180 && p[1] < 100 && p[2] < 100
            }))
            .count();
        assert_eq!(red_cols, w - 20, "zoomed-in axis line must be unbroken across all columns");
    }

    #[test]
    fn smooth_shading_keeps_cube_sharp_and_smooths_cylinder() {
        // Cube has 90-degree edges: smooth normals match flat normals so only 3 distinct face colors appear.
        let c = cube(20.0, 20.0, 20.0);
        let mut cam = Cam::default();
        cam.fit(&c);
        let sn_cube = smooth_normals(&c);
        let px_cube = render_with(&c, &cam, 160, 120, Some(&sn_cube));
        let colors_cube: std::collections::HashSet<[u8; 3]> = px_cube.as_chunks::<4>().0.iter().filter(|p| p[3] == 255).map(|p| [p[0], p[1], p[2]]).collect();
        assert!(colors_cube.len() <= 6, "cube faces must keep sharp edges under 40-degree crease angle, got {}", colors_cube.len());

        // 16-sided open cylinder: adjacent faces meet at 22.5 degrees (< 40 degrees), so smooth shading
        // produces far more unique shades (continuous gradient) than flat shading (at most ~8 visible facets).
        let segs = 16usize;
        let mut pos = Vec::new();
        for i in 0..segs {
            let a0 = i as f32 / segs as f32 * std::f32::consts::TAU;
            let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
            let (x0, y0) = (a0.cos() * 10.0, a0.sin() * 10.0);
            let (x1, y1) = (a1.cos() * 10.0, a1.sin() * 10.0);
            pos.extend([x0, y0, 0.0, x1, y1, 0.0, x1, y1, 20.0]);
            pos.extend([x0, y0, 0.0, x1, y1, 20.0, x0, y0, 20.0]);
        }
        let cyl = Mesh { tris: segs * 2, pos, min: [-10.0, -10.0, 0.0], max: [10.0, 10.0, 20.0] };
        let mut cam = Cam::default();
        cam.fit(&cyl);
        let px_flat = render(&cyl, &cam, 160, 120);
        let sn_cyl = smooth_normals(&cyl);
        let px_smooth = render_with(&cyl, &cam, 160, 120, Some(&sn_cyl));
        let shades = |px: &[u8]| -> usize {
            px.as_chunks::<4>().0.iter().filter(|p| p[3] == 255).map(|p| [p[0], p[1], p[2]]).collect::<std::collections::HashSet<_>>().len()
        };
        assert!(shades(&px_smooth) > shades(&px_flat) * 2, "smooth shading should produce continuous gradients: smooth={} flat={}", shades(&px_smooth), shades(&px_flat));
    }
}
