use crate::{Attribute, Error, Holds, Meaning, Values};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

/// The four levels where attributes can live.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    Point,
    Vertex,
    Primitive,
    Detail,
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Level::Point => "point",
            Level::Vertex => "vertex",
            Level::Primitive => "primitive",
            Level::Detail => "detail",
        })
    }
}

/// A polygon, as a run of vertices. An open one is a curve made of straight lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Primitive {
    pub first_vertex: u32,
    pub vertex_count: u32,
    pub closed: bool,
}

impl Primitive {
    pub fn vertices(&self) -> std::ops::Range<usize> {
        self.first_vertex as usize..(self.first_vertex + self.vertex_count) as usize
    }
}

/// Points, the primitives that connect them, and their attributes and groups.
///
/// Cloning is cheap: data is shared until one of the copies changes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Geometry {
    point_count: usize,
    /// The point of each vertex.
    vertices: Arc<Vec<u32>>,
    primitives: Arc<Vec<Primitive>>,
    attributes: [BTreeMap<String, Attribute>; 4],
    /// Membership of each point, vertex or primitive.
    groups: [BTreeMap<String, Arc<Vec<bool>>>; 3],
    /// Edges, as pairs of points with the lowest first.
    edge_groups: BTreeMap<String, Arc<BTreeSet<[u32; 2]>>>,
}

impl Default for Geometry {
    fn default() -> Self {
        Self::from_points(Vec::new())
    }
}

impl Geometry {
    /// Points without primitives.
    pub fn from_points(positions: Vec<[f32; 3]>) -> Self {
        let mut geometry = Self {
            point_count: positions.len(),
            vertices: Default::default(),
            primitives: Default::default(),
            attributes: Default::default(),
            groups: Default::default(),
            edge_groups: Default::default(),
        };
        let position = Attribute::new(3, Values::Float(positions.into_flattened()))
            .expect("positions have 3 numbers")
            .with_meaning(Meaning::Position);
        geometry.attributes[0].insert("P".into(), position);
        geometry
    }

    /// Adds points at the end. They get the default of each attribute.
    pub fn add_points(&mut self, positions: &[[f32; 3]]) {
        let first = self.point_count;
        self.point_count += positions.len();
        self.attributes[0].values_mut().for_each(|attribute| *attribute = attribute.extended(positions.len()));
        self.groups[0].values_mut().for_each(|group| Arc::make_mut(group).resize(self.point_count, false));
        let mut all = self.positions()[..first * 3].to_vec();
        all.extend_from_slice(positions.as_flattened());
        let old = &self.attributes[0]["P"];
        let position = Attribute::new(3, Values::Float(all)).and_then(|new| new.with_default(old.default().clone()));
        let position = position.expect("positions have 3 numbers").with_meaning(old.meaning());
        self.attributes[0].insert("P".into(), position);
    }

    /// Adds a primitive that connects existing points, and returns its number. New elements
    /// get the default of each attribute.
    pub fn add_primitive(&mut self, points: &[u32], closed: bool) -> Result<usize, Error> {
        if let Some(&point) = points.iter().find(|&&point| point as usize >= self.point_count) {
            return Err(Error::OutOfRange { level: Level::Point, number: point as usize, count: self.point_count });
        }
        let first_vertex = self.vertices.len() as u32;
        Arc::make_mut(&mut self.vertices).extend_from_slice(points);
        Arc::make_mut(&mut self.primitives).push(Primitive { first_vertex, vertex_count: points.len() as u32, closed });
        for (level, added) in [(Level::Vertex, points.len()), (Level::Primitive, 1)] {
            for attribute in self.attributes[level as usize].values_mut() {
                *attribute = attribute.extended(added);
            }
            for group in self.groups[level as usize].values_mut() {
                let members = group.len() + added;
                Arc::make_mut(group).resize(members, false);
            }
        }
        Ok(self.primitives.len() - 1)
    }

