//! The stage: a shape that grows out of another one with things on it, moved by Windows' compositor alone. Everything is
//! drawn once, each thing on a surface of its own. Then the whole way is worked out ahead, picture by picture, and
//! handed over: the shape is a rounded cut that Windows itself moves, the things slide, grow and fade within it. From
//! then on it runs at the pace of the screen, however busy this program or the PC is. Sent elsewhere half way, a new way
//! is handed over that begins where the old one stands.
use super::*;

/// Where a layer lies: under the shape (what goes in behind it), within it, or over it (its rim, what is never cut).
#[derive(Clone, Copy, PartialEq)]
pub enum Lies {
    Under,
    Within,
    Over,
}

/// How a layer stands at one moment: so far from where it was drawn, so much its size, and so much of it there.
#[derive(Clone, Copy)]
pub struct Stand {
    pub x: f32,
    pub y: f32,
    pub wide: f32,
    pub high: f32,
    pub clear: f32,
}

impl Stand {
    pub fn low(y: f32, clear: f32) -> Stand {
        Stand { x: 0., y, wide: 1., high: 1., clear }
    }

    /// What was drawn on `from`, now on `to`. The layer is a little larger than that: it ends at whole points.
    pub fn drawn(layer: Rect, from: Rect, to: Rect, clear: f32) -> Stand {
        let (wide, high) = (to.w() / from.w().max(0.01), to.h() / from.h().max(0.01));
        Stand { x: to.l - layer.l - (from.l - layer.l) * wide, y: to.t - layer.t - (from.t - layer.t) * high, wide, high, clear }
    }

    /// What was drawn on `from`, which is the layer itself, now on `to`.
    pub fn onto(from: Rect, to: Rect, clear: f32) -> Stand {
        Stand { x: to.l - from.l, y: to.t - from.t, wide: to.w() / from.w().max(0.01), high: to.h() / from.h().max(0.01), clear }
    }
}

/// One moment of the way: the cut, how round it is, and every layer in the order they were added.
pub struct Moment {
    pub shape: Rect,
    pub round: f32,
    pub at: Vec<Stand>,
}

struct Layer {
    lies: Lies,
    /// Its place on the window as it was drawn, and the picture it is cut from.
    r: Rect,
    from: usize,
    parts: Option<(IDCompositionSurface, IDCompositionVisual, IDCompositionScaleTransform, IDCompositionEffectGroup)>,
}

pub struct Stage {
    rooms: [IDCompositionVisual; 3],
    cut: IDCompositionRectangleClip,
    layers: Vec<Layer>,
    shown: bool,
}

/// A soft line through values that lie this many seconds apart, or the one value if they are all the same.
fn track(device: &IDCompositionDevice, values: &[f32], every: f64) -> Result<std::result::Result<IDCompositionAnimation, f32>> {
    let (first, last) = (values[0], values[values.len() - 1]);
    if values.iter().all(|v| (v - first).abs() < 0.0005) {
        return Ok(Err(last));
    }
    let animation = unsafe { device.CreateAnimation()? };
    for (n, [a, b, c, d]) in curves(values, every as f32).into_iter().enumerate() {
        unsafe { animation.AddCubic(n as f64 * every, a, b, c, d)? };
    }
    unsafe { animation.End((values.len() - 1) as f64 * every, last)? };
    Ok(Ok(animation))
}

/// For each stretch between two values the four numbers of its curve; at each value both stretches are equally steep.
fn curves(values: &[f32], every: f32) -> Vec<[f32; 4]> {
    let steep = |n: usize| {
        let (a, b) = (n.saturating_sub(1), (n + 1).min(values.len() - 1));
        (values[b] - values[a]) / ((b - a).max(1) as f32 * every)
    };
    (0..values.len() - 1)
        .map(|n| {
            let (from, far, m, o) = (values[n], values[n + 1] - values[n], steep(n), steep(n + 1));
            [from, m, (3. * far / every - 2. * m - o) / every, (m + o - 2. * far / every) / (every * every)]
        })
        .collect()
}

macro_rules! runs {
    ($device:expr, $on:expr, $moving:ident, $still:ident, $values:expr, $every:expr) => {
        match track($device, &$values, $every)? {
            Ok(a) => $on.$moving(&a)?,
            Err(v) => $on.$still(v)?,
        }
    };
}

impl Canvas {
    /// Whether a stage can be used here at all.
    pub fn stages(&self) -> bool {
        self.carried_here()
    }

