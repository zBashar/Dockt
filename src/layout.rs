//! The layouts of the window tiling: where each of so many windows lies on a screen, which lines part them, what
//! happens when a line is pulled, and layouts drawn by hand. Nothing here knows about Windows, so all of it is tested
//! anywhere.
use std::collections::HashMap;

/// The layouts that come with Dockt, by what people read.
pub const LAYOUTS: [&str; 9] = ["Main left", "Main centre", "Rows", "3 columns", "4 columns", "Wide middle", "Grid", "Main right", "Golden spiral"];
/// The one that is there at first: the first window has the golden share of the room, the next one the golden share of
/// what is left, and so on, round and round.
pub const GOLDEN: usize = 8;
/// In which order they are offered.
pub const ORDER: [usize; 9] = [GOLDEN, 0, 1, 2, 3, 4, 5, 6, 7];
/// The larger part of the golden ratio.
const LARGE: f32 = 0.618_034;
/// A layout drawn by hand has its own number and this.
pub const OWN: usize = 1000;
/// The smallest part of a room that a pulled line leaves.
const LEAST: f32 = 0.08;

/// A place for one window, or a line that parts two of these. `at` is how much of the room the first one has.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Leaf(usize),
    Split { down: bool, id: u32, at: f32, kids: Box<(Node, Node)> },
}

/// Lines moved by hand: the screen, the layout, the line, and where it is.
pub type Moved = HashMap<(u32, usize, u32), f32>;
/// Left, top, right and bottom.
pub type Four = [f32; 4];

/// A layout drawn by hand.
#[derive(Clone, Debug, PartialEq)]
pub struct Own {
    pub id: usize,
    pub name: String,
    pub tree: Node,
}

pub fn split(down: bool, id: u32, at: f32, a: Node, b: Node) -> Node {
    Node::Split { down, id, at, kids: Box::new((a, b)) }
}

/// Several in a row or a column, all of the same size.
fn share(all: &[usize], down: bool, id: u32) -> Node {
    match all {
        [one] => Node::Leaf(*one),
        _ => split(down, id * 100 + all.len() as u32, 1. / all.len() as f32, Node::Leaf(all[0]), share(&all[1..], down, id)),
    }
}

/// Groups beside each other, each as wide as its part says, the windows of a group under each other.
fn columns(groups: Vec<(Vec<usize>, f32)>, id: u32) -> Node {
    let all: f32 = groups.iter().map(|g| g.1).sum();
    let mut left = groups;
    let first = left.remove(0);
    let one = share(&first.0, true, id * 10 + left.len() as u32 + 1);
    if left.is_empty() { one } else { split(false, id * 1000 + left.len() as u32, first.1 / all, one, columns(left, id)) }
}

/// `n` windows in `most` columns at most: the first ones get one each, the rest go under them from the right.
fn even(n: usize, most: usize, id: u32) -> Node {
    let count = most.min(n);
    let mut groups: Vec<(Vec<usize>, f32)> = (0..count).map(|i| (vec![i], 1.)).collect();
    for i in count..n {
        groups[count - 1 - (i - count) % count].0.push(i);
    }
    columns(groups, id)
}

/// The places of `n` windows; the first is the big one.
pub fn build(layout: usize, n: usize, own: &[Own]) -> Node {
    if n < 2 {
        return Node::Leaf(0);
    }
    if layout >= OWN {
        return match own.iter().find(|o| o.id == layout - OWN) {
            Some(o) => fit(&o.tree, n),
            None => build(GOLDEN, n, own),
        };
    }
    if layout == GOLDEN {
        // Without a screen to look at: one that is a little wide.
        return golden(&(0..n).collect::<Vec<_>>(), 0, [1.6, 1.]);
    }
    let sides = |from: usize| -> (Vec<usize>, Vec<usize>) { ((from..n).step_by(2).collect(), (from + 1..n).step_by(2).collect()) };
    match layout {
        1 | 5 => {
            // One big in the middle, the others in a column at each side.
            let (left, right) = sides(1);
            let wide = layout == 5;
            if right.is_empty() {
                return split(false, 1, if wide { 0.35 } else { 0.3 }, share(&left, true, 3), Node::Leaf(0));
            }
            let (l, m) = if wide { (0.2, 0.75) } else { (0.235, 0.695) };
            split(false, 1, l, share(&left, true, 3), split(false, 2, m, Node::Leaf(0), share(&right, true, 4)))
        }
        2 => {
            let all: Vec<usize> = (0..n).collect();
            let (top, foot) = all.split_at(n / 2);
            split(true, 1, 0.55, share(top, false, 2), share(foot, false, 3))
        }
        3 => even(n, 3, 5),
        4 => even(n, 4, 6),
        6 => {
            // As square as it goes; what is missing in the last row is shared by its windows.
            let wide = (n as f32).sqrt().ceil() as usize;
            let all: Vec<usize> = (0..n).collect();
            let rows: Vec<Vec<usize>> = all.chunks(wide).map(|c| c.to_vec()).collect();
            fn under(rows: &[Vec<usize>]) -> Node {
                let one = share(&rows[0], false, 70 + rows.len() as u32);
                if rows.len() == 1 { one } else { split(true, 700 + rows.len() as u32, 1. / rows.len() as f32, one, under(&rows[1..])) }
            }
            under(&rows)
        }
        _ => {
            // One big at one side, at the other one above and two under it; the fifth halves the big one's place.
            let (mut big, mut top, mut foot) = (vec![0], Vec::new(), Vec::new());
            for i in 1..n {
                match i {
                    1 => top.push(i),
                    2 | 3 => foot.push(i),
                    _ => match i % 3 {
                        1 => big.push(i),
                        2 => foot.push(i),
                        _ => top.push(i),
                    },
                }
            }
            let rest = if foot.is_empty() { share(&top, false, 3) } else { split(true, 2, 0.55, share(&top, false, 3), share(&foot, false, 4)) };
            let big = share(&big, true, 5);
            if layout == 7 { split(false, 1, 0.5, rest, big) } else { split(false, 1, 0.5, big, rest) }
        }
    }
}

