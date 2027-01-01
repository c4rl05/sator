//! Structures that grow from a kit of pieces, such as pipes, scaffolds and fences.
//!
//! Each piece is a point: `name` says which one it is, `P` and `orient` where it stands. Pieces
//! join at their sockets, and never overlap.

use crate::{Attribute, Error, Field, Geometry, Level, Meaning, Values, math};
use std::collections::BTreeSet;

/// Boxes closer than this only touch, which is allowed.
const TOUCH: f64 = 1e-4;

/// The most places along one rail.
const MOST_PLACES: u32 = 10_000;

/// The most points where one solid is checked.
const MOST_CHECKS: u32 = 100_000;

/// A box, in the space of its piece.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    pub center: [f32; 3],
    pub size: [f32; 3],
}

/// Where a piece joins others. Several sockets can share a name.
///
/// Two joined sockets look at each other: their `out` are opposite, and their `up` the same.
#[derive(Clone, Debug, PartialEq)]
pub struct Socket {
    pub name: String,
    pub at: [f32; 3],
    /// Away from the piece.
    pub out: [f32; 3],
    /// Square to `out`.
    pub up: [f32; 3],
    /// 0 is a single place. Otherwise it is a rail this long, centered on `at`, that runs along
    /// `up` × `out` and where pieces can join anywhere.
    pub length: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Piece {
    pub name: String,
    /// What it fills.
    pub solid: Vec<Solid>,
    /// What has to stay empty around it, such as the room a door needs to open. Two pieces cannot
    /// share it.
    pub clearance: Vec<Solid>,
    pub sockets: Vec<Socket>,
}

/// A piece to join, by one of its sockets.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub piece: String,
    /// The first socket of the piece with this name.
    pub socket: String,
    /// The ways it can be turned about the join, in degrees, counterclockwise from outside.
    pub turns: Vec<f64>,
    /// How often it is tried first, compared with the others. 0 is never.
    pub weight: f64,
}

/// Where along a rail pieces join.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Along {
    Middle,
    /// As many as fit at this distance, centered.
    Every(f64),
    /// This many random places.
    Random(u32),
}

/// What can join the sockets of one name.
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    /// The name of the sockets.
    pub from: String,
    pub along: Along,
    /// How many of the places are used: none at 0 or below, and all at 1 or above. It can read
    /// the position of the place, `P`, and `N`, which is where its socket looks. It can be random
    /// too, and then it is another number at each place.
    pub chance: Field,
    /// Tried in random order until one fits.
    pub places: Vec<Place>,
}

/// How a structure grows.
#[derive(Clone, Debug, PartialEq)]
pub struct Growth {
    pub seed: u32,
    /// A socket follows the rule with its name, and stays empty if there is none.
    pub rules: Vec<Rule>,
    /// The most pieces to add.
    pub most: usize,
    /// How many times the pieces that were just added get pieces of their own. 1 only adds to what
    /// there was.
    pub generations: u32,
    /// How many pieces can be taken back at a dead end, to try another way. A piece is one when
    /// something could have joined it and nothing fits. 0 leaves it there.
    pub retreat: u32,
    /// The pieces to grow from, as a field on points that is not 0. All of them if there is none.
    pub from: Option<Field>,
    /// Where pieces can be, as a field that is not 0. It is checked at points all over each solid
    /// and clearance, and has to hold at every one. It can read their position, `P`, and `N`, which is where the piece
    /// leaves the one it joins. If it is random, each place gets one number for the whole piece.
    pub within: Option<Field>,
    /// The most distance between the points where `within` is checked, along each side of a solid.
    /// A smaller one is slower. Something to avoid that is thinner than this can be missed, and a
    /// corner or a round shape can be cut by a part of it.
    pub step: f64,
}

type V3 = [f64; 3];

fn add(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] + b[i])
}

fn sub(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] - b[i])
}

