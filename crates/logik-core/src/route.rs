//! Ordnet Bauteile in Spalten an und legt die Leitungen dazwischen.
//!
//! Vorgehen: Spalten nach Abstand von den Eingängen, Reihenfolge nach dem Schwerpunkt der Nachbarn,
//! Höhen angleichen, dann senkrechte Spuren zwischen den Spalten verteilen.

use std::fmt::Write;

const MARGIN: f32 = 28.0;
/// Mindestabstand zweier Bauteile übereinander.
const GAP: f32 = 22.0;
/// Abstand zweier Leitungen.
const TRACK: f32 = 10.0;
/// Platz neben jeder Spalte, auch für Beschriftungen an den Anschlüssen.
const SIDE: f32 = 34.0;

pub struct Shape {
    pub w: f32,
    pub h: f32,
    /// Höhen der Anschlüsse ab der Oberkante.
    pub inputs: Vec<f32>,
    pub outputs: Vec<f32>,
    /// `false`: ganz links, `true`: ganz rechts.
    pub at_end: Option<bool>,
}

/// Bauteil und Anschluss.
pub type End = (usize, usize);

pub struct Net {
    pub from: End,
    pub to: Vec<End>,
}

#[derive(Default)]
pub struct Route {
    pub path: String,
    pub dots: Vec<[f32; 2]>,
}

pub struct Placed {
    pub positions: Vec<(f32, f32)>,
    pub routes: Vec<Route>,
    pub width: f32,
    pub height: f32,
}

/// Platz in einer Spalte: ein Bauteil oder eine durchlaufende Leitung.
#[derive(Clone, Copy, PartialEq)]
enum Spot {
    Block(usize),
    Pass(usize),
}

struct Cell {
    spot: Spot,
    y: f32,
    h: f32,
}

pub fn place(shapes: &[Shape], nets: &[Net]) -> Placed {
    let layers = layers(shapes, nets);
    let count = layers.iter().max().map_or(1, |l| l + 1);
    let mut columns: Vec<Vec<Cell>> = (0..count).map(|_| Vec::new()).collect();
    for (block, shape) in shapes.iter().enumerate() {
        columns[layers[block]].push(Cell { spot: Spot::Block(block), y: 0.0, h: shape.h });
    }
    for (index, net) in nets.iter().enumerate() {
        let from = layers[net.from.0];
        let last = net.to.iter().map(|(b, _)| layers[*b]).max().unwrap_or(from);
        for column in columns.iter_mut().take(last).skip(from + 1) {
            column.push(Cell { spot: Spot::Pass(index), y: 0.0, h: 0.0 });
        }
    }
    let links = Links::new(shapes, nets, &layers, &columns);
    order(&mut columns, &links);
    settle(&mut columns, &links);
    route(shapes, nets, &layers, &columns)
}

// -------------------------------------------------------------------- Spalten

/// Spalte je Bauteil. Rückwärts laufende Leitungen, etwa hinter einem Register, zählen nicht.
fn layers(shapes: &[Shape], nets: &[Net]) -> Vec<usize> {
    let mut next: Vec<Vec<usize>> = vec![Vec::new(); shapes.len()];
    for net in nets {
        next[net.from.0].extend(net.to.iter().map(|(b, _)| *b));
    }
    // Tiefensuche: Kanten zu einem noch offenen Bauteil schließen einen Kreis.
    let mut state = vec![0u8; shapes.len()];
    let mut finished = Vec::new();
    let mut back: Vec<(usize, usize)> = Vec::new();
    let mut starts: Vec<usize> = (0..shapes.len()).collect();
    starts.sort_by_key(|b| shapes[*b].at_end != Some(false));
    for start in starts {
        if state[start] != 0 {
            continue;
        }
        state[start] = 1;
        let mut stack = vec![(start, 0)];
        while let Some((block, index)) = stack.last_mut() {
            let block = *block;
            if let Some(&target) = next[block].get(*index) {
                *index += 1;
                match state[target] {
                    0 => {
                        state[target] = 1;
                        stack.push((target, 0));
                    }
                    1 => back.push((block, target)),
                    _ => {}
                }
            } else {
                state[block] = 2;
                finished.push(block);
                stack.pop();
            }
        }
    }
    let mut layer = vec![0usize; shapes.len()];
    let has_inputs = shapes.iter().any(|s| s.at_end == Some(false));
    for &block in finished.iter().rev() {
        if has_inputs && shapes[block].at_end != Some(false) {
            layer[block] = layer[block].max(1);
        }
        for &target in &next[block] {
            if !back.contains(&(block, target)) {
                layer[target] = layer[target].max(layer[block] + 1);
            }
        }
    }
    // Bauteile ohne Eingänge rücken nah an ihren ersten Abnehmer.
    let mut fed = vec![false; shapes.len()];
    nets.iter().flat_map(|n| &n.to).for_each(|(b, _)| fed[*b] = true);
    for block in 0..shapes.len() {
        if !fed[block] && shapes[block].at_end.is_none() {
            let first = next[block].iter().filter(|t| !back.contains(&(block, **t))).map(|t| layer[*t]).min();
            layer[block] = first.map_or(layer[block], |f| f.saturating_sub(1).max(layer[block]));
        }
    }
    let end = layer.iter().max().copied().unwrap_or(0).max(1);
    for (block, shape) in shapes.iter().enumerate().filter(|(_, s)| s.at_end == Some(true)) {
        debug_assert!(shape.outputs.is_empty());
        layer[block] = end;
    }
    layer
}

