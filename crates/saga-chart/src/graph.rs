//! The layered layout of a graph of people and families (Sugiyama's method), for the graph reports Gramps draws with Graphviz.
//!
//! The steps are the classic ones:
//! 1. Ranks: each node is one rank below its deepest predecessor (the longest path from the oldest generation); a node with no predecessor is then pulled down to just above its nearest successor, so that a spouse whose parents are not in the graph stands on their partner's rank.
//! 2. Links over several ranks pass through dummy nodes, one per rank crossed.
//! 3. Order within each rank: barycentre sweeps down and up, then transposition of neighbours while it removes crossings; the ordering with the fewest crossings is kept. Nodes of a group (a couple) stay side by side and move as one.
//! 4. Coordinates across the ranks: rank after rank, down then up, the positions nearest (least squares) to the medians of each node's neighbours in the rank before that keep the nodes apart, found exactly by isotonic regression; dummy nodes weigh more, so long links run straight.
//! 5. Links are drawn in the theme's branch shape from the bottom of a node, through its dummy nodes, to the top of the next.
//!
//! Links go from the older generation to the younger (a parent to a family, a family to a child); the caller orients them so.

use std::collections::HashMap;

use crate::scene::{Item, Path, Point, Rect, Scene};
use crate::style::{Accent, BoxShape, Direction, LineKind, TextRole, Theme, to_world};
use crate::text;
use crate::tree::Spacing;

/// What a node is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NodeKind {
    /// A person, with the accent of their gender.
    Person(Accent),
    /// A family: a small pill, or a dot when it has no text.
    Family,
}

/// A node.
#[derive(Debug, Clone, PartialEq)]
pub struct GraphNode {
    /// A stable id (a Gramps id), for the scene's groups.
    pub id: String,
    pub kind: NodeKind,
    pub lines: Vec<(TextRole, String)>,
    /// A fill in place of the theme's (Gramps' colours by gender or by surname).
    pub fill: Option<crate::scene::Color>,
    /// A photograph, above the text or beside it.
    pub image: Option<(crate::scene::Image, ImagePlace)>,
}

/// Where a node's photograph goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImagePlace {
    Above,
    Beside,
}

/// The height of a photograph in a node, in millimetres.
const PHOTO_HEIGHT: f32 = 16.0;

/// A photograph's size in a node: [`PHOTO_HEIGHT`] tall, as wide as its proportions give (square when they are unknown).
fn photo_size(image: &crate::scene::Image) -> (f32, f32) {
    match image.pixel_size() {
        Some((w, h)) if w > 0 && h > 0 => (PHOTO_HEIGHT * w as f32 / h as f32, PHOTO_HEIGHT),
        _ => (PHOTO_HEIGHT, PHOTO_HEIGHT),
    }
}

/// The parts of a person node: its box, the rectangle of its text and that of its photograph.
fn person_parts(node: &GraphNode, theme: &Theme, rect: Rect) -> (Rect, Option<Rect>) {
    let Some((image, place)) = &node.image else {
        return (rect, None);
    };
    let (w, h) = photo_size(image);
    let (px, py) = theme.padding;
    match place {
        ImagePlace::Above => {
            let photo = Rect::new(rect.center().x - w / 2.0, rect.y + py, w, h);
            let text = Rect::new(
                rect.x,
                photo.bottom(),
                rect.width,
                rect.bottom() - photo.bottom(),
            );
            (text, Some(photo))
        }
        ImagePlace::Beside => {
            let left = rect.x + theme.accent_edge + px;
            let photo = Rect::new(left, rect.center().y - h / 2.0, w, h);
            let text = Rect::new(
                photo.right(),
                rect.y,
                rect.right() - photo.right(),
                rect.height,
            );
            (text, Some(photo))
        }
    }
}

/// A link from an older node to a younger one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GraphEdge {
    pub from: usize,
    pub to: usize,
    pub kind: LineKind,
}

/// A graph.
#[derive(Debug, Clone, PartialEq)]
pub struct GraphChart {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
    /// Nodes kept side by side on their rank (a couple), in their order.
    pub groups: Vec<Vec<usize>>,
    /// The direction from the older generations to the younger.
    pub direction: Direction,
    pub title: Option<String>,
    /// A note, its lines, at the top left or (`true`) the bottom left (Graphviz's `noteloc`).
    pub note: Option<(Vec<String>, bool)>,
}

/// Where everything goes: a rectangle per node, and per link the points it passes through (its ends on the nodes' edges, its dummy nodes between).
#[derive(Debug, Clone, PartialEq)]
pub struct GraphLayout {
    pub rects: Vec<Rect>,
    pub routes: Vec<Vec<Point>>,
    /// Per link, per segment of its route, where an elbow turns: a coordinate along the growth, in the gap the segment crosses.
    pub bars: Vec<Vec<f32>>,
}

