use crate::{Error, Geometry, Holds, Level, Values, math};

/// A description of a value, computed later for each element.
///
/// Fields combine with `+ - * /` and with methods. One number combines with any size:
/// `Field::position() * 0.5` scales all three coordinates.
#[derive(Clone, Debug, PartialEq)]
pub enum Field {
    /// The same numbers for every element.
    Constant(Vec<f64>),
    /// An attribute of the element, on the level where the field is evaluated.
    Attribute(String),
    /// The number of the element.
    Number,
    /// Numbers from 0 up to, and not including, 1, different for each element. They follow `id` when there is one.
    Random { size: usize, seed: u32 },
    /// Smooth noise from about -1 to 1, at a position of up to 3 coordinates.
    Noise { position: Box<Field>, seed: u32 },
    Unary(Unary, Box<Field>),
    Binary(Binary, Box<Field>, Box<Field>),
    /// The second field where the first is not 0, and the third elsewhere.
    Select(Box<Field>, Box<Field>, Box<Field>),
    /// Several fields side by side, such as 3 numbers for a position.
    Vector(Vec<Field>),
    /// One of the numbers of a field, counting from 0.
    Component(Box<Field>, usize),
    /// The length of a vector.
    Length(Box<Field>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unary {
    Negate,
    Absolute,
    Floor,
    Ceil,
    Round,
    Fraction,
    SquareRoot,
    Sine,
    Cosine,
    Tangent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binary {
    Add,
    Subtract,
    Multiply,
    Divide,
    /// The remainder, with the sign of the divisor.
    Modulo,
    Minimum,
    Maximum,
    /// Comparisons give 1 when true and 0 when false.
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    Equal,
}

impl Unary {
    fn apply(self, x: f64) -> f64 {
        match self {
            Unary::Negate => -x,
            Unary::Absolute => x.abs(),
            Unary::Floor => x.floor(),
            Unary::Ceil => x.ceil(),
            Unary::Round => (x + 0.5).floor(),
            Unary::Fraction => x - x.floor(),
            Unary::SquareRoot => x.sqrt(),
            Unary::Sine => math::sin(x),
            Unary::Cosine => math::cos(x),
            Unary::Tangent => math::tan(x),
        }
    }
}

impl Binary {
    /// The name of the method that makes it.
    fn name(self) -> &'static str {
        match self {
            Binary::Add => "add",
            Binary::Subtract => "sub",
            Binary::Multiply => "mul",
            Binary::Divide => "div",
            Binary::Modulo => "modulo",
            Binary::Minimum => "min",
            Binary::Maximum => "max",
            Binary::Less => "less",
            Binary::LessOrEqual => "less_or_equal",
            Binary::Greater => "greater",
            Binary::GreaterOrEqual => "greater_or_equal",
            Binary::Equal => "equal",
        }
    }

    fn apply(self, a: f64, b: f64) -> f64 {
        let truth = |x: bool| if x { 1.0 } else { 0.0 };
        match self {
            Binary::Add => a + b,
            Binary::Subtract => a - b,
            Binary::Multiply => a * b,
            Binary::Divide => a / b,
            Binary::Modulo => a - b * (a / b).floor(),
            Binary::Minimum => if b < a { b } else { a },
            Binary::Maximum => if b > a { b } else { a },
            Binary::Less => truth(a < b),
            Binary::LessOrEqual => truth(a <= b),
            Binary::Greater => truth(a > b),
            Binary::GreaterOrEqual => truth(a >= b),
            Binary::Equal => truth(a == b),
        }
    }
}

/// `size` numbers for each element.
pub(crate) struct Column {
    pub size: usize,
    pub values: Vec<f64>,
}

impl Column {
    fn map(mut self, f: impl Fn(f64) -> f64) -> Self {
        self.values.iter_mut().for_each(|x| *x = f(*x));
        self
    }

    /// Repeats a single number to match a larger size.
    fn widen(self, size: usize) -> Self {
        if self.size == size {
            return self;
        }
        assert_eq!(self.size, 1, "only a single number can be repeated");
        let values = self.values.iter().flat_map(|&x| std::iter::repeat_n(x, size)).collect();
        Self { size, values }
    }

    fn matched(operation: &'static str, a: Self, b: Self) -> Result<(Self, Self), Error> {
        if a.size != b.size && a.size != 1 && b.size != 1 {
            return Err(Error::SizeMismatch { operation, left: a.size, right: b.size });
        }
        let size = a.size.max(b.size);
        Ok((a.widen(size), b.widen(size)))
    }
}

impl Field {
    pub fn attribute(name: &str) -> Self {
        Field::Attribute(name.into())
    }

    /// The position of a point. The same as `attribute("P")`.
    pub fn position() -> Self {
        Self::attribute("P")
    }

    pub fn random(size: usize, seed: u32) -> Self {
        Field::Random { size, seed }
    }

    pub fn noise(position: impl Into<Field>, seed: u32) -> Self {
        Field::Noise { position: Box::new(position.into()), seed }
    }

    pub fn vector(parts: impl IntoIterator<Item = Field>) -> Self {
        Field::Vector(parts.into_iter().collect())
    }

    pub fn component(self, index: usize) -> Self {
        Field::Component(Box::new(self), index)
    }

    pub fn length(self) -> Self {
        Field::Length(Box::new(self))
    }

    pub fn select(self, yes: impl Into<Field>, no: impl Into<Field>) -> Self {
        Field::Select(Box::new(self), Box::new(yes.into()), Box::new(no.into()))
    }

    /// Computes the field for every element of a level.
    pub(crate) fn evaluate(&self, geometry: &Geometry, level: Level) -> Result<Column, Error> {
        let count = geometry.count(level);
        let evaluate = |field: &Field| field.evaluate(geometry, level);
        Ok(match self {
            Field::Constant(numbers) => {
                if numbers.is_empty() {
                    return Err(Error::EmptyField { field: "constant" });
                }
                let values = std::iter::repeat_n(numbers, count).flatten().copied().collect();
                Column { size: numbers.len(), values }
            }
            Field::Attribute(name) => {
                let attribute = geometry.attribute(level, name).ok_or_else(|| geometry.missing(name, level))?;
                let values = match (attribute.holds(), attribute.values()) {
                    (Holds::Integers, Values::Int(v)) => v.iter().map(|&x| x as f64).collect(),
                    (Holds::Floats, Values::Float(v)) => v.iter().map(|&x| x as f64).collect(),
                    (holds, _) => return Err(Error::UnreadableAttribute { name: name.clone(), level, holds }),
                };
                Column { size: attribute.size(), values }
            }
            Field::Number => Column { size: 1, values: (0..count).map(|i| i as f64).collect() },
            Field::Random { size, seed } => {
                if *size == 0 {
                    return Err(Error::EmptyField { field: "random" });
                }
                let ids = geometry.ids(level);
                let id = |element: usize| ids.map_or(element as u32, |ids| ids[element] as u32);
                let values = (0..count)
                    .flat_map(|i| (0..*size as u32).map(move |part| (i, part)))
                    .map(|(i, part)| math::unit(math::hash(&[*seed, id(i), part])))
                    .collect();
                Column { size: *size, values }
            }
            Field::Noise { position, seed } => {
                let position = evaluate(position)?;
                if position.size > 3 {
                    return Err(Error::NoisePositionSize { size: position.size });
                }
                let values = position.values.chunks(position.size).map(|p| {
                    let mut at = [0.0; 3];
                    at[..p.len()].copy_from_slice(p);
                    math::noise(at, *seed)
                });
                Column { size: 1, values: values.collect() }
            }
            Field::Unary(operation, a) => evaluate(a)?.map(|x| operation.apply(x)),
            Field::Binary(operation, a, b) => {
                let mut a = evaluate(a)?;
                // A constant is not repeated for every element, which most fields would do often.
                if let Field::Constant(numbers) = &**b
                    && (numbers.len() == 1 || numbers.len() == a.size)
                {
                    for element in a.values.chunks_exact_mut(numbers.len()) {
                        element.iter_mut().zip(numbers).for_each(|(a, &b)| *a = operation.apply(*a, b));
                    }
                    return Ok(a);
                }
                let (mut a, b) = Column::matched(operation.name(), a, evaluate(b)?)?;
                a.values.iter_mut().zip(b.values).for_each(|(a, b)| *a = operation.apply(*a, b));
                a
            }
            Field::Select(condition, yes, no) => {
                let (mut yes, no) = Column::matched("select", evaluate(yes)?, evaluate(no)?)?;
                let condition = evaluate(condition)?;
                if condition.size != 1 && condition.size != yes.size {
                    return Err(Error::ConditionSize { size: condition.size, values: yes.size });
                }
                let condition = condition.widen(yes.size);
                for ((yes, no), condition) in yes.values.iter_mut().zip(no.values).zip(condition.values) {
                    if condition == 0.0 {
                        *yes = no;
                    }
                }
                yes
            }
            Field::Vector(parts) => {
                let parts = parts.iter().map(evaluate).collect::<Result<Vec<_>, _>>()?;
                let size = parts.iter().map(|part| part.size).sum();
                if size == 0 {
                    return Err(Error::EmptyField { field: "vector" });
                }
                let mut values = Vec::with_capacity(size * count);
                for i in 0..count {
                    for part in &parts {
                        values.extend_from_slice(&part.values[i * part.size..(i + 1) * part.size]);
                    }
                }
                Column { size, values }
            }
            Field::Component(a, index) => {
                let a = evaluate(a)?;
                if *index >= a.size {
                    return Err(Error::MissingComponent { index: *index, size: a.size });
                }
                Column { size: 1, values: a.values.iter().skip(*index).step_by(a.size).copied().collect() }
            }
            Field::Length(a) => {
                let a = evaluate(a)?;
                let length = |v: &[f64]| v.iter().fold(0.0, |sum, x| sum + x * x).sqrt();
                Column { size: 1, values: a.values.chunks(a.size).map(length).collect() }
            }
        })
    }
}

impl Field {
    /// The elements where it is not 0.
    pub(crate) fn selection(&self, geometry: &Geometry, level: Level) -> Result<Vec<bool>, Error> {
        let column = self.evaluate(geometry, level)?;
        if column.size != 1 {
            return Err(Error::SelectionSize { size: column.size });
        }
        if let Some(number) = column.values.iter().position(|x| x.is_nan()) {
            return Err(Error::InvalidSelection { level, number });
        }
        Ok(column.values.iter().map(|&x| x != 0.0).collect())
    }
}

impl From<f64> for Field {
    fn from(value: f64) -> Self {
        Field::Constant(vec![value])
    }
}

impl<const N: usize> From<[f64; N]> for Field {
    fn from(values: [f64; N]) -> Self {
        Field::Constant(values.into())
    }
}

macro_rules! unary {
    ($($name:ident $operation:ident),*) => {
        impl Field {
            $(pub fn $name(self) -> Self { Field::Unary(Unary::$operation, Box::new(self)) })*
        }
    };
}
unary!(abs Absolute, floor Floor, ceil Ceil, round Round, fract Fraction, sqrt SquareRoot, sin Sine, cos Cosine, tan Tangent);

macro_rules! binary {
    ($($name:ident $operation:ident),*) => {
        impl Field {
            $(pub fn $name(self, other: impl Into<Field>) -> Self {
                Field::Binary(Binary::$operation, Box::new(self), Box::new(other.into()))
            })*
        }
    };
}
binary!(modulo Modulo, min Minimum, max Maximum, less Less, less_or_equal LessOrEqual, greater Greater, greater_or_equal GreaterOrEqual, equal Equal);

macro_rules! operator {
    ($($trait:ident $name:ident $operation:ident),*) => {
        $(impl<T: Into<Field>> std::ops::$trait<T> for Field {
            type Output = Field;
            fn $name(self, other: T) -> Field {
                Field::Binary(Binary::$operation, Box::new(self), Box::new(other.into()))
            }
        })*
    };
}
operator!(Add add Add, Sub sub Subtract, Mul mul Multiply, Div div Divide);

impl std::ops::Neg for Field {
    type Output = Field;
    fn neg(self) -> Field {
        Field::Unary(Unary::Negate, Box::new(self))
    }
}