fn scale(a: V3, by: f64) -> V3 {
    a.map(|x| x * by)
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// Where something is and how it is turned, as the directions of its axes.
#[derive(Clone, Copy)]
struct Pose {
    at: V3,
    axes: [V3; 3],
}

impl Pose {
    fn from_quaternion(at: V3, q: [f64; 4]) -> Self {
        let length = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
        let [x, y, z, w] = if length > 0.0 { q.map(|v| v / length) } else { [0.0, 0.0, 0.0, 1.0] };
        let axes = [
            [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + z * w), 2.0 * (x * z - y * w)],
            [2.0 * (x * y - z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + x * w)],
            [2.0 * (x * z + y * w), 2.0 * (y * z - x * w), 1.0 - 2.0 * (x * x + y * y)],
        ];
        Self { at, axes }
    }

    fn quaternion(&self) -> [f64; 4] {
        let [x, y, z] = self.axes;
        let trace = x[0] + y[1] + z[2];
        let q = if trace > 0.0 {
            [y[2] - z[1], z[0] - x[2], x[1] - y[0], 1.0 + trace]
        } else if x[0] >= y[1] && x[0] >= z[2] {
            [1.0 + x[0] - y[1] - z[2], x[1] + y[0], z[0] + x[2], y[2] - z[1]]
        } else if y[1] >= z[2] {
            [x[1] + y[0], 1.0 + y[1] - x[0] - z[2], y[2] + z[1], z[0] - x[2]]
        } else {
            [z[0] + x[2], y[2] + z[1], 1.0 + z[2] - x[0] - y[1], x[1] - y[0]]
        };
        let length = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
        q.map(|v| v / length)
    }

    fn turn(&self, v: V3) -> V3 {
        add(add(scale(self.axes[0], v[0]), scale(self.axes[1], v[1])), scale(self.axes[2], v[2]))
    }

    fn apply(&self, v: V3) -> V3 {
        add(self.at, self.turn(v))
    }
}

/// A socket with its directions checked: along, up and out.
struct Frame {
    at: V3,
    axes: [V3; 3],
}

/// A solid or clearance in the space of everything.
struct Block {
    center: V3,
    half: V3,
    axes: [V3; 3],
    /// Half of the box around it with straight sides.
    around: V3,
}

impl Block {
    fn new(solid: &Solid, pose: &Pose) -> Self {
        let half = solid.size.map(|s| f64::from(s).abs() * 0.5);
        let around = std::array::from_fn(|i| (0..3).map(|k| pose.axes[k][i].abs() * half[k]).sum());
        Self { center: pose.apply(solid.center.map(f64::from)), half, axes: pose.axes, around }
    }

    /// Whether they share more than `touch`.
    fn overlaps(&self, other: &Block, touch: f64) -> bool {
        let apart = sub(other.center, self.center);
        if (0..3).any(|i| apart[i].abs() > self.around[i] + other.around[i] - touch) {
            return false;
        }
        // They are apart if there is a direction along which they are.
        let separates = |axis: V3| {
            let length = dot(axis, axis).sqrt();
            let reach = |block: &Block| (0..3).map(|k| dot(block.axes[k], axis).abs() * block.half[k]).sum::<f64>();
            length > 1e-6 && dot(apart, axis).abs() > reach(self) + reach(other) - touch * length
        };
        let faces = self.axes.into_iter().chain(other.axes);
        let edges = self.axes.into_iter().flat_map(|a| other.axes.map(|b| cross(a, b)));
        !faces.chain(edges).any(separates)
    }
}

fn blocks(piece: &Piece, pose: &Pose) -> Vec<Block> {
    piece.solid.iter().chain(&piece.clearance).map(|solid| Block::new(solid, pose)).collect()
}

/// A way to join a piece, ready to try.
struct Choice<'a> {
    piece: usize,
    frame: &'a Frame,
    turn: f64,
    weight: f64,
}

/// A place where a piece can join another.
#[derive(Clone, Copy)]
struct Spot {
    end: usize,
    socket: usize,
    along: f64,
    rule: usize,
    seed: u32,
}

struct Standing {
    piece: usize,
    pose: Pose,
    /// What its randomness follows: its `id`, or its number if there are none.
    id: u32,
    /// Where it joined, and how many choices have been tried there. None if it was there before.
    joined: Option<(Spot, usize)>,
    carries: usize,
    is_gone: bool,
}

struct Structure<'a> {
    kit: &'a [Piece],
    frames: &'a [Vec<Frame>],
    growth: &'a Growth,
    rules: Vec<Vec<Choice<'a>>>,
    standing: Vec<Standing>,
    /// What they fill, with the number of each.
    filled: Vec<(usize, Block)>,
    /// The ids in use, if the pieces have them.
    ids: Option<BTreeSet<u32>>,
}

