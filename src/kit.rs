//! Structures that grow from a kit of pieces, such as pipes, scaffolds and fences.
//!
//! Each piece is a point: `name` says which one it is, `P` and `orient` where it stands. Pieces
//! join at their sockets, and never overlap.
//!
//! ```
//! use sator::kit::{Along, Choice, Growth, Piece, Rule, Socket, Solid, grow};
//! use sator::{Attribute, Error, Geometry, Level, Values};
//!
//! fn main() -> Result<(), Error> {
//!     // A pipe along X. Its sockets are on its ends, and look away from it.
//!     let socket = |name: &str, x: f32, out: f32| Socket {
//!         name: name.into(),
//!         at: [x, 0.0, 0.0],
//!         out: [out, 0.0, 0.0],
//!         up: [0.0, 1.0, 0.0],
//!         length: 0.0,
//!     };
//!     let pipe = Piece {
//!         name: "pipe".into(),
//!         solid: vec![Solid { center: [1.0, 0.0, 0.0], size: [2.0, 0.5, 0.5] }],
//!         sockets: vec![socket("start", 0.0, -1.0), socket("end", 2.0, 1.0)],
//!         ..Default::default()
//!     };
//!     // The end of a pipe joins the start of another.
//!     let choice = Choice { piece: "pipe".into(), socket: "start".into(), turns: vec![0.0], weight: 1.0 };
//!     let rule = Rule { from: "end".into(), along: Along::Middle, chance: 1.0.into(), choices: vec![choice] };
//!     let growth = Growth {
//!         seed: 1,
//!         rules: vec![rule],
//!         most: 100,
//!         generations: 9,
//!         retreat: 0,
//!         from: None,
//!         within: None,
//!         inherit: vec![],
//!     };
//!
//!     // It grows from a point that says which piece stands there.
//!     let mut first = Geometry::from_points(vec![[0.0; 3]]);
//!     first.set_attribute(Level::Point, "name", Attribute::new(1, Values::String(vec!["pipe".into()]))?)?;
//!     let (pipes, report) = grow(&first, &[pipe], &growth)?;
//!     assert_eq!(pipes.count(Level::Point), 10);
//!     // Why there are no more, and what did not fit.
//!     println!("{report}");
//!     Ok(())
//! }
//! ```

use crate::space::{Pose, V3, add, cross, dot, length, names, orients, positions, scale, sub, unit};
use crate::{Attribute, Error, Field, Geometry, Level, Values, math};
use std::collections::{BTreeMap, BTreeSet};

mod hang;
mod report;
pub use hang::{Hanging, hang};
pub use report::{GrowthReport, HangingReport, Misses, RuleReport, Stopped};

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

/// A piece that a rule can choose, and how it joins.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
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
    pub choices: Vec<Choice>,
}

/// Where things can be.
#[derive(Clone, Debug, PartialEq)]
pub struct Within {
    /// Not 0 where they can be. It can read the position, `P`.
    pub field: Field,
    /// The most distance between the points where the field is checked. A smaller one is slower.
    /// Something to avoid that is thinner than this can be missed, and a corner or a round shape
    /// can be cut by a part of it. So it is usually the width of the thinnest thing to avoid.
    pub step: f64,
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
    /// Where pieces can be, or anywhere if there is none. It is checked all over each solid and
    /// clearance, and has to hold at every point. It can also read `N`, which is where the piece
    /// leaves the one it joins. If it is random, each place gets one number for the whole piece.
    pub within: Option<Within>,
    /// The names of point attributes that a new piece takes from the one it joins, such as the
    /// number of its structure. The others get their default.
    pub inherit: Vec<String>,
}

/// A solid or clearance in the space of everything.
struct Block {
    center: V3,
    half: V3,
    axes: [V3; 3],
    /// Half of the box around it with straight sides.
    around: V3,
    /// How much of it can be shared when it only touches another.
    touch: f64,
}

impl Block {
    fn new(solid: &Solid, pose: &Pose) -> Self {
        let half = solid.size.map(|s| f64::from(s).abs() * 0.5);
        let around = std::array::from_fn(|i| (0..3).map(|k| pose.axes[k][i].abs() * half[k]).sum());
        let center = pose.apply(solid.center.map(f64::from));
        // Positions have 32 bits, so far away this is more than the rounding of two of them. It
        // stays a small part of the box, or boxes on top of each other would only touch.
        let rounding = furthest(center) * f64::from(f32::EPSILON) * 2.0;
        let thinnest = half.into_iter().fold(f64::MAX, f64::min) * 2.0;
        let touch = rounding.min(thinnest * 0.25).max(TOUCH);
        Self { center, half, axes: pose.axes, around, touch }
    }