/// These windows in a golden spiral in a room of this size: each splits the longer side. `turned` says at which splits
/// (a bit for each) it is the other side instead.
fn golden(all: &[usize], turned: u32, size: [f32; 2]) -> Node {
    fn go(all: &[usize], turned: u32, size: [f32; 2], deep: u32, sides: [bool; 2]) -> Node {
        if all.len() < 2 {
            return Node::Leaf(all.first().copied().unwrap_or(0));
        }
        let down = (size[1] > size[0]) != (turned >> deep.min(31) & 1 == 1);
        let i = down as usize;
        let (mut left, mut next) = (size, sides);
        left[i] *= 1. - LARGE;
        next[i] = !next[i];
        let rest = go(&all[1..], turned, left, deep + 1, next);
        let one = Node::Leaf(all[0]);
        // Left, above, right, below, and round again.
        let id = 9500 + deep * 2 + i as u32;
        if sides[i] { split(down, id, 1. - LARGE, rest, one) } else { split(down, id, LARGE, one, rest) }
    }
    go(all, turned, size, 0, [false; 2])
}

/// Groups beside each other (`across`: under each other), each of the same size, the windows of a group the other way.
fn shelves(groups: &[Vec<usize>], across: bool, id: u32) -> Node {
    let one = share(&groups[0], !across, id * 10 + groups.len() as u32);
    if groups.len() == 1 { one } else { split(across, id * 1000 + groups.len() as u32, 1. / groups.len() as f32, one, shelves(&groups[1..], across, id)) }
}

/// The layout for windows of which some cannot be small: `least` says how small each can be at best. None of them may
/// lie over another, so if the layout itself has no room for them as they are, those that need more take the larger
/// places; else they lie in a spiral that turns another way, or in columns or rows; and only if the screen is too small
/// for all of them do some share one place, one wholly behind the other. Gives the places, and who shares whose.
pub fn arrange(layout: usize, n: usize, own: &[Own], area: Four, half: f32, least: &[[f32; 2]]) -> (Node, Vec<(usize, usize)>) {
    let size = [area[2] - area[0], area[3] - area[1]];
    let first = if layout == GOLDEN && n > 1 { golden(&(0..n).collect::<Vec<_>>(), 0, size) } else { build(layout, n, own) };
    let least: Vec<[f32; 2]> = (0..n).map(|i| least.get(i).copied().unwrap_or_default()).collect();
    if n < 2 || goes(&first, &least, half, size) {
        return (first, Vec::new());
    }
    // Those that share a place count as one that is as large as the larger of them.
    let mut groups: Vec<Vec<usize>> = (0..n).map(|i| vec![i]).collect();
    loop {
        let needs: Vec<[f32; 2]> = groups.iter().map(|g| [0, 1].map(|i| g.iter().map(|w| least[*w][i]).fold(0., f32::max))).collect();
        let whole = groups.len() == n;
        if let Some(tree) = other(whole.then_some(&first), &needs, half, size) {
            let mut tree = tree;
            fn name(node: &mut Node, groups: &[Vec<usize>]) {
                match node {
                    Node::Leaf(i) => *i = groups[*i][0],
                    Node::Split { kids, .. } => {
                        name(&mut kids.0, groups);
                        name(&mut kids.1, groups);
                    }
                }
            }
            name(&mut tree, &groups);
            return (tree, groups.iter().flat_map(|g| g[1..].iter().map(|w| (*w, g[0]))).collect());
        }
        // The two later ones that are most alike in size; the first keeps its own as long as there are others.
        let from = (groups.len() > 2) as usize;
        let apart = |a: usize, b: usize| [0, 1].iter().map(|&i| (needs[a][i] - needs[b][i]).abs()).sum::<f32>() + 200. * (groups[a].len() + groups[b].len()) as f32;
        let pairs = (from..groups.len()).flat_map(|a| (a + 1..groups.len()).map(move |b| (a, b)));
        let Some((a, b)) = pairs.min_by(|x, y| apart(x.0, x.1).total_cmp(&apart(y.0, y.1))) else { return (Node::Leaf(0), (1..n).map(|w| (w, 0)).collect()) };
        let more = groups.remove(b);
        groups[a].extend(more);
    }
}

