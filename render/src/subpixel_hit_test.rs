//! Flash Player's shape-mode hit test on the screen's subpixel grid.
//!
//! Flash Player doesn't test the exact point against the exact outline. It puts the shape on the
//! screen, snapped to the subpixel grid of the current quality (1 subpixel per pixel at LOW, 2 at
//! MEDIUM, 4 at HIGH and BEST), cuts every edge into short pieces the way its rasterizer does, and
//! tests the pixel that the point rounds to. This module does the same for the fills of a
//! `DefineShape`. Which arithmetic is used depends on the main movie's SWF version: SWF 5 to 7
//! use 16.16 fixed point with halves rounded up, SWF 8 and later exact values and float32 with
//! halves rounded to even.
//!
//! The rules were measured black-box in Flash Player 32 (and 8 and 5 for older movies):
//! - A point of the path (an end or a control point) goes to whole subpixels through the full
//!   matrix: its place in the shape and each clip's translation are rounded on their own and
//!   added up (see [`SubpixelMatrix`]).
//! - A line is a curve with its control point at the midpoint of its ends (rounded down).
//! - A curve whose control point lies outside its ends in y is cut where y turns, in 16.16
//!   fixed point, or clamped if the control point is at most 2 subpixels outside.
//! - A curve that is already small, with its control point within 1 subpixel of its ends'
//!   midpoint, becomes a line.
//! - Each curve is halved with rounded-down midpoints until the box around its three points has
//!   width + height <= 6 and neither over 4. Such a piece covers the subpixel rows from its upper
//!   end (included) to its lower end, at x = the largest x of its three points.
//! - Pixel (X, Y) is inside if, for some fill of some style layer, an odd number of the pieces in
//!   row `Y * g` with that fill on exactly one side lie at or right of `X * g`. The shape is the
//!   union of its fills.
//! - The pixel must also be inside the shape's bounds put on the subpixel grid (a closed box).

use crate::shape_utils::FillRule;
use swf::{Shape, ShapeRecord};

/// Which arithmetic Flash Player uses, chosen by the main movie's SWF version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arithmetic {
    /// SWF 5 to 7: 16.16 fixed point, exact halves rounded up.
    Fixed,
    /// SWF 8 and later: exact values and float32, exact halves rounded to even.
    Float,
}

impl Arithmetic {
    pub fn from_swf_version(version: u8) -> Self {
        if version >= 8 {
            Self::Float
        } else {
            Self::Fixed
        }
    }
}

/// A 16.16 fixed-point matrix term times a number, rounded half up (toward +infinity).
#[inline]
pub fn fixed_apply(n: i64, term: i64) -> i64 {
    ((i128::from(n) * i128::from(term) + 32768) >> 16) as i64
}

/// Two 16.16 fixed-point numbers multiplied, rounded half up.
#[inline]
pub fn fixed_mul(a: i64, b: i64) -> i64 {
    fixed_apply(a, b)
}

/// Rounds to float32, then to a whole number with halves to even.
#[inline]
fn round_f32(v: f64) -> i64 {
    (v as f32).round_ties_even() as i64
}

/// The terms of a 2x2 matrix, `x' = a x + c y`, `y' = b x + d y`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Terms<T> {
    pub a: T,
    pub b: T,
    pub c: T,
    pub d: T,
}

/// A matrix from a shape's twips to whole subpixels on the screen.
///
/// Build it top-down: [`SubpixelMatrix::new`] with the screen's scale and offset, then
/// [`SubpixelMatrix::push`] once for each display object from the stage down to the shape.
#[derive(Clone, Copy, Debug)]
pub struct SubpixelMatrix {
    arithmetic: Arithmetic,
    /// SWF 5 to 7: everything so far, the screen included, in 16.16 subpixels per twip.
    fixed: Terms<i64>,
    /// SWF 8 and later: everything so far but the screen, each term kept as a float32.
    float: Terms<f64>,
    /// SWF 8 and later: the screen's twips-to-subpixels factor on each axis, a float32.
    k: (f64, f64),
    /// The translations so far, each rounded to subpixels on its own, plus the screen's offset.
    offset: (i64, i64),
}

