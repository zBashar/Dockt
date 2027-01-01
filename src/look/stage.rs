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

/// What the shape itself is made of on its way. The edge travels with it: glass is bent and lit along its edge, and that
/// belongs to where the edge is now, not to where it will be.
#[derive(Clone, Copy)]
pub enum Piece {
    /// The ground without its edge.
    Plain,
    /// The ground as it will be, which comes as the shape reaches its place.
    Whole,
    /// The edge of the ground, by corners (right, low, how large) and sides (upright, far, from where, how deep).
    Bend(bool, bool, f32),
    Along(bool, bool, f32, f32),
    /// The line around it, the same way.
    Corner(bool, bool, f32),
    Side(bool, bool, f32, f32),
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
        // What the shadow lies under is on its way now: it comes again with the first picture that is drawn in full.
        crate::shade::lies(self.window, Vec::new(), Default::default(), 0);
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
        if self.shaded.get() && let Some(end) = film.last() {
            let gone = end.shape.w() < 2. || end.shape.h() < 2. || end.shape.b <= 0.;
            self.under(if gone { Vec::new() } else { vec![(self.flip(end.shape), end.round)] }, (film.len() as f32 * every * crate::base::slowness()) as u64);
        }
        played
    }

    /// How far below its place all of the window's picture stands, a value for every `every` thousandths of a second from
    /// now on (one alone: at once). What reaches over the edge of the window is cut there. False: it cannot be here.
    pub fn slide(&self, film: &[f32], every: f32) -> bool {
        let Surface::Composed(c) = &*self.surface.borrow() else { return false };
        let film: Vec<f32> = film.iter().map(|v| v * self.scale()).collect();
        let every = (every * crate::base::slowness()) as f64 / 1000.;
        let run = || -> Result<()> {
            let device = &c._keep.0;
            unsafe {
                if let [one] = film[..] {
                    c.root.SetOffsetY2(one)?;
                } else {
                    runs!(device, c.root, SetOffsetY, SetOffsetY2, film, every);
                }
                device.Commit()
            }
        };
        !film.is_empty() && run().is_ok()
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
                self.outlined(r, look.panel_line, round, look.edge());
                if look.dark {
                    self.outlined(r.inset(1., 1.), rgb(0xFFFFFF, if look.mac { 0.09 } else { 0.04 }), (round - 1.).max(0.), 1.);
                }
            }
            Shape::Linux => self.outlined(r, look.outline(), 0., look.edge()),
            Shape::Aero => {
                self.outlined(r, look.panel_line, round, look.edge());
                self.outlined(r.inset(1., 1.), rgb(0xFFFFFF, if look.dark { 0.3 } else { 0.7 }), (round - 1.).max(0.), 1.);
            }
            Shape::Kashkool => {
                let (body, off) = (self.body(r, look), hard(r));
                let side = if self.rtl.get() { -off } else { off };
                let (l, right) = (body.l + side, body.r + side);
                self.filled_box(if side > 0. { rect(body.r, body.t + off, right, body.b + off) } else { rect(l, body.t + off, body.l, body.b + off) }, look.outline(), 0.);
                self.filled_box(rect(l, body.b, right, body.b + off), look.outline(), 0.);
                self.outlined(body, look.outline(), 0., look.edge());
            }
            Shape::Frosted if look.thick.is_none_or(|t| t <= 0.) => {}
            _ => self.outlined(r, look.panel_line, round, look.edge()),
        }
    }

    /// How deep the edge of a style's ground reaches, and from where on it fades into the rest.
    fn deep(&self, look: &Look) -> Option<(f32, f32)> {
        if look.contrast || look.square {
            None
        } else if self.drops.get() && look.glass {
            Some((crate::lens::RIM * 0.3, crate::lens::RIM + 2.))
        } else {
            (look.shape == Shape::Aero || look.glow > 0.).then_some((9., 14.))
        }
    }

    /// The ground a shape grows into, in layers: `piece` says where each of them stands on the way.
    pub fn stage_ground(&self, end: Rect, round: f32, look: &Look) -> Vec<(Piece, Rect)> {
        let mut on = Vec::new();
        let Some((full, none)) = self.deep(look) else {
            let draw = || if look.shape == Shape::Kashkool { self.surface(end.inset(-12., -12.), 0., look) } else { self.bare(end, round, look) };
            on.extend(self.stage_layer(Lies::Within, end, draw).map(|r| (Piece::Plain, r)));
            return on;
        };
        let glass = self.drops.get() && look.glass;
        let Some(whole) = self.stage_sheet(end, || if glass { self.bare(end, round, look) } else { self.surface(end, round, look) }) else { return on };
        let Some((picture, at)) = self.asides.borrow().get(&whole).cloned() else { return on };
        let plain = || {
            if glass {
                // Its clear middle, drawn out as far as the edge: what lies behind is soft, so nobody sees it.
                let (from, to) = (D2D_RECT_F { left: none + 2., top: none + 2., right: at.w() - none - 2., bottom: at.h() - none - 2. }, at.d2d());
                unsafe { self.t().DrawBitmap(&picture, Some(&to), 1., D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&from)) };
            } else {
                self.surface(rect(end.l - 16., end.t, end.r + 16., end.b + 16.), round, look);
            }
        };
        on.extend(self.stage_layer(Lies::Within, end, plain).map(|r| (Piece::Plain, r)));
        self.stage_cut(Lies::Within, whole, at);
        on.push((Piece::Whole, at));
        let corner = self.corner_now(end, round, look);
        let mask = self.bitmap(&self.edge_mask(end, at, corner, full, none));
        let edge = self.stage_sheet(end, || unsafe {
            let t = self.t();
            let lay = D2D1_BRUSH_PROPERTIES { opacity: 1., transform: Matrix3x2 { m11: 1., m12: 0., m21: 0., m22: 1., m31: at.l, m32: at.t } };
            let (Some(mask), Ok(brush)) = (&mask, t.CreateBitmapBrush(&picture, None, Some(&lay))) else { return };
            let (was, size) = (t.GetAntialiasMode(), mask.GetSize());
            t.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
            t.FillOpacityMask(mask, &brush, D2D1_OPACITY_MASK_CONTENT_GRAPHICS, Some(&at.d2d()), Some(&D2D_RECT_F { left: 0., top: 0., right: size.width, bottom: size.height }));
            t.SetAntialiasMode(was);
        });
        if let Some(edge) = edge {
            let size = corner.max(none).ceil();
            // The sides first: they run on beneath the corners, which hide what is too long of them.
            for (upright, far) in [(false, false), (false, true), (true, false), (true, true)] {
                let r = side(end, upright, far, size, none);
                self.stage_cut(Lies::Within, edge, r);
                on.push((Piece::Along(upright, far, size, none), r));
            }
            for (right, low) in [(false, false), (false, true), (true, false), (true, true)] {
                let r = nook(end, right, low, size);
                self.stage_cut(Lies::Within, edge, r);
                on.push((Piece::Bend(right, low, size), r));
            }
        }
        on
    }

    /// How much of the ground belongs to its edge, point by point: all of it as deep as `full`, nothing from `none` on.
    fn edge_mask(&self, end: Rect, at: Rect, round: f32, full: f32, none: f32) -> Picture {
        let scale = self.scale();
        let (w, h) = ((at.w() * scale).round().max(1.) as usize, (at.h() * scale).round().max(1.) as usize);
        let mut pixels = vec![0u8; w * h * 4];
        let (wide, tall, full, none, round) = (end.w() * scale, end.h() * scale, full * scale, none * scale, round * scale);
        let (left, top, far) = ((end.l - at.l) * scale, (end.t - at.t) * scale, none.max(round) as usize + 2);
        for (y, row) in pixels.chunks_exact_mut(w * 4).enumerate() {
            let middle = y > far && y + far < h;
            for x in 0..w {
                if middle && x > far && x + far < w {
                    continue;
                }
                let (d, ..) = crate::lens::edge(x as f32 + 0.5 - left - wide / 2., y as f32 + 0.5 - top - tall / 2., wide, tall, round);
                let v = ((1. - crate::pour::soft(-d, full, none)) * 255. + 0.5) as u8;
                row[x * 4..x * 4 + 4].fill(v);
            }
        }
        Picture { width: w as _, height: h as _, pixels, ..Default::default() }
    }

    /// The line around it, in eight pieces that lie over everything.
    pub fn stage_rim(&self, end: Rect, round: f32, look: &Look) -> Vec<(Piece, Rect)> {
        let mut on = Vec::new();
        // The frame of Aero is wide, and is an edge as that of glass is.
        if !(self.drops.get() && look.glass) && self.deep(look).is_some() {
            return on;
        }
        let Some(sheet) = self.stage_sheet(end.inset(-BESIDE, -BESIDE), || self.rim(end, round, look)) else { return on };
        let deep = if look.shape == Shape::Kashkool && !look.contrast { 9. } else { 3. };
        let size = self.corner_now(end, round, look).max(deep + 1.);
        for (one, other) in [(false, false), (false, true), (true, false), (true, true)] {
            let r = beside(nook(end, one, other, size), Some(one), Some(other));
            self.stage_cut(Lies::Over, sheet, r);
            on.push((Piece::Corner(one, other, size), r));
            let r = side(end, one, other, size, deep);
            let r = if one { beside(r, Some(other), None) } else { beside(r, None, Some(other)) };
            self.stage_cut(Lies::Over, sheet, r);
            on.push((Piece::Side(one, other, size, deep), r));
        }
        on
    }

    /// Where a piece drawn on `r` for `end` stands while the shape is `shape`, its corners `k` of what they become, and
    /// `p` of the way is behind it.
    pub fn piece(&self, piece: Piece, r: Rect, end: Rect, shape: Rect, k: f32, p: f32) -> Stand {
        let over = rect(end.l.min(shape.l), end.t.min(shape.t), end.r.max(shape.r), end.b.max(shape.b));
        let fits = |size: f32| (size * k).min(shape.h() / 2.).min(shape.w() / 2.).max(0.01);
        match piece {
            // Swinging past its end the ground is drawn out a little with the shape.
            Piece::Plain => Stand::onto(end, over, 1.),
            Piece::Whole => Stand::onto(end, over, crate::pour::soft(p, 0.86, 0.995)),
            Piece::Bend(right, low, size) => Stand::onto(r, nook(shape, right, low, fits(size)), 1.),
            Piece::Along(upright, far, size, deep) => {
                let (c, deep) = (fits(size), fits(deep));
                // Along the shape it stays where it was drawn, so that what shines through it does not slide;
                // but it always reaches the corners, which are smaller at first.
                let to = side(shape, upright, far, c, deep);
                let to = if upright {
                    rect(to.l, (over.t + size).min(shape.t + c), to.r, (over.b - size).max(shape.b - c))
                } else {
                    rect((over.l + size).min(shape.l + c), to.t, (over.r - size).max(shape.r - c), to.b)
                };
                Stand::onto(r, to, 1.)
            }
            Piece::Corner(right, low, size) => Stand::drawn(r, nook(end, right, low, size), nook(shape, right, low, fits(size)), 1.),
            Piece::Side(upright, far, size, deep) => Stand::drawn(r, side(end, upright, far, size, deep), side(shape, upright, far, fits(size), deep), 1.),
        }
    }

    /// The cut of a shape: where its line lies further in than its shadow, as far as the line.
    pub fn cut_of(&self, shape: Rect, look: &Look) -> Rect {
        self.body(shape, look)
    }

    /// The corner a shape of this size is really drawn with.
    pub fn corner_now(&self, r: Rect, radius: f32, look: &Look) -> f32 {
        if look.square { 0. } else if self.drops.get() && look.glass { self.panel_corner(r, radius) } else { look.corner(radius, r.h()) }
    }
}

