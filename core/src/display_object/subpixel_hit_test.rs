//! AVM1 `hitTest(x, y, true)` on the screen's subpixel grid, as Flash Player does it.
//!
//! Flash Player rounds the point to a screen pixel and tests it against the shape as drawn,
//! snapped to the subpixels of the stage quality, rather than testing the exact point against the
//! exact outline. See `ruffle_render::subpixel_hit_test` for the rules.

use crate::context::UpdateContext;
use crate::display_object::{DisplayObject, TDisplayObject};
use ruffle_render::matrix::Matrix;
use ruffle_render::quality::StageQuality;
use ruffle_render::subpixel_hit_test::{Arithmetic, SubpixelMatrix, Terms, point_to_pixel};
use swf::{Point, Twips};

/// The screen and the pixel an AVM1 shape-mode hitTest is testing.
#[derive(Clone, Copy, Debug)]
pub struct SubpixelProbe {
    pub arithmetic: Arithmetic,
    /// Subpixels per pixel: 1 at LOW, 2 at MEDIUM, 4 at HIGH and above.
    pub subpixels: i64,
    /// The window's scale from stage pixels to screen pixels.
    pub scale: (f64, f64),
    /// The screen position of the stage's origin, in whole pixels.
    pub offset: (i64, i64),
    /// The screen pixel the point lands on.
    pub pixel: (i64, i64),
}

impl SubpixelProbe {
    /// The probe for `hitTest(x, y, true)` called with `point` in the coordinates of `root`
    /// (already cut to whole twips). `None` when `root` isn't a level directly on the stage.
    pub fn new(
        context: &UpdateContext<'_>,
        root: DisplayObject<'_>,
        point: Point<Twips>,
    ) -> Option<Self> {
        root.parent()?.as_stage()?;
        // The main movie's version picks the arithmetic.
        let arithmetic = Arithmetic::from_swf_version(context.root_swf.version());
        let subpixels = match context.stage.quality() {
            StageQuality::Low => 1,
            StageQuality::Medium => 2,
            _ => 4,
        };
        // Screen pixels, not device pixels.
        let view = context.stage.view_matrix();
        let dpi = context
            .renderer
            .viewport_dimensions()
            .scale_factor
            .max(f64::MIN_POSITIVE);
        let scale = (f64::from(view.a) / dpi, f64::from(view.d) / dpi);
        let offset = (
            (view.tx.to_pixels() / dpi).floor() as i64,
            (view.ty.to_pixels() / dpi).floor() as i64,
        );
        let m = root.base().matrix();
        let pixel = point_to_pixel(
            arithmetic,
            scale,
            offset,
            subpixels,
            (terms(&m), m.tx.get().into(), m.ty.get().into()),
            (point.x.get().into(), point.y.get().into()),
        );
        Some(Self {
            arithmetic,
            subpixels,
            scale,
            offset,
            pixel,
        })
    }

    /// The matrix from `object`'s twips to whole subpixels on the screen.
    pub fn matrix(&self, object: DisplayObject<'_>) -> SubpixelMatrix {
        let mut chain = vec![];
        let mut next = Some(object);
        while let Some(o) = next {
            chain.push(o.base().matrix());
            next = o.parent();
        }
        let mut m = SubpixelMatrix::new(self.arithmetic, self.scale, self.offset, self.subpixels);
        for o in chain.iter().rev() {
            m.push(terms(o), o.tx.get().into(), o.ty.get().into());
        }
        m
    }

    /// How far outside an object's exact bounds a point can still hit it: the point and the
    /// edges each move up to half a pixel when rounded. Two screen pixels, in stage twips.
    pub fn bounds_margin(&self) -> Twips {
        let s = self.scale.0.min(self.scale.1).max(1.0 / 64.0);
        Twips::new((40.0 / s).ceil() as i32 + 20)
    }
}

/// A matrix's terms in 16.16 fixed point, as Flash Player holds them.
fn terms(m: &Matrix) -> Terms<i64> {
    let f = |v: f32| (f64::from(v) * 65536.0).round() as i64;
    Terms {
        a: f(m.a),
        b: f(m.b),
        c: f(m.c),
        d: f(m.d),
    }
}