impl Structure<'_> {
    fn fill(&mut self, number: usize) {
        let Standing { piece, pose, .. } = &self.standing[number];
        self.filled.extend(blocks(&self.kit[*piece], pose).into_iter().map(|block| (number, block)));
    }

    /// Every socket of some pieces that can take another, in random order, so that no side is favored.
    fn spots(&self, ends: &[usize]) -> Result<Vec<Spot>, Error> {
        let mut all: Vec<Vec<Spot>> = self.growth.rules.iter().map(|_| Vec::new()).collect();
        for &end in ends {
            for (number, socket) in self.kit[self.standing[end].piece].sockets.iter().enumerate() {
                let Some(rule) = self.growth.rules.iter().position(|rule| rule.from == socket.name) else { continue };
                let about = &self.growth.rules[rule];
                let seed = |spot: u32| math::hash(&[self.growth.seed, self.standing[end].id, number as u32, spot]);
                for (i, along) in places_along(about.along, f64::from(socket.length), &seed).into_iter().enumerate() {
                    all[rule].push(Spot { end, socket: number, along, rule, seed: seed(i as u32) });
                }
            }
        }
        let mut spots = Vec::new();
        for (rule, all) in self.growth.rules.iter().zip(all) {
            let chances = self.chances(rule, &all)?;
            let used = all.into_iter().zip(chances).filter(|(spot, chance)| math::unit(math::hash(&[spot.seed, 1])) < *chance);
            spots.extend(used.map(|(spot, _)| spot));
        }
        spots.sort_by_key(|spot| (math::hash(&[spot.seed, 2]), spot.end, spot.socket));
        Ok(spots)
    }

    fn chances(&self, rule: &Rule, spots: &[Spot]) -> Result<Vec<f64>, Error> {
        let places: Vec<(V3, V3)> = spots.iter().map(|&spot| self.place(spot)).map(|(at, _, out)| (at, out)).collect();
        let places = places_geometry(&places, spots.iter().map(|spot| spot.seed as i32).collect())?;
        let chances = rule.chance.evaluate(&places, Level::Point)?;
        if chances.size != 1 {
            return Err(Error::ChanceSize { from: rule.from.clone(), size: chances.size });
        }
        if let Some(i) = chances.values.iter().position(|chance| chance.is_nan()) {
            let at = std::array::from_fn(|k| places.positions()[i * 3 + k]);
            return Err(Error::InvalidChance { from: rule.from.clone(), at });
        }
        Ok(chances.values)
    }

    /// Where something joins, and the directions up and out there.
    fn place(&self, spot: Spot) -> (V3, V3, V3) {
        let end = &self.standing[spot.end];
        let socket = &self.frames[end.piece][spot.socket];
        let at = end.pose.apply(add(socket.at, scale(socket.axes[0], spot.along)));
        let [_, up, out] = socket.axes.map(|axis| end.pose.turn(axis));
        (at, up, out)
    }

    /// Joins the first choice that fits, after those that were tried. Returns its number.
    fn join(&mut self, spot: Spot, tried: usize) -> Result<Option<usize>, Error> {
        let (at, up, out) = self.place(spot);
        for (i, choice) in shuffled(&self.rules[spot.rule], spot.seed).enumerate().skip(tried) {
            let pose = joined(at, up, out, choice);
            let added = blocks(&self.kit[choice.piece], &pose);
            if added.iter().any(|a| self.filled.iter().any(|(_, b)| a.overlaps(b, TOUCH))) {
                continue;
            }
            if let Some(within) = &self.growth.within
                && !is_within(self.growth, within, &added, out, spot.seed as i32)?
            {
                continue;
            }
            let (number, piece) = (self.standing.len(), choice.piece);
            let id = match &mut self.ids {
                Some(ids) => {
                    let mut id = math::hash(&[spot.seed, 3]);
                    while !ids.insert(id) {
                        id = math::hash(&[id, 3]);
                    }
                    id
                }
                None => number as u32,
            };
            self.standing.push(Standing { piece, pose, id, joined: Some((spot, i + 1)), carries: 0, is_gone: false });
            self.standing[spot.end].carries += 1;
            self.filled.extend(added.into_iter().map(|block| (number, block)));
            return Ok(Some(number));
        }
        Ok(None)
    }

    /// Takes back a piece that leads nowhere, and those before it if needed, until another way is
    /// found. Leaves them if there is none.
    fn retreat(&mut self, mut end: usize) -> Result<Option<usize>, Error> {
        let mut gone = Vec::new();
        for _ in 0..self.growth.retreat {
            let Some((spot, tried)) = self.standing[end].joined.filter(|_| self.standing[end].carries == 0) else { break };
            self.standing[end].is_gone = true;
            self.standing[spot.end].carries -= 1;
            self.filled.retain(|(number, _)| *number != end);
            gone.push(end);
            if let Some(other) = self.join(spot, tried)? {
                return Ok(Some(other));
            }
            end = spot.end;
        }
        for number in gone {
            self.standing[number].is_gone = false;
            let (spot, _) = self.standing[number].joined.expect("only what was joined is taken back");
            self.standing[spot.end].carries += 1;
            self.fill(number);
        }
        Ok(None)
    }
}