impl SubpixelMatrix {
    /// The screen: `scale` is the window's scale from stage pixels to screen pixels on each
    /// axis, `offset` the screen position of the stage's origin in whole pixels, and
    /// `subpixels` the subpixels per pixel of the quality.
    pub fn new(
        arithmetic: Arithmetic,
        scale: (f64, f64),
        offset: (i64, i64),
        subpixels: i64,
    ) -> Self {
        let g = subpixels as f64;
        let q = |s: f64| (s * g / 20.0 * 65536.0 + 0.5).floor() as i64;
        let k = |s: f64| f64::from((s * g / 20.0) as f32);
        Self {
            arithmetic,
            fixed: Terms {
                a: q(scale.0),
                b: 0,
                c: 0,
                d: q(scale.1),
            },
            float: Terms {
                a: 1.0,
                b: 0.0,
                c: 0.0,
                d: 1.0,
            },
            k: (k(scale.0), k(scale.1)),
            offset: (offset.0 * subpixels, offset.1 * subpixels),
        }
    }

    /// Adds a display object inside the ones pushed so far: its matrix terms in 16.16 fixed
    /// point and its translation in twips.
    pub fn push(&mut self, terms: Terms<i64>, tx: i64, ty: i64) {
        let t = self.translation(tx, ty);
        self.offset = (self.offset.0 + t.0, self.offset.1 + t.1);
        let Terms {
            a: a1,
            b: b1,
            c: c1,
            d: d1,
        } = terms;
        match self.arithmetic {
            Arithmetic::Fixed => {
                // Each product rounded to 1/65536, then summed.
                let Terms {
                    a: a2,
                    b: b2,
                    c: c2,
                    d: d2,
                } = self.fixed;
                let m = fixed_mul;
                self.fixed = Terms {
                    a: m(a1, a2) + m(b1, c2),
                    b: m(a1, b2) + m(b1, d2),
                    c: m(c1, a2) + m(d1, c2),
                    d: m(c1, b2) + m(d1, d2),
                };
            }
            Arithmetic::Float => {
                // The exact sum, kept as a float32.
                let Terms {
                    a: a2,
                    b: b2,
                    c: c2,
                    d: d2,
                } = self.float;
                let (a1, b1, c1, d1) = [a1, b1, c1, d1].map(|v| v as f64 / 65536.0).into();
                let f = |v: f64| f64::from(v as f32);
                self.float = Terms {
                    a: f(a1 * a2 + b1 * c2),
                    b: f(a1 * b2 + b1 * d2),
                    c: f(c1 * a2 + d1 * c2),
                    d: f(c1 * b2 + d1 * d2),
                };
            }
        }
    }

    /// A translation in the coordinates of the last object pushed, in whole subpixels.
    fn translation(&self, x: i64, y: i64) -> (i64, i64) {
        match self.arithmetic {
            Arithmetic::Fixed => {
                let Terms { a, b, c, d } = self.fixed;
                (
                    fixed_apply(x, a) + fixed_apply(y, c),
                    fixed_apply(x, b) + fixed_apply(y, d),
                )
            }
            Arithmetic::Float => {
                let Terms { a, b, c, d } = self.float;
                let (x, y) = (x as f64, y as f64);
                (
                    round_f32((x * a + y * c) * self.k.0),
                    round_f32((x * b + y * d) * self.k.1),
                )
            }
        }
    }

    /// A point of the shape, in twips, to whole subpixels on the screen.
    pub fn map(&self, x: i64, y: i64) -> (i64, i64) {
        let t = self.translation(x, y);
        (t.0 + self.offset.0, t.1 + self.offset.1)
    }
}

