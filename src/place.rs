//! Where the cards of the desktop stand. They hold to each other like magnets: one that is let go near another glides
//! to exactly the chosen gap beside, above or below it, with an edge in line; one let go far from all stays there.
//! Cards that stand under each other are a column. When one of them grows, the rest of the column makes way in the
//! direction that leads away from the nearest edge of the screen, and comes back when it shrinks; the edge nearest to
//! the side of the screen stays one line. What no longer fits below goes into a new column beside it.
//! Nothing here knows of windows: only whole numbers, in points of the screen.

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct R {
    pub l: i32,
    pub t: i32,
    pub r: i32,
    pub b: i32,
}

pub fn at(x: i32, y: i32, w: i32, h: i32) -> R {
    R { l: x, t: y, r: x + w, b: y + h }
}

impl R {
    pub fn w(&self) -> i32 {
        self.r - self.l
    }
    pub fn h(&self) -> i32 {
        self.b - self.t
    }
    /// They lie on each other, or closer together than this.
    pub fn hits(&self, o: &R, by: i32) -> bool {
        self.l < o.r + by && o.l < self.r + by && self.t < o.b + by && o.t < self.b + by
    }
    fn turned(&self, x: bool, y: bool) -> R {
        let (l, r) = if x { (-self.r, -self.l) } else { (self.l, self.r) };
        let (t, b) = if y { (-self.b, -self.t) } else { (self.t, self.b) };
        R { l, t, r, b }
    }
    fn within(&self, area: &R) -> bool {
        self.l >= area.l && self.r <= area.r && self.t >= area.t && self.b <= area.b
    }
    fn held(&self, area: &R) -> R {
        at(self.l.min(area.r - self.w()).max(area.l), self.t.min(area.b - self.h()).max(area.t), self.w(), self.h())
    }
    /// How much two spans share.
    fn beside(&self, o: &R) -> i32 {
        self.b.min(o.b) - self.t.max(o.t)
    }
    fn above(&self, o: &R) -> i32 {
        self.r.min(o.r) - self.l.max(o.l)
    }
}

/// A card: where it stood, how large it is from now on, and the part of its screen it may use.
#[derive(Clone, Copy, Debug)]
pub struct Card {
    pub was: R,
    pub w: i32,
    pub h: i32,
    pub area: R,
}

/// The room between the cards as it was and as it is to be, and how far beyond it one still holds to another.
#[derive(Clone, Copy, Debug)]
pub struct Gap {
    pub was: i32,
    pub now: i32,
    pub reach: i32,
}

/// Cards that stand under each other, from the one nearest to the edge they hold to, and which way that edge lies.
#[derive(Clone, Debug)]
struct Column {
    cards: Vec<usize>,
    turn: (bool, bool),
}

pub struct Laid {
    pub at: Vec<R>,
    /// Every card found room. When not, some lie on others: the change that led to it is better not made.
    pub fits: bool,
}

fn free(r: &R, area: &R, others: &[R], icons: &[R], gap: i32) -> bool {
    r.within(area) && !others.iter().any(|o| r.hits(o, gap)) && !icons.iter().any(|o| r.hits(o, 0))
}

/// The free place nearest to this one.
fn spot(r: R, area: &R, others: &[R], icons: &[R], gap: i32) -> Option<R> {
    let (w, h) = (r.w(), r.h());
    let mut xs = vec![r.l, area.l, area.r - w];
    let mut ys = vec![r.t, area.t, area.b - h];
    for (list, room) in [(others, gap), (icons, 0)] {
        for o in list {
            xs.extend([o.r + room, o.l - room - w, o.l, o.r - w]);
            ys.extend([o.b + room, o.t - room - h, o.t, o.b - h]);
        }
    }
    for v in [&mut xs, &mut ys] {
        v.sort_unstable();
        v.dedup();
    }
    let mut best: Option<(i64, R)> = None;
    for &x in xs.iter().filter(|x| **x >= area.l && **x + w <= area.r) {
        for &y in ys.iter().filter(|y| **y >= area.t && **y + h <= area.b) {
            let far = ((x - r.l) as i64).pow(2) + ((y - r.t) as i64).pow(2);
            let c = at(x, y, w, h);
            if best.is_none_or(|b| far < b.0) && free(&c, area, others, icons, gap) {
                best = Some((far, c));
            }
        }
    }
    best.map(|b| b.1)
}