/// Adds pieces to the sockets of the ones there are, then to the sockets of those, until nothing
/// else fits. What was there does not change, and cannot overlap either.
///
/// With an `id` for each piece, the structure does not depend on the order of the pieces, and the
/// new ones get an `id` too.
pub fn grow(geometry: &Geometry, kit: &[Piece], growth: &Growth) -> Result<Geometry, Error> {
    check_kit(kit)?;
    if growth.within.is_some() {
        check_step(kit, growth.step)?;
    }
    let frames = kit.iter().map(frames).collect::<Result<Vec<_>, _>>()?;
    for (i, rule) in growth.rules.iter().enumerate() {
        if growth.rules[..i].iter().any(|other| other.from == rule.from) {
            return Err(Error::DuplicateRule { from: rule.from.clone() });
        }
    }
    let rules = growth.rules.iter().map(|rule| choices(rule, kit, &frames)).collect::<Result<Vec<_>, _>>()?;
    let pieces = piece_names(geometry)?.iter().map(|name| number_of(kit, name)).collect::<Result<Vec<_>, _>>()?;
    let ids = geometry.ids(Level::Point);
    let id = |number: usize| ids.map_or(number as u32, |ids| ids[number] as u32);
    let standing = pieces.into_iter().zip(poses(geometry)?).enumerate().map(|(number, (piece, pose))| {
        Standing { piece, pose, id: id(number), joined: None, carries: 0, is_gone: false }
    });
    let standing = standing.collect();
    let used = ids.map(|ids| ids.iter().map(|&id| id as u32).collect());
    let mut structure = Structure { kit, frames: &frames, growth, rules, standing, filled: Vec::new(), ids: used };

    let first = structure.standing.len();
    (0..first).for_each(|number| structure.fill(number));
    check_start(&structure)?;
    let mut ends: Vec<usize> = (0..first).collect();
    ends.sort_by_key(|&end| id(end));
    if let Some(from) = &growth.from {
        let from = selection(from, geometry)?;
        ends.retain(|&i| from[i]);
    }
    let mut added = 0;
    for _ in 0..growth.generations {
        let spots = structure.spots(&ends)?;
        let mut next = Vec::new();
        for &spot in &spots {
            if added == growth.most {
                break;
            }
            if let Some(number) = structure.join(spot, 0)? {
                next.push(number);
                added += 1;
            }
        }
        if added < growth.most {
            ends.retain(|&end| spots.iter().any(|spot| spot.end == end));
            for &end in &ends {
                if structure.standing[end].carries == 0 {
                    next.extend(structure.retreat(end)?);
                }
            }
            added = structure.standing[first..].iter().filter(|standing| !standing.is_gone).count();
        }
        ends = next;
        if ends.is_empty() {
            break;
        }
    }

    let standing = || structure.standing.iter().filter(|standing| !standing.is_gone);
    let mut result = geometry.clone();
    result.add_points(&standing().skip(first).map(|s| s.pose.at.map(|x| x as f32)).collect::<Vec<_>>());
    let orient = standing().flat_map(|s| s.pose.quaternion()).map(|x| x as f32).collect();
    result.set_attribute(Level::Point, "orient", Attribute::new(4, Values::Float(orient))?.with_meaning(Meaning::Quaternion))?;
    if let Some(old) = geometry.attribute(Level::Point, "id").filter(|_| ids.is_some()) {
        let ids = Attribute::new(1, Values::Int(standing().map(|s| s.id as i32).collect()))?;
        result.set_attribute(Level::Point, "id", ids.with_meaning(old.meaning()).with_default(old.default().clone())?)?;
    }
    let names = standing().map(|s| kit[s.piece].name.clone()).collect();
    result.set_attribute(Level::Point, "name", Attribute::new(1, Values::String(names))?)?;
    Ok(result)
}