/// The size of a family node without text.
const DOT: f32 = 3.0;

fn family_theme(theme: &Theme) -> Theme {
    let mut t = theme.clone();
    t.box_shape = BoxShape::Pill;
    t.accent_edge = 0.0;
    t.min_box_width = 0.0;
    t.padding = (theme.padding.0, theme.padding.1 * 0.6);
    t
}

/// The size of a node's box.
fn node_size(node: &GraphNode, theme: &Theme) -> (f32, f32) {
    let lines: Vec<(TextRole, &str)> = node.lines.iter().map(|(r, l)| (*r, l.as_str())).collect();
    match node.kind {
        NodeKind::Person(_) => {
            let (w, h) = theme.box_size(&lines);
            match &node.image {
                None => (w, h),
                Some((image, ImagePlace::Above)) => {
                    let (iw, ih) = photo_size(image);
                    (w.max(iw + 2.0 * theme.padding.0), h + ih + theme.padding.1)
                }
                Some((image, ImagePlace::Beside)) => {
                    let (iw, ih) = photo_size(image);
                    (w + iw + theme.padding.0, h.max(ih + 2.0 * theme.padding.1))
                }
            }
        }
        NodeKind::Family if lines.is_empty() => (DOT, DOT),
        NodeKind::Family => family_theme(theme).box_size(&lines),
    }
}

/// The rank of each node.
pub fn ranks(chart: &GraphChart) -> Vec<usize> {
    let n = chart.nodes.len();
    let mut succ = vec![Vec::new(); n];
    let mut pred = vec![Vec::new(); n];
    for e in &chart.edges {
        if e.from != e.to && e.from < n && e.to < n && !succ[e.from].contains(&e.to) {
            succ[e.from].push(e.to);
            pred[e.to].push(e.from);
        }
    }
    // Break cycles: a depth-first search from each node in order drops the links back to a node on its path.
    let mut state = vec![0u8; n];
    for root in 0..n {
        if state[root] != 0 {
            continue;
        }
        let mut stack = vec![(root, 0usize)];
        state[root] = 1;
        while let Some(&mut (v, ref mut i)) = stack.last_mut() {
            if *i < succ[v].len() {
                let w = succ[v][*i];
                *i += 1;
                match state[w] {
                    0 => {
                        state[w] = 1;
                        stack.push((w, 0));
                    }
                    1 => {
                        succ[v].retain(|x| *x != w);
                        pred[w].retain(|x| *x != v);
                        if let Some(top) = stack.last_mut() {
                            top.1 -= 1;
                        }
                    }
                    _ => {}
                }
            } else {
                state[v] = 2;
                stack.pop();
            }
        }
    }
    // Longest path, in topological order.
    let mut indeg: Vec<usize> = pred.iter().map(Vec::len).collect();
    let mut queue: Vec<usize> = (0..n).filter(|v| indeg[*v] == 0).collect();
    let mut topo = Vec::with_capacity(n);
    let mut head = 0;
    while head < queue.len() {
        let v = queue[head];
        head += 1;
        topo.push(v);
        for &w in &succ[v] {
            indeg[w] -= 1;
            if indeg[w] == 0 {
                queue.push(w);
            }
        }
    }
    let mut rank = vec![0i64; n];
    for &v in &topo {
        for &w in &succ[v] {
            rank[w] = rank[w].max(rank[v] + 1);
        }
    }
    // Pull nodes without predecessors down to their nearest successor.
    for &v in topo.iter().rev() {
        if pred[v].is_empty()
            && let Some(min) = succ[v].iter().map(|w| rank[*w]).min()
        {
            rank[v] = min - 1;
        }
    }
    let lowest = rank.iter().copied().min().unwrap_or(0);
    rank.iter().map(|r| (r - lowest) as usize).collect()
}

/// The layered graph: real nodes then dummy nodes, each on a rank, and the links between consecutive ranks.
struct Layered {
    rank: Vec<usize>,
    /// For each vertex, its neighbours on the rank above and below.
    up: Vec<Vec<usize>>,
    down: Vec<Vec<usize>>,
    /// For each edge of the chart, its vertices from start to end.
    chains: Vec<Vec<usize>>,
    real: usize,
    group: Vec<Option<usize>>,
}