// -------------------------------------------------------------------- Reihenfolge und Höhe

/// Verbindung zwischen Nachbarspalten: Platz links mit Versatz, Platz rechts mit Versatz.
struct Link {
    left: usize,
    left_y: f32,
    right: usize,
    right_y: f32,
}

/// Verbindungen je Zwischenraum. Die Plätze sind Nummern in der ursprünglichen Reihenfolge.
struct Links {
    between: Vec<Vec<Link>>,
}

impl Links {
    fn new(shapes: &[Shape], nets: &[Net], layers: &[usize], columns: &[Vec<Cell>]) -> Self {
        let find = |layer: usize, spot: Spot| columns[layer].iter().position(|c| c.spot == spot);
        let mut between: Vec<Vec<Link>> = (0..columns.len()).map(|_| Vec::new()).collect();
        for (index, net) in nets.iter().enumerate() {
            let from = layers[net.from.0];
            let last = net.to.iter().map(|(b, _)| layers[*b]).max().unwrap_or(from);
            let mut left = (find(from, Spot::Block(net.from.0)), shapes[net.from.0].outputs[net.from.1]);
            for layer in from + 1..=last {
                for (block, pin) in net.to.iter().filter(|(b, _)| layers[*b] == layer) {
                    if let (Some(l), Some(r)) = (left.0, find(layer, Spot::Block(*block))) {
                        let right_y = shapes[*block].inputs[*pin];
                        between[layer - 1].push(Link { left: l, left_y: left.1, right: r, right_y });
                    }
                }
                if layer < last {
                    let pass = find(layer, Spot::Pass(index));
                    if let (Some(l), Some(r)) = (left.0, pass) {
                        between[layer - 1].push(Link { left: l, left_y: left.1, right: r, right_y: 0.0 });
                    }
                    left = (pass, 0.0);
                }
            }
        }
        Self { between }
    }

    /// Nachbarn eines Platzes: Nummer in der anderen Spalte, eigener Versatz, fremder Versatz.
    fn neighbours(&self, layer: usize, count: usize, forward: bool) -> Vec<Vec<(usize, f32, f32)>> {
        let mut result = vec![Vec::new(); count];
        if forward && layer > 0 {
            for l in &self.between[layer - 1] {
                result[l.right].push((l.left, l.right_y, l.left_y));
            }
        }
        if !forward {
            for l in &self.between[layer] {
                result[l.left].push((l.right, l.left_y, l.right_y));
            }
        }
        result
    }
}

/// Sortiert die Spalten so, dass sich Leitungen selten kreuzen. Danach stehen die Zellen in `columns` noch
/// an ihrem Platz, ihre Reihenfolge steckt in `y`.
fn order(columns: &mut [Vec<Cell>], links: &Links) {
    for column in columns.iter_mut() {
        stack_up(column);
    }
    for round in 0..10 {
        let forward = round % 2 == 0;
        let last = columns.len() - 1;
        for step in 1..=last {
            let layer = if forward { step } else { last - step };
            let other = if forward { layer - 1 } else { layer + 1 };
            let near = links.neighbours(layer, columns[layer].len(), forward);
            let wanted: Vec<f32> = near
                .iter()
                .zip(&columns[layer])
                .map(|(near, cell)| match near.len() {
                    0 => cell.y + cell.h / 2.0,
                    n => near.iter().map(|(o, _, there)| columns[other][*o].y + there).sum::<f32>() / n as f32,
                })
                .collect();
            let mut sorted: Vec<usize> = (0..columns[layer].len()).collect();
            sorted.sort_by(|a, b| wanted[*a].total_cmp(&wanted[*b]));
            let mut y = 0.0;
            for index in sorted {
                columns[layer][index].y = y;
                y += columns[layer][index].h + GAP;
            }
        }
    }
}