    pub fn count(&self, level: Level) -> usize {
        match level {
            Level::Point => self.point_count,
            Level::Vertex => self.vertices.len(),
            Level::Primitive => self.primitives.len(),
            Level::Detail => 1,
        }
    }

    /// The point of each vertex.
    pub fn vertices(&self) -> &[u32] {
        &self.vertices
    }

    pub fn primitives(&self) -> &[Primitive] {
        &self.primitives
    }

    pub fn positions(&self) -> &[f32] {
        self.attributes[0]["P"].floats().expect("P is always numbers")
    }

    pub fn attribute(&self, level: Level, name: &str) -> Option<&Attribute> {
        self.attributes[level as usize].get(name)
    }

    /// The error for an attribute that is not on a level.
    pub(crate) fn missing(&self, name: &str, level: Level) -> Error {
        let levels = [Level::Point, Level::Vertex, Level::Primitive, Level::Detail];
        Error::MissingAttribute {
            name: name.into(),
            level,
            other_levels: levels.into_iter().filter(|&other| self.attribute(other, name).is_some()).collect(),
            available: self.attributes(level).map(|(name, _)| name.into()).collect(),
        }
    }

    /// What randomness follows: `id`, when it is one integer for each element.
    pub(crate) fn ids(&self, level: Level) -> Option<&[i32]> {
        self.attribute(level, "id").filter(|id| id.size() == 1 && !id.is_array())?.ints()
    }

    /// The attribute on the most specific level that has it.
    pub fn find_attribute(&self, name: &str) -> Option<(Level, &Attribute)> {
        [Level::Vertex, Level::Point, Level::Primitive, Level::Detail]
            .into_iter()
            .find_map(|level| Some((level, self.attribute(level, name)?)))
    }

    /// Names in alphabetical order.
    pub fn attributes(&self, level: Level) -> impl Iterator<Item = (&str, &Attribute)> {
        self.attributes[level as usize].iter().map(|(name, attribute)| (name.as_str(), attribute))
    }

    /// Adds an attribute, or replaces the one with that name on that level. Standard names, such
    /// as `N`, get their usual meaning if it has none.
    pub fn set_attribute(&mut self, level: Level, name: &str, attribute: Attribute) -> Result<(), Error> {
        let expected = self.count(level);
        if attribute.count() != expected {
            return Err(Error::WrongCount { name: name.into(), level, expected, found: attribute.count() });
        }
        let (size, holds) = (attribute.size(), attribute.holds());
        if level == Level::Point && name == "P" && (size, holds) != (3, Holds::Floats) {
            return Err(Error::InvalidPosition { size, holds });
        }
        let meaning = if attribute.meaning() == Meaning::None { standard_meaning(name, size, holds) } else { attribute.meaning() };
        self.attributes[level as usize].insert(name.into(), attribute.with_meaning(meaning));
        Ok(())
    }

    /// Removes an attribute and returns it. Every point keeps its position.
    pub fn remove_attribute(&mut self, level: Level, name: &str) -> Option<Attribute> {
        if level == Level::Point && name == "P" {
            return None;
        }
        self.attributes[level as usize].remove(name)
    }

    /// Which points, vertices or primitives belong to a group.
    pub fn group(&self, level: Level, name: &str) -> Option<&[bool]> {
        self.groups.get(level as usize)?.get(name).map(|group| group.as_slice())
    }

    pub fn set_group(&mut self, level: Level, name: &str, members: Vec<bool>) -> Result<(), Error> {
        let expected = self.count(level);
        let groups = self.groups.get_mut(level as usize).ok_or_else(|| Error::DetailGroup { name: name.into() })?;
        if members.len() != expected {
            return Err(Error::WrongCount { name: name.into(), level, expected, found: members.len() });
        }
        groups.insert(name.into(), Arc::new(members));
        Ok(())
    }