    /// Whether they share more than `touch`.
    fn overlaps(&self, other: &Block, touch: f64) -> bool {
        let apart = sub(other.center, self.center);
        if (0..3).any(|i| apart[i].abs() > self.around[i] + other.around[i] - touch) {
            return false;
        }
        // They are apart if there is a direction along which they are.
        let separates = |axis: V3| {
            let length = length(axis);
            let reach = |block: &Block| (0..3).map(|k| dot(block.axes[k], axis).abs() * block.half[k]).sum::<f64>();
            length > 1e-6 && dot(apart, axis).abs() > reach(self) + reach(other) - touch * length
        };
        let faces = self.axes.into_iter().chain(other.axes);
        let edges = self.axes.into_iter().flat_map(|a| other.axes.map(|b| cross(a, b)));
        !faces.chain(edges).any(separates)
    }
}

/// Blocks by the cell where their center is, each with the number of its piece. A cell is as large
/// as the largest block, so those that meet are in the same cell or in two that touch.
struct Filled {
    side: f64,
    cells: BTreeMap<[i64; 3], Vec<(usize, Block)>>,
}

impl Filled {
    fn new(kit: &[Piece]) -> Self {
        let solids = kit.iter().flat_map(|piece| piece.solid.iter().chain(&piece.clearance));
        let largest = solids.map(|solid| length(solid.size.map(f64::from))).fold(0.0, f64::max);
        Self { side: largest * 1.001 + TOUCH, cells: BTreeMap::new() }
    }

    fn cell(&self, block: &Block) -> [i64; 3] {
        // Far enough from the limit of whole numbers to have cells on both sides.
        block.center.map(|x| (x / self.side).floor().clamp(-1e18, 1e18) as i64)
    }

    fn add(&mut self, number: usize, blocks: Vec<Block>) {
        for block in blocks {
            self.cells.entry(self.cell(&block)).or_default().push((number, block));
        }
    }

    fn remove(&mut self, number: usize, blocks: &[Block]) {
        for block in blocks {
            if let Some(cell) = self.cells.get_mut(&self.cell(block)) {
                cell.retain(|(other, _)| *other != number);
            }
        }
    }

    fn overlaps(&self, block: &Block) -> bool {
        let [x, y, z] = self.cell(block);
        (x - 1..=x + 1).flat_map(|x| (y - 1..=y + 1).map(move |y| [x, y])).any(|[x, y]| {
            let row = self.cells.range([x, y, z - 1]..=[x, y, z + 1]);
            row.flat_map(|(_, blocks)| blocks).any(|(_, other)| block.overlaps(other, block.touch.min(other.touch)))
        })
    }

    fn iter(&self) -> impl Iterator<Item = &(usize, Block)> {
        self.cells.values().flatten()
    }
}

/// The most that a place is from 0 along an axis.
fn furthest(at: V3) -> f64 {
    at.into_iter().fold(0.0, |most, x| most.max(x.abs()))
}

fn blocks(piece: &Piece, pose: &Pose) -> Vec<Block> {
    piece.solid.iter().chain(&piece.clearance).map(|solid| Block::new(solid, pose)).collect()
}

/// The sockets with one name, and which of their places are used.
struct Joints<'a> {
    from: &'a str,
    along: Along,
    chance: &'a Field,
}

/// A way to join a piece, ready to try.
struct Way {
    piece: usize,
    /// The socket it joins with.
    frame: Pose,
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
    /// The number of the piece that it started from, which can be itself.
    root: u32,
    pose: Pose,
    /// What its randomness follows: its `id`, or its number if there are none.
    id: u32,
    /// Where it joined, and how many ways have been tried there. None if it was there before.
    joined: Option<(Spot, usize)>,
    carries: usize,
    is_gone: bool,
}

struct Structure<'a> {
    kit: &'a [Piece],
    /// The sockets of each piece of the kit. Their axes are along, up and out.
    frames: Vec<Vec<Pose>>,
    standing: Vec<Standing>,
    filled: Filled,
    /// The ids in use, if the pieces have them.
    ids: Option<BTreeSet<u32>>,
}