fn layered(chart: &GraphChart) -> Layered {
    let mut rank = ranks(chart);
    let real = rank.len();
    let mut up = vec![Vec::new(); real];
    let mut down = vec![Vec::new(); real];
    let mut chains = Vec::new();
    for e in &chart.edges {
        let (mut a, mut b) = (e.from, e.to);
        if a >= real || b >= real || a == b {
            chains.push(Vec::new());
            continue;
        }
        let reversed = rank[a] > rank[b];
        if reversed {
            std::mem::swap(&mut a, &mut b);
        }
        let mut chain = vec![a];
        if rank[a] == rank[b] {
            // A link within a rank (a cycle broken there) is drawn straight, without dummy nodes.
            chain.push(b);
        } else {
            let mut prev = a;
            for r in rank[a] + 1..rank[b] {
                let d = rank.len();
                rank.push(r);
                up.push(vec![prev]);
                down.push(Vec::new());
                down[prev].push(d);
                chain.push(d);
                prev = d;
            }
            down[prev].push(b);
            up[b].push(prev);
            chain.push(b);
        }
        if reversed {
            chain.reverse();
        }
        chains.push(chain);
    }
    let mut group = vec![None; rank.len()];
    for (g, members) in chart.groups.iter().enumerate() {
        for &m in members {
            if m < real {
                group[m] = Some(g);
            }
        }
    }
    Layered {
        rank,
        up,
        down,
        chains,
        real,
        group,
    }
}

/// The crossings between rank `layer` and the rank below.
fn crossings(order: &[Vec<usize>], pos: &[usize], down: &[Vec<usize>], layer: usize) -> usize {
    let mut ends: Vec<(usize, usize)> = Vec::new();
    for &v in &order[layer] {
        for &w in &down[v] {
            ends.push((pos[v], pos[w]));
        }
    }
    ends.sort_unstable();
    // Count inversions of the lower ends.
    let lower: Vec<usize> = ends.iter().map(|e| e.1).collect();
    let mut count = 0;
    for i in 0..lower.len() {
        for j in i + 1..lower.len() {
            if lower[j] < lower[i] && ends[j].0 != ends[i].0 {
                count += 1;
            }
        }
    }
    count
}

fn total_crossings(order: &[Vec<usize>], pos: &[usize], down: &[Vec<usize>]) -> usize {
    (0..order.len().saturating_sub(1))
        .map(|l| crossings(order, pos, down, l))
        .sum()
}

fn positions(order: &[Vec<usize>], n: usize) -> Vec<usize> {
    let mut pos = vec![0; n];
    for layer in order {
        for (i, v) in layer.iter().enumerate() {
            pos[*v] = i;
        }
    }
    pos
}

/// The runs of a rank: a group's members side by side, or a single vertex.
fn units(layer: &[usize], group: &[Option<usize>]) -> Vec<Vec<usize>> {
    let mut units: Vec<Vec<usize>> = Vec::new();
    let mut index: HashMap<usize, usize> = HashMap::new();
    for &v in layer {
        match group[v] {
            Some(g) => match index.get(&g) {
                Some(&u) => units[u].push(v),
                None => {
                    index.insert(g, units.len());
                    units.push(vec![v]);
                }
            },
            None => units.push(vec![v]),
        }
    }
    units
}

/// Reorder `layer` by the barycentre of each vertex's neighbours (`adj`) on the fixed rank, groups moving as one.
fn sort_layer(layer: &mut Vec<usize>, adj: &[Vec<usize>], pos: &[usize], group: &[Option<usize>]) {
    let bary = |v: usize| -> f32 {
        if adj[v].is_empty() {
            pos[v] as f32
        } else {
            adj[v].iter().map(|w| pos[*w] as f32).sum::<f32>() / adj[v].len() as f32
        }
    };
    let mut keyed: Vec<(f32, usize, Vec<usize>)> = units(layer, group)
        .into_iter()
        .enumerate()
        .map(|(i, mut u)| {
            let linked: Vec<usize> = u.iter().copied().filter(|v| !adj[*v].is_empty()).collect();
            let key = if linked.is_empty() {
                u.iter().map(|v| pos[*v] as f32).sum::<f32>() / u.len() as f32
            } else {
                linked.iter().map(|v| bary(*v)).sum::<f32>() / linked.len() as f32
            };
            if u.len() > 1 {
                u.sort_by(|a, b| bary(*a).total_cmp(&bary(*b)));
            }
            (key, i, u)
        })
        .collect();
    keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    *layer = keyed.into_iter().flat_map(|k| k.2).collect();
}

/// The crossings among the links of `a` and `b` to the vertices `adj` reach, with `a` before `b`.
fn pair_crossings(a: &[usize], b: &[usize], adj: &[Vec<usize>], pos: &[usize]) -> usize {
    let mut count = 0;
    for &x in a {
        for &y in b {
            for &p in &adj[x] {
                for &q in &adj[y] {
                    if pos[p] > pos[q] {
                        count += 1;
                    }
                }
            }
        }
    }
    count
}