    /// The edges of a group, as pairs of points with the lowest first.
    pub fn edge_group(&self, name: &str) -> Option<&BTreeSet<[u32; 2]>> {
        self.edge_groups.get(name).map(|group| &**group)
    }

    pub fn set_edge_group(&mut self, name: &str, edges: impl IntoIterator<Item = [u32; 2]>) -> Result<(), Error> {
        let mut group = BTreeSet::new();
        for [a, b] in edges {
            let highest = a.max(b);
            if highest as usize >= self.point_count {
                return Err(Error::OutOfRange { level: Level::Point, number: highest as usize, count: self.point_count });
            }
            group.insert([a.min(b), highest]);
        }
        self.edge_groups.insert(name.into(), Arc::new(group));
        Ok(())
    }

    /// Several geometries as one.
    pub(crate) fn merged(parts: &[&Self]) -> Result<Self, Error> {
        let mut merged = Self::default();
        let levels = [Level::Point, Level::Vertex, Level::Primitive, Level::Detail];
        for level in levels {
            let names: BTreeSet<&String> = parts.iter().flat_map(|part| part.attributes[level as usize].keys()).collect();
            for name in names {
                let all = parts.iter().map(|part| (part.attribute(level, name), part.count(level)));
                let all: Vec<_> = if level == Level::Detail {
                    // There is one detail, so the first one that has it wins.
                    all.filter(|(attribute, _)| attribute.is_some()).take(1).collect()
                } else {
                    all.collect()
                };
                merged.attributes[level as usize].insert(name.clone(), Attribute::merged(name, level, &all)?);
            }
        }
        for level in &levels[..3] {
            let names: BTreeSet<&String> = parts.iter().flat_map(|part| part.groups[*level as usize].keys()).collect();
            for name in names {
                let members = parts.iter().flat_map(|part| match part.group(*level, name) {
                    Some(group) => group.to_vec(),
                    None => vec![false; part.count(*level)],
                });
                merged.groups[*level as usize].insert(name.clone(), Arc::new(members.collect()));
            }
        }
        let (mut vertices, mut primitives) = (Vec::new(), Vec::new());
        let mut edge_groups = BTreeMap::<String, BTreeSet<[u32; 2]>>::new();
        for part in parts {
            let (first_point, first_vertex) = (merged.point_count as u32, vertices.len() as u32);
            vertices.extend(part.vertices.iter().map(|point| first_point + point));
            let moved = |p: &Primitive| Primitive { first_vertex: first_vertex + p.first_vertex, ..*p };
            primitives.extend(part.primitives.iter().map(moved));
            for (name, edges) in &part.edge_groups {
                let edges = edges.iter().map(|edge| edge.map(|point| first_point + point));
                edge_groups.entry(name.clone()).or_default().extend(edges);
            }
            merged.point_count += part.point_count;
        }
        merged.vertices = Arc::new(vertices);
        merged.primitives = Arc::new(primitives);
        merged.edge_groups = edge_groups.into_iter().map(|(name, edges)| (name, Arc::new(edges))).collect();
        Ok(merged)
    }

    /// The same attributes and groups, without any point, vertex or primitive.
    pub(crate) fn emptied(&self) -> Self {
        self.without(&vec![true; self.point_count], &vec![true; self.vertices.len()], &vec![true; self.primitives.len()])
    }

    /// Changes attributes without changing how many elements they are for.
    pub(crate) fn map_attributes(
        mut self,
        change: impl Fn(Level, &str, &Attribute) -> Result<Option<Attribute>, Error>,
    ) -> Result<Self, Error> {
        for level in [Level::Point, Level::Vertex, Level::Primitive, Level::Detail] {
            for (name, attribute) in &mut self.attributes[level as usize] {
                if let Some(changed) = change(level, name, attribute)? {
                    *attribute = changed;
                }
            }
        }
        Ok(self)
    }