fn stack_up(column: &mut [Cell]) {
    let mut y = 0.0;
    for cell in column {
        cell.y = y;
        y += cell.h + GAP;
    }
}

/// Zieht Bauteile auf die Höhe ihrer Nachbarn, ohne die Reihenfolge zu ändern.
fn settle(columns: &mut [Vec<Cell>], links: &Links) {
    for round in 0..24 {
        let forward = round % 2 == 0;
        for step in 0..columns.len() {
            let layer = if forward { step } else { columns.len() - 1 - step };
            let other = if forward { layer.wrapping_sub(1) } else { layer + 1 };
            if other >= columns.len() {
                continue;
            }
            let near = links.neighbours(layer, columns[layer].len(), forward);
            let wanted: Vec<f32> = near
                .iter()
                .zip(&columns[layer])
                .map(|(near, cell)| {
                    let mut all: Vec<f32> =
                        near.iter().map(|(o, own, there)| columns[other][*o].y + there - own).collect();
                    all.sort_by(f32::total_cmp);
                    all.get(all.len() / 2).copied().unwrap_or(cell.y)
                })
                .collect();
            align(&mut columns[layer], &wanted);
        }
    }
    let top = columns.iter().flatten().map(|c| c.y).fold(f32::INFINITY, f32::min);
    columns.iter_mut().flatten().for_each(|c| c.y = c.y - top + MARGIN);
}

/// Setzt jede Zelle möglichst auf ihre Wunschhöhe. Wo es eng wird, teilt sich eine Gruppe die Abweichung.
fn align(column: &mut [Cell], wanted: &[f32]) {
    let mut sorted: Vec<usize> = (0..column.len()).collect();
    sorted.sort_by(|a, b| column[*a].y.total_cmp(&column[*b].y));
    // Gruppe: Summe der Wunschhöhen des Anfangs, Zahl der Mitglieder, Länge, Mitglieder ab
    let mut groups: Vec<(f32, f32, f32, usize)> = Vec::new();
    for (place, index) in sorted.iter().enumerate() {
        let mut group = (wanted[*index], 1.0, column[*index].h + GAP, place);
        while let Some(last) = groups.last() {
            if last.0 / last.1 + last.2 <= group.0 / group.1 {
                break;
            }
            let merged = (last.0 + group.0 - group.1 * last.2, last.1 + group.1, last.2 + group.2, last.3);
            group = merged;
            groups.pop();
        }
        groups.push(group);
    }
    for (number, group) in groups.iter().enumerate() {
        let end = groups.get(number + 1).map_or(sorted.len(), |g| g.3);
        let mut y = (group.0 / group.1).round();
        for index in &sorted[group.3..end] {
            column[*index].y = y;
            y += column[*index].h + GAP;
        }
    }
}

// -------------------------------------------------------------------- Leitungen

/// Senkrechtes Stück einer Leitung in einem Zwischenraum.
struct Riser {
    net: usize,
    /// Höhe, auf der die Leitung von links kommt.
    enter: f32,
    /// Höhen, auf denen es nach rechts weitergeht.
    leave: Vec<f32>,
    /// Bei Rückleitungen: Höhe der Spur ganz unten.
    lane: Option<f32>,
    /// Kommt über die Rückleitung statt von links.
    returns: bool,
    track: usize,
}

