use crate::Level;
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// The attribute does not exist on the level where it was read.
    MissingAttribute { name: String, level: Level },
    /// The attribute exists, but cannot be used here, such as a string in a calculation.
    UnsuitableAttribute { name: String, reason: &'static str },
    /// The attribute exists with another size than the field that would set it.
    AttributeSize { name: String, size: usize, found: usize },
    /// Two values that cannot be combined, such as 2 numbers with 3.
    SizeMismatch { left: usize, right: usize },
    /// Data with the wrong number of values for its level.
    WrongCount { expected: usize, found: usize },
    /// A reference to an element that does not exist.
    OutOfRange { level: Level, number: usize },
    /// A request that makes no sense, such as deleting the detail.
    Invalid(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::MissingAttribute { name, level } => write!(f, "there is no {level} attribute named {name}"),
            Error::UnsuitableAttribute { name, reason } => write!(f, "the attribute {name} cannot be used: {reason}"),
            Error::AttributeSize { name, size, found } => {
                write!(f, "the attribute {name} has size {size} and the field has size {found}: to replace it, remove it first")
            }
            Error::SizeMismatch { left, right } => write!(f, "cannot combine {left} values with {right}"),
            Error::WrongCount { expected, found } => write!(f, "expected {expected} values and found {found}"),
            Error::OutOfRange { level, number } => write!(f, "there is no {level} {number}"),
            Error::Invalid(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for Error {}