/// Swap neighbouring units of each rank while it removes crossings with both neighbouring ranks.
fn transpose(order: &mut [Vec<usize>], l: &Layered) {
    for _ in 0..4 {
        let mut improved = false;
        for r in 0..order.len() {
            let pos = positions(order, l.rank.len());
            let mut us = units(&order[r], &l.group);
            let mut changed = false;
            let mut i = 0;
            while i + 1 < us.len() {
                let before = pair_crossings(&us[i], &us[i + 1], &l.up, &pos)
                    + pair_crossings(&us[i], &us[i + 1], &l.down, &pos);
                let after = pair_crossings(&us[i + 1], &us[i], &l.up, &pos)
                    + pair_crossings(&us[i + 1], &us[i], &l.down, &pos);
                if after < before {
                    us.swap(i, i + 1);
                    changed = true;
                }
                i += 1;
            }
            if changed {
                order[r] = us.into_iter().flatten().collect();
                improved = true;
            }
        }
        if !improved {
            break;
        }
    }
}

fn ordering(l: &Layered) -> Vec<Vec<usize>> {
    let n = l.rank.len();
    let ranks = l.rank.iter().copied().max().map_or(0, |r| r + 1);
    // A first order: depth first from the nodes without predecessors, in the chart's order.
    let mut order = vec![Vec::new(); ranks];
    let mut seen = vec![false; n];
    let visit = |start: usize, order: &mut Vec<Vec<usize>>, seen: &mut Vec<bool>| {
        let mut stack = vec![start];
        while let Some(v) = stack.pop() {
            if seen[v] {
                continue;
            }
            seen[v] = true;
            order[l.rank[v]].push(v);
            for &w in l.down[v].iter().rev() {
                stack.push(w);
            }
        }
    };
    for (v, up) in l.up.iter().enumerate().take(l.real) {
        if up.is_empty() {
            visit(v, &mut order, &mut seen);
        }
    }
    for v in 0..n {
        visit(v, &mut order, &mut seen);
    }
    for layer in &mut order {
        let us = units(layer, &l.group);
        *layer = us.into_iter().flatten().collect();
    }
    let mut best = order.clone();
    let mut best_count = total_crossings(&best, &positions(&best, n), &l.down);
    for _ in 0..12 {
        if best_count == 0 {
            break;
        }
        for r in 1..ranks {
            let pos = positions(&order, n);
            sort_layer(&mut order[r], &l.up, &pos, &l.group);
        }
        for r in (0..ranks.saturating_sub(1)).rev() {
            let pos = positions(&order, n);
            sort_layer(&mut order[r], &l.down, &pos, &l.group);
        }
        transpose(&mut order, l);
        let count = total_crossings(&order, &positions(&order, n), &l.down);
        if count < best_count {
            best_count = count;
            best = order.clone();
        }
    }
    best
}

/// The positions nearest to `targets` (least squares, weighted) that keep each at least `seps[k]` after the one before: with `y[k] = x[k] - (seps[0] + … + seps[k - 1])` the constraint is that `y` does not decrease, which pool-adjacent-violators solves exactly.
fn isotonic(targets: &[f32], weights: &[f32], seps: &[f32]) -> Vec<f32> {
    let n = targets.len();
    let mut offset = vec![0.0f32; n];
    for k in 1..n {
        offset[k] = offset[k - 1] + seps[k - 1];
    }
    // Blocks of (weighted mean, weight, count).
    let mut blocks: Vec<(f32, f32, usize)> = Vec::with_capacity(n);
    for k in 0..n {
        let mut block = (targets[k] - offset[k], weights[k], 1);
        while let Some(&(m, w, c)) = blocks.last() {
            if m <= block.0 {
                break;
            }
            blocks.pop();
            let total = w + block.1;
            block = ((m * w + block.0 * block.1) / total, total, c + block.2);
        }
        blocks.push(block);
    }
    let mut out = Vec::with_capacity(n);
    for (m, _, c) in blocks {
        for _ in 0..c {
            let k = out.len();
            out.push(m + offset[k]);
        }
    }
    out
}

/// The median of `values`.
fn median(values: &mut [f32]) -> f32 {
    values.sort_by(f32::total_cmp);
    let m = values.len() / 2;
    if values.len() % 2 == 1 {
        values[m]
    } else {
        (values[m - 1] + values[m]) / 2.0
    }
}