    /// Begins a stage: `begin` was called, and what follows are `stage_layer`s. False: it cannot be.
    pub fn stage_new(&self) -> bool {
        self.asides.borrow_mut().clear();
        let surface = self.surface.borrow();
        let Surface::Composed(c) = &*surface else { return false };
        let make = || -> Result<Stage> {
            unsafe {
                let device = &c._keep.0;
                let rooms = [device.CreateVisual()?, device.CreateVisual()?, device.CreateVisual()?];
                let cut = device.CreateRectangleClip()?;
                rooms[1].SetClip(&cut)?;
                rooms[1].SetBorderMode(DCOMPOSITION_BORDER_MODE_SOFT)?;
                Ok(Stage { rooms, cut, layers: Vec::new(), shown: false })
            }
        };
        let Ok(stage) = make() else { return false };
        if let Some(old) = c.stage.replace(Some(stage)) {
            old.gone(c);
        }
        true
    }

    /// Draws a layer, as large as `r`. Answers its place on the window, in whole points of the screen.
    pub fn stage_layer(&self, lies: Lies, r: Rect, draw: impl FnOnce()) -> Option<Rect> {
        let id = self.asides.borrow().len();
        let aside = self.set_aside(r)?;
        draw();
        self.put_aside(id, aside);
        let r = self.asides.borrow().get(&id)?.1;
        self.stage_cut(lies, id, r);
        Some(r)
    }

    /// The same in two steps, for what draws with more than the canvas: draw between the two.
    pub fn stage_open(&self, r: Rect) -> Option<Aside> {
        self.set_aside(r)
    }

    pub fn stage_shut(&self, lies: Lies, aside: Aside) -> Option<Rect> {
        let id = self.asides.borrow().len();
        self.put_aside(id, aside);
        let r = self.asides.borrow().get(&id)?.1;
        self.stage_cut(lies, id, r);
        Some(r)
    }

    /// The same without showing it: pieces of it are shown by `stage_cut`. Answers its number.
    pub fn stage_sheet(&self, r: Rect, draw: impl FnOnce()) -> Option<usize> {
        let id = self.asides.borrow().len();
        let aside = self.set_aside(r)?;
        draw();
        self.put_aside(id, aside);
        Some(id)
    }

    /// A layer that is a piece of a sheet; `r` is its place on the window.
    pub fn stage_cut(&self, lies: Lies, from: usize, r: Rect) {
        if let Surface::Composed(c) = &*self.surface.borrow()
            && let Some(stage) = c.stage.borrow_mut().as_mut()
        {
            stage.layers.push(Layer { lies, r, from, parts: None });
        }
    }

    /// Ends the drawing `begin` began without showing any of it: what was drawn are layers.
    pub fn unseen(&self) -> bool {
        self.arriving.set((1., 0.));
        self.begun.set(None);
        if self.veiled.replace(false) {
            unsafe { self.t().PopLayer() }
        }
        let ok = unsafe { self.t().EndDraw(None, None) }.is_ok();
        if !ok {
            self.drop_all();
        }
        ok
    }

    /// Puts what was drawn onto the surfaces the compositor moves. After `unseen`.
    pub fn stage_ready(&self) -> bool {
        let done = {
            let surface = self.surface.borrow();
            let Surface::Composed(c) = &*surface else { return false };
            let mut stage = c.stage.borrow_mut();
            let Some(stage) = stage.as_mut() else { return false };
            let all = (0..stage.layers.len()).try_for_each(|n| self.lay(c, stage, n));
            _ = self.back_buffer(c);
            all.is_ok()
        };
        self.asides.borrow_mut().clear();
        if !done {
            self.stage_leave();
        }
        done
    }

    /// Draws one layer anew, in place, because what is on it changed while it moves: after `begin` and before drawing.
    pub fn stage_again(&self, n: usize) -> Option<Aside> {
        let r = match &*self.surface.borrow() {
            Surface::Composed(c) => c.stage.borrow().as_ref().and_then(|s| s.layers.get(n)).map(|l| l.r),
            _ => None,
        }?;
        // It lies on whole points already: half a point less keeps `set_aside` from making it larger.
        let half = 0.5 / self.scale();
        self.set_aside(self.flip(rect(r.l + half, r.t + half, r.r - half, r.b - half)))
    }

    /// Ends what `stage_again` began, and `begin` with it.
    pub fn stage_anew(&self, n: usize, aside: Aside) {
        let id = usize::MAX;
        self.put_aside(id, aside);
        if self.unseen()
            && let Surface::Composed(c) = &*self.surface.borrow()
            && let Some(stage) = c.stage.borrow_mut().as_mut()
        {
            stage.layers[n].from = id;
            _ = self.lay(c, stage, n);
            _ = self.back_buffer(c);
            _ = unsafe { c._keep.0.Commit() };
        }
        self.asides.borrow_mut().remove(&id);
    }