/// The screen pixel that a hitTest point lands on.
///
/// `root` is the matrix of the movie's root (16.16 terms and translation in twips), and `point`
/// the point in the root's coordinates, already cut toward zero to whole twips.
pub fn point_to_pixel(
    arithmetic: Arithmetic,
    scale: (f64, f64),
    offset: (i64, i64),
    subpixels: i64,
    root: (Terms<i64>, i64, i64),
    point: (i64, i64),
) -> (i64, i64) {
    let (Terms { a, b, c, d }, rtx, rty) = root;
    let (x, y) = point;
    let g = subpixels as f64;
    match arithmetic {
        Arithmetic::Fixed => {
            // The screen's subpixel factor brought back to pixels.
            let p = |s: f64| {
                let q = (s * g / 20.0 * 65536.0 + 0.5).floor() as i64;
                (q + subpixels / 2) / subpixels
            };
            let (px, py) = (p(scale.0), p(scale.1));
            let m = fixed_mul;
            (
                fixed_apply(x, m(a, px))
                    + fixed_apply(y, m(c, px))
                    + fixed_apply(rtx, px)
                    + offset.0,
                fixed_apply(x, m(b, py))
                    + fixed_apply(y, m(d, py))
                    + fixed_apply(rty, py)
                    + offset.1,
            )
        }
        Arithmetic::Float => {
            // Exact stage twips, one float32 multiply into subpixels, then back to pixels.
            let k = |s: f64| f64::from((s * g / 20.0) as f32);
            let (a, b, c, d) = [a, b, c, d].map(|v| v as f64 / 65536.0).into();
            let (x, y) = (x as f64, y as f64);
            let sx = (x * a + y * c + rtx as f64) * k(scale.0);
            let sy = (x * b + y * d + rty as f64) * k(scale.1);
            (
                ((sx as f32) / subpixels as f32).round_ties_even() as i64 + offset.0,
                ((sy as f32) / subpixels as f32).round_ties_even() as i64 + offset.1,
            )
        }
    }
}

type P = (i64, i64);

#[inline]
fn mid(p: P, q: P) -> P {
    ((p.0 + q.0) >> 1, (p.1 + q.1) >> 1)
}

#[inline]
fn small(a: P, b: P, c: P) -> bool {
    let w = a.0.max(b.0).max(c.0) - a.0.min(b.0).min(c.0);
    let h = a.1.max(b.1).max(c.1) - a.1.min(b.1).min(c.1);
    w + h <= 6 && w.max(h) <= 4
}

/// `floor(n / d)` for any sign of `d`.
fn floor_div(n: i128, d: i128) -> i128 {
    let (n, d) = if d < 0 { (-n, -d) } else { (n, d) };
    n.div_euclid(d)
}

/// The curve, or the two curves either side of where its y turns (or the curve with its control
/// point clamped into its ends' y, if it is only just outside).
fn cut_at_turn(a: P, b: P, c: P) -> ([(P, P, P); 2], usize) {
    let den = a.1 - 2 * b.1 + c.1;
    let (lo, hi) = (a.1.min(c.1), a.1.max(c.1));
    if den == 0 || (lo <= b.1 && b.1 <= hi) {
        return ([(a, b, c); 2], 1);
    }
    if (b.1 - lo).abs().min((b.1 - hi).abs()) <= 2 {
        return ([(a, (b.0, b.1.clamp(lo, hi)), c); 2], 1);
    }
    // t = (a.y - b.y) / den in 16.16, rounded to nearest.
    let t = floor_div(
        2 * i128::from(a.1 - b.1) * 65536 + i128::from(den),
        2 * i128::from(den),
    );
    let lerp1 = |p: i64, q: i64| p + ((i128::from(q - p) * t + 32768) >> 16) as i64;
    let lerp = |p: P, q: P| (lerp1(p.0, q.0), lerp1(p.1, q.1));
    let q0 = lerp(a, b);
    let q1 = lerp(b, c);
    let m = lerp(q0, q1);
    ([(a, q0, m), (m, q1, c)], 2)
}