fn check_kit(kit: &[Piece]) -> Result<(), Error> {
    let finite = |numbers: &[f32]| numbers.iter().all(|x| x.is_finite());
    for (i, piece) in kit.iter().enumerate() {
        if kit[..i].iter().any(|other| other.name == piece.name) {
            return Err(Error::DuplicatePiece { name: piece.name.clone() });
        }
        for solid in piece.solid.iter().chain(&piece.clearance) {
            if !finite(&solid.center) || !finite(&solid.size) || solid.size.iter().any(|&size| size < 0.0) {
                return Err(Error::InvalidSolid { piece: piece.name.clone(), size: solid.size });
            }
        }
        for Socket { name, at, length, .. } in &piece.sockets {
            if !finite(at) || !finite(&[*length]) || *length < 0.0 {
                return Err(Error::InvalidSocket { piece: piece.name.clone(), socket: name.clone(), length: *length });
            }
        }
    }
    Ok(())
}

fn check_step(kit: &[Piece], step: f64) -> Result<(), Error> {
    if !(step.is_finite() && step > 0.0) {
        return Err(Error::InvalidStep { value: step });
    }
    for piece in kit {
        for solid in piece.solid.iter().chain(&piece.clearance) {
            let checks = parts(solid.size.map(|size| f64::from(size) * 0.5), step).iter().map(|parts| parts + 1.0).product();
            if checks > f64::from(MOST_CHECKS) {
                return Err(Error::TooManyChecks { piece: piece.name.clone(), checks, most: MOST_CHECKS });
            }
        }
    }
    Ok(())
}

/// Checks that the pieces to grow from do not overlap each other.
fn check_start(structure: &Structure) -> Result<(), Error> {
    let largest = structure.standing.iter().flat_map(|s| s.pose.at).fold(0.0, |most: f64, x| most.max(x.abs()));
    // Positions have 32 bits, so pieces that touch can share a little after they are rounded.
    let touch = TOUCH * 10.0 + largest * f64::from(f32::EPSILON) * 4.0;
    let side = |block: &Block, sign: f64| block.center[0] + sign * block.around[0];
    let mut filled: Vec<&(usize, Block)> = structure.filled.iter().collect();
    filled.sort_by(|(i, a), (j, b)| side(a, -1.0).total_cmp(&side(b, -1.0)).then(i.cmp(j)));
    for (i, (first, a)) in filled.iter().enumerate() {
        // The rest start after this one ends.
        for (second, b) in filled[i + 1..].iter().take_while(|(_, b)| side(b, -1.0) < side(a, 1.0)) {
            if first != second && a.overlaps(b, touch) {
                return Err(Error::PiecesOverlap { first: *first.min(second), second: *first.max(second) });
            }
        }
    }
    Ok(())
}

/// Where a piece stands when one of its sockets joins another.
fn joined(at: V3, up: V3, out: V3, choice: &Choice) -> Pose {
    let angle = choice.turn.to_radians();
    let up = add(scale(up, math::cos(angle)), scale(cross(out, up), math::sin(angle)));
    let out = scale(out, -1.0);
    let to = [cross(up, out), up, out];
    let from = &choice.frame.axes;
    // From the axes of its socket to those of the other.
    let axes = std::array::from_fn(|i| {
        add(add(scale(to[0], from[0][i]), scale(to[1], from[1][i])), scale(to[2], from[2][i]))
    });
    let turned = Pose { at: [0.0; 3], axes };
    Pose { at: sub(at, turned.turn(choice.frame.at)), axes }
}

/// How many parts each side of a solid is divided into, to check it. The middle is always checked.
fn parts(half: V3, step: f64) -> V3 {
    half.map(|half| (half / step - 1e-6).ceil().max(1.0) * 2.0)
}