    fn lay(&self, c: &Composed, stage: &mut Stage, n: usize) -> Result<()> {
        let (device, scale) = (&c._keep.0, self.scale());
        let layer = &mut stage.layers[n];
        let r = layer.r;
        let (w, h) = (((r.w() * scale).round() as u32).max(1), ((r.h() * scale).round() as u32).max(1));
        unsafe {
            if layer.parts.is_none() {
                let surface = device.CreateSurface(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED)?;
                let (visual, sized, clear) = (device.CreateVisual()?, device.CreateScaleTransform()?, device.CreateEffectGroup()?);
                visual.SetContent(&surface)?;
                visual.SetTransform(&sized)?;
                visual.SetEffect(&clear)?;
                visual.SetBitmapInterpolationMode(DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR)?;
                // The later one lies over the earlier ones.
                stage.rooms[layer.lies as usize].AddVisual(&visual, false, None::<&IDCompositionVisual>)?;
                layer.parts = Some((surface, visual, sized, clear));
            }
            let asides = self.asides.borrow();
            let (Some((picture, whole)), Some((surface, ..))) = (asides.get(&layer.from), layer.parts.as_ref()) else { return Err(windows::core::Error::empty()) };
            let mut off = POINT::default();
            let onto: IDXGISurface = surface.BeginDraw(None, &mut off)?;
            let draw = || -> Result<()> {
                let dpi = self.dpi.get();
                let about = D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                    dpiX: dpi,
                    dpiY: dpi,
                    bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                    ..Default::default()
                };
                let target = c.context.CreateBitmapFromDxgiSurface(&onto, Some(&about))?;
                c.context.SetTarget(&target);
                c.context.SetDpi(dpi, dpi);
                c.context.BeginDraw();
                c.context.SetTransform(&Matrix3x2::identity());
                let (x, y) = (off.x as f32 / scale, off.y as f32 / scale);
                let to = D2D_RECT_F { left: x, top: y, right: x + w as f32 / scale, bottom: y + h as f32 / scale };
                c.context.PushAxisAlignedClip(&to, D2D1_ANTIALIAS_MODE_ALIASED);
                c.context.Clear(None);
                let from = D2D_RECT_F { left: r.l - whole.l, top: r.t - whole.t, right: r.l - whole.l + w as f32 / scale, bottom: r.t - whole.t + h as f32 / scale };
                let plain: &ID2D1RenderTarget = &c.context;
                plain.DrawBitmap(picture, Some(&to), 1., D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, Some(&from));
                c.context.PopAxisAlignedClip();
                c.context.EndDraw(None, None)
            }();
            c.context.SetTarget(None::<&ID2D1Image>);
            surface.EndDraw()?;
            draw
        }
    }

    /// Hands the way over: `film` has a moment for every `every` thousandths of a second, from now on.
    pub fn stage_play(&self, film: &[Moment], every: f32) -> bool {
        let played = {
            let surface = self.surface.borrow();
            let Surface::Composed(c) = &*surface else { return false };
            let mut stage = c.stage.borrow_mut();
            let Some(stage) = stage.as_mut().filter(|_| film.len() > 1) else { return false };
            stage.play(c, film, (every * crate::base::slowness()) as f64 / 1000., self.scale()).is_ok()
        };
        if !played {
            self.stage_leave();
        }
        played
    }

    pub fn staged(&self) -> bool {
        matches!(&*self.surface.borrow(), Surface::Composed(c) if c.stage.borrow().is_some())
    }

    /// The window's own picture shows again, instead of the stage: both change in the same picture of the screen.
    pub fn stage_leave(&self) {
        if let Surface::Composed(c) = &*self.surface.borrow()
            && let Some(stage) = c.stage.take()
        {
            stage.gone(c);
            _ = unsafe { c._keep.0.Commit() };
        }
    }

    /// Just the line around a shape, as `surface` and `through` draw it.
    pub fn rim(&self, r: Rect, radius: f32, look: &Look) {
        let round = self.corner_now(r, radius, look);
        if look.contrast {
            return self.outlined(r, look.text, round, 1.);
        }
        match look.shape {
            Shape::Liquid if look.glass && self.drops.get() => self.lit_rim(r, round, look),
            Shape::Windows | Shape::Mac => {
                self.outlined(r, look.panel_line, round, 1.);
                if look.dark {
                    self.outlined(r.inset(1., 1.), rgb(0xFFFFFF, if look.mac { 0.09 } else { 0.04 }), (round - 1.).max(0.), 1.);
                }
            }
            Shape::Linux => self.outlined(r, look.outline(), 0., look.edge()),
            Shape::Aero => {
                self.outlined(r, look.panel_line, round, 1.);
                self.outlined(r.inset(1., 1.), rgb(0xFFFFFF, if look.dark { 0.3 } else { 0.7 }), (round - 1.).max(0.), 1.);
            }
            Shape::Frosted | Shape::Kashkool => {}
            _ => self.outlined(r, look.panel_line, round, 1.),
        }
    }

    /// The corner a shape of this size is really drawn with.
    pub fn corner_now(&self, r: Rect, radius: f32, look: &Look) -> f32 {
        if look.square { 0. } else if self.drops.get() && look.glass { self.panel_corner(r, radius) } else { look.corner(radius, r.h()) }
    }
}