/// The layout with places that can be worked in: none is smaller than `least`. When the next window would only get a
/// stamp, the largest of the later places is halved for it instead, then the big one too; and when that is not enough,
/// all lie in columns or rows. None: there are too many windows for places of that size.
pub fn roomy(layout: usize, n: usize, own: &[Own], area: Four, half: f32, least: &[[f32; 2]], wish: [f32; 2]) -> Option<Node> {
    let size = [area[2] - area[0], area[3] - area[1]];
    let whole = [0., 0., size[0], size[1]];
    let begin = |k: usize| if layout == GOLDEN && k > 1 { golden(&(0..k).collect::<Vec<_>>(), 0, size) } else { build(layout, k, own) };
    let good = |tree: &Node| {
        let mut out = Vec::new();
        lay(tree, whole, half, &|_, at| at, least, &mut out);
        goes(tree, least, half, size) && out.iter().all(|(_, r)| (0..2).all(|i| r[i + 2] - r[i] >= wish[i] - 1.))
    };
    'fewer: for k in (1..=n).rev() {
        let mut tree = begin(k);
        if !good(&tree) {
            continue;
        }
        for next in k..n {
            let mut all = Vec::new();
            places(&tree, whole, 0., &|_, at, _| at, &mut all);
            let room = |r: &Four| (r[2] - r[0]) * (r[3] - r[1]);
            all.sort_by(|a, b| (a.0 == 0).cmp(&(b.0 == 0)).then(room(&b.1).total_cmp(&room(&a.1))));
            let more = all.iter().find_map(|(leaf, r)| {
                let (w, h) = (r[2] - r[0], r[3] - r[1]);
                [w <= h, w > h].into_iter().find_map(|down| {
                    let mut more = tree.clone();
                    cut(&mut more, *leaf, down, next);
                    good(&more).then_some(more)
                })
            });
            let Some(more) = more else { continue 'fewer };
            tree = more;
        }
        return Some(tree);
    }
    let all: Vec<[f32; 2]> = (0..n).map(|i| [0, 1].map(|s| least.get(i).map_or(0., |l| l[s]).max(wish[s]))).collect();
    other(None, &all, half, size).filter(good)
}

/// Which window stands in which place: for each place of the plan the number of the window that lies mostly in it. None:
/// they do not lie in this layout.
pub fn stands(plan: &[(usize, Four)], is: &[Four]) -> Option<Vec<usize>> {
    let room = |r: &Four| (r[2] - r[0]).max(0.) * (r[3] - r[1]).max(0.);
    let both = |a: &Four, b: &Four| {
        let own = [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])];
        let own = if own[2] > own[0] && own[3] > own[1] { room(&own) } else { 0. };
        own / (room(a) + room(b) - own).max(1.)
    };
    if plan.len() != is.len() {
        return None;
    }
    let mut pairs: Vec<(f32, usize, usize)> = plan.iter().flat_map(|(n, r)| is.iter().enumerate().map(move |(w, i)| (both(r, i), *n, w))).collect();
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut out = vec![usize::MAX; is.len()];
    let mut had = vec![false; is.len()];
    for (much, n, w) in pairs {
        if much > 0.4 && out[n] == usize::MAX && !had[w] {
            (out[n], had[w]) = (w, true);
        }
    }
    // One that was opened or changed meanwhile takes what is left; with more of them it is another picture altogether.
    let left: Vec<usize> = (0..is.len()).filter(|w| !had[*w]).collect();
    if left.len() * 3 > is.len() {
        return None;
    }
    let mut left = left.into_iter();
    out.iter_mut().filter(|o| **o == usize::MAX).for_each(|o| *o = left.next().unwrap_or(0));
    Some(out)
}

/// Whether there is room for all as small as they can be.
fn goes(node: &Node, least: &[[f32; 2]], half: f32, size: [f32; 2]) -> bool {
    let n = needs(node, least, half);
    n[0] <= size[0] + 0.5 && n[1] <= size[1] + 0.5
}