/// Lay out the graph.
pub fn layout(chart: &GraphChart, theme: &Theme, spacing: Spacing) -> GraphLayout {
    let l = layered(chart);
    let order = ordering(&l);
    let n = l.rank.len();
    let vertical = matches!(chart.direction, Direction::Down | Direction::Up);
    // Sizes along the growth (`along`) and across it (`across`).
    let mut along = vec![0.0f32; n];
    let mut across = vec![0.0f32; n];
    for (i, node) in chart.nodes.iter().enumerate() {
        let (w, h) = node_size(node, theme);
        (along[i], across[i]) = if vertical { (h, w) } else { (w, h) };
    }
    let gap = |a: usize, b: usize| -> f32 {
        // Dummy nodes, and partners of one couple, stand closer.
        if a >= l.real || b >= l.real || (l.group[a].is_some() && l.group[a] == l.group[b]) {
            spacing.sibling / 2.0
        } else {
            spacing.sibling
        }
    };
    // Packed from the left, then each rank in turn placed as near as it can be to its neighbours' medians.
    let mut v = vec![0.0f32; n];
    for layer in &order {
        let mut x = 0.0;
        for (i, &a) in layer.iter().enumerate() {
            if i > 0 {
                let p = layer[i - 1];
                x += across[p] / 2.0 + gap(p, a) + across[a] / 2.0;
            }
            v[a] = x;
        }
    }
    // A family node stays under its parents: on the upward sweeps too it follows them, not its children.
    let is_family = |a: usize| a < l.real && chart.nodes[a].kind == NodeKind::Family;
    for pass in 0..9 {
        let downward = pass % 2 == 0;
        let ranks: Vec<usize> = if downward {
            (1..order.len()).collect()
        } else {
            (0..order.len().saturating_sub(1)).rev().collect()
        };
        let adj = if downward { &l.up } else { &l.down };
        for r in ranks {
            let layer = &order[r];
            let us = units(layer, &l.group);
            // Each unit's reference is its first member; the others keep their offsets from it.
            let mut targets = Vec::with_capacity(us.len());
            let mut weights = Vec::with_capacity(us.len());
            let mut seps = Vec::with_capacity(us.len());
            for (k, unit) in us.iter().enumerate() {
                let reference = v[unit[0]];
                let mut shifts: Vec<f32> = Vec::new();
                for &a in unit {
                    let near = if !downward && is_family(a) && !l.up[a].is_empty() {
                        &l.up[a]
                    } else {
                        &adj[a]
                    };
                    if !near.is_empty() {
                        let mut xs: Vec<f32> = near.iter().map(|w| v[*w]).collect();
                        shifts.push(median(&mut xs) - v[a]);
                    }
                }
                if shifts.is_empty() {
                    targets.push(reference);
                    weights.push(0.05);
                } else {
                    targets.push(reference + shifts.iter().sum::<f32>() / shifts.len() as f32);
                    weights.push(if unit.iter().all(|a| *a >= l.real) {
                        8.0
                    } else {
                        1.0
                    });
                }
                if k > 0 {
                    let prev = &us[k - 1];
                    let (p, a) = (*prev.last().unwrap(), unit[0]);
                    let span = v[p] - v[prev[0]];
                    seps.push(span + across[p] / 2.0 + gap(p, a) + across[a] / 2.0);
                }
            }
            let placed = isotonic(&targets, &weights, &seps);
            for (unit, x) in us.iter().zip(placed) {
                let delta = x - v[unit[0]];
                for &a in unit {
                    v[a] += delta;
                }
            }
        }
    }
    // The segments of the links in each gap between ranks, grouped by the node they share (a family and its children, or a family and its parents); the groups whose spans overlap take separate tracks, so that their bars do not merge.
    let ranks = order.len();
    let mut segments: Vec<(usize, usize, usize, usize)> = Vec::new(); // (chain, segment, gap, group key)
    for (ci, chain) in l.chains.iter().enumerate() {
        for k in 0..chain.len().saturating_sub(1) {
            let (x, y) = (chain[k], chain[k + 1]);
            if l.rank[x] == l.rank[y] {
                continue;
            }
            let (hi, lo) = if l.rank[x] < l.rank[y] {
                (x, y)
            } else {
                (y, x)
            };
            let key = if hi < l.real && l.down[hi].len() > 1 {
                hi
            } else {
                lo
            };
            segments.push((ci, k, l.rank[hi], key));
        }
    }
    let mut spans: HashMap<(usize, usize), (f32, f32)> = HashMap::new();
    for &(ci, k, gap_index, key) in &segments {
        let chain = &l.chains[ci];
        let (a, b) = (v[chain[k]], v[chain[k + 1]]);
        let span = spans
            .entry((gap_index, key))
            .or_insert((f32::INFINITY, f32::NEG_INFINITY));
        span.0 = span.0.min(a.min(b));
        span.1 = span.1.max(a.max(b));
    }
    let mut track: HashMap<(usize, usize), usize> = HashMap::new();
    let mut tracks = vec![0usize; ranks];
    // Per gap, each bar's key and span.
    type Bar = ((usize, usize), (f32, f32));
    let mut by_gap: Vec<Vec<Bar>> = vec![Vec::new(); ranks];
    for (k, s) in &spans {
        by_gap[k.0].push((*k, *s));
    }
    for (g, groups) in by_gap.iter_mut().enumerate() {
        groups.sort_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.0.1.cmp(&b.0.1)));
        // Greedy colouring of the intervals: the first track whose last bar ends before this one starts.
        let mut ends: Vec<f32> = Vec::new();
        for (key, (lo, hi)) in groups.iter() {
            let margin = spacing.sibling / 2.0;
            let t = match ends.iter().position(|e| *e + margin < *lo) {
                Some(t) => t,
                None => {
                    ends.push(f32::NEG_INFINITY);
                    ends.len() - 1
                }
            };
            ends[t] = *hi;
            track.insert(*key, t);
        }
        tracks[g] = ends.len();
    }
    // Ranks along the growth: each as deep as its deepest node, the gaps wide enough for their tracks.
    let mut depth = vec![0.0f32; ranks];
    for a in 0..chart.nodes.len() {
        depth[l.rank[a]] = depth[l.rank[a]].max(along[a]);
    }
    let track_gap = 2.5;
    let rank_gap: Vec<f32> = tracks
        .iter()
        .map(|t| spacing.column.max(10.0).max((*t + 1) as f32 * track_gap))
        .collect();
    let mut u = vec![0.0f32; ranks];
    for r in 1..ranks {
        u[r] = u[r - 1] + depth[r - 1] / 2.0 + rank_gap[r - 1] + depth[r] / 2.0;
    }
    let mut bars: Vec<Vec<f32>> = l
        .chains
        .iter()
        .map(|c| vec![0.0; c.len().saturating_sub(1)])
        .collect();
    for &(ci, k, g, key) in &segments {
        let start = u[g] + depth[g] / 2.0;
        let t = track[&(g, key)];
        bars[ci][k] = start + rank_gap[g] * (t + 1) as f32 / (tracks[g] + 1) as f32;
    }
    let low = (0..n)
        .map(|a| v[a] - across[a] / 2.0)
        .fold(f32::INFINITY, f32::min);
    let low = if low.is_finite() { low } else { 0.0 };
    let centre = |a: usize| to_world(u[l.rank[a]], v[a] - low, chart.direction);
    let rects = chart
        .nodes
        .iter()
        .enumerate()
        .map(|(a, node)| {
            let c = centre(a);
            let (w, h) = node_size(node, theme);
            Rect::new(c.x - w / 2.0, c.y - h / 2.0, w, h)
        })
        .collect();
    let routes = l
        .chains
        .iter()
        .map(|chain| {
            if chain.len() < 2 {
                return Vec::new();
            }
            // A node is left or entered on its face towards the other end; a dummy node is a single point.
            let face = |a: usize, other: usize| {
                let du = if a < l.real { along[a] / 2.0 } else { 0.0 };
                let u0 = u[l.rank[a]];
                let uu = match l.rank[other].cmp(&l.rank[a]) {
                    std::cmp::Ordering::Greater => u0 + du,
                    std::cmp::Ordering::Less => u0 - du,
                    std::cmp::Ordering::Equal => u0,
                };
                to_world(uu, v[a] - low, chart.direction)
            };
            let last = chain.len() - 1;
            chain
                .iter()
                .enumerate()
                .map(|(k, &a)| match k {
                    0 => face(a, chain[1]),
                    k if k == last => face(a, chain[k - 1]),
                    _ => to_world(u[l.rank[a]], v[a] - low, chart.direction),
                })
                .collect()
        })
        .collect();
    GraphLayout {
        rects,
        routes,
        bars,
    }
}