impl Structure<'_> {
    fn blocks(&self, number: usize) -> Vec<Block> {
        let Standing { piece, pose, .. } = &self.standing[number];
        blocks(&self.kit[*piece], pose)
    }

    fn fill(&mut self, number: usize) {
        self.filled.add(number, self.blocks(number));
    }

    /// Every socket of some pieces that can take another, in random order, so that no side is
    /// favored. Also how many there were for each of the joints before the chance left some out.
    fn spots(&self, seed: u32, joints: &[Joints], ends: &[usize]) -> Result<(Vec<Spot>, Vec<usize>), Error> {
        let mut all: Vec<Vec<Spot>> = joints.iter().map(|_| Vec::new()).collect();
        for &end in ends {
            for (number, socket) in self.kit[self.standing[end].piece].sockets.iter().enumerate() {
                let Some(rule) = joints.iter().position(|joints| joints.from == socket.name) else { continue };
                let seed = |spot: u32| math::hash(&[seed, self.standing[end].id, number as u32, spot]);
                for (i, along) in places_along(joints[rule].along, f64::from(socket.length), &seed).into_iter().enumerate() {
                    all[rule].push(Spot { end, socket: number, along, rule, seed: seed(i as u32) });
                }
            }
        }
        let counts = all.iter().map(Vec::len).collect();
        let mut spots = Vec::new();
        for (joints, all) in joints.iter().zip(all) {
            let chances = self.chances(joints, &all)?;
            let used = all.into_iter().zip(chances).filter(|(spot, chance)| math::unit(math::hash(&[spot.seed, 1])) < *chance);
            spots.extend(used.map(|(spot, _)| spot));
        }
        spots.sort_by_key(|spot| (math::hash(&[spot.seed, 2]), spot.end, spot.socket));
        Ok((spots, counts))
    }

    fn chances(&self, joints: &Joints, spots: &[Spot]) -> Result<Vec<f64>, Error> {
        let (at, out): (Vec<V3>, Vec<V3>) = spots.iter().map(|&spot| self.place(spot)).map(|(at, _, out)| (at, out)).unzip();
        let places = places_geometry(&at, Some(&out), spots.iter().map(|spot| spot.seed as i32).collect())?;
        let chances = joints.chance.evaluate(&places, Level::Point)?;
        if chances.size != 1 {
            return Err(Error::ChanceSize { from: joints.from.into(), size: chances.size });
        }
        if let Some(i) = chances.values.iter().position(|chance| chance.is_nan()) {
            let at = std::array::from_fn(|k| places.positions()[i * 3 + k]);
            return Err(Error::InvalidChance { from: joints.from.into(), at });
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

    /// Joins in the first way that fits, after those that were tried. Returns its number.
    fn join(
        &mut self,
        spot: Spot,
        tried: usize,
        growth: &Growth,
        ways: &[Vec<Way>],
        misses: &mut Misses,
    ) -> Result<Option<usize>, Error> {
        let (at, up, out) = self.place(spot);
        for (i, way) in shuffled(&ways[spot.rule], spot.seed).enumerate().skip(tried) {
            let pose = joined(at, up, out, way);
            let added = blocks(&self.kit[way.piece], &pose);
            if added.iter().any(|block| self.filled.overlaps(block)) {
                let own = self.blocks(spot.end);
                let is_own = added.iter().any(|a| own.iter().any(|b| a.overlaps(b, a.touch.min(b.touch))));
                *(if is_own { &mut misses.own } else { &mut misses.others }) += 1;
                continue;
            }
            if !is_within(growth, &added, out, spot.seed as i32)? {
                misses.outside += 1;
                continue;
            }
            let (number, piece) = (self.standing.len(), way.piece);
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
            let root = self.standing[spot.end].root;
            self.standing.push(Standing { piece, root, pose, id, joined: Some((spot, i + 1)), carries: 0, is_gone: false });
            self.standing[spot.end].carries += 1;
            self.filled.add(number, added);
            return Ok(Some(number));
        }
        Ok(None)
    }

    /// Takes back a piece that leads nowhere, and those before it if needed, until another way is
    /// found. Leaves them if there is none.
    fn retreat(
        &mut self,
        mut end: usize,
        growth: &Growth,
        ways: &[Vec<Way>],
        rules: &mut [RuleReport],
    ) -> Result<Option<usize>, Error> {
        let mut gone = Vec::new();
        for _ in 0..growth.retreat {
            let Some((spot, tried)) = self.standing[end].joined.filter(|_| self.standing[end].carries == 0) else { break };
            self.standing[end].is_gone = true;
            self.standing[spot.end].carries -= 1;
            self.filled.remove(end, &self.blocks(end));
            gone.push((end, spot));
            if let Some(other) = self.join(spot, tried, growth, ways, &mut rules[spot.rule].misses)? {
                return Ok(Some(other));
            }
            end = spot.end;
        }
        for (number, spot) in gone {
            self.standing[number].is_gone = false;
            self.standing[spot.end].carries += 1;
            self.fill(number);
        }
        Ok(None)
    }
}

/// Adds pieces to the sockets of the ones there are, then to the sockets of those, until nothing
/// else fits. What was there does not change, and cannot overlap either.
///
/// Pieces are turned by `orient` alone. `N`, `up`, `pscale` and the like only matter when shapes are
/// copied to the points, so a piece with another size there does not fill more here.
///
/// With an `id` for each piece, the structure does not depend on the order of the pieces, and the
/// new ones get an `id` too.
///
/// The report says why places stayed empty. It is the first thing to look at when there are fewer
/// pieces than expected, because that is not an error.
pub fn grow(geometry: &Geometry, kit: &[Piece], growth: &Growth) -> Result<(Geometry, GrowthReport), Error> {
    check_kit(kit)?;
    for name in &growth.inherit {
        if ["P", "orient", "name", "id"].contains(&name.as_str()) {
            return Err(Error::CannotInherit { name: name.clone() });
        }
        geometry.attribute(Level::Point, name).ok_or_else(|| geometry.missing(name, Level::Point))?;
    }
    if let Some(within) = &growth.within {
        check_step(kit, within.step)?;
    }
    let frames = kit.iter().map(frames).collect::<Result<Vec<_>, _>>()?;
    for (i, rule) in growth.rules.iter().enumerate() {
        if growth.rules[..i].iter().any(|other| other.from == rule.from) {
            return Err(Error::DuplicateRule { from: rule.from.clone() });
        }
    }
    let joints = growth.rules.iter().map(|rule| Joints { from: &rule.from, along: rule.along, chance: &rule.chance });
    let joints: Vec<Joints> = joints.collect();
    let ways = growth.rules.iter().zip(&joints).map(|(rule, joints)| {
        joints.check(kit)?;
        ways(rule, kit, &frames)
    });
    let ways = ways.collect::<Result<Vec<_>, _>>()?;
    let mut structure = start(geometry, kit, frames)?;
    check_start(&structure)?;
    let first = structure.standing.len();
    let mut ends: Vec<usize> = (0..first).collect();
    ends.sort_by_key(|&end| structure.standing[end].id);
    if let Some(from) = &growth.from {
        let from = from.selection(geometry, Level::Point)?;
        ends.retain(|&i| from[i]);
    }
    let report = |rule: &Rule| RuleReport { from: rule.from.clone(), ..Default::default() };
    let mut rules: Vec<RuleReport> = growth.rules.iter().map(report).collect();
    let mut is_full = false;
    let mut added = 0;
    for _ in 0..growth.generations {
        let (spots, counts) = structure.spots(growth.seed, &joints, &ends)?;
        for (rule, count) in rules.iter_mut().zip(counts) {
            rule.places += count;
            rule.skipped += count;
        }
        spots.iter().for_each(|spot| rules[spot.rule].skipped -= 1);
        let mut next = Vec::new();
        for &spot in &spots {
            if added == growth.most {
                is_full = true;
                break;
            }
            let rule = &mut rules[spot.rule];
            if let Some(number) = structure.join(spot, 0, growth, &ways, &mut rule.misses)? {
                next.push(number);
                added += 1;
            } else {
                rule.empty += 1;
            }
        }
        if growth.retreat > 0 && added < growth.most {
            let had_spots: BTreeSet<usize> = spots.iter().map(|spot| spot.end).collect();
            for &end in &ends {
                if structure.standing[end].carries == 0 && had_spots.contains(&end) {
                    next.extend(structure.retreat(end, growth, &ways, &mut rules)?);
                }
            }
            added = structure.standing[first..].iter().filter(|standing| !standing.is_gone).count();
        }
        ends = next;
        if is_full || ends.is_empty() {
            break;
        }
    }
    for standing in &structure.standing {
        if let Some((spot, _)) = standing.joined {
            let rule = &mut rules[spot.rule];
            *(if standing.is_gone { &mut rule.taken_back } else { &mut rule.joined }) += 1;
        }
    }
    let can_take = |end: usize| {
        let sockets = &kit[structure.standing[end].piece].sockets;
        sockets.iter().any(|socket| joints.iter().any(|joints| joints.from == socket.name))
    };
    let stopped = if is_full {
        Stopped::Most
    } else if ends.into_iter().any(can_take) {
        Stopped::Generations
    } else {
        Stopped::Finished
    };
    Ok((with_pieces(geometry, &structure, first, &growth.inherit)?, GrowthReport { rules, stopped }))
}

/// The geometry with the pieces that grew on it, which are those after the first ones.
fn with_pieces(geometry: &Geometry, structure: &Structure, first: usize, inherit: &[String]) -> Result<Geometry, Error> {
    let standing = || structure.standing.iter().filter(|standing| !standing.is_gone);
    let mut result = geometry.clone();
    result.add_points(&standing().skip(first).map(|s| s.pose.at.map(|x| x as f32)).collect::<Vec<_>>());
    let orient = standing().flat_map(|s| s.pose.quaternion()).map(|x| x as f32).collect();
    result.set_attribute(Level::Point, "orient", Attribute::new(4, Values::Float(orient))?)?;
    if let Some(old) = geometry.attribute(Level::Point, "id").filter(|_| structure.ids.is_some()) {
        let ids = Values::Int(standing().map(|s| s.id as i32).collect());
        result.set_attribute(Level::Point, "id", old.with_values(ids))?;
    }
    let roots: Vec<u32> = standing().map(|s| s.root).collect();
    for name in inherit {
        let attribute = geometry.attribute(Level::Point, name).expect("it was checked");
        result.set_attribute(Level::Point, name, attribute.keep(&roots))?;
    }
    let names = standing().map(|s| structure.kit[s.piece].name.clone()).collect();
    result.set_attribute(Level::Point, "name", Attribute::new(1, Values::String(names))?)?;
    Ok(result)
}

/// The pieces that there are, before anything grows.
fn start<'a>(geometry: &Geometry, kit: &'a [Piece], frames: Vec<Vec<Pose>>) -> Result<Structure<'a>, Error> {
    let pieces = names(geometry)?.iter().map(|name| number_of(kit, name)).collect::<Result<Vec<_>, _>>()?;
    // Points without orient, or where it is 0, are not turned.
    let orients = orients(geometry)?.unwrap_or_else(|| vec![[0.0; 4]; geometry.count(Level::Point)]);
    let poses = positions(geometry)?.into_iter().zip(orients).map(|(at, q)| Pose::from_quaternion(at, q));
    let ids = geometry.ids(Level::Point);
    let id = |number: usize| ids.map_or(number as u32, |ids| ids[number] as u32);
    let standing = pieces.into_iter().zip(poses).enumerate().map(|(number, (piece, pose))| {
        Standing { piece, root: number as u32, pose, id: id(number), joined: None, carries: 0, is_gone: false }
    });
    let standing: Vec<_> = standing.collect();
    let count = standing.len();
    let used = ids.map(|ids| ids.iter().map(|&id| id as u32).collect());
    let mut structure = Structure { kit, frames, standing, filled: Filled::new(kit), ids: used };
    (0..count).for_each(|number| structure.fill(number));
    Ok(structure)
}