/// A place in any case: clear of all, else clear of the cards and on the icons, else on others (and then it says so).
fn some_spot(r: R, area: &R, others: &[R], icons: &[R], gap: i32, fits: &mut bool) -> R {
    spot(r, area, others, icons, gap).or_else(|| spot(r, area, others, &[], gap)).unwrap_or_else(|| {
        *fits = false;
        r.held(area)
    })
}

/// Which cards stand under which, by how they stood.
fn stacks(cards: &[Card], skip: Option<usize>, gap: Gap) -> Vec<Vec<usize>> {
    let near = gap.was + gap.reach;
    let mid = |r: &R| r.t + r.b;
    // For each card the one it stands under: the nearest, and of two as near the one whose edge is in line with it.
    let over = |j: usize| -> Option<usize> {
        let b = &cards[j].was;
        (0..cards.len()).filter(|&i| i != j && Some(i) != skip && cards[i].area == cards[j].area).filter_map(|i| {
            let a = &cards[i].was;
            let (far, wide) = (b.t - a.b, a.above(b));
            let line = (a.l - b.l).abs().min((a.r - b.r).abs());
            ((mid(a), i) < (mid(b), j) && far <= near && far > -a.h().min(b.h()) && wide * 5 >= a.w().min(b.w()) * 2).then_some((far.abs() + line, i))
        }).min().map(|b| b.1)
    };
    let over: Vec<Option<usize>> = (0..cards.len()).map(|j| if Some(j) == skip { None } else { over(j) }).collect();
    // One card has only one below it: of several the one most in line.
    let under = |i: usize| (0..cards.len()).filter(|&j| over[j] == Some(i)).min_by_key(|&j| {
        let (a, b) = (&cards[i].was, &cards[j].was);
        (a.l - b.l).abs().min((a.r - b.r).abs()) + (b.t - a.b).abs()
    });
    let mut found = Vec::new();
    for i in (0..cards.len()).filter(|i| Some(*i) != skip) {
        if over[i].is_some_and(|a| under(a) == Some(i)) {
            continue;
        }
        let (mut stack, mut last) = (vec![i], i);
        while let Some(next) = under(last) {
            stack.push(next);
            last = next;
        }
        found.push(stack);
    }
    found
}