/// Calls `f(x)` for each piece of the curve that covers subpixel row `row` and lies at or right
/// of `x_min`.
fn pieces_at(a: P, b: P, c: P, row: i64, x_min: i64, f: &mut impl FnMut(i64)) {
    fn split(a: P, b: P, c: P, row: i64, x_min: i64, depth: u32, f: &mut impl FnMut(i64)) {
        let top = a.1.min(b.1).min(c.1);
        let bottom = a.1.max(b.1).max(c.1);
        let right = a.0.max(b.0).max(c.0);
        if row < top || row > bottom || right < x_min {
            return;
        }
        if small(a, b, c) || depth > 40 {
            if a.1.min(c.1) <= row && row < a.1.max(c.1) {
                f(right);
            }
            return;
        }
        let q0 = mid(a, b);
        let q1 = mid(b, c);
        let m = mid(q0, q1);
        split(a, q0, m, row, x_min, depth + 1, f);
        split(m, q1, c, row, x_min, depth + 1, f);
    }

    let (curves, n) = cut_at_turn(a, b, c);
    for &(a, b, c) in &curves[..n] {
        // A small curve with its control point within 1 subpixel of its ends' midpoint is a line.
        let m = mid(a, c);
        let near = (b.0 - m.0).pow(2) + (b.1 - m.1).pow(2) <= 1;
        let b = if near && small(a, b, c) { m } else { b };
        split(a, b, c, row, x_min, 0, f);
    }
}

