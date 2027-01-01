use crate::{Level, Meaning};
use std::fmt;

/// What went wrong, and how to fix it when there is a clear way.
#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// An attribute that is not on the level where it is read.
    MissingAttribute {
        name: String,
        level: Level,
        /// The levels that do have an attribute with that name.
        other_levels: Vec<Level>,
        /// The attributes that the level has.
        available: Vec<String>,
    },
    /// A field reads an attribute that does not hold plain numbers.
    UnreadableAttribute { name: String, level: Level, holds: Holds },
    /// A field sets an attribute that does not hold plain numbers.
    UnsettableAttribute { name: String, level: Level, holds: Holds },
    /// A field sets an attribute that has another size.
    AttributeSize { name: String, level: Level, size: usize, found: usize },
    /// A field sets an attribute that holds integers to a number that is not one, or is too large.
    IntegerRange { name: String, level: Level, number: usize, value: f64 },
    /// The point attribute `P` with anything but 3 floats.
    InvalidPosition { size: usize, holds: Holds },
    /// A calculation with two fields that have different sizes.
    SizeMismatch { operation: &'static str, left: usize, right: usize },
    /// The condition of a select, with a size that does not match the values.
    ConditionSize { size: usize, values: usize },
    /// The position of a noise, with more than 3 numbers.
    NoisePositionSize { size: usize },
    /// A field that selects elements, with more than one number.
    SelectionSize { size: usize },
    /// A field that selects elements, when it is not a number for one of them.
    InvalidSelection { level: Level, number: usize },
    /// A constant, random or vector field without numbers.
    EmptyField { field: &'static str },
    /// A component beyond the size of a field.
    MissingComponent { index: usize, size: usize },
    /// An operation that deletes on a level where that is not possible.
    CannotDelete { level: Level },
    /// An attribute or group that does not match the number of elements.
    WrongCount { name: String, level: Level, expected: usize, found: usize },
    /// A reference to an element that does not exist.
    OutOfRange { level: Level, number: usize, count: usize },
    /// A group on the detail.
    DetailGroup { name: String },
    /// An attribute with size 0.
    ZeroSize,
    /// Values that do not divide into whole elements.
    IncompleteValues { size: usize, found: usize },
    /// Arrays with lengths that do not add up to the number of values.
    ArrayLengths { expected: u64, found: usize },
    /// A grid with a spacing or positions that are not finite.
    InvalidSpacing { spacing: [f32; 3] },
    /// A grid with more points than 32 bits can count, or than fit in memory.
    TooManyPoints { count: u128 },
    /// A default with another type than the attribute.
    DefaultType { expected: Holds, found: Holds },
    /// A default with another size than the attribute.
    DefaultSize { size: usize, found: usize },
    /// A piece that is not in the kit.
    MissingPiece { name: String, available: Vec<String> },
    /// A socket that a piece, or any piece of the kit, does not have.
    MissingSocket { name: String, piece: Option<String>, available: Vec<String> },
    /// A socket with directions that do not make a frame.
    SocketDirections { piece: String, socket: String },
    /// Points that do not say which piece or shape they are.
    UnnamedPoints,
    /// A point attribute that says how something is placed, such as `orient`, with another type.
    InvalidPlacing { name: &'static str, expected: usize, size: usize, holds: Holds },
    /// A scale that is not a number above 0, in a transform or at a point.
    InvalidScale { value: f64, point: Option<usize> },
    /// A transform with a move or turn that is not finite.
    InvalidTransform,
    /// An attribute with a meaning that needs another type, such as a normal without 3 floats.
    InvalidMeaning { name: String, level: Level, meaning: Meaning, size: usize, holds: Holds },
    /// An attribute that has different types in the geometries to merge.
    MergeType { name: String, level: Level, first: (Holds, usize), geometry: usize, found: (Holds, usize) },
    /// An attribute that has different meanings in the geometries to merge.
    MergeMeaning { name: String, level: Level, first: Meaning, geometry: usize, found: Meaning },
    /// A point that asks for a shape that is not there.
    MissingShape { name: String, point: usize, available: Vec<String> },
    /// Two pieces of a kit, or two shapes, with the same name.
    DuplicateName { kind: &'static str, name: String },
    /// A distance, step or radius that is not a number above 0.
    NotPositive { name: &'static str, value: f64 },
    /// A rule that puts too many places along a rail.
    TooManyPlaces { socket: String, places: f64, most: u32 },
    /// Two rules for the sockets of one name.
    DuplicateRule { from: String },
    /// A solid or clearance with numbers that are not finite, or a size below 0.
    InvalidSolid { piece: String, size: [f32; 3] },
    /// A socket with a place or length that is not finite, or a length below 0.
    InvalidSocket { piece: String, socket: String, length: f32 },
    /// A choice of a rule without turns.
    NoTurns { piece: String },
    /// A turn that is not finite.
    InvalidTurn { piece: String, value: f64 },
    /// A weight that is not finite, or below 0.
    InvalidWeight { piece: String, value: f64 },
    /// The chance of a rule, when it is not a number at some place.
    InvalidChance { from: String, at: [f32; 3] },
    /// The field of a within, when it is not a number at some place.
    InvalidWithin { at: [f32; 3] },
    /// The chance of a rule, with more than one number.
    ChanceSize { from: String, size: usize },
    /// An attribute that a new piece cannot take from the one it joins.
    CannotInherit { name: String },
    /// The distance or slack of what hangs, when it is not a range from 0 up.
    InvalidRange { name: &'static str, low: f64, high: f64 },
    /// A number of straight parts that does not make a line.
    InvalidSegments { value: u32, most: u32 },
    /// A piece that needs too many checks to see if it is within a field, or a line if there is
    /// none.
    TooManyChecks { piece: Option<String>, checks: f64, most: u32 },
    /// A point where something is placed, with a position or direction that is not finite.
    NotFinite { name: &'static str, number: usize },
    /// Two pieces to grow from that fill the same space.
    PiecesOverlap { first: usize, second: usize },
}

/// What the values of an attribute are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holds {
    Integers,
    Floats,
    Text,
    /// Arrays of any of the others.
    Arrays,
}

impl fmt::Display for Holds {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Holds::Integers => "integers",
            Holds::Floats => "floats",
            Holds::Text => "text",
            Holds::Arrays => "arrays",
        })
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::MissingAttribute { name, level, other_levels, available } => {
                write!(f, "there is no {level} attribute named {name}: ")?;
                if !other_levels.is_empty() {
                    let levels: Vec<String> = other_levels.iter().map(Level::to_string).collect();
                    let levels = levels.join(", ");
                    write!(f, "only the {level} level is read here, and {name} is on: {levels}")
                } else if available.is_empty() {
                    write!(f, "the {level} level has no attributes")
                } else {
                    write!(f, "the {level} level has {}", available.join(", "))
                }
            }
            Error::UnreadableAttribute { name, level, holds } => {
                write!(f, "a field cannot read the {level} attribute {name}: it holds {holds}, and fields are plain numbers")
            }
            Error::UnsettableAttribute { name, level, holds } => write!(
                f,
                "a field cannot set the {level} attribute {name}: it holds {holds}, and fields are plain numbers. \
                 To replace it, remove it first"
            ),
            Error::AttributeSize { name, level, size, found } => write!(
                f,
                "the {level} attribute {name} has size {size} and the field has size {found}: to replace it, remove it first"
            ),
            Error::IntegerRange { name, level, number, value } => write!(
                f,
                "the {level} attribute {name} holds integers, and the field gives {value} for {level} {number}: \
                 it has to be from {} to {}",
                i32::MIN,
                i32::MAX
            ),
            Error::InvalidPosition { size, holds } => {
                write!(f, "the point attribute P has to hold floats with size 3, and this holds {holds} with size {size}")
            }
            Error::SizeMismatch { operation, left, right } => write!(
                f,
                "{operation} cannot combine a field of size {left} with one of size {right}: \
                 the sizes have to be equal, or one of them 1"
            ),
            Error::ConditionSize { size, values: 1 } => {
                write!(f, "the condition of a select has size {size}: it has to be 1, because the values have size 1")
            }
            Error::ConditionSize { size, values } => {
                write!(f, "the condition of a select has size {size}: it has to be 1, or {values} like the values")
            }
            Error::NoisePositionSize { size } => {
                write!(f, "the position of a noise has size {size}: it has to be 1, 2 or 3")
            }
            Error::SelectionSize { size } => write!(
                f,
                "the field that selects elements has size {size}: it has to be 1, such as one component or the length"
            ),
            Error::InvalidSelection { level, number } => write!(
                f,
                "the field that selects elements is NaN for {level} {number}: compare it with a number, \
                 because comparisons with NaN are false"
            ),
            Error::EmptyField { field } => write!(f, "a {field} field needs at least one number"),
            Error::MissingComponent { index, size } => {
                write!(f, "there is no component {index}: the field has size {size}, and components count from 0")
            }
            Error::CannotDelete { level } => {
                write!(f, "delete does not work on the {level} level: it has to be point or primitive")
            }
            Error::WrongCount { name, level, expected, found } => {
                write!(f, "{name} is for {found} elements, and the {level} level has {expected}")
            }
            Error::OutOfRange { level, number, count } => {
                write!(f, "there is no {level} {number}: the {level} level has {count} elements, counting from 0")
            }
            Error::DetailGroup { name } => write!(
                f,
                "the group {name} cannot be on the detail level: it has to be point, vertex or primitive"
            ),
            Error::ZeroSize => f.write_str("an attribute cannot have size 0: it has to be at least 1"),
            Error::IncompleteValues { size, found } => {
                write!(f, "{found} values do not divide into elements of size {size}: the number has to be a multiple of {size}")
            }
            Error::ArrayLengths { expected, found } => {
                write!(f, "the lengths of the arrays add up to {expected} values, and there are {found}")
            }
            Error::InvalidSpacing { spacing } => write!(
                f,
                "the grid has the spacing {spacing:?}: it has to be finite, and so do the positions it gives"
            ),
            Error::TooManyPoints { count } => write!(
                f,
                "the grid has {count} points: that is more than fit in memory, or than {}, which is the most there can be",
                u32::MAX
            ),
            Error::DefaultType { expected, found } => {
                write!(f, "the default holds {found} and the attribute holds {expected}: they have to be the same")
            }
            Error::DefaultSize { size, found } => {
                write!(f, "the default has size {found} and the attribute has size {size}: they have to be the same")
            }
            Error::MissingPiece { name, available } => {
                write!(f, "there is no piece named {name}: the kit has {}", list(available))
            }
            Error::MissingSocket { name, piece: Some(piece), available } => {
                write!(f, "the piece {piece} has no socket named {name}: it has {}", list(available))
            }
            Error::MissingSocket { name, piece: None, available } => {
                write!(f, "no piece of the kit has a socket named {name}: they have {}", list(available))
            }
            Error::SocketDirections { piece, socket } => write!(
                f,
                "the socket {socket} of the piece {piece} has no direction: out and up cannot be 0 or parallel"
            ),
            Error::UnnamedPoints => f.write_str(
                "the points do not say what stands there: they need a point attribute name that holds text with size 1",
            ),
            Error::InvalidPlacing { name, expected, size, holds } => write!(
                f,
                "the point attribute {name} has to hold floats with size {expected}, and this holds {holds} with size {size}"
            ),
            Error::InvalidScale { value, point: None } => {
                write!(f, "the scale is {value}: it has to be a number above 0 in each direction")
            }
            Error::InvalidScale { value, point: Some(point) } => write!(
                f,
                "the scale of point {point} is {value}: pscale and scale have to be above 0. To have nothing there, \
                 delete the point first"
            ),
            Error::InvalidTransform => f.write_str("the translate and rotate of a transform have to be finite numbers"),
            Error::InvalidMeaning { name, level, meaning, size, holds } => write!(
                f,
                "the {level} attribute {name} means {meaning:?}, which needs floats with size {}, and it holds {holds} \
                 with size {size}: change its meaning or its values",
                meaning.placed_size().unwrap_or_default()
            ),
            Error::MergeType { name, level, first, geometry, found } => write!(
                f,
                "the {level} attribute {name} holds {} with size {} in geometry {geometry}, and {} with size {} in one \
                 before it: make them the same, or remove one",
                found.0, found.1, first.0, first.1
            ),
            Error::MergeMeaning { name, level, first, geometry, found } => write!(
                f,
                "the {level} attribute {name} means {found:?} in geometry {geometry}, and {first:?} in one before it: \
                 make them the same, or remove one"
            ),
            Error::MissingShape { name, point, available } => {
                write!(f, "there is no shape named {name}, for point {point}: there are {}", list(available))
            }
            Error::DuplicateName { kind, name } => {
                write!(f, "there is more than one {kind} named {name}: each one needs its own name")
            }
            Error::NotPositive { name, value } => write!(f, "the {name} is {value}: it has to be a number above 0"),
            Error::TooManyPlaces { socket, places, most } => write!(
                f,
                "{socket} gets {places} places along a rail: it can have up to {most}, \
                 with a larger distance or a smaller number"
            ),
            Error::DuplicateRule { from } => {
                write!(f, "there is more than one rule for {from}: put all its choices in the same one")
            }
            Error::InvalidSolid { piece, size } => write!(
                f,
                "the piece {piece} has a solid or clearance with size {size:?}: \
                 its center and size have to be finite, and no size below 0"
            ),
            Error::InvalidSocket { piece, socket, length } => write!(
                f,
                "the socket {socket} of the piece {piece} has length {length}: \
                 its place and length have to be finite, and the length 0 or more"
            ),
            Error::NoTurns { piece } => {
                write!(f, "the choice of the piece {piece} has no turns: it needs at least one, such as 0")
            }
            Error::InvalidTurn { piece, value } => {
                write!(f, "the choice of the piece {piece} has the turn {value}: it has to be a finite number of degrees")
            }
            Error::InvalidWeight { piece, value } => {
                write!(f, "the choice of the piece {piece} has the weight {value}: it has to be finite, and 0 or more")
            }
            Error::InvalidChance { from, at } => {
                write!(f, "the chance for {from} is NaN at {at:?}: it has to be a number, usually from 0 to 1")
            }
            Error::InvalidWithin { at } => {
                write!(f, "the field of within is NaN at {at:?}: compare it with a number, because comparisons with NaN are false")
            }
            Error::ChanceSize { from, size } => write!(
                f,
                "the chance for {from} has size {size}: it has to be 1, such as one component or the length"
            ),
            Error::CannotInherit { name } => {
                write!(f, "a new piece cannot inherit {name}: each piece has its own P, orient, name and id")
            }
            Error::InvalidRange { name, low, high } => write!(
                f,
                "the {name} goes from {low} to {high}: both have to be finite and 0 or more, with the lower one first"
            ),
            Error::InvalidSegments { value, most } => {
                write!(f, "a line cannot have {value} segments: it has to be from 2 to {most}")
            }
            Error::TooManyChecks { piece: None, checks, most } => {
                write!(f, "the longest line needs {checks} checks: it can need up to {most}, with a larger step")
            }
            Error::TooManyChecks { piece: Some(piece), checks, most } => write!(
                f,
                "the piece {piece} has a solid or clearance that needs {checks} checks: it can need up to {most}, \
                 with a larger step"
            ),
            Error::NotFinite { name, number } => {
                write!(f, "the point attribute {name} is not finite for point {number}: nothing can be placed there")
            }
            Error::PiecesOverlap { first, second } => write!(
                f,
                "the pieces at point {first} and point {second} overlap: remove or move one of them before growing"
            ),
        }
    }
}

fn list(names: &[String]) -> String {
    if names.is_empty() { "none".into() } else { names.join(", ") }
}

impl std::error::Error for Error {}