fn route(shapes: &[Shape], nets: &[Net], layers: &[usize], columns: &[Vec<Cell>]) -> Placed {
    let count = columns.len();
    let y_of = |layer: usize, spot: Spot| columns[layer].iter().find(|c| c.spot == spot).map_or(0.0, |c| c.y);
    let pin_y = |(block, pin): End, input: bool| {
        let pins = if input { &shapes[block].inputs } else { &shapes[block].outputs };
        y_of(layers[block], Spot::Block(block)) + pins[pin]
    };
    let bottom = columns.iter().flatten().map(|c| c.y + c.h).fold(0.0, f32::max);
    let mut lanes = 0;
    // Zwischenraum 0 liegt links von der ersten Spalte.
    let mut channels: Vec<Vec<Riser>> = (0..=count).map(|_| Vec::new()).collect();
    for (index, net) in nets.iter().enumerate() {
        let from = layers[net.from.0];
        let last = net.to.iter().map(|(b, _)| layers[*b]).max().unwrap_or(from);
        let back: Vec<End> = net.to.iter().copied().filter(|(b, _)| layers[*b] <= from).collect();
        let lane = (!back.is_empty()).then(|| {
            lanes += 1;
            bottom + GAP + (lanes - 1) as f32 * TRACK
        });
        let mut enter = pin_y(net.from, false);
        for layer in from..last.max(from + 1) {
            let targets = net.to.iter().filter(|(b, _)| layers[*b] == layer + 1);
            let mut leave: Vec<f32> = targets.map(|t| pin_y(*t, true)).collect();
            let through = (layer + 1 < last).then(|| y_of(layer + 1, Spot::Pass(index)));
            leave.extend(through);
            let lane = lane.filter(|_| layer == from);
            channels[layer + 1].push(Riser { net: index, enter, leave, lane, returns: false, track: 0 });
            enter = through.unwrap_or(enter);
        }
        let mut entered: Vec<usize> = back.iter().map(|(b, _)| layers[*b]).collect();
        entered.sort_unstable();
        entered.dedup();
        for layer in entered {
            let leave = back.iter().filter(|(b, _)| layers[*b] == layer).map(|t| pin_y(*t, true)).collect();
            let enter = lane.unwrap_or(bottom);
            channels[layer].push(Riser { net: index, enter, leave, lane, returns: true, track: 0 });
        }
    }
    let widths: Vec<f32> = channels.iter_mut().map(|c| spread(c)).collect();

    let mut x = MARGIN;
    let mut channel_x = vec![0.0; count + 1];
    let mut column_x = vec![(0.0, 0.0); count];
    for layer in 0..=count {
        channel_x[layer] = x;
        let is_outside = (layer == 0 || layer == count) && channels[layer].is_empty();
        x += if is_outside { 0.0 } else { widths[layer] + 2.0 * SIDE };
        if layer < count {
            let w = columns[layer].iter().map(|c| if let Spot::Block(b) = c.spot { shapes[b].w } else { 0.0 });
            let w = w.fold(0.0, f32::max);
            column_x[layer] = (x, w);
            x += w;
        }
    }
    let positions: Vec<(f32, f32)> = (0..shapes.len())
        .map(|b| {
            let (x, w) = column_x[layers[b]];
            // Eingänge rechtsbündig, Ausgänge linksbündig, der Rest mittig in der Spalte.
            let shift = match shapes[b].at_end {
                Some(false) => w - shapes[b].w,
                Some(true) => 0.0,
                None => (w - shapes[b].w) / 2.0,
            };
            (x + shift, y_of(layers[b], Spot::Block(b)))
        })
        .collect();

    let mut routes: Vec<Route> = nets.iter().map(|_| Route::default()).collect();
    for (layer, channel) in channels.iter().enumerate() {
        for riser in channel {
            let net = &nets[riser.net];
            let route = &mut routes[riser.net];
            let track = channel_x[layer] + SIDE + riser.track as f32 * TRACK;
            // Von links: Ausgang des Bauteils oder Durchlauf in der Spalte davor.
            let start = if riser.returns {
                None
            } else if layers[net.from.0] + 1 == layer {
                Some(positions[net.from.0].0 + shapes[net.from.0].w)
            } else {
                Some(column_x[layer - 1].0)
            };
            if let Some(start) = start {
                let _ = write!(route.path, "M{start} {}H{track}", riser.enter);
            }
            let mut stops: Vec<f32> = riser.leave.clone();
            stops.push(riser.enter);
            stops.extend(riser.lane);
            let (top, low) = stops.iter().fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(*y), b.max(*y)));
            if top < low {
                let _ = write!(route.path, "M{track} {top}V{low}");
            }
            for y in &riser.leave {
                let target = net.to.iter().find(|t| layers[t.0] == layer && (pin_y(**t, true) - y).abs() < 0.1);
                let end = match target {
                    Some((block, _)) => positions[*block].0,
                    None => column_x[layer].0 + column_x[layer].1,
                };
                let _ = write!(route.path, "M{track} {y}H{end}");
            }
            if riser.leave.len() + usize::from(riser.lane.is_some() && !riser.returns) > 1 {
                let inner = stops.iter().filter(|y| **y > top && **y < low);
                route.dots.extend(inner.map(|y| [track, *y]));
                let at_edge = (riser.enter == top || riser.enter == low) && riser.leave.contains(&riser.enter);
                if at_edge {
                    route.dots.push([track, riser.enter]);
                }
            }
            route.dots.dedup();
        }
    }
    // Rückleitungen: waagerecht ganz unten entlang.
    for (index, net) in nets.iter().enumerate() {
        let of_net = || {
            channels.iter().enumerate().flat_map(move |(layer, c)| {
                c.iter().filter(move |r| r.net == index && r.lane.is_some()).map(move |r| (layer, r))
            })
        };
        let xs: Vec<f32> = of_net().map(|(layer, r)| channel_x[layer] + SIDE + r.track as f32 * TRACK).collect();
        if let (Some(lane), true) = (of_net().find_map(|(_, r)| r.lane), xs.len() > 1) {
            let left = xs.iter().copied().fold(f32::MAX, f32::min);
            let right = xs.iter().copied().fold(f32::MIN, f32::max);
            let _ = write!(routes[index].path, "M{left} {lane}H{right}");
        }
        debug_assert!(!net.to.is_empty());
    }
    let lanes = if lanes > 0 { GAP + lanes as f32 * TRACK } else { 0.0 };
    Placed { positions, routes, width: x + MARGIN, height: bottom + lanes + MARGIN }
}

