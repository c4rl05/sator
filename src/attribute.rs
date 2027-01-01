use crate::{Error, Holds, Level};
use std::sync::Arc;

/// Plain values, all of one type.
#[derive(Clone, Debug, PartialEq)]
pub enum Values {
    Int(Vec<i32>),
    Float(Vec<f32>),
    String(Vec<String>),
}

impl Values {
    pub fn len(&self) -> usize {
        match self {
            Values::Int(v) => v.len(),
            Values::Float(v) => v.len(),
            Values::String(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn holds(&self) -> Holds {
        match self {
            Values::Int(_) => Holds::Integers,
            Values::Float(_) => Holds::Floats,
            Values::String(_) => Holds::Text,
        }
    }

    fn empty_like(&self) -> Values {
        match self {
            Values::Int(_) => Values::Int(Vec::new()),
            Values::Float(_) => Values::Float(Vec::new()),
            Values::String(_) => Values::String(Vec::new()),
        }
    }

    fn extend(&mut self, other: &Values, range: std::ops::Range<usize>) {
        match (self, other) {
            (Values::Int(a), Values::Int(b)) => a.extend_from_slice(&b[range]),
            (Values::Float(a), Values::Float(b)) => a.extend_from_slice(&b[range]),
            (Values::String(a), Values::String(b)) => a.extend_from_slice(&b[range]),
            _ => unreachable!("values of different types"),
        }
    }
}

/// What the values stand for, which decides how a transform affects them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Meaning {
    #[default]
    None,
    Position,
    Vector,
    Normal,
    Color,
    Quaternion,
    TextureCoordinate,
}

impl Meaning {
    /// The size of what moves with its geometry, or nothing if it stays the same.
    pub(crate) fn placed_size(self) -> Option<usize> {
        match self {
            Meaning::Position | Meaning::Vector | Meaning::Normal => Some(3),
            Meaning::Quaternion => Some(4),
            Meaning::None | Meaning::Color | Meaning::TextureCoordinate => None,
        }
    }
}

/// A named value for every element of one level. The name and level are kept by the geometry.
#[derive(Clone, Debug, PartialEq)]
pub struct Attribute {
    size: usize,
    meaning: Meaning,
    default: Values,
    values: Arc<Values>,
    /// Only for arrays: where each element's entries start, in entries, plus the end.
    offsets: Option<Arc<Vec<u32>>>,
}

impl Attribute {
    /// `size` numbers for each element, such as 3 for a position.
    pub fn new(size: usize, values: Values) -> Result<Self, Error> {
        if size == 0 {
            return Err(Error::ZeroSize);
        }
        if !values.len().is_multiple_of(size) {
            return Err(Error::IncompleteValues { size, found: values.len() });
        }
        let default = match &values {
            Values::Int(_) => Values::Int(vec![0; size]),
            Values::Float(_) => Values::Float(vec![0.0; size]),
            Values::String(_) => Values::String(vec![String::new(); size]),
        };
        Ok(Self { size, meaning: Meaning::None, default, values: Arc::new(values), offsets: None })
    }

    /// An array of any length for each element. `lengths` counts entries of `size` numbers.
    pub fn arrays(size: usize, lengths: &[u32], values: Values) -> Result<Self, Error> {
        let mut attribute = Self::new(size, values)?;
        // The total can be too large for 32 bits.
        let total: u64 = lengths.iter().map(|&length| u64::from(length)).sum();
        let (expected, found) = (total.saturating_mul(size as u64), attribute.values.len());
        if expected != found as u64 {
            return Err(Error::ArrayLengths { expected, found });
        }
        let mut offsets = vec![0];
        let mut end = 0;
        for length in lengths {
            end += length;
            offsets.push(end);
        }
        attribute.default = attribute.default.empty_like();
        attribute.offsets = Some(Arc::new(offsets));
        Ok(attribute)
    }

    pub fn with_meaning(mut self, meaning: Meaning) -> Self {
        self.meaning = meaning;
        self
    }

    /// The value for new elements. For arrays it can have any number of entries.
    pub fn with_default(mut self, default: Values) -> Result<Self, Error> {
        let (expected, found) = (self.values.holds(), default.holds());
        if expected != found {
            return Err(Error::DefaultType { expected, found });
        }
        let (size, found) = (self.size, default.len());
        if self.is_array() && !found.is_multiple_of(size) {
            return Err(Error::IncompleteValues { size, found });
        }
        if !self.is_array() && found != size {
            return Err(Error::DefaultSize { size, found });
        }
        self.default = default;
        Ok(self)
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn meaning(&self) -> Meaning {
        self.meaning
    }

    pub fn default(&self) -> &Values {
        &self.default
    }

    /// Every value, one element after another.
    pub fn values(&self) -> &Values {
        &self.values
    }

    pub fn floats(&self) -> Option<&[f32]> {
        match &*self.values {
            Values::Float(v) => Some(v),
            _ => None,
        }
    }

    pub fn ints(&self) -> Option<&[i32]> {
        match &*self.values {
            Values::Int(v) => Some(v),
            _ => None,
        }
    }

    pub fn strings(&self) -> Option<&[String]> {
        match &*self.values {
            Values::String(v) => Some(v),
            _ => None,
        }
    }

    pub fn holds(&self) -> Holds {
        if self.is_array() { Holds::Arrays } else { self.values.holds() }
    }

    pub fn is_array(&self) -> bool {
        self.offsets.is_some()
    }

    /// How many elements it has values for.
    pub fn count(&self) -> usize {
        match &self.offsets {
            Some(offsets) => offsets.len() - 1,
            None => self.values.len() / self.size,
        }
    }

    /// Where the values of one element are in `values`.
    pub fn range(&self, element: usize) -> std::ops::Range<usize> {
        match &self.offsets {
            Some(offsets) => offsets[element] as usize * self.size..offsets[element + 1] as usize * self.size,
            None => element * self.size..(element + 1) * self.size,
        }
    }

    /// Whether two elements have the same value.
    pub(crate) fn is_same(&self, a: usize, b: usize) -> bool {
        let (a, b) = (self.range(a), self.range(b));
        match &*self.values {
            Values::Int(v) => v[a] == v[b],
            Values::Float(v) => v[a] == v[b],
            Values::String(v) => v[a] == v[b],
        }
    }

    /// The same attribute for only some of the elements, in the order given.
    pub(crate) fn keep(&self, elements: &[u32]) -> Self {
        let mut values = self.values.empty_like();
        let mut offsets = self.offsets.as_ref().map(|_| vec![0u32]);
        for &element in elements {
            values.extend(&self.values, self.range(element as usize));
            if let Some(offsets) = &mut offsets {
                offsets.push((values.len() / self.size) as u32);
            }
        }
        Self { values: Arc::new(values), offsets: offsets.map(Arc::new), ..self.clone() }
    }

    /// The attribute of several geometries one after another. Each part is an attribute, if the
    /// geometry has it, and how many elements there are. Those without it get the default.
    pub(crate) fn merged(name: &str, level: Level, parts: &[(Option<&Self>, usize)]) -> Result<Self, Error> {
        let first = parts.iter().find_map(|(part, _)| *part).expect("one of the geometries has it");
        let mut meaning = first.meaning;
        let mut values = first.values.empty_like();
        let mut offsets = first.offsets.as_ref().map(|_| vec![0u32]);
        for (geometry, &(part, count)) in parts.iter().enumerate() {
            let mut defaults = None;
            let part = part.unwrap_or_else(|| {
                let defaults = defaults.insert(first.keep(&[]));
                defaults.extend(count);
                defaults
            });
            if (part.size, part.is_array(), part.values.holds()) != (first.size, first.is_array(), first.values.holds()) {
                // For two arrays, what differs is what is in them.
                let both = part.is_array() && first.is_array();
                let kind = |a: &Self| (if both { a.values.holds() } else { a.holds() }, a.size);
                return Err(Error::MergeType { name: name.into(), level, first: kind(first), geometry, found: kind(part) });
            }
            if meaning == Meaning::None {
                meaning = part.meaning;
            } else if part.meaning != Meaning::None && part.meaning != meaning {
                let (first, found) = (meaning, part.meaning);
                return Err(Error::MergeMeaning { name: name.into(), level, first, geometry, found });
            }
            let start = (values.len() / first.size) as u32;
            values.extend(&part.values, 0..part.values.len());
            if let (Some(offsets), Some(more)) = (&mut offsets, &part.offsets) {
                offsets.extend(more[1..].iter().map(|offset| start + offset));
            }
        }
        Ok(Self { meaning, values: Arc::new(values), offsets: offsets.map(Arc::new), ..first.clone() })
    }

    /// The same attribute with other values of the same type.
    pub(crate) fn with_values(&self, values: Values) -> Self {
        Self { values: Arc::new(values), ..self.clone() }
    }

    /// Adds elements at the end, which get the default.
    pub(crate) fn extend(&mut self, added: usize) {
        let values = Arc::make_mut(&mut self.values);
        for _ in 0..added {
            values.extend(&self.default, 0..self.default.len());
            if let Some(offsets) = &mut self.offsets {
                Arc::make_mut(offsets).push((values.len() / self.size) as u32);
            }
        }
    }

    pub(crate) fn floats_mut(&mut self) -> Option<&mut [f32]> {
        match Arc::make_mut(&mut self.values) {
            Values::Float(v) => Some(v),
            _ => None,
        }
    }
}