fn other(first: Option<&Node>, least: &[[f32; 2]], half: f32, size: [f32; 2]) -> Option<Node> {
    let n = least.len();
    if n == 1 {
        return Some(Node::Leaf(0));
    }
    let room = |i: &usize| (least[*i][0] + 2. * half) * (least[*i][1] + 2. * half);
    if (0..n).map(|i| room(&i)).sum::<f32>() > size[0] * size[1] + 1. {
        return None;
    }
    let mut large: Vec<usize> = (0..n).collect();
    large.sort_by(|a, b| room(b).total_cmp(&room(a)));
    // The same places, the large ones for those that need them.
    if let Some(first) = first {
        let mut all = Vec::new();
        places(first, [0., 0., size[0], size[1]], 0., &|_, at, _| at, &mut all);
        all.sort_by(|a, b| ((b.1[2] - b.1[0]) * (b.1[3] - b.1[1])).total_cmp(&((a.1[2] - a.1[0]) * (a.1[3] - a.1[1]))));
        let mut to = vec![0; n];
        all.iter().zip(&large).for_each(|(leaf, w)| to[leaf.0] = *w);
        fn turn(node: &mut Node, to: &[usize]) {
            match node {
                Node::Leaf(i) => *i = to[*i],
                Node::Split { kids, .. } => {
                    turn(&mut kids.0, to);
                    turn(&mut kids.1, to);
                }
            }
        }
        let mut tree = first.clone();
        turn(&mut tree, &to);
        if goes(&tree, least, half, size) {
            return Some(tree);
        }
    }
    // A spiral that turns elsewhere, as late and as seldom as it can.
    let usual: Vec<usize> = (0..n).collect();
    let mut turns: Vec<u32> = (0..1u32 << (n - 1).min(11)).collect();
    turns.sort_by_key(|t| (t.count_ones(), std::cmp::Reverse(t.trailing_zeros())));
    for order in [&usual, &large] {
        if let Some(tree) = turns.iter().map(|t| golden(order, *t, size)).find(|t| goes(t, least, half, size)) {
            return Some(tree);
        }
    }
    // Columns or rows, about as many as make them square.
    let best = (n as f32 * size[0] / size[1].max(1.)).sqrt();
    let mut counts: Vec<usize> = (1..=n).collect();
    counts.sort_by(|a, b| (*a as f32 - best).abs().total_cmp(&(*b as f32 - best).abs()));
    for count in counts {
        for across in [false, true] {
            let (wide, tall) = (across as usize, !across as usize);
            let long = |w: usize| least[w][tall] + 2. * half;
            // Each into the group with the most room left; or those of the same width together, one group after the other.
            let mut by_long = usual.clone();
            by_long.sort_by(|a, b| long(*b).total_cmp(&long(*a)));
            let mut even: Vec<(f32, Vec<usize>)> = vec![(0., Vec::new()); count];
            for w in by_long {
                if let Some(g) = even.iter_mut().min_by(|a, b| a.0.total_cmp(&b.0)) {
                    g.0 += long(w);
                    g.1.push(w);
                }
            }
            let mut by_wide = usual.clone();
            by_wide.sort_by(|a, b| least[*b][wide].total_cmp(&least[*a][wide]));
            let mut full: Vec<(f32, Vec<usize>)> = vec![(0., Vec::new()); count];
            for w in by_wide {
                let at = full.iter().position(|g| g.0 + long(w) <= size[tall] + 0.5).unwrap_or(count - 1);
                full[at].0 += long(w);
                full[at].1.push(w);
            }
            for groups in [even, full] {
                let mut groups: Vec<Vec<usize>> = groups.into_iter().map(|g| g.1).filter(|g| !g.is_empty()).collect();
                groups.iter_mut().for_each(|g| g.sort());
                groups.sort();
                let tree = shelves(&groups, across, 90 + across as u32);
                if goes(&tree, least, half, size) {
                    return Some(tree);
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------- drawn by hand

pub fn leaves(node: &Node) -> usize {
    match node {
        Node::Leaf(_) => 1,
        Node::Split { kids, .. } => leaves(&kids.0) + leaves(&kids.1),
    }
}

/// A drawn layout for another number of windows: places too many go, the later ones first, and for more windows the
/// largest place that is left is halved again and again.
fn fit(tree: &Node, n: usize) -> Node {
    fn less(node: &Node, n: usize) -> Option<Node> {
        match node {
            Node::Leaf(i) => (*i < n).then(|| node.clone()),
            Node::Split { down, id, at, kids } => match (less(&kids.0, n), less(&kids.1, n)) {
                (Some(a), Some(b)) => Some(split(*down, *id, *at, a, b)),
                (a, b) => a.or(b),
            },
        }
    }
    let mut tree = less(tree, n).unwrap_or(Node::Leaf(0));
    for next in leaves(&tree)..n {
        let mut all = Vec::new();
        places(&tree, [0., 0., 1.6, 1.], 0., &|_, at, _| at, &mut all);
        let size = |r: &Four| (r[2] - r[0]) * (r[3] - r[1]);
        // The first place stays the big one as long as it can.
        let Some((leaf, r)) = all.iter().skip((all.len() > 1) as usize).max_by(|a, b| size(&a.1).total_cmp(&size(&b.1))).copied() else { break };
        let down = r[2] - r[0] <= (r[3] - r[1]) * 1.2;
        cut(&mut tree, leaf, down, next);
    }
    tree
}

/// Parts one place in two; the new one gets the number `next`.
pub fn cut(node: &mut Node, leaf: usize, down: bool, next: usize) -> bool {
    match node {
        Node::Leaf(i) if *i == leaf => {
            *node = split(down, 9000 + next as u32, 0.5, Node::Leaf(leaf), Node::Leaf(next));
            true
        }
        Node::Leaf(_) => false,
        Node::Split { kids, .. } => cut(&mut kids.0, leaf, down, next) || cut(&mut kids.1, leaf, down, next),
    }
}

/// Takes a line away: its two sides become one place. The numbers close up.
pub fn join(node: &mut Node, line: u32) -> bool {
    fn least(n: &Node) -> usize {
        match n {
            Node::Leaf(i) => *i,
            Node::Split { kids, .. } => least(&kids.0).min(least(&kids.1)),
        }
    }
    fn go(node: &mut Node, line: u32) -> bool {
        let Node::Split { id, kids, .. } = node else { return false };
        if *id == line {
            *node = Node::Leaf(least(node));
            return true;
        }
        go(&mut kids.0, line) || go(&mut kids.1, line)
    }
    let done = go(node, line);
    if done {
        tidy(node);
    }
    done
}

/// Numbers without holes, in the order they had, and every line a number of its own.
fn tidy(node: &mut Node) {
    fn all(n: &Node, out: &mut Vec<usize>) {
        match n {
            Node::Leaf(i) => out.push(*i),
            Node::Split { kids, .. } => {
                all(&kids.0, out);
                all(&kids.1, out);
            }
        }
    }
    let mut order = Vec::new();
    all(node, &mut order);
    order.sort();
    fn set(n: &mut Node, order: &[usize], next: &mut u32) {
        match n {
            Node::Leaf(i) => *i = order.iter().position(|o| o == i).unwrap_or(0),
            Node::Split { id, kids, .. } => {
                *id = 8000 + *next;
                *next += 1;
                set(&mut kids.0, order, next);
                set(&mut kids.1, order, next);
            }
        }
    }
    set(node, &order, &mut 0);
}

/// Moves a drawn line.
pub fn shift(node: &mut Node, line: u32, to: f32) {
    if let Node::Split { id, at, kids, .. } = node {
        if *id == line {
            *at = to.clamp(LEAST, 1. - LEAST);
        } else {
            shift(&mut kids.0, line, to);
            shift(&mut kids.1, line, to);
        }
    }
}

/// As it stands in the file: `|50(1 -30(2 3))`.
pub fn write(node: &Node) -> String {
    match node {
        Node::Leaf(i) => i.to_string(),
        Node::Split { down, at, kids, .. } => format!("{}{:.1}({} {})", if *down { '-' } else { '|' }, at * 100., write(&kids.0), write(&kids.1)),
    }
}

/// Reads what `write` wrote. None: it is not a layout.
pub fn read(text: &str) -> Option<Node> {
    fn number(s: &[u8], at: &mut usize) -> Option<f32> {
        let from = *at;
        while *at < s.len() && (s[*at].is_ascii_digit() || s[*at] == b'.') {
            *at += 1;
        }
        std::str::from_utf8(&s[from..*at]).ok()?.parse().ok()
    }
    fn go(s: &[u8], at: &mut usize, deep: usize) -> Option<Node> {
        if deep > 12 {
            return None;
        }
        let c = *s.get(*at)?;
        if c != b'|' && c != b'-' {
            return Some(Node::Leaf(number(s, at)? as usize));
        }
        *at += 1;
        let part = number(s, at)?;
        let take = |want: u8, at: &mut usize| (s.get(*at) == Some(&want)).then(|| *at += 1);
        take(b'(', at)?;
        let a = go(s, at, deep + 1)?;
        take(b' ', at)?;
        let b = go(s, at, deep + 1)?;
        take(b')', at)?;
        Some(split(c == b'-', 0, (part / 100.).clamp(LEAST, 1. - LEAST), a, b))
    }
    let (s, mut at) = (text.trim().as_bytes(), 0);
    let mut tree = go(s, &mut at, 0).filter(|_| at == s.len())?;
    tidy(&mut tree);
    Some(tree)
}

// ---------------------------------------------------------------- places and lines

fn parts(node: &Node, r: Four, line: &dyn Fn(u32, f32, &Node) -> f32) -> Option<(Four, Four)> {
    let Node::Split { down, id, at, .. } = node else { return None };
    let at = line(*id, *at, node);
    let i = *down as usize;
    let line = r[i] + (r[i + 2] - r[i]) * at;
    let (mut a, mut b) = (r, r);
    (a[i + 2], b[i]) = (line, line);
    Some((a, b))
}

/// Where each window lies, with half the gap taken off all around. `line` says where a line really is.
pub fn places(node: &Node, r: Four, half: f32, line: &dyn Fn(u32, f32, &Node) -> f32, out: &mut Vec<(usize, Four)>) {
    match (node, parts(node, r, line)) {
        (Node::Split { kids, .. }, Some((a, b))) => {
            places(&kids.0, a, half, line, out);
            places(&kids.1, b, half, line, out);
        }
        (Node::Leaf(i), _) => out.push((*i, [r[0] + half, r[1] + half, r[2] - half, r[3] - half])),
        _ => {}
    }
}

/// The lines themselves, for a layout being drawn: which, whether it lies across, and the room it parts.
pub fn lines(node: &Node, r: Four, out: &mut Vec<(u32, bool, f32, Four)>) {
    if let (Node::Split { down, id, at, kids }, Some((a, b))) = (node, parts(node, r, &|_, at, _| at)) {
        out.push((*id, *down, r[*down as usize] + (r[*down as usize + 2] - r[*down as usize]) * at, r));
        lines(&kids.0, a, out);
        lines(&kids.1, b, out);
    }
}

fn holds(node: &Node, leaf: usize) -> bool {
    match node {
        Node::Leaf(i) => *i == leaf,
        Node::Split { kids, .. } => holds(&kids.0, leaf) || holds(&kids.1, leaf),
    }
}

/// The line that a window's edge lies on (0 left, 1 top, 2 right, 3 bottom): which, and the room it parts.
pub fn line_at(node: &Node, r: Four, leaf: usize, edge: usize, line: &dyn Fn(u32, f32, &Node) -> f32) -> Option<(u32, Four)> {
    let Node::Split { down, id, kids, .. } = node else { return None };
    let (a, b) = parts(node, r, line)?;
    let first = holds(&kids.0, leaf);
    if !first && !holds(&kids.1, leaf) {
        return None;
    }
    let deeper = if first { line_at(&kids.0, a, leaf, edge, line) } else { line_at(&kids.1, b, leaf, edge, line) };
    deeper.or((*down as usize == edge % 2 && first == (edge >= 2)).then_some((*id, r)))
}

/// The least room a part of the layout needs, with the gaps in it, from the least size of each window.
pub fn needs(node: &Node, least: &[[f32; 2]], half: f32) -> [f32; 2] {
    match node {
        Node::Leaf(i) => least.get(*i).map_or([0.; 2], |l| [l[0] + 2. * half, l[1] + 2. * half]),
        Node::Split { down, kids, .. } => {
            let (a, b) = (needs(&kids.0, least, half), needs(&kids.1, least, half));
            let i = *down as usize;
            let mut out = [a[0].max(b[0]), a[1].max(b[1])];
            out[i] = a[i] + b[i];
            out
        }
    }
}

/// The places of the windows when each has a least size: a line steps aside for a window that cannot get smaller. Is
/// there not enough room for all of them, the room is shared by what they need, and none lies outside the screen.
pub fn lay(node: &Node, r: Four, half: f32, moved: &dyn Fn(u32, f32) -> f32, least: &[[f32; 2]], out: &mut Vec<(usize, Four)>) {
    match node {
        Node::Leaf(i) => {
            let mut p = [r[0] + half, r[1] + half, r[2] - half, r[3] - half];
            if let Some(l) = least.get(*i) {
                (p[2], p[3]) = (p[2].max(p[0] + l[0]), p[3].max(p[1] + l[1]));
            }
            out.push((*i, p));
        }
        Node::Split { down, id, at, kids } => {
            let i = *down as usize;
            let line = |id: u32, at: f32, _: &Node| {
                let size = (r[i + 2] - r[i]).max(1.);
                let (a, b) = (needs(&kids.0, least, half)[i] / size, needs(&kids.1, least, half)[i] / size);
                let at = moved(id, at);
                if a + b >= 1. { a / (a + b).max(0.001) } else { at.max(a).min(1. - b) }
            };
            _ = at;
            if let Some((a, b)) = parts(node, r, &|n, at, k| line(if n == *id { *id } else { n }, at, k)) {
                lay(&kids.0, a, half, moved, least, out);
                lay(&kids.1, b, half, moved, least, out);
            }
        }
    }
}

/// With how many windows a layout is shown in small, so that it is known at once.
pub fn shown(layout: usize, own: &[Own]) -> usize {
    match layout {
        3 => 3,
        0 | 4 | 7 => 4,
        l if l >= OWN => own.iter().find(|o| OWN + o.id == l).map_or(4, |o| leaves(&o.tree)),
        _ => 5,
    }
}

/// The nearest window in a direction (0 left, 1 up, 2 right, 3 down), from the middle of one.
pub fn beside(all: &[(usize, Four)], from: Four, way: usize) -> Option<usize> {
    let middle = |r: &Four| [(r[0] + r[2]) / 2., (r[1] + r[3]) / 2.];
    let m = middle(&from);
    let i = way % 2;
    let sign = if way < 2 { -1. } else { 1. };
    all.iter()
        .filter_map(|(n, r)| {
            let o = middle(r);
            let far = (o[i] - m[i]) * sign;
            // What lies beside it counts for more than what is only a little further that way.
            let apart = (r[1 - i].max(from[1 - i]) - r[3 - i].min(from[3 - i])).max(0.);
            // One that only stands a little to that side while it lies above or below is not the one that is meant.
            let past = if way < 2 { r[2 + i] <= from[i] + 8. } else { r[i] >= from[2 + i] - 8. };
            (far > 4. && past).then_some((*n, far + apart * 3. + (o[1 - i] - m[1 - i]).abs() * 0.3))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|b| b.0)
}

/// How far a window has come on its way, both from 0 to 1. Taken from the video Bashar chose, picture by picture:
/// it gets going softly, is fastest before the middle and has a long soft end, without going too far.
pub fn way(part: f32) -> f32 {
    let part = part.clamp(0., 1.);
    let curve = |s: f32, a: f32, b: f32| 3. * (1. - s) * (1. - s) * s * a + 3. * (1. - s) * s * s * b + s * s * s;
    let (mut low, mut high) = (0f32, 1f32);
    for _ in 0..16 {
        let s = (low + high) / 2.;
        if curve(s, 0.4, 0.4) < part { low = s } else { high = s }
    }
    if part >= 1. { 1. } else { curve((low + high) / 2., 0., 0.95) }
}

/// The same way for something that was still moving when it was sent elsewhere: it goes on with its speed (per
/// thousandth of a second) and bends into the new way, so that nothing jerks when it turns round.
pub fn bent(from: f32, to: f32, speed: f32, part: f32, time: f32) -> f32 {
    let p = part.clamp(0., 1.);
    from + (to - from) * way(p) + speed * time * p * (1. - p).powi(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(r: &Four) -> f32 {
        (r[2] - r[0]) * (r[3] - r[1])
    }

    fn own() -> Vec<Own> {
        vec![Own { id: 1, name: "Mine".into(), tree: read("|25(1 |66.7(0 -50(2 3)))").unwrap() }]
    }

    #[test]
    fn places_fill_the_room_and_never_overlap() {
        for layout in (0..LAYOUTS.len()).chain([OWN + 1, OWN + 7]) {
            for n in 1..14 {
                let mut out = Vec::new();
                lay(&build(layout, n, &own()), [0., 0., 5120., 1300.], 5., &|_, at| at, &[], &mut out);
                assert_eq!(out.len(), n, "{layout}");
                let mut seen: Vec<usize> = out.iter().map(|o| o.0).collect();
                seen.sort();
                assert_eq!(seen, (0..n).collect::<Vec<_>>(), "{layout}");
                let room: f32 = out.iter().map(|(_, r)| (r[2] - r[0] + 10.) * (r[3] - r[1] + 10.)).sum();
                assert!((room - 5120. * 1300.).abs() < 200., "{layout} {n}: {room}");
                for (i, (_, a)) in out.iter().enumerate() {
                    for (_, b) in &out[i + 1..] {
                        assert!(a[2] <= b[0] + 0.1 || b[2] <= a[0] + 0.1 || a[3] <= b[1] + 0.1 || b[3] <= a[1] + 0.1);
                    }
                }
            }
        }
    }

    #[test]
    fn every_line_of_a_layout_has_a_number_of_its_own() {
        for layout in (0..LAYOUTS.len()).chain([OWN + 1]) {
            for n in 2..14 {
                let mut all = Vec::new();
                lines(&build(layout, n, &own()), [0., 0., 1., 1.], &mut all);
                let count = all.len();
                let mut ids: Vec<u32> = all.iter().map(|l| l.0).collect();
                ids.sort();
                ids.dedup();
                assert_eq!(ids.len(), count, "{layout} {n}");
            }
        }
    }

    #[test]
    fn a_window_that_cannot_get_smaller_keeps_its_size_and_nothing_overlaps() {
        for layout in 0..LAYOUTS.len() {
            for n in 2..5 {
                let mut least = vec![[200., 150.]; n];
                least[1] = [700., 400.];
                let mut out = Vec::new();
                lay(&build(layout, n, &[]), [0., 0., 2560., 1340.], 5., &|_, at| at, &least, &mut out);
                for (i, r) in &out {
                    assert!(r[2] - r[0] >= least[*i][0] - 0.5 && r[3] - r[1] >= least[*i][1] - 0.5, "{layout} {n} {i} {r:?}");
                    assert!(r[0] >= 0. && r[1] >= 0. && r[2] <= 2560.5 && r[3] <= 1340.5, "{layout} {n} {i} {r:?}");
                }
                for (i, (_, a)) in out.iter().enumerate() {
                    for (_, b) in &out[i + 1..] {
                        assert!(a[2] <= b[0] + 0.5 || b[2] <= a[0] + 0.5 || a[3] <= b[1] + 0.5 || b[3] <= a[1] + 0.5);
                    }
                }
            }
        }
    }

    #[test]
    fn many_windows_never_lie_over_each_other() {
        // Small ones of ours, a browser, one that will not shrink, and one that is large.
        let kinds = [[220., 140.], [486., 88.], [604., 380.], [500., 400.], [940., 600.]];
        for size in [[1920., 1000.], [2560., 1340.], [5120., 1340.]] {
            for layout in (0..LAYOUTS.len()).chain([OWN + 1]) {
                for n in 2..16 {
                    for mix in 0..5 {
                        let least: Vec<[f32; 2]> = (0..n).map(|i| if mix == 0 { kinds[0] } else { kinds[(i * mix + i / 3) % 5] }).collect();
                        let (tree, behind) = arrange(layout, n, &own(), [0., 0., size[0], size[1]], 8., &least);
                        let mut out = Vec::new();
                        let max: Vec<[f32; 2]> = (0..n).map(|i| behind.iter().filter(|b| b.1 == i).fold(least[i], |m, b| [m[0].max(least[b.0][0]), m[1].max(least[b.0][1])])).collect();
                        lay(&tree, [0., 0., size[0], size[1]], 8., &|_, at| at, &max, &mut out);
                        assert_eq!(out.len() + behind.len(), n);
                        if mix == 0 {
                            assert!(behind.is_empty(), "{size:?} {layout} {n}");
                        }
                        for (i, (w, a)) in out.iter().enumerate() {
                            assert!(a[2] - a[0] >= max[*w][0] - 1. && a[3] - a[1] >= max[*w][1] - 1. && a[0] >= 0. && a[1] >= 0. && a[2] <= size[0] + 1. && a[3] <= size[1] + 1., "{size:?} {layout} {n} {mix} {a:?}");
                            for (_, b) in &out[i + 1..] {
                                assert!(a[2] <= b[0] + 0.5 || b[2] <= a[0] + 0.5 || a[3] <= b[1] + 0.5 || b[3] <= a[1] + 0.5, "{size:?} {layout} {n} {mix}: {a:?} {b:?}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_spiral_has_golden_shares() {
        let mut out = Vec::new();
        lay(&arrange(GOLDEN, 5, &[], [0., 0., 2560., 1440.], 0., &[]).0, [0., 0., 2560., 1440.], 0., &|_, at| at, &[], &mut out);
        out.sort_by_key(|o| o.0);
        for pair in out.windows(2).take(3) {
            let by = area(&pair[0].1) / area(&pair[1].1);
            assert!((by - 1.618 * 1.618).abs() < 1.1 && by > 1.5, "{by}");
        }
        assert!((out[0].1[2] - 1582.).abs() < 1.);
    }

    #[test]
    fn no_place_is_as_small_as_a_stamp() {
        for (size, most) in [([1920., 1032.], 9), ([2560., 1392.], 16), ([1080., 1872.], 8), ([1366., 720.], 4)] {
            let mut before: Vec<(usize, Four)> = Vec::new();
            for n in 1..=most {
                let least = vec![[480., 320.]; n];
                let tree = roomy(GOLDEN, n, &[], [0., 0., size[0], size[1]], 4., &[], least[0]).unwrap_or_else(|| panic!("{size:?} {n}"));
                let mut out = Vec::new();
                lay(&tree, [0., 0., size[0], size[1]], 4., &|_, at| at, &[], &mut out);
                out.sort_by_key(|o| o.0);
                assert_eq!(out.len(), n);
                for (i, r) in &out {
                    assert!(r[2] - r[0] >= 479. && r[3] - r[1] >= 319., "{size:?} {n}: {i} {r:?}");
                }
                // One more window moves only one of the others, as long as the spiral goes on.
                if n > 1 && n <= 5 && size[0] == 1920. {
                    let moved = before.iter().zip(&out).filter(|(a, b)| a.1 != b.1).count();
                    assert!(moved <= 1, "{n}: {before:?} {out:?}");
                }
                before = out;
            }
        }
        // As it always was where there is room enough.
        assert_eq!(roomy(GOLDEN, 3, &[], [0., 0., 2560., 1392.], 4., &[], [480., 320.]), Some(arrange(GOLDEN, 3, &[], [0., 0., 2560., 1392.], 4., &[]).0));
        assert!(roomy(GOLDEN, 30, &[], [0., 0., 1920., 1032.], 4., &[], [480., 320.]).is_none());
    }

    #[test]
    fn windows_are_found_where_they_stand() {
        let mut plan = Vec::new();
        lay(&build(GOLDEN, 5, &[]), [0., 0., 1920., 1080.], 4., &|_, at| at, &[], &mut plan);
        plan.sort_by_key(|p| p.0);
        let order = [3, 0, 4, 1, 2];
        let mut is = vec![[0.; 4]; 5];
        order.iter().enumerate().for_each(|(n, w)| is[*w] = plan[n].1.map(|v| v + 3.));
        assert_eq!(stands(&plan, &is), Some(order.to_vec()));
        // One of them was moved away meanwhile; and all of them lie anywhere.
        is[3] = [100., 700., 500., 1000.];
        assert_eq!(stands(&plan, &is), Some(order.to_vec()));
        assert_eq!(stands(&plan, &[[600., 300., 1300., 800.]; 5]), None);
    }

    #[test]
    fn a_drawn_layout_is_written_and_read_again() {
        let tree = read("|25(1 |66.7(0 -50(2 3)))").unwrap();
        assert_eq!(read(&write(&tree)), Some(tree.clone()));
        for bad in ["", "|50(1", "x", "|50(1 2) 3", "((", "|(0 1)"] {
            assert_eq!(read(bad), None, "{bad}");
        }
        let mut tree = tree;
        assert!(cut(&mut tree, 0, true, 4));
        assert_eq!(leaves(&tree), 5);
        let mut all = Vec::new();
        lines(&tree, [0., 0., 1., 1.], &mut all);
        assert!(join(&mut tree, all.last().unwrap().0));
        assert_eq!(leaves(&tree), 4);
        // The first place stays the largest when there are more windows than places.
        let mut out = Vec::new();
        lay(&build(OWN + 1, 4, &own()), [0., 0., 5120., 1300.], 5., &|_, at| at, &[], &mut out);
        let big = out.iter().max_by(|a, b| area(&a.1).total_cmp(&area(&b.1))).unwrap().0;
        assert_eq!(big, 0);
    }

    #[test]
    fn the_window_beside_it() {
        let mut all = Vec::new();
        lay(&build(0, 4, &[]), [0., 0., 2000., 1000.], 5., &|_, at| at, &[], &mut all);
        let at = |i: usize| all.iter().find(|a| a.0 == i).unwrap().1;
        assert!(beside(&all, at(0), 2).is_some_and(|i| i != 0));
        assert_eq!(beside(&all, at(1), 0), Some(0));
        assert_eq!(beside(&all, at(1), 3).is_some_and(|i| i == 2 || i == 3), true);
        assert_eq!(beside(&all, at(2), 2), Some(3));
        assert_eq!(beside(&all, at(0), 0), None);
    }

    #[test]
    fn the_way_is_soft_and_does_not_go_too_far() {
        assert_eq!((way(0.) * 100.).round(), 0.);
        assert_eq!(way(1.), 1.);
        for i in 0..100 {
            let (a, b) = (way(i as f32 / 100.), way((i + 1) as f32 / 100.));
            assert!(b >= a && b <= 1.);
        }
        // Sent back halfway it goes on for a moment before it turns, and arrives exactly.
        assert_eq!(bent(500., 0., 2., 0., 650.), 500.);
        assert!(bent(500., 0., 2., 0.02, 650.) > 500.);
        assert_eq!(bent(500., 0., 2., 1., 650.), 0.);
    }
}