/// Clear room outside the line, in its own layer: between two rows of points the line is shared out to both, and without
/// this room the outer share would be cut off, so that the line grew faint and strong again as it moved.
const BESIDE: f32 = 2.;

/// This piece with that room at its outer side: to the right (or left) and at the foot (or head), or not that way at all.
fn beside(r: Rect, right: Option<bool>, low: Option<bool>) -> Rect {
    let by = |on: Option<bool>, far: bool| if on == Some(far) { BESIDE } else { 0. };
    rect(r.l - by(right, false), r.t - by(low, false), r.r + by(right, true), r.b + by(low, true))
}

/// A corner of this shape, so large.
fn nook(r: Rect, right: bool, low: bool, c: f32) -> Rect {
    let (l, t) = (if right { r.r - c } else { r.l }, if low { r.b - c } else { r.t });
    rect(l, t, l + c, t + c)
}

/// A side of it, from corner to corner.
fn side(r: Rect, upright: bool, far: bool, c: f32, deep: f32) -> Rect {
    if upright {
        rect(if far { r.r - deep } else { r.l }, r.t + c, if far { r.r } else { r.l + deep }, (r.b - c).max(r.t + c))
    } else {
        rect(r.l + c, if far { r.b - deep } else { r.t }, (r.r - c).max(r.l + c), if far { r.b } else { r.t + deep })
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