/// The path of a link through `points`, in the theme's branch shape: straight segments, right angles at the segment's bar (`bars`, along the growth), or curves leaving and reaching the nodes along the growth.
fn route_path(theme: &Theme, points: &[Point], bars: &[f32], d: Direction) -> Path {
    use crate::style::BranchShape;
    let mut p = Path::new();
    let Some(first) = points.first() else {
        return p;
    };
    p.move_to(*first);
    let local = |q: Point| crate::style::to_local(q, d);
    for (k, pair) in points.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let (ua, va) = local(a);
        let (ub, vb) = local(b);
        let mid = bars.get(k).copied().unwrap_or((ua + ub) / 2.0);
        match theme.branch_shape {
            BranchShape::Straight => {
                p.line_to(b);
            }
            BranchShape::Elbow | BranchShape::RoundedElbow if (va - vb).abs() > 0.01 => {
                p.line_to(to_world(mid, va, d))
                    .line_to(to_world(mid, vb, d))
                    .line_to(b);
            }
            BranchShape::Curved | BranchShape::Organic if (va - vb).abs() > 0.01 => {
                p.cubic_to(to_world(mid, va, d), to_world(mid, vb, d), b);
            }
            _ => {
                p.line_to(b);
            }
        }
    }
    p
}

/// Draw the graph.
pub fn render(chart: &GraphChart, theme: &Theme, spacing: Spacing) -> Scene {
    let laid = layout(chart, theme, spacing);
    let mut scene = Scene::new(0.0, 0.0);
    for ((e, route), bars) in chart.edges.iter().zip(&laid.routes).zip(&laid.bars) {
        if route.len() < 2 {
            continue;
        }
        scene.push(Item::stroke(
            route_path(theme, route, bars, chart.direction),
            theme.line_stroke(e.kind),
        ));
    }
    let families = family_theme(theme);
    for ((node, rect), _) in chart.nodes.iter().zip(&laid.rects).zip(0..) {
        let lines: Vec<(TextRole, &str)> =
            node.lines.iter().map(|(r, l)| (*r, l.as_str())).collect();
        let item = match node.kind {
            NodeKind::Person(accent) => {
                let mut t = theme.clone();
                if let Some(fill) = node.fill {
                    t.palette.box_fill = fill;
                }
                let (text_rect, photo) = person_parts(node, theme, *rect);
                let extra = match (photo, &node.image) {
                    (Some(photo), Some((image, _))) => vec![Item::Image {
                        rect: photo,
                        image: image.clone(),
                    }],
                    _ => Vec::new(),
                };
                t.framed_box(&node.id, *rect, text_rect, accent, &lines, extra)
            }
            NodeKind::Family if lines.is_empty() => Item::group(
                &node.id,
                vec![Item::fill(
                    Path::ellipse(*rect),
                    // A dot is too small for a pale fill to show: it keeps the line colour.
                    crate::scene::Fill::solid(theme.palette.line),
                )],
            ),
            NodeKind::Family => {
                let mut t = families.clone();
                if let Some(fill) = node.fill {
                    t.palette.box_fill = fill;
                }
                t.person_box(&node.id, *rect, Accent::Neutral, &lines)
            }
        };
        scene.push(item);
    }
    if let Some((lines, bottom)) = &chart.note {
        let bounds = scene
            .content_bounds()
            .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
        let roles: Vec<(TextRole, &str)> = lines
            .iter()
            .map(|l| (TextRole::Detail, l.as_str()))
            .collect();
        let (w, h) = theme.box_size(&roles);
        let gap = spacing.subtree.max(4.0);
        let y = if *bottom {
            bounds.bottom() + gap
        } else {
            bounds.y - gap - h
        };
        scene.push(theme.person_box(
            "note",
            Rect::new(bounds.x, y, w, h),
            Accent::Neutral,
            &roles,
        ));
    }
    if let Some(title) = &chart.title {
        let bounds = scene
            .content_bounds()
            .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
        let (font, size) = theme.typography.title;
        let m = text::metrics(font, size);
        scene.push(Item::Text(crate::scene::TextRun::at(
            Point::new(bounds.x, bounds.y - spacing.subtree.max(4.0) - m.descent),
            text::shape(title, font, size),
            theme.palette.text,
            crate::scene::Align::Start,
        )));
    }
    scene.fit_to_content(2.0);
    scene
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(id: &str) -> GraphNode {
        GraphNode {
            id: id.into(),
            kind: NodeKind::Person(Accent::Unknown),
            lines: vec![(TextRole::Name, id.into())],
            fill: None,
            image: None,
        }
    }

    fn family(id: &str) -> GraphNode {
        GraphNode {
            id: id.into(),
            kind: NodeKind::Family,
            lines: Vec::new(),
            fill: None,
            image: None,
        }
    }

    fn edge(from: usize, to: usize) -> GraphEdge {
        GraphEdge {
            from,
            to,
            kind: LineKind::Birth,
        }
    }

    /// Two grandparents' couples, their children married to each other, and a grandchild; one spouse's parents are unknown.
    fn sample() -> GraphChart {
        // 0 1: couple A, 2: family A; 3 4: couple B, 5: family B; 6: child of A, 7: child of B, 8: family of 6 and 7, 9: their child; 10: an in-law without parents, 11: family of 9 and 10, 12: child.
        let nodes = (0..13)
            .map(|i| {
                if [2, 5, 8, 11].contains(&i) {
                    family(&format!("F{i}"))
                } else {
                    person(&format!("Person {i}"))
                }
            })
            .collect();
        let edges = vec![
            edge(0, 2),
            edge(1, 2),
            edge(3, 5),
            edge(4, 5),
            edge(2, 6),
            edge(5, 7),
            edge(6, 8),
            edge(7, 8),
            edge(8, 9),
            edge(9, 11),
            edge(10, 11),
            edge(11, 12),
        ];
        GraphChart {
            nodes,
            edges,
            groups: vec![vec![0, 1], vec![3, 4], vec![6, 7], vec![9, 10]],
            direction: Direction::Down,
            title: None,
            note: None,
        }
    }

    #[test]
    fn generations_take_ranks_and_spouses_share_them() {
        let r = ranks(&sample());
        assert_eq!(r[0], 0);
        assert_eq!(r[2], 1);
        assert_eq!(r[6], 2);
        assert_eq!(r[9], 4);
        // The in-law without parents stands on their partner's rank, not at the top.
        assert_eq!(r[10], r[9]);
        assert_eq!(r[12], 6);
    }

    #[test]
    fn nodes_do_not_overlap_and_couples_stay_together() {
        let chart = sample();
        let theme = Theme::classique_saga();
        let laid = layout(&chart, &theme, Spacing::of(&theme, 1.0));
        for (i, a) in laid.rects.iter().enumerate() {
            for b in &laid.rects[i + 1..] {
                assert!(!a.overlaps(b), "{a:?} overlaps {b:?}");
            }
        }
        for g in &chart.groups {
            let (a, b) = (laid.rects[g[0]], laid.rects[g[1]]);
            assert!((a.center().y - b.center().y).abs() < 0.01);
            let between = (a.right().min(b.right()) - a.x.max(b.x)).abs();
            assert!(
                (b.x - a.right()).abs() < 5.0 || (a.x - b.right()).abs() < 5.0,
                "spouses side by side, {between}"
            );
        }
        // A family sits between its parents and its children.
        let f = laid.rects[8].center();
        assert!(f.y > laid.rects[6].bottom() && f.y < laid.rects[9].y);
        // Every link joins its two nodes.
        for (e, route) in chart.edges.iter().zip(&laid.routes) {
            let (a, b) = (route[0], *route.last().unwrap());
            assert!((a.y - laid.rects[e.from].bottom()).abs() < 0.01, "{e:?}");
            assert!((b.y - laid.rects[e.to].y).abs() < 0.01, "{e:?}");
        }
    }

    #[test]
    fn long_links_pass_through_dummy_nodes_in_a_straight_line() {
        // A grandparent linked straight to a grandchild over three ranks, beside a chain.
        let nodes = (0..5).map(|i| person(&format!("P{i}"))).collect();
        let edges = vec![edge(0, 1), edge(1, 2), edge(2, 3), edge(0, 3), edge(4, 3)];
        let chart = GraphChart {
            nodes,
            edges,
            groups: Vec::new(),
            direction: Direction::Right,
            title: Some("A graph".into()),
            note: Some((vec!["A note".into()], true)),
        };
        let theme = Theme::classique_saga();
        let laid = layout(&chart, &theme, Spacing::of(&theme, 1.0));
        assert_eq!(
            laid.routes[3].len(),
            4,
            "two ends and a point per dummy node"
        );
        // Growing right: the route runs left to right.
        assert!(laid.routes[3].windows(2).all(|p| p[1].x >= p[0].x - 0.01));
        let scene = render(&chart, &theme, Spacing::of(&theme, 1.0));
        assert!(scene.width > 0.0 && scene.height > 0.0);
    }

    #[test]
    fn photographs_go_above_or_beside_the_text() {
        // A PNG two pixels wide and one high.
        let png: Vec<u8> = vec![
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 1,
            8, 2, 0, 0, 0, 123, 64, 232, 221, 0, 0, 0, 15, 73, 68, 65, 84, 120, 156, 99, 224, 207,
            74, 250, 255, 255, 63, 0, 9, 245, 3, 217, 32, 198, 236, 47, 0, 0, 0, 0, 73, 69, 78, 68,
            174, 66, 96, 130,
        ];
        let image = crate::scene::Image::new(png).unwrap();
        assert_eq!(image.pixel_size(), Some((2, 1)));
        let theme = Theme::classique_saga();
        for place in [ImagePlace::Above, ImagePlace::Beside] {
            let mut node = person("Lewis Anderson Garner");
            node.image = Some((image.clone(), place));
            let chart = GraphChart {
                nodes: vec![node.clone()],
                edges: Vec::new(),
                groups: Vec::new(),
                direction: Direction::Down,
                title: None,
                note: None,
            };
            let rect = layout(&chart, &theme, Spacing::of(&theme, 1.0)).rects[0];
            let (text, photo) = person_parts(&node, &theme, rect);
            let photo = photo.unwrap();
            assert!(
                (photo.width - 2.0 * photo.height).abs() < 0.01,
                "proportions kept"
            );
            assert!(
                photo.x >= rect.x
                    && photo.right() <= rect.right()
                    && photo.bottom() <= rect.bottom()
            );
            assert!(
                !photo.overlaps(&text)
                    || place == ImagePlace::Above && photo.bottom() <= text.y + 0.01
            );
            let (tw, th) = theme.box_size(&[(TextRole::Name, "Lewis Anderson Garner")]);
            assert!(
                text.height >= th - 2.0 * theme.padding.1 - 0.01
                    && text.width >= tw - 2.0 * theme.padding.0 - theme.accent_edge - 0.01
            );
            let scene = render(&chart, &theme, Spacing::of(&theme, 1.0));
            assert!(format!("{:?}", scene.items).contains("Image"));
        }
    }
}