    /// Removes points, and the vertices that use them. Primitives left without a shape go too.
    pub(crate) fn without_points(&self, delete: &[bool]) -> Self {
        let vertices: Vec<bool> = self.vertices.iter().map(|&point| delete[point as usize]).collect();
        let primitives: Vec<bool> = self
            .primitives
            .iter()
            .map(|primitive| {
                let left = primitive.vertices().filter(|&v| !vertices[v]).count();
                left < primitive.vertex_count as usize && left < if primitive.closed { 3 } else { 2 }
            })
            .collect();
        self.without(delete, &vertices, &primitives)
    }

    /// Removes primitives, and the points that only they used.
    pub(crate) fn without_primitives(&self, delete: &[bool]) -> Self {
        let mut points = vec![false; self.point_count];
        for (primitive, _) in self.primitives.iter().zip(delete).filter(|(_, delete)| **delete) {
            primitive.vertices().for_each(|v| points[self.vertices[v] as usize] = true);
        }
        for (primitive, _) in self.primitives.iter().zip(delete).filter(|(_, delete)| !**delete) {
            primitive.vertices().for_each(|v| points[self.vertices[v] as usize] = false);
        }
        self.without(&points, &vec![false; self.vertices.len()], delete)
    }

    fn without(&self, points: &[bool], vertices: &[bool], primitives: &[bool]) -> Self {
        let kept = |delete: &[bool]| -> Vec<u32> { (0..delete.len() as u32).filter(|&i| !delete[i as usize]).collect() };
        let kept_points = kept(points);
        let mut new_point = vec![u32::MAX; self.point_count];
        for (new, &old) in kept_points.iter().enumerate() {
            new_point[old as usize] = new as u32;
        }
        let kept_primitives = kept(primitives);
        let mut kept_vertices = Vec::new();
        let mut new_primitives = Vec::new();
        for &number in &kept_primitives {
            let primitive = self.primitives[number as usize];
            let first_vertex = kept_vertices.len() as u32;
            kept_vertices.extend(primitive.vertices().filter(|&v| !vertices[v]).map(|v| v as u32));
            let vertex_count = kept_vertices.len() as u32 - first_vertex;
            new_primitives.push(Primitive { first_vertex, vertex_count, ..primitive });
        }
        let new_vertices = kept_vertices.iter().map(|&v| new_point[self.vertices[v as usize] as usize]).collect();

        let kept = [&kept_points, &kept_vertices, &kept_primitives];
        let mut attributes = self.attributes.clone();
        let mut groups = self.groups.clone();
        for (level, kept) in kept.iter().enumerate() {
            attributes[level].values_mut().for_each(|attribute| *attribute = attribute.keep(kept));
            for group in groups[level].values_mut() {
                *group = Arc::new(kept.iter().map(|&i| group[i as usize]).collect());
            }
        }
        let edge_groups = self.edge_groups.iter().map(|(name, edges)| {
            let edges = edges.iter().map(|edge| edge.map(|point| new_point[point as usize]));
            (name.clone(), Arc::new(edges.filter(|edge| !edge.contains(&u32::MAX)).collect()))
        });
        Self {
            point_count: kept_points.len(),
            vertices: Arc::new(new_vertices),
            primitives: Arc::new(new_primitives),
            attributes,
            groups,
            edge_groups: edge_groups.collect(),
        }
    }
}

/// An attribute with a standard name but another type is something else, and has no meaning.
fn standard_meaning(name: &str, size: usize, holds: Holds) -> Meaning {
    match (name, size, holds) {
        ("P", 3, Holds::Floats) => Meaning::Position,
        ("N", 3, Holds::Floats) => Meaning::Normal,
        ("v" | "up", 3, Holds::Floats) => Meaning::Vector,
        ("orient", 4, Holds::Floats) => Meaning::Quaternion,
        ("Cd", ..) => Meaning::Color,
        ("uv", ..) => Meaning::TextureCoordinate,
        _ => Meaning::None,
    }
}