fn check_kit(kit: &[Piece]) -> Result<(), Error> {
    let finite = |numbers: &[f32]| numbers.iter().all(|x| x.is_finite());
    for (i, piece) in kit.iter().enumerate() {
        if kit[..i].iter().any(|other| other.name == piece.name) {
            return Err(Error::DuplicateName { kind: "piece", name: piece.name.clone() });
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

fn check_step_size(step: f64) -> Result<(), Error> {
    if math::is_positive(step) { Ok(()) } else { Err(Error::NotPositive { name: "step of within", value: step }) }
}

fn check_step(kit: &[Piece], step: f64) -> Result<(), Error> {
    check_step_size(step)?;
    for piece in kit {
        for solid in piece.solid.iter().chain(&piece.clearance) {
            let checks = parts(solid.size.map(|size| f64::from(size) * 0.5), step).iter().map(|parts| parts + 1.0).product();
            if checks > f64::from(MOST_CHECKS) {
                return Err(Error::TooManyChecks { piece: Some(piece.name.clone()), checks, most: MOST_CHECKS });
            }
        }
    }
    Ok(())
}

/// Checks that the pieces to grow from do not overlap each other.
fn check_start(structure: &Structure) -> Result<(), Error> {
    let largest = structure.standing.iter().map(|s| furthest(s.pose.at)).fold(0.0, f64::max);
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
fn joined(at: V3, up: V3, out: V3, way: &Way) -> Pose {
    let angle = way.turn.to_radians();
    let up = add(scale(up, math::cos(angle)), scale(cross(out, up), math::sin(angle)));
    let out = scale(out, -1.0);
    let to = [cross(up, out), up, out];
    let from = &way.frame.axes;
    // From the axes of its socket to those of the other.
    let [x, y, _] = std::array::from_fn(|i| {
        add(add(scale(to[0], from[0][i]), scale(to[1], from[1][i])), scale(to[2], from[2][i]))
    });
    // Each piece turns from the one before, so rounding would grow along a chain until nothing fits.
    let x = scale(x, 1.0 / length(x));
    let z = cross(x, y);
    let z = scale(z, 1.0 / length(z));
    let turned = Pose { at: [0.0; 3], axes: [x, cross(z, x), z] };
    Pose { at: sub(at, turned.turn(way.frame.at)), axes: turned.axes }
}

/// How many parts each side of a solid is divided into, to check it. The middle is always checked.
fn parts(half: V3, step: f64) -> V3 {
    half.map(|half| (half / step - 1e-6).ceil().max(1.0) * 2.0)
}

fn is_within(growth: &Growth, blocks: &[Block], out: V3, id: i32) -> Result<bool, Error> {
    let Some(within) = &growth.within else { return Ok(true) };
    let mut points: Vec<V3> = Vec::new();
    for block in blocks {
        // What only touches the limit is within it.
        let half = block.half.map(|half| (half - block.touch).max(0.0));
        let parts = parts(block.half, within.step);
        let along = |k: usize, i: u32| scale(block.axes[k], half[k] * (f64::from(i) / parts[k] * 2.0 - 1.0));
        for z in 0..=parts[2] as u32 {
            for y in 0..=parts[1] as u32 {
                let row = add(block.center, add(along(1, y), along(2, z)));
                points.extend((0..=parts[0] as u32).map(|x| add(row, along(0, x))));
            }
        }
    }
    holds_at(&within.field, &points, Some(out), id)
}

/// Whether a field is not 0 at any of some points. Random numbers are the same at all of them, and
/// follow `id`.
fn holds_at(field: &Field, points: &[V3], out: Option<V3>, id: i32) -> Result<bool, Error> {
    let out = out.map(|out| vec![out; points.len()]);
    let geometry = places_geometry(points, out.as_deref(), vec![id; points.len()])?;
    match field.selection(&geometry, Level::Point) {
        Ok(selection) => Ok(selection.iter().all(|&yes| yes)),
        Err(Error::InvalidSelection { number, .. }) => Err(Error::InvalidWithin { at: points[number].map(|x| x as f32) }),
        Err(error) => Err(error),
    }
}

/// What fields can read here: some points, and the direction of a socket at each if there is one.
fn places_geometry(at: &[V3], out: Option<&[V3]>, ids: Vec<i32>) -> Result<Geometry, Error> {
    let mut geometry = Geometry::from_points(at.iter().map(|at| at.map(|x| x as f32)).collect());
    if let Some(out) = out {
        let normals = out.iter().flatten().map(|&x| x as f32).collect();
        geometry.set_attribute(Level::Point, "N", Attribute::new(3, Values::Float(normals))?)?;
    }
    geometry.set_attribute(Level::Point, "id", Attribute::new(1, Values::Int(ids))?)?;
    Ok(geometry)
}

impl Along {
    /// How many places there are along a rail.
    fn count(self, length: f64) -> f64 {
        match self {
            _ if length <= 0.0 => 1.0,
            Along::Middle => 1.0,
            Along::Every(distance) => (length / distance + 1e-6).floor() + 1.0,
            Along::Random(count) => f64::from(count),
        }
    }
}

/// How far from the middle of a rail each place is.
fn places_along(along: Along, length: f64, seed: &impl Fn(u32) -> u32) -> Vec<f64> {
    let count = along.count(length);
    let place = |i: u32| match along {
        _ if length <= 0.0 => 0.0,
        Along::Middle => 0.0,
        Along::Every(distance) => (f64::from(i) - (count - 1.0) * 0.5) * distance,
        Along::Random(_) => (math::unit(math::hash(&[seed(i), 0])) - 0.5) * length,
    };
    (0..count as u32).map(place).collect()
}

/// The ways in random order, those with more weight more often first.
fn shuffled(ways: &[Way], seed: u32) -> impl Iterator<Item = &Way> {
    let mut left: Vec<&Way> = ways.iter().filter(|way| way.weight > 0.0).collect();
    let mut draw = 3;
    std::iter::from_fn(move || {
        draw += 1;
        let total: f64 = left.iter().map(|way| way.weight).sum();
        let mut at = math::unit(math::hash(&[seed, draw])) * total;
        let chosen = left.iter().position(|way| {
            at -= way.weight;
            at < 0.0
        });
        let last = left.len().checked_sub(1)?;
        Some(left.remove(chosen.unwrap_or(last)))
    })
}

impl Joints<'_> {
    fn check(&self, kit: &[Piece]) -> Result<(), Error> {
        let sockets = || kit.iter().flat_map(|piece| &piece.sockets);
        if !sockets().any(|socket| socket.name == self.from) {
            let mut available: Vec<String> = sockets().map(|socket| socket.name.clone()).collect();
            available.sort();
            available.dedup();
            return Err(Error::MissingSocket { name: self.from.into(), piece: None, available });
        }
        if let Along::Every(distance) = self.along
            && !math::is_positive(distance)
        {
            return Err(Error::NotPositive { name: "distance along a rail", value: distance });
        }
        for socket in sockets().filter(|socket| socket.name == self.from) {
            let places = self.along.count(f64::from(socket.length));
            if places > f64::from(MOST_PLACES) {
                return Err(Error::TooManyPlaces { socket: self.from.into(), places, most: MOST_PLACES });
            }
        }
        Ok(())
    }
}

/// Each choice of a rule, in each of its turns.
fn ways(rule: &Rule, kit: &[Piece], frames: &[Vec<Pose>]) -> Result<Vec<Way>, Error> {
    let mut ways = Vec::new();
    for choice in &rule.choices {
        let piece = number_of(kit, &choice.piece)?;
        let sockets = &kit[piece].sockets;
        let socket = sockets.iter().position(|socket| socket.name == choice.socket).ok_or_else(|| Error::MissingSocket {
            name: choice.socket.clone(),
            piece: Some(choice.piece.clone()),
            available: sockets.iter().map(|socket| socket.name.clone()).collect(),
        })?;
        let name = || choice.piece.clone();
        if choice.turns.is_empty() {
            return Err(Error::NoTurns { piece: name() });
        }
        if let Some(&value) = choice.turns.iter().find(|turn| !turn.is_finite()) {
            return Err(Error::InvalidTurn { piece: name(), value });
        }
        if !choice.weight.is_finite() || choice.weight < 0.0 {
            return Err(Error::InvalidWeight { piece: name(), value: choice.weight });
        }
        let weight = choice.weight / choice.turns.len() as f64;
        ways.extend(choice.turns.iter().map(|&turn| Way { piece, frame: frames[piece][socket], turn, weight }));
    }
    Ok(ways)
}

fn number_of(kit: &[Piece], name: &str) -> Result<usize, Error> {
    kit.iter().position(|piece| piece.name == name).ok_or_else(|| Error::MissingPiece {
        name: name.into(),
        available: kit.iter().map(|piece| piece.name.clone()).collect(),
    })
}

fn frames(piece: &Piece) -> Result<Vec<Pose>, Error> {
    let frame = |socket: &Socket| {
        let (out, up) = (socket.out.map(f64::from), socket.up.map(f64::from));
        let parallel = || Error::SocketDirections { piece: piece.name.clone(), socket: socket.name.clone() };
        let out = unit(out).ok_or_else(parallel)?;
        let along = unit(cross(up, out)).ok_or_else(parallel)?;
        Ok(Pose { at: socket.at.map(f64::from), axes: [along, cross(out, along), out] })
    };
    piece.sockets.iter().map(frame).collect()
}