fn is_within(growth: &Growth, field: &Field, blocks: &[Block], out: V3, id: i32) -> Result<bool, Error> {
    let mut points: Vec<(V3, V3)> = Vec::new();
    for block in blocks {
        // What only touches the limit is within it.
        let half = block.half.map(|half| (half - TOUCH).max(0.0));
        let parts = parts(block.half, growth.step);
        let along = |k: usize, i: u32| scale(block.axes[k], half[k] * (f64::from(i) / parts[k] * 2.0 - 1.0));
        for z in 0..=parts[2] as u32 {
            for y in 0..=parts[1] as u32 {
                let row = add(block.center, add(along(1, y), along(2, z)));
                points.extend((0..=parts[0] as u32).map(|x| (add(row, along(0, x)), out)));
            }
        }
    }
    // Random numbers are the same everywhere in a piece, and different for each place.
    let geometry = places_geometry(&points, vec![id; points.len()])?;
    Ok(selection(field, &geometry)?.iter().all(|&yes| yes))
}

/// What the fields of a growth can read: some points, with the direction of a socket at each.
fn places_geometry(places: &[(V3, V3)], ids: Vec<i32>) -> Result<Geometry, Error> {
    let mut geometry = Geometry::from_points(places.iter().map(|(at, _)| at.map(|x| x as f32)).collect());
    let normals = places.iter().flat_map(|(_, out)| out.map(|x| x as f32)).collect();
    geometry.set_attribute(Level::Point, "N", Attribute::new(3, Values::Float(normals))?.with_meaning(Meaning::Normal))?;
    geometry.set_attribute(Level::Point, "id", Attribute::new(1, Values::Int(ids))?)?;
    Ok(geometry)
}

/// The points where a field is not 0.
fn selection(field: &Field, geometry: &Geometry) -> Result<Vec<bool>, Error> {
    let column = field.evaluate(geometry, Level::Point)?;
    if column.size != 1 {
        return Err(Error::SelectionSize { size: column.size });
    }
    Ok(column.values.iter().map(|&x| x != 0.0).collect())
}

/// How far from the middle of a rail each place is.
fn places_along(along: Along, length: f64, seed: &impl Fn(u32) -> u32) -> Vec<f64> {
    match along {
        _ if length <= 0.0 => vec![0.0],
        Along::Middle => vec![0.0],
        Along::Every(distance) => {
            let steps = (length / distance + 1e-6).floor();
            (0..=steps as u32).map(|i| (f64::from(i) - steps * 0.5) * distance).collect()
        }
        Along::Random(count) => (0..count).map(|i| (math::unit(math::hash(&[seed(i), 0])) - 0.5) * length).collect(),
    }
}

/// The choices in random order, those with more weight more often first.
fn shuffled<'a>(choices: &'a [Choice<'a>], seed: u32) -> impl Iterator<Item = &'a Choice<'a>> {
    let mut left: Vec<&Choice> = choices.iter().filter(|choice| choice.weight > 0.0).collect();
    let mut draw = 3;
    std::iter::from_fn(move || {
        draw += 1;
        let total: f64 = left.iter().map(|choice| choice.weight).sum();
        let mut at = math::unit(math::hash(&[seed, draw])) * total;
        let chosen = left.iter().position(|choice| {
            at -= choice.weight;
            at < 0.0
        });
        let last = left.len().checked_sub(1)?;
        Some(left.remove(chosen.unwrap_or(last)))
    })
}