/// Everything takes its place again: with new sizes, a new gap, or one card taken out (`skip`, whose place is then of
/// no meaning).
fn flow(cards: &[Card], icons: &[R], gap: Gap, skip: Option<usize>) -> (Laid, Vec<Column>) {
    let stacks = stacks(cards, skip, gap);
    let near = gap.was + gap.reach;
    let touch = |a: &[usize], b: &[usize]| a.iter().any(|&i| b.iter().any(|&j| {
        let (x, y) = (&cards[i].was, &cards[j].was);
        cards[i].area == cards[j].area && x.beside(y) * 5 >= x.h().min(y.h()) && (y.l - x.r).max(x.l - y.r) <= near
    }));
    let mut out: Vec<R> = cards.iter().map(|c| at(c.was.l, c.was.t, c.w, c.h)).collect();
    let mut done: Vec<usize> = Vec::new();
    let mut columns: Vec<Column> = Vec::new();
    let mut fits = true;
    let mut left: Vec<usize> = (0..stacks.len()).collect();
    while let Some(&first) = left.first() {
        // All that hold together, directly or through others.
        let mut group = vec![first];
        let mut n = 0;
        while n < group.len() {
            for &s in &left {
                if !group.contains(&s) && touch(&stacks[group[n]], &stacks[s]) {
                    group.push(s);
                }
            }
            n += 1;
        }
        left.retain(|s| !group.contains(s));
        let area = cards[stacks[first][0]].area;
        let all = group.iter().flat_map(|&s| &stacks[s]).map(|&i| cards[i].was).reduce(|a, b| R { l: a.l.min(b.l), t: a.t.min(b.t), r: a.r.max(b.r), b: a.b.max(b.b) }).unwrap_or_default();
        // The edges of the screen it holds to: those it is nearest to. Worked out as if they were the left and the top.
        let turn = (area.r - all.r < all.l - area.l, area.b - all.b < all.t - area.t);
        let area = area.turned(turn.0, turn.1);
        let icons: Vec<R> = icons.iter().map(|i| i.turned(turn.0, turn.1)).collect();
        let was = |i: usize| cards[i].was.turned(turn.0, turn.1);
        let mut here: Vec<(usize, R)> = done.iter().map(|&i| (i, out[i].turned(turn.0, turn.1))).collect();
        let mut rows: Vec<Vec<usize>> = group.iter().map(|&s| {
            let mut s = stacks[s].clone();
            if turn.1 {
                s.reverse();
            }
            s
        }).collect();
        rows.sort_by_key(|s| s.iter().map(|&i| (was(i).l, was(i).t)).min());
        let mut placed: Vec<Vec<usize>> = Vec::new();
        while !rows.is_empty() {
            // The next one is one that stands beside what has its place already.
            let next = rows.iter().position(|s| placed.iter().any(|p| touch(p, s))).unwrap_or(0);
            let stack = rows.remove(next);
            let tall: i32 = stack.iter().map(|&i| cards[i].h + gap.now).sum::<i32>() - gap.now;
            let top = was(stack[0]);
            let mut lines: Vec<i32> = stack.iter().map(|&i| was(i).l).collect();
            lines.sort_unstable();
            let new = |i: usize, here: &[(usize, R)]| here.iter().find(|h| h.0 == i).map_or(R::default(), |h| h.1);
            let beside = placed.iter().find(|p| touch(p, &stack)).cloned();
            let (mut x, mut y) = (lines[(lines.len() - 1) / 2], top.t);
            if let Some(p) = &beside {
                // As high as the card it stood beside, in the same way: tops in line, bottoms in line, or as far below.
                if let Some(&by) = p.iter().filter(|&&i| was(i).beside(&top) > 0).min_by_key(|&&i| (was(i).t - top.t).abs().min((was(i).b - top.b).abs())) {
                    let (a, b) = (was(by), new(by, &here));
                    y = if (a.t - top.t).abs() > (a.b - top.b).abs() && stack.len() == 1 { b.b - cards[stack[0]].h } else if (a.t - top.t).abs() <= gap.reach / 2 { b.t } else { b.t + top.t - a.t };
                }
            } else {
                y = y.min(area.b - tall);
            }
            y = y.max(area.t);
            if let Some(p) = &beside {
                let span = at(0, y, 1, tall);
                let next_to: Vec<R> = p.iter().map(|&i| new(i, &here)).filter(|r| r.beside(&span) > 0).collect();
                let middle = |s: &[usize]| s.iter().map(|&i| was(i).l + was(i).r).sum::<i32>() / s.len() as i32;
                if middle(&stack) >= middle(p) {
                    x = next_to.iter().map(|r| r.r).max().unwrap_or(x - gap.now) + gap.now;
                } else {
                    let wide = stack.iter().map(|&i| cards[i].w).max().unwrap_or(0);
                    x = next_to.iter().map(|r| r.l).min().unwrap_or(x + wide + gap.now) - gap.now - wide;
                }
            }
            x = x.max(area.l);
            // Beside the icons, not on them.
            for _ in 0..icons.len().min(40) {
                let Some(edge) = icons.iter().filter(|c| stack.iter().scan(y, |t, &i| { let r = at(x, *t, cards[i].w, cards[i].h); *t = r.b + gap.now; Some(r) }).any(|r| r.hits(c, 0))).map(|c| c.r).max() else { break };
                if edge + gap.now + stack.iter().map(|&i| cards[i].w).max().unwrap_or(0) > area.r {
                    break;
                }
                x = edge + gap.now;
            }
            let start = y;
            let mut wide = x;
            for &i in &stack {
                let (w, h) = (cards[i].w, cards[i].h);
                let others: Vec<R> = here.iter().map(|h| h.1).collect();
                // Below what is there already.
                let down = |x: i32, mut y: i32| {
                    while let Some(o) = others.iter().filter(|o| at(x, y, w, h).hits(o, gap.now)).map(|o| o.b).max() {
                        y = o + gap.now;
                    }
                    at(x, y, w, h)
                };
                let mut r = down(x, y);
                if r.b > area.b {
                    // The column is full: the next one begins beside it, as high as this one.
                    x = wide + gap.now;
                    r = down(x, start);
                }
                if !free(&r, &area, &others, &icons, gap.now) {
                    r = some_spot(r, &area, &others, &icons, gap.now, &mut fits);
                    (x, y) = (r.l, r.b + gap.now);
                } else {
                    y = r.b + gap.now;
                }
                wide = wide.max(r.r);
                here.push((i, r));
                out[i] = r.turned(turn.0, turn.1);
                done.push(i);
            }
            placed.push(stack.clone());
            columns.push(Column { cards: stack, turn });
        }
    }
    (Laid { at: out, fits }, columns)
}