impl Stage {
    fn play(&mut self, c: &Composed, film: &[Moment], every: f64, scale: f32) -> Result<()> {
        let device = &c._keep.0;
        let of = |f: &dyn Fn(&Moment) -> f32| film.iter().map(f).collect::<Vec<f32>>();
        unsafe {
            runs!(device, self.cut, SetLeft, SetLeft2, of(&|m| m.shape.l * scale), every);
            runs!(device, self.cut, SetTop, SetTop2, of(&|m| m.shape.t * scale), every);
            runs!(device, self.cut, SetRight, SetRight2, of(&|m| m.shape.r * scale), every);
            runs!(device, self.cut, SetBottom, SetBottom2, of(&|m| m.shape.b * scale), every);
            let round = of(&|m| m.round * scale);
            runs!(device, self.cut, SetTopLeftRadiusX, SetTopLeftRadiusX2, round, every);
            runs!(device, self.cut, SetTopLeftRadiusY, SetTopLeftRadiusY2, round, every);
            runs!(device, self.cut, SetTopRightRadiusX, SetTopRightRadiusX2, round, every);
            runs!(device, self.cut, SetTopRightRadiusY, SetTopRightRadiusY2, round, every);
            runs!(device, self.cut, SetBottomLeftRadiusX, SetBottomLeftRadiusX2, round, every);
            runs!(device, self.cut, SetBottomLeftRadiusY, SetBottomLeftRadiusY2, round, every);
            runs!(device, self.cut, SetBottomRightRadiusX, SetBottomRightRadiusX2, round, every);
            runs!(device, self.cut, SetBottomRightRadiusY, SetBottomRightRadiusY2, round, every);
            for (n, layer) in self.layers.iter().enumerate() {
                let Some((_, visual, sized, clear)) = &layer.parts else { continue };
                let r = layer.r;
                runs!(device, visual, SetOffsetX, SetOffsetX2, of(&|m| (r.l + m.at[n].x) * scale), every);
                runs!(device, visual, SetOffsetY, SetOffsetY2, of(&|m| (r.t + m.at[n].y) * scale), every);
                runs!(device, sized, SetScaleX, SetScaleX2, of(&|m| m.at[n].wide.max(0.)), every);
                runs!(device, sized, SetScaleY, SetScaleY2, of(&|m| m.at[n].high.max(0.)), every);
                runs!(device, clear, SetOpacity, SetOpacity2, of(&|m| m.at[n].clear.clamp(0., 1.)), every);
            }
            if !self.shown {
                self.shown = true;
                for room in &self.rooms {
                    c.root.AddVisual(room, false, None::<&IDCompositionVisual>)?;
                }
                c.clear.SetOpacity2(0.)?;
            }
            device.Commit()
        }
    }

    fn gone(self, c: &Composed) {
        unsafe {
            if self.shown {
                for room in &self.rooms {
                    _ = c.root.RemoveVisual(room);
                }
                _ = c.clear.SetOpacity2(1.);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn meets_every_value_and_never_bends() {
        let values: Vec<f32> = (0..40).map(|n| (n as f32 * 0.2).sin() * 50.).collect();
        let every = 0.008;
        let all = super::curves(&values, every);
        let at = |c: &[f32; 4], t: f32| c[0] + t * (c[1] + t * (c[2] + t * c[3]));
        let steep = |c: &[f32; 4], t: f32| c[1] + t * (2. * c[2] + t * 3. * c[3]);
        for (n, c) in all.iter().enumerate() {
            assert!((at(c, every) - values[n + 1]).abs() < 0.01);
            if let Some(next) = all.get(n + 1) {
                assert!((steep(c, every) - next[1]).abs() < 1.);
            }
        }
    }
}