fn choices<'a>(rule: &Rule, kit: &[Piece], frames: &'a [Vec<Frame>]) -> Result<Vec<Choice<'a>>, Error> {
    if !kit.iter().flat_map(|piece| &piece.sockets).any(|socket| socket.name == rule.from) {
        let mut available: Vec<String> = kit.iter().flat_map(|piece| &piece.sockets).map(|socket| socket.name.clone()).collect();
        available.sort();
        available.dedup();
        return Err(Error::MissingSocket { name: rule.from.clone(), piece: None, available });
    }
    if let Along::Every(distance) = rule.along
        && !(distance.is_finite() && distance > 0.0)
    {
        return Err(Error::InvalidDistance { value: distance });
    }
    let rails = kit.iter().flat_map(|piece| &piece.sockets).filter(|socket| socket.name == rule.from);
    for socket in rails.filter(|socket| socket.length > 0.0) {
        let places = match rule.along {
            Along::Middle => 1.0,
            Along::Every(distance) => (f64::from(socket.length) / distance).floor() + 1.0,
            Along::Random(count) => f64::from(count),
        };
        if places > f64::from(MOST_PLACES) {
            return Err(Error::TooManyPlaces { socket: rule.from.clone(), places, most: MOST_PLACES });
        }
    }
    let mut choices = Vec::new();
    for place in &rule.places {
        let piece = number_of(kit, &place.piece)?;
        let sockets = &kit[piece].sockets;
        let socket = sockets.iter().position(|socket| socket.name == place.socket).ok_or_else(|| Error::MissingSocket {
            name: place.socket.clone(),
            piece: Some(place.piece.clone()),
            available: sockets.iter().map(|socket| socket.name.clone()).collect(),
        })?;
        let name = || place.piece.clone();
        if place.turns.is_empty() {
            return Err(Error::NoTurns { piece: name() });
        }
        if let Some(&value) = place.turns.iter().find(|turn| !turn.is_finite()) {
            return Err(Error::InvalidTurn { piece: name(), value });
        }
        if !place.weight.is_finite() || place.weight < 0.0 {
            return Err(Error::InvalidWeight { piece: name(), value: place.weight });
        }
        let weight = place.weight / place.turns.len() as f64;
        choices.extend(place.turns.iter().map(|&turn| Choice { piece, frame: &frames[piece][socket], turn, weight }));
    }
    Ok(choices)
}

fn number_of(kit: &[Piece], name: &str) -> Result<usize, Error> {
    kit.iter().position(|piece| piece.name == name).ok_or_else(|| Error::MissingPiece {
        name: name.into(),
        available: kit.iter().map(|piece| piece.name.clone()).collect(),
    })
}

fn frames(piece: &Piece) -> Result<Vec<Frame>, Error> {
    let frame = |socket: &Socket| {
        let unit = |v: V3| {
            let length = dot(v, v).sqrt();
            (length > 1e-6).then(|| scale(v, 1.0 / length))
        };
        let (out, up) = (socket.out.map(f64::from), socket.up.map(f64::from));
        let parallel = || Error::SocketDirections { piece: piece.name.clone(), socket: socket.name.clone() };
        let out = unit(out).ok_or_else(parallel)?;
        let along = unit(cross(up, out)).ok_or_else(parallel)?;
        Ok(Frame { at: socket.at.map(f64::from), axes: [along, cross(out, along), out] })
    };
    piece.sockets.iter().map(frame).collect()
}

fn piece_names(geometry: &Geometry) -> Result<Vec<String>, Error> {
    let count = geometry.count(Level::Point);
    if count == 0 {
        return Ok(Vec::new());
    }
    let name = geometry.attribute(Level::Point, "name").filter(|name| name.size() == 1 && !name.is_array());
    Ok(name.and_then(Attribute::strings).ok_or(Error::UnnamedPieces)?.to_vec())
}

/// Points without `orient`, or where it is 0, are not turned.
fn poses(geometry: &Geometry) -> Result<Vec<Pose>, Error> {
    let finite = |name, numbers: &[f32], size| match numbers.iter().position(|x| !x.is_finite()) {
        Some(i) => Err(Error::NotFinite { name, number: i / size }),
        None => Ok(()),
    };
    finite("P", geometry.positions(), 3)?;
    let places = geometry.positions().chunks_exact(3).map(|p| [p[0], p[1], p[2]].map(f64::from));
    let Some(orient) = geometry.attribute(Level::Point, "orient") else {
        return Ok(places.map(|at| Pose::from_quaternion(at, [0.0, 0.0, 0.0, 1.0])).collect());
    };
    let quaternions = orient.floats().filter(|_| orient.size() == 4 && !orient.is_array());
    let quaternions = quaternions.ok_or(Error::InvalidOrient { size: orient.size(), holds: orient.holds() })?;
    finite("orient", quaternions, 4)?;
    let quaternions = quaternions.chunks_exact(4).map(|q| [q[0], q[1], q[2], q[3]].map(f64::from));
    Ok(places.zip(quaternions).map(|(at, q)| Pose::from_quaternion(at, q)).collect())
}