/// The cards with new sizes or a new gap: neighbours stay neighbours.
pub fn again(cards: &[Card], icons: &[R], gap: Gap) -> Laid {
    flow(cards, icons, gap, None).0
}

/// One card is held at this place, or let go there: where it would come to stand, and where the others stand then.
pub fn held(cards: &[Card], icons: &[R], gap: Gap, card: usize, over: R) -> Laid {
    let (mut laid, columns) = flow(cards, icons, gap, Some(card));
    let area = cards[card].area;
    let over = over.held(&area);
    let near = |r: &R| r.hits(&over, gap.now + gap.reach);
    // Every way to stand by a card that is near: after it in its column, before the first one, or beside it.
    struct Way {
        far: i32,
        r: R,
        /// The column it joins, how it is turned, and the cards that have to make way, in their order.
        after: Vec<usize>,
        turn: (bool, bool),
    }
    let mut ways: Vec<Way> = Vec::new();
    let others: Vec<R> = (0..cards.len()).filter(|i| *i != card).map(|i| laid.at[i]).collect();
    let far = |r: &R| (r.l - over.l).abs() + (r.t - over.t).abs();
    let (w, h) = (over.w(), over.h());
    for c in columns.iter().filter(|c| cards[c.cards[0]].area == area) {
        let turned = |i: usize| laid.at[i].turned(c.turn.0, c.turn.1);
        let back = |r: R| r.turned(c.turn.0, c.turn.1);
        for (n, &i) in c.cards.iter().enumerate() {
            if !near(&laid.at[i]) {
                continue;
            }
            let a = turned(i);
            let r = back(at(a.l, a.b + gap.now, w, h));
            ways.push(Way { far: far(&r), r, after: c.cards[n + 1..].to_vec(), turn: c.turn });
            if n == 0 {
                let r = back(at(a.l, a.t - gap.now - h, w, h));
                if free(&r, &area, &others, icons, gap.now) {
                    ways.push(Way { far: far(&r), r, after: Vec::new(), turn: c.turn });
                } else {
                    let r = back(at(a.l, a.t, w, h));
                    ways.push(Way { far: far(&r), r, after: c.cards.clone(), turn: c.turn });
                }
            }
            let a = laid.at[i];
            for x in [a.r + gap.now, a.l - gap.now - w] {
                for y in [a.t, a.b - h] {
                    let r = at(x, y, w, h);
                    if free(&r, &area, &others, icons, gap.now) {
                        ways.push(Way { far: far(&r), r, after: Vec::new(), turn: c.turn });
                    }
                }
            }
        }
    }
    ways.sort_by_key(|w| w.far);
    for way in &ways {
        // Those after it make way, and whatever they come upon does too. A way that ends off the screen is none.
        let area = area.turned(way.turn.0, way.turn.1);
        let icons: Vec<R> = icons.iter().map(|i| i.turned(way.turn.0, way.turn.1)).collect();
        let first = way.r.turned(way.turn.0, way.turn.1);
        if !first.within(&area) || icons.iter().any(|i| i.hits(&first, 0)) {
            continue;
        }
        let mut set: Vec<(usize, R)> = vec![(card, first)];
        let mut rest: Vec<usize> = (0..cards.len()).filter(|i| *i != card && !way.after.contains(i)).collect();
        rest.sort_by_key(|&i| laid.at[i].turned(way.turn.0, way.turn.1).t);
        let mut fits = laid.fits;
        let mut y = first.b + gap.now;
        // First what stands free of it, then its column, then what is in the way of these.
        let (stay, moved): (Vec<usize>, Vec<usize>) = rest.into_iter().partition(|&i| !laid.at[i].hits(&way.r, gap.now));
        for i in stay {
            set.push((i, laid.at[i].turned(way.turn.0, way.turn.1)));
        }
        let mut good = true;
        for (n, i) in way.after.iter().chain(&moved).copied().enumerate() {
            let mine = cards[i].area.turned(way.turn.0, way.turn.1);
            let was = laid.at[i].turned(way.turn.0, way.turn.1);
            let there: Vec<R> = set.iter().map(|s| s.1).collect();
            let mut r = at(was.l, if n < way.after.len() { y } else { was.t }, was.w(), was.h());
            while let Some(o) = there.iter().filter(|o| r.hits(o, gap.now)).map(|o| o.b).max() {
                r = at(r.l, o + gap.now, r.w(), r.h());
            }
            if !free(&r, &mine, &there, &icons, gap.now) {
                // Off the end of the column: beside it, from the height the one that came has.
                let wide = set.iter().map(|s| s.1).filter(|s| s.above(&was) > 0).map(|s| s.r).max().unwrap_or(was.r);
                let mut ok = true;
                r = some_spot(at(wide + gap.now, first.t.min(mine.b - r.h()), r.w(), r.h()), &mine, &there, &icons, gap.now, &mut ok);
                good &= ok;
            }
            y = r.b + gap.now;
            set.push((i, r));
        }
        if !good {
            continue;
        }
        fits &= good;
        for (i, r) in set {
            laid.at[i] = r.turned(way.turn.0, way.turn.1);
        }
        return Laid { at: laid.at, fits };
    }
    // Far from all it stays where it is; only the edge of the screen draws it a little.
    let mut r = over;
    if r.l - area.l < gap.reach { r = at(area.l, r.t, w, h) } else if area.r - r.r < gap.reach { r = at(area.r - w, r.t, w, h) }
    if r.t - area.t < gap.reach { r = at(r.l, area.t, w, h) } else if area.b - r.b < gap.reach { r = at(r.l, area.b - h, w, h) }
    let mut fits = laid.fits;
    laid.at[card] = some_spot(r, &area, &others, icons, gap.now, &mut fits);
    Laid { at: laid.at, fits }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: R = R { l: 12, t: 12, r: 1908, b: 1068 };
    const G: Gap = Gap { was: 16, now: 16, reach: 40 };

    fn cards(at: &[R]) -> Vec<Card> {
        at.iter().map(|r| Card { was: *r, w: r.w(), h: r.h(), area: SCREEN }).collect()
    }
    fn apart(at: &[R], gap: i32) {
        for i in 0..at.len() {
            for j in 0..i {
                assert!(!at[i].hits(&at[j], gap), "{i} {:?} and {j} {:?} of {at:?}", at[i], at[j]);
            }
        }
    }

    /// The column of a reported picture: the music player was made large in a column at the right, whose gaps were uneven.
    fn picture() -> Vec<R> {
        vec![at(1600, 22, 215, 108), at(1600, 147, 215, 224), at(1600, 388, 215, 107), at(1600, 515, 215, 108), at(1600, 639, 215, 107), at(1600, 763, 215, 224)]
    }

    #[test]
    fn a_card_made_large_pushes_the_rest_and_keeps_the_line() {
        let first = again(&cards(&picture()), &[], G).at;
        for n in 1..6 {
            assert_eq!(first[n].t - first[n - 1].b, 16, "one gap for all");
        }
        let mut large = cards(&first);
        (large[3].w, large[3].h) = (336, 168);
        let laid = again(&large, &[], G);
        assert!(laid.fits && laid.at.iter().all(|r| r.r == 1815) && laid.at[5].t - laid.at[4].b == 16, "{:?}", laid.at);
        // On a lower screen six of them no longer fit: the last begins a new column beside the others.
        large.iter_mut().for_each(|c| c.area.b = 1000);
        let laid = again(&large, &[], G);
        assert!(laid.fits);
        apart(&laid.at, 16);
        for r in &laid.at[..5] {
            assert_eq!(r.r, 1815, "the right edges stay in line");
        }
        assert_eq!(laid.at[4].t - laid.at[3].b, 16);
        assert_eq!(laid.at[5].t, laid.at[0].t);
        assert!(laid.at[5].r <= laid.at[3].l - 16);
        // Without the last one, small again: all as it was.
        let five = &first[..5];
        let mut large = cards(five);
        (large[3].w, large[3].h) = (336, 168);
        let grown = again(&large, &[], G).at;
        let mut small = cards(&grown);
        (small[3].w, small[3].h) = (215, 108);
        assert_eq!(again(&small, &[], G).at, five);
    }

    #[test]
    fn at_the_left_the_left_edges_stay_and_at_the_bottom_the_bottoms() {
        let mut left = cards(&[at(12, 12, 200, 100), at(12, 128, 200, 100), at(12, 244, 200, 100)]);
        (left[1].w, left[1].h) = (300, 160);
        let laid = again(&left, &[], G).at;
        assert!(laid.iter().all(|r| r.l == 12));
        assert_eq!((laid[1].t, laid[2].t), (128, 304));
        let mut row = cards(&[at(12, 968, 200, 100), at(228, 968, 200, 100), at(444, 968, 200, 100)]);
        (row[1].w, row[1].h) = (300, 160);
        let laid = again(&row, &[], G).at;
        assert!(laid.iter().all(|r| r.b == 1068), "{laid:?}");
        assert_eq!((laid[1].l, laid[2].l), (228, 544));
        // The same row at the top holds its tops.
        let mut row = cards(&[at(12, 12, 200, 100), at(228, 12, 200, 100), at(444, 12, 200, 100)]);
        (row[1].w, row[1].h) = (300, 160);
        let laid = again(&row, &[], G).at;
        assert!(laid.iter().all(|r| r.t == 12));
        assert_eq!((laid[1].l, laid[2].l), (228, 544));
    }

    #[test]
    fn a_new_gap_holds_between_all() {
        let from = [at(1696, 12, 212, 100), at(1696, 128, 212, 220), at(1468, 12, 212, 100), at(1468, 128, 212, 100), at(300, 500, 200, 100)];
        let laid = again(&cards(&from), &[], Gap { now: 30, ..G }).at;
        assert_eq!(laid, vec![at(1696, 12, 212, 100), at(1696, 142, 212, 220), at(1454, 12, 212, 100), at(1454, 142, 212, 100), at(300, 500, 200, 100)]);
        assert_eq!(again(&cards(&laid), &[], Gap { was: 30, now: 16, reach: 40 }).at, from);
    }

    #[test]
    fn let_go_near_another_it_takes_the_gap_and_far_from_all_it_stays() {
        let from = [at(1000, 300, 200, 100), at(1000, 416, 200, 100), at(100, 800, 200, 100)];
        let all = cards(&from);
        assert_eq!(held(&all, &[], G, 2, at(1012, 540, 200, 100)).at[2], at(1000, 532, 200, 100), "below");
        assert_eq!(held(&all, &[], G, 2, at(1225, 310, 200, 100)).at[2], at(1216, 300, 200, 100), "beside");
        assert_eq!(held(&all, &[], G, 2, at(990, 170, 200, 100)).at[2], at(1000, 184, 200, 100), "above");
        assert_eq!(held(&all, &[], G, 2, at(500, 700, 200, 100)).at, vec![from[0], from[1], at(500, 700, 200, 100)], "free");
        // Between the two: the lower one makes way.
        assert_eq!(held(&all, &[], G, 2, at(1010, 400, 200, 100)).at, vec![from[0], at(1000, 532, 200, 100), at(1000, 416, 200, 100)]);
        // Taken out of the column, the rest closes up.
        assert_eq!(held(&all, &[], G, 0, at(500, 700, 200, 100)).at[1].t, 416);
    }

    #[test]
    fn never_on_another_whatever_is_done() {
        let mut seed = 7u64;
        let mut roll = |n: i32| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 33) % n as u64) as i32
        };
        let sizes = [(215, 108), (215, 225), (269, 134), (269, 282), (336, 168), (336, 352)];
        let icons: Vec<R> = (0..9).map(|n| at(0, n * 100, 76, 100)).collect();
        let mut full = 0;
        for _ in 0..300 {
            let mut now: Vec<R> = Vec::new();
            let mut gap = 16;
            for _ in 0..40 {
                let mut c = cards(&now);
                let mut to = gap;
                let laid = match roll(5) {
                    0 | 1 if now.len() < 11 => {
                        let (w, h) = sizes[roll(6) as usize];
                        c.push(Card { was: at(0, 0, w, h), w, h, area: SCREEN });
                        held(&c, &icons, Gap { was: gap, now: gap, reach: 40 }, now.len(), at(roll(1700), roll(900), w, h))
                    }
                    2 if !now.is_empty() => {
                        let i = roll(now.len() as i32) as usize;
                        held(&c, &icons, Gap { was: gap, now: gap, reach: 40 }, i, at(roll(1700), roll(900), now[i].w(), now[i].h()))
                    }
                    3 if !now.is_empty() => {
                        let i = roll(now.len() as i32) as usize;
                        (c[i].w, c[i].h) = sizes[roll(6) as usize];
                        again(&c, &icons, Gap { was: gap, now: gap, reach: 40 })
                    }
                    _ => {
                        to = roll(40);
                        again(&c, &icons, Gap { was: gap, now: to, reach: 40 })
                    }
                };
                if !laid.fits {
                    full += 1;
                    continue;
                }
                apart(&laid.at, to);
                assert!(laid.at.iter().all(|r| r.within(&SCREEN)), "{:?}", laid.at);
                (now, gap) = (laid.at, to);
                // Once it stands, asking again changes nothing.
                let calm = again(&cards(&now), &icons, Gap { was: gap, now: gap, reach: 40 });
                if calm.fits {
                    apart(&calm.at, gap);
                }
            }
        }
        assert!(full < 600, "{full} of 12000 found no room");
    }
}