/// Whether pixel `pixel` is inside the fills of `shape` put on the screen by `matrix`, with
/// `subpixels` subpixels per pixel. `None` for a shape this test doesn't cover (the nonzero fill
/// rule of DefineShape4, which wasn't measured).
pub fn shape_fill_hit_test(
    shape: &Shape,
    matrix: &SubpixelMatrix,
    subpixels: i64,
    pixel: (i64, i64),
) -> Option<bool> {
    if FillRule::from_flags(shape.flags) != FillRule::EvenOdd {
        return None;
    }
    let (x, row) = (pixel.0 * subpixels, pixel.1 * subpixels);

    // The shape's box, as drawn.
    let r = &shape.shape_bounds;
    let corners = [
        matrix.map(r.x_min.get().into(), r.y_min.get().into()),
        matrix.map(r.x_max.get().into(), r.y_min.get().into()),
        matrix.map(r.x_min.get().into(), r.y_max.get().into()),
        matrix.map(r.x_max.get().into(), r.y_max.get().into()),
    ];
    let (l, rt) = (
        corners.iter().map(|p| p.0).min()?,
        corners.iter().map(|p| p.0).max()?,
    );
    let (t, b) = (
        corners.iter().map(|p| p.1).min()?,
        corners.iter().map(|p| p.1).max()?,
    );
    if !(l <= x && x <= rt && t <= row && row <= b) {
        return Some(false);
    }

    // The parity of each fill of the current layer; a new layer settles the old one.
    let mut odd: Vec<bool> = vec![false; shape.styles.fill_styles.len() + 1];
    let mut cursor = (0i64, 0i64);
    let mut point = matrix.map(0, 0);
    let (mut f0, mut f1) = (0usize, 0usize);
    let count = |odd: &mut Vec<bool>, f0: usize, f1: usize, a: P, b: P, c: P| {
        if f0 == f1 {
            return;
        }
        pieces_at(a, b, c, row, x, &mut |_| {
            for f in [f0, f1] {
                if f > 0 {
                    if f >= odd.len() {
                        odd.resize(f + 1, false);
                    }
                    odd[f] = !odd[f];
                }
            }
        });
    };
    for record in &shape.shape {
        match record {
            ShapeRecord::StyleChange(change) => {
                if let Some(styles) = &change.new_styles {
                    if odd.iter().any(|&o| o) {
                        return Some(true);
                    }
                    odd = vec![false; styles.fill_styles.len() + 1];
                }
                if let Some(to) = &change.move_to {
                    cursor = (to.x.get().into(), to.y.get().into());
                    point = matrix.map(cursor.0, cursor.1);
                }
                if let Some(i) = change.fill_style_0 {
                    f0 = i as usize;
                }
                if let Some(i) = change.fill_style_1 {
                    f1 = i as usize;
                }
            }
            ShapeRecord::StraightEdge { delta } => {
                cursor = (
                    cursor.0 + i64::from(delta.dx.get()),
                    cursor.1 + i64::from(delta.dy.get()),
                );
                let end = matrix.map(cursor.0, cursor.1);
                count(&mut odd, f0, f1, point, mid(point, end), end);
                point = end;
            }
            ShapeRecord::CurvedEdge {
                control_delta,
                anchor_delta,
            } => {
                let control = (
                    cursor.0 + i64::from(control_delta.dx.get()),
                    cursor.1 + i64::from(control_delta.dy.get()),
                );
                cursor = (
                    control.0 + i64::from(anchor_delta.dx.get()),
                    control.1 + i64::from(anchor_delta.dy.get()),
                );
                let end = matrix.map(cursor.0, cursor.1);
                count(
                    &mut odd,
                    f0,
                    f1,
                    point,
                    matrix.map(control.0, control.1),
                    end,
                );
                point = end;
            }
        }
    }
    Some(odd.iter().any(|&o| o))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity() -> Terms<i64> {
        Terms {
            a: 65536,
            b: 0,
            c: 0,
            d: 65536,
        }
    }

    /// A 20 px square at local 0..400 twips, placed at `at` twips in a 1x window.
    fn square_edges(arith: Arithmetic, g: i64, at: i64) -> (i64, i64) {
        let mut m = SubpixelMatrix::new(arith, (1.0, 1.0), (0, 0), g);
        m.push(identity(), 0, 0); // the root
        m.push(identity(), at, at);
        (m.map(0, 0).0, m.map(400, 400).0)
    }

    #[test]
    fn square_at_100_05_px() {
        // The square at 100.05 px: its left edge at subpixel 400 at HIGH (100.05 * 4 = 400.2).
        assert_eq!(square_edges(Arithmetic::Fixed, 4, 2001), (400, 480));
        // At 100.25 px, exactly half a MEDIUM subpixel: up at SWF 5, to even at SWF 8.
        assert_eq!(square_edges(Arithmetic::Fixed, 2, 2005).0, 201);
        assert_eq!(square_edges(Arithmetic::Float, 2, 2005).0, 200);
    }

    #[test]
    fn point_rounds_half_up_at_swf5_and_to_even_at_swf8() {
        let px =
            |arith, t| point_to_pixel(arith, (1.0, 1.0), (0, 0), 1, (identity(), 0, 0), (t, 0)).0;
        // 100.5 px: 101 at SWF 5, 100 at SWF 8.
        assert_eq!(px(Arithmetic::Fixed, 2010), 101);
        assert_eq!(px(Arithmetic::Float, 2010), 100);
        assert_eq!(px(Arithmetic::Float, 2030), 102);
    }

    #[test]
    fn rotated_terms_fixed() {
        // rotation_probe: SWF 5's subpixel terms are each product rounded to 1/65536.
        let mut m = SubpixelMatrix::new(Arithmetic::Fixed, (1.0, 1.0), (0, 0), 4);
        m.push(
            Terms {
                a: 0,
                b: 65536,
                c: -65536,
                d: 0,
            },
            0,
            0,
        );
        assert_eq!(m.map(400, 0), (0, 80));
        assert_eq!(m.map(0, 400), (-80, 0));
    }
}