/// Verteilt senkrechte Stücke auf Spuren, die sich nicht überdecken. Liefert die nötige Breite.
fn spread(channel: &mut [Riser]) -> f32 {
    let range = |r: &Riser| {
        let all = r.leave.iter().chain(r.lane.iter()).copied().chain([r.enter]);
        all.fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(y), b.max(y)))
    };
    let mut sorted: Vec<usize> = (0..channel.len()).collect();
    // Wer nach unten geht, wird von rechts nach links verteilt, das spart Kreuzungen.
    sorted.sort_by(|a, b| {
        let key = |r: &Riser| {
            let mean = r.leave.iter().sum::<f32>() / r.leave.len().max(1) as f32;
            if mean > r.enter { -r.enter } else { r.enter }
        };
        key(&channel[*a]).total_cmp(&key(&channel[*b]))
    });
    let mut tracks: Vec<Vec<(f32, f32)>> = Vec::new();
    for index in sorted {
        let (top, low) = range(&channel[index]);
        let free = |used: &Vec<(f32, f32)>| used.iter().all(|(a, b)| low + 4.0 < *a || *b + 4.0 < top);
        let track = tracks.iter().position(free).unwrap_or_else(|| {
            tracks.push(Vec::new());
            tracks.len() - 1
        });
        tracks[track].push((top, low));
        channel[index].track = track;
    }
    tracks.len().saturating_sub(1) as f32 * TRACK
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(inputs: usize, at_end: Option<bool>) -> Shape {
        let pins = |n: usize| (0..n).map(|i| 10.0 + 20.0 * i as f32).collect();
        let outputs = pins(usize::from(at_end != Some(true)));
        Shape { w: 40.0, h: 40.0, inputs: pins(inputs), outputs, at_end }
    }

    #[test]
    fn ordnet_von_links_nach_rechts() {
        let shapes = [part(0, Some(false)), part(0, Some(false)), part(2, None), part(1, Some(true))];
        let nets = [
            Net { from: (0, 0), to: vec![(2, 0)] },
            Net { from: (1, 0), to: vec![(2, 1)] },
            Net { from: (2, 0), to: vec![(3, 0)] },
        ];
        let placed = place(&shapes, &nets);
        let x: Vec<f32> = placed.positions.iter().map(|p| p.0).collect();
        assert!(x[0] == x[1] && x[1] < x[2] && x[2] < x[3], "{x:?}");
        assert!((placed.positions[0].1 - placed.positions[1].1).abs() >= 40.0);
        assert!(placed.routes.iter().all(|r| r.path.starts_with('M')));
    }

    #[test]
    fn rueckleitung_laeuft_unten_herum() {
        let shapes = [part(1, None), part(1, None), part(1, Some(true))];
        let nets = [Net { from: (0, 0), to: vec![(1, 0), (2, 0)] }, Net { from: (1, 0), to: vec![(0, 0)] }];
        let placed = place(&shapes, &nets);
        let blocks = placed.positions.iter().map(|p| p.1 + 40.0).fold(0.0, f32::max);
        assert!(placed.height > blocks + GAP);
    }
}
