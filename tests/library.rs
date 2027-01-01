use sator::kit::{self, Along, Choice, Growth, Hanging, Misses, Piece, Rule, Socket, Solid, Stopped, Within};
use sator::operations::{Transform, copy_named_to_points, copy_to_points, delete, grid, merge, set_attribute, transform};
use sator::{Attribute, Error, Field, Geometry, Holds, Level, Meaning, Values, math};

#[path = "../examples/checksum.rs"]
mod checksum;
use checksum::blocks;

/// Without the report.
fn grow(geometry: &Geometry, kit: &[Piece], growth: &Growth) -> Result<Geometry, Error> {
    kit::grow(geometry, kit, growth).map(|(geometry, _)| geometry)
}

fn hang(geometry: &Geometry, kit: &[Piece], hanging: &Hanging) -> Result<Geometry, Error> {
    kit::hang(geometry, kit, hanging).map(|(lines, _)| lines)
}

/// Two triangles that share an edge: 4 points, 6 vertices, 2 primitives.
fn two_triangles() -> Geometry {
    let mut g = Geometry::from_points(vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [1., 1., 0.]]);
    g.add_primitive(&[0, 1, 2], true).unwrap();
    g.add_primitive(&[2, 1, 3], true).unwrap();
    g
}

fn numbers(g: &Geometry, field: &Field) -> Vec<f32> {
    let g = set_attribute(g, Level::Point, "out", field).unwrap();
    g.attribute(Level::Point, "out").unwrap().floats().unwrap().to_vec()
}

#[test]
fn shared_points_are_counted_once() {
    let g = two_triangles();
    let counts = [Level::Point, Level::Vertex, Level::Primitive, Level::Detail].map(|level| g.count(level));
    assert_eq!(counts, [4, 6, 2, 1]);
    assert_eq!(g.vertices(), [0, 1, 2, 2, 1, 3]);
}

#[test]
fn grid_is_centered_and_x_changes_fastest() {
    let g = grid([2, 3, 1], [1.0, 2.0, 5.0]).unwrap();
    assert_eq!(g.count(Level::Point), 6);
    assert_eq!(g.positions()[..9], [-0.5, -2.0, 0.0, 0.5, -2.0, 0.0, -0.5, 0.0, 0.0]);
    assert_eq!(grid([0, 3, 1], [1.0; 3]).unwrap().count(Level::Point), 0);
}

#[test]
fn deleting_by_distance_makes_a_tunnel() {
    let distance = Field::vector([Field::position().component(0), Field::position().component(1)]).length();
    let g = delete(&grid([10, 10, 4], [1.0; 3]).unwrap(), Level::Point, &distance.less(4.0)).unwrap();
    assert!(g.count(Level::Point) > 0 && g.count(Level::Point) < 400);
    assert!(g.positions().chunks(3).all(|p| (p[0] * p[0] + p[1] * p[1]).sqrt() >= 4.0));
}

#[test]
fn deleting_a_point_updates_everything_that_refers_to_it() {
    let mut g = two_triangles();
    g.set_attribute(Level::Primitive, "name", Attribute::new(1, Values::String(vec!["a".into(), "b".into()])).unwrap()).unwrap();
    g.set_attribute(Level::Point, "list", Attribute::arrays(1, &[1, 0, 2, 1], Values::Int(vec![7, 8, 9, 10])).unwrap()).unwrap();
    g.set_group(Level::Point, "last", vec![false, false, false, true]).unwrap();
    g.set_edge_group("sides", [[0, 1], [3, 2]]).unwrap();
    let g = delete(&g, Level::Point, &Field::Number.equal(0.0)).unwrap();
    assert_eq!([g.count(Level::Point), g.count(Level::Vertex), g.count(Level::Primitive)], [3, 3, 1]);
    assert_eq!(g.vertices(), [1, 0, 2]);
    assert_eq!(g.attribute(Level::Primitive, "name").unwrap().strings().unwrap(), ["b"]);
    let list = g.attribute(Level::Point, "list").unwrap();
    assert_eq!((list.range(0), list.range(1), list.ints().unwrap()), (0..0, 0..2, &[8, 9, 10][..]));
    assert_eq!(g.group(Level::Point, "last").unwrap(), [false, false, true]);
    assert_eq!(g.edge_group("sides").unwrap().iter().collect::<Vec<_>>(), [&[1, 2]]);
}

#[test]
fn deleting_a_primitive_removes_only_the_points_it_alone_used() {
    let g = delete(&two_triangles(), Level::Primitive, &Field::Number.equal(0.0)).unwrap();
    assert_eq!([g.count(Level::Point), g.count(Level::Primitive)], [3, 1]);
    assert_eq!(g.vertices(), [1, 0, 2]);
}

#[test]
fn new_elements_get_the_default() {
    let mut g = Geometry::from_points(vec![[0.0; 3]; 3]);
    let weight = Attribute::new(1, Values::Float(vec![])).unwrap().with_default(Values::Float(vec![0.5])).unwrap();
    g.set_attribute(Level::Primitive, "weight", weight).unwrap();
    g.add_primitive(&[0, 1, 2], false).unwrap();
    assert_eq!(g.attribute(Level::Primitive, "weight").unwrap().floats().unwrap(), [0.5]);
}

#[test]
fn the_most_specific_level_wins() {
    let mut g = two_triangles();
    let value = |count, x| Attribute::new(1, Values::Float(vec![x; count])).unwrap();
    g.set_attribute(Level::Detail, "Alpha", value(1, 1.0)).unwrap();
    g.set_attribute(Level::Point, "Alpha", value(4, 2.0)).unwrap();
    assert_eq!(g.find_attribute("Alpha").unwrap().0, Level::Point);
    g.set_attribute(Level::Vertex, "Alpha", value(6, 3.0)).unwrap();
    assert_eq!(g.find_attribute("Alpha").unwrap().0, Level::Vertex);
}

#[test]
fn operations_leave_their_input_alone() {
    let before = two_triangles();
    let copy = before.clone();
    set_attribute(&before, Level::Point, "P", &(Field::position() * 2.0)).unwrap();
    delete(&before, Level::Point, &1.0.into()).unwrap();
    assert_eq!(before, copy);
}

#[test]
fn randomness_follows_id() {
    let g = set_attribute(&grid([8, 1, 1], [1.0; 3]).unwrap(), Level::Point, "id", &Field::Number).unwrap();
    let all = numbers(&g, &Field::random(1, 5));
    let some = numbers(&delete(&g, Level::Point, &Field::Number.less(3.0)).unwrap(), &Field::random(1, 5));
    assert_eq!(some, all[3..]);
    assert_ne!(all, numbers(&g, &Field::random(1, 6)));
    assert!(all.iter().all(|x| (0.0..1.0).contains(x)));
}

#[test]
fn randomness_never_reaches_one() {
    // With seed 5, these produce numbers so close to 1 that 32 bits would round them up.
    let mut g = Geometry::from_points(vec![[0.0; 3]; 2]);
    g.set_attribute(Level::Point, "id", Attribute::new(1, Values::Int(vec![24703264, 84196775])).unwrap()).unwrap();
    assert!(numbers(&g, &Field::random(1, 5)).iter().all(|&x| x > 0.999 && x < 1.0));
    assert!(numbers(&g, &(Field::random(1, 5) * 6.0)).iter().all(|&x| x < 6.0));
}

#[test]
fn every_nan_has_the_same_bits() {
    let g = grid([2, 1, 1], [1.0; 3]).unwrap();
    let zero = || Field::position() * 0.0;
    for field in [zero() / zero(), (zero() - 1.0).sqrt(), -(zero() / zero())] {
        assert!(numbers(&g, &field).iter().all(|x| x.to_bits() == 0x7FC0_0000));
    }
}

#[test]
fn setting_never_replaces_text_or_arrays() {
    let mut g = Geometry::from_points(vec![[0.0; 3]; 2]);
    let text = Attribute::new(1, Values::String(vec!["a".into(), "b".into()])).unwrap();
    let list = Attribute::arrays(1, &[2, 0], Values::Float(vec![1.0, 2.0])).unwrap();
    g.set_attribute(Level::Point, "name", text).unwrap();
    g.set_attribute(Level::Point, "list", list).unwrap();
    for (name, holds) in [("name", Holds::Text), ("list", Holds::Arrays)] {
        let error = set_attribute(&g, Level::Point, name, &1.0.into()).unwrap_err();
        assert_eq!(error, Error::UnsettableAttribute { name: name.into(), level: Level::Point, holds });
        g.remove_attribute(Level::Point, name);
        assert!(set_attribute(&g, Level::Point, name, &1.0.into()).is_ok());
    }
}

#[test]
fn setting_never_changes_the_size() {
    let mut g = Geometry::from_points(vec![[0.0; 3]; 2]);
    let half = Values::Float(vec![0.5]);
    let weight = Attribute::new(1, Values::Float(vec![1.0, 2.0])).unwrap().with_default(half.clone()).unwrap();
    g.set_attribute(Level::Point, "weight", weight).unwrap();

    let same = set_attribute(&g, Level::Point, "weight", &3.0.into()).unwrap();
    let same = same.attribute(Level::Point, "weight").unwrap();
    assert_eq!((same.floats().unwrap(), same.default()), (&[3.0, 3.0][..], &half));

    let error = set_attribute(&g, Level::Point, "weight", &Field::position()).unwrap_err();
    assert_eq!(error, Error::AttributeSize { name: "weight".into(), level: Level::Point, size: 1, found: 3 });
    g.remove_attribute(Level::Point, "weight");
    let replaced = set_attribute(&g, Level::Point, "weight", &Field::position()).unwrap();
    assert_eq!(replaced.attribute(Level::Point, "weight").unwrap().size(), 3);

    // The position cannot be removed, so its error does not suggest it.
    let error = set_attribute(&g, Level::Point, "P", &1.0.into()).unwrap_err();
    assert_eq!(error, Error::InvalidPosition { size: 1, holds: Holds::Floats });
}

#[test]
fn integers_are_rounded_down_and_never_cut() {
    let g = Geometry::from_points(vec![[0.0; 3]; 2]);
    let set = |field: Field| set_attribute(&g, Level::Point, "id", &field);
    let ids = |field| set(field).unwrap().attribute(Level::Point, "id").unwrap().ints().unwrap().to_vec();
    assert_eq!(ids(Field::Number - 0.5), [-1, 0]);
    // The lowest and highest that fit, also before rounding down.
    assert_eq!(ids(Field::Number * 4294967295.0 - 2147483648.0), [i32::MIN, i32::MAX]);
    assert_eq!(ids(2147483647.9.into()), [i32::MAX; 2]);

    let only_second = |x: f64| Field::Number.select(x, 0.0);
    for (x, text) in [(f64::NAN, "NaN"), (f64::INFINITY, "inf"), (2147483648.0, "2147483648"), (-2147483648.5, "-2147483648.5")] {
        let expected = format!(
            "the point attribute id holds integers, and the field gives {text} for point 1: \
             it has to be from -2147483648 to 2147483647"
        );
        assert_eq!(set(only_second(x)).unwrap_err().to_string(), expected);
    }
    // The element is named, not the position among all the numbers.
    let pair = Field::vector([0.0.into(), only_second(3e9)]);
    let error = set(pair).unwrap_err();
    assert_eq!(error, Error::IntegerRange { name: "id".into(), level: Level::Point, number: 1, value: 3e9 });
}

#[test]
fn noise_is_smooth_and_zero_at_whole_coordinates() {
    let line = set_attribute(&grid([200, 1, 1], [0.05; 3]).unwrap(), Level::Point, "P", &(Field::position() + 0.5 * 0.05)).unwrap();
    let values = numbers(&line, &Field::noise(Field::position() + [0.0, 0.3, 0.7], 1));
    assert!(values.windows(2).all(|w| (w[0] - w[1]).abs() < 0.2));
    assert!(values.iter().all(|x| x.abs() <= 1.1) && values.iter().any(|x| x.abs() > 0.2));
    assert!(numbers(&grid([3, 3, 3], [1.0; 3]).unwrap(), &Field::noise(Field::position(), 1)).iter().all(|&x| x == 0.0));
}

#[test]
fn sine_and_cosine_are_accurate() {
    for i in -2000..2000 {
        let x = i as f64 * 0.137;
        assert!((math::sin(x) - x.sin()).abs() < 1e-13, "sin {x}");
        assert!((math::cos(x) - x.cos()).abs() < 1e-13, "cos {x}");
    }
}

#[test]
fn mistakes_are_reported() {
    let mut g = two_triangles();
    let text = |count| Attribute::new(1, Values::String(vec!["a".into(); count])).unwrap();
    let floats = |size, count| Attribute::new(size, Values::Float(vec![0.0; count]));
    g.set_attribute(Level::Point, "name", text(4)).unwrap();
    g.set_attribute(Level::Point, "weight", floats(1, 4).unwrap()).unwrap();
    let p = Field::position;
    let set = |level, name, field: Field| set_attribute(&g, level, name, &field).unwrap_err();
    let get = |field| set(Level::Point, "out", field);
    let mut other = g.clone();
    let errors = [
        (get(Field::attribute("wieght")), "there is no point attribute named wieght: the point level has P, name, weight"),
        (set(Level::Detail, "out", Field::attribute("a")), "there is no detail attribute named a: the detail level has no attributes"),
        (set(Level::Primitive, "out", p()), "there is no primitive attribute named P: only the primitive level is read here, and P is on: point"),
        (get(Field::attribute("name")), "a field cannot read the point attribute name: it holds text, and fields are plain numbers"),
        (set(Level::Point, "name", 1.0.into()), "a field cannot set the point attribute name: it holds text, and fields are plain numbers. To replace it, remove it first"),
        (set(Level::Point, "weight", p()), "the point attribute weight has size 1 and the field has size 3: to replace it, remove it first"),
        (set(Level::Point, "P", 1.0.into()), "the point attribute P has to hold floats with size 3, and this holds floats with size 1"),
        (get(p() + [1.0, 2.0]), "add cannot combine a field of size 3 with one of size 2: the sizes have to be equal, or one of them 1"),
        (get(Field::Number.select(p(), [1.0, 2.0])), "select cannot combine a field of size 3 with one of size 2: the sizes have to be equal, or one of them 1"),
        (get(p().select(1.0, 2.0)), "the condition of a select has size 3: it has to be 1, because the values have size 1"),
        (get(Field::from([1.0, 2.0]).select(p(), 0.0)), "the condition of a select has size 2: it has to be 1, or 3 like the values"),
        (get(Field::noise([0.0; 4], 1)), "the position of a noise has size 4: it has to be 1, 2 or 3"),
        (get(Field::random(0, 1)), "a random field needs at least one number"),
        (get(p().component(3)), "there is no component 3: the field has size 3, and components count from 0"),
        (delete(&g, Level::Point, &p()).unwrap_err(), "the field that selects elements has size 3: it has to be 1, such as one component or the length"),
        (delete(&g, Level::Detail, &0.0.into()).unwrap_err(), "delete does not work on the detail level: it has to be point or primitive"),
        (other.add_primitive(&[9], true).unwrap_err(), "there is no point 9: the point level has 4 elements, counting from 0"),
        (other.set_attribute(Level::Point, "name", text(3)).unwrap_err(), "name is for 3 elements, and the point level has 4"),
        (other.set_group(Level::Detail, "all", vec![true]).unwrap_err(), "the group all cannot be on the detail level: it has to be point, vertex or primitive"),
        (floats(0, 0).unwrap_err(), "an attribute cannot have size 0: it has to be at least 1"),
        (floats(3, 7).unwrap_err(), "7 values do not divide into elements of size 3: the number has to be a multiple of 3"),
        (Attribute::arrays(2, &[1, 2], Values::Int(vec![0; 4])).unwrap_err(), "the lengths of the arrays add up to 6 values, and there are 4"),
        (text(1).with_default(Values::Int(vec![0])).unwrap_err(), "the default holds integers and the attribute holds text: they have to be the same"),
        (floats(3, 3).unwrap().with_default(Values::Float(vec![0.0])).unwrap_err(), "the default has size 1 and the attribute has size 3: they have to be the same"),
    ];
    for (error, message) in errors {
        assert_eq!(error.to_string(), message);
    }
    let missing = Error::MissingAttribute {
        name: "P".into(),
        level: Level::Primitive,
        other_levels: vec![Level::Point],
        available: vec![],
    };
    assert_eq!(set(Level::Primitive, "out", p()), missing);
}

fn floats(size: usize, values: &[f32]) -> Attribute {
    Attribute::new(size, Values::Float(values.to_vec())).unwrap()
}

fn texts(values: &[&str]) -> Attribute {
    Attribute::new(1, Values::String(values.iter().map(|x| x.to_string()).collect())).unwrap()
}

/// Points that say which piece stands there.
fn named(places: &[([f32; 3], &str)]) -> Geometry {
    let mut g = Geometry::from_points(places.iter().map(|(at, _)| *at).collect());
    g.set_attribute(Level::Point, "name", texts(&places.iter().map(|(_, name)| *name).collect::<Vec<_>>())).unwrap();
    g
}

/// Turns something by a quaternion, apart from how the library does it.
fn turned(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let axis = [q[0], q[1], q[2]];
    let t = cross(axis, v).map(|x| x * 2.0);
    let s = cross(axis, t);
    std::array::from_fn(|k| v[k] + q[3] * t[k] + s[k])
}

fn assert_close(a: &[f32], b: &[f32]) {
    assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5), "{a:?} is not {b:?}");
}

#[test]
fn merging_keeps_everything_and_fills_in_defaults() {
    let mut a = two_triangles();
    a.set_attribute(Level::Primitive, "name", texts(&["a", "b"])).unwrap();
    a.set_attribute(Level::Detail, "title", texts(&["first"])).unwrap();
    a.set_group(Level::Point, "last", vec![false, false, false, true]).unwrap();
    a.set_edge_group("sides", [[0, 1]]).unwrap();
    let mut b = two_triangles();
    b.set_attribute(Level::Point, "weight", floats(1, &[1., 2., 3., 4.]).with_default(Values::Float(vec![0.5])).unwrap()).unwrap();
    b.set_attribute(Level::Point, "list", Attribute::arrays(1, &[1, 0, 2, 1], Values::Int(vec![7, 8, 9, 10])).unwrap()).unwrap();
    b.set_attribute(Level::Detail, "title", texts(&["second"])).unwrap();
    b.set_edge_group("sides", [[2, 3]]).unwrap();
    let dots = Geometry::from_points(vec![[9.0; 3]]);
    let g = merge([&a, &dots, &b]).unwrap();
    assert_eq!([Level::Point, Level::Vertex, Level::Primitive, Level::Detail].map(|level| g.count(level)), [9, 12, 4, 1]);
    assert_eq!(g.vertices(), [0, 1, 2, 2, 1, 3, 5, 6, 7, 7, 6, 8]);
    assert_eq!(g.primitives().iter().map(|p| p.first_vertex).collect::<Vec<_>>(), [0, 3, 6, 9]);
    assert_eq!(g.positions()[12..18], [9., 9., 9., 0., 0., 0.]);
    assert_eq!(g.attribute(Level::Primitive, "name").unwrap().strings().unwrap(), ["a", "b", "", ""]);
    assert_eq!(g.attribute(Level::Point, "weight").unwrap().floats().unwrap(), [0.5, 0.5, 0.5, 0.5, 0.5, 1., 2., 3., 4.]);
    let list = g.attribute(Level::Point, "list").unwrap();
    assert_eq!((list.count(), list.range(4), list.range(5), list.range(7), list.range(8)), (9, 0..0, 0..1, 1..3, 3..4));
    assert_eq!(g.attribute(Level::Detail, "title").unwrap().strings().unwrap(), ["first"]);
    assert_eq!(g.group(Level::Point, "last").unwrap(), [false, false, false, true, false, false, false, false, false]);
    assert_eq!(g.edge_group("sides").unwrap().iter().collect::<Vec<_>>(), [&[0, 1], &[7, 8]]);
    assert_eq!(merge([&a]).unwrap(), a);
    assert_eq!(merge([]).unwrap(), Geometry::default());

    let with = |attribute| {
        let mut g = Geometry::from_points(vec![[0.0; 3]]);
        g.set_attribute(Level::Point, "x", attribute).unwrap();
        g
    };
    let wrong = |a, b| merge([&dots, &with(a), &with(b)]).unwrap_err().to_string();
    assert_eq!(wrong(floats(1, &[0.]), floats(3, &[0.; 3])), "the point attribute x holds floats with size 3 in geometry 2, and floats with size 1 in one before it: make them the same, or remove one");
    let array = |values| Attribute::arrays(1, &[1], values).unwrap();
    assert_eq!(wrong(floats(1, &[0.]), array(Values::Float(vec![0.]))), "the point attribute x holds arrays with size 1 in geometry 2, and floats with size 1 in one before it: make them the same, or remove one");
    assert_eq!(wrong(array(Values::Int(vec![0])), array(Values::Float(vec![0.]))), "the point attribute x holds floats with size 1 in geometry 2, and integers with size 1 in one before it: make them the same, or remove one");
    let meaning = |meaning| floats(3, &[0.; 3]).with_meaning(meaning);
    assert_eq!(wrong(meaning(Meaning::Vector), meaning(Meaning::Normal)), "the point attribute x means Normal in geometry 2, and Vector in one before it: make them the same, or remove one");
}

#[test]
fn a_transform_moves_attributes_as_their_meaning_says() {
    let mut g = Geometry::from_points(vec![[1.0, 0.0, 0.0]]);
    let leaning = [0.6, 0.8, 0.0];
    for (name, attribute) in [
        ("N", floats(3, &[1.2, 1.6, 0.0])),
        ("v", floats(3, &leaning)),
        ("Cd", floats(3, &leaning)),
        ("other", floats(3, &leaning)),
        ("orient", floats(4, &[0., 0., 0., 1.])),
        ("pscale", floats(1, &[2.0])),
    ] {
        g.set_attribute(Level::Point, name, attribute).unwrap();
    }
    g.set_attribute(Level::Detail, "center", floats(3, &[1., 0., 0.]).with_meaning(Meaning::Position)).unwrap();
    // Scaled to (2, 0, 0), turned to (0, 2, 0), and then moved.
    let change = Transform { translate: [0.0, 0.0, 5.0], rotate: [0.0, 0.0, 90.0], scale: [2.0, 1.0, 1.0] };
    let moved = transform(&g, &change).unwrap();
    let get = |name| moved.attribute(Level::Point, name).unwrap().floats().unwrap();
    assert_close(moved.positions(), &[0., 2., 5.]);
    assert_close(moved.attribute(Level::Detail, "center").unwrap().floats().unwrap(), &[0., 2., 5.]);
    assert_close(get("v"), &[-0.8, 1.2, 0.]);
    // Square to what was square to it, (-0.8, 0.6, 0), and still 2 long.
    let (n, along) = (get("N"), [-0.6, -1.6, 0.0]);
    assert!((n[0] * along[0] + n[1] * along[1]).abs() < 1e-5);
    assert!(((n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() - 2.0).abs() < 1e-5);
    assert_close(get("orient"), &[0., 0., 0.5f32.sqrt(), 0.5f32.sqrt()]);
    assert_eq!((get("Cd"), get("other"), get("pscale")), (&leaning[..], &leaning[..], &[2.0][..]));
    // About X first, then Y, then Z.
    let turned = transform(&Geometry::from_points(vec![[0., 1., 0.]]), &Transform { rotate: [90.0, 90.0, 0.0], ..Default::default() }).unwrap();
    assert_close(turned.positions(), &[1., 0., 0.]);
    assert_eq!(transform(&g, &Transform::default()).unwrap().positions(), g.positions());

    let wrong = |change| transform(&g, &change).unwrap_err().to_string();
    assert_eq!(wrong(Transform { scale: [1.0, -1.0, 1.0], ..Default::default() }), "the scale is -1: it has to be a number above 0 in each direction");
    assert_eq!(wrong(Transform { rotate: [f64::NAN, 0.0, 0.0], ..Default::default() }), "the translate and rotate of a transform have to be finite numbers");
    g.set_attribute(Level::Point, "flow", floats(2, &[0., 1.]).with_meaning(Meaning::Vector)).unwrap();
    assert_eq!(transform(&g, &change).unwrap_err().to_string(), "the point attribute flow means Vector, which needs floats with size 3, and it holds floats with size 2: change its meaning or its values");
}

#[test]
fn copies_are_placed_like_in_houdini() {
    // Its points show where the axes of a copy go.
    let axes = Geometry::from_points(vec![[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]);
    let copy = |attributes: &[(&str, &[f32])]| {
        let mut point = Geometry::from_points(vec![[0.0; 3]]);
        for (name, values) in attributes {
            point.set_attribute(Level::Point, name, floats(values.len(), values)).unwrap();
        }
        copy_to_points(&axes, &point).map(|g| g.positions().to_vec())
    };
    let half = 0.5f32.sqrt();
    let (orient, n, up): (&[f32], &[f32], &[f32]) = (&[0., 0., half, half], &[5., 0., 0.], &[1., 0., 2.]);
    assert_close(&copy(&[]).unwrap(), &[1., 0., 0., 0., 1., 0., 0., 0., 1.]);
    assert_close(&copy(&[("orient", orient), ("N", n)]).unwrap(), &[0., 1., 0., -1., 0., 0., 0., 0., 1.]);
    // Z along N, and Y as close to up as it can be.
    assert_close(&copy(&[("N", n), ("up", up), ("v", &[0., 1., 0.])]).unwrap(), &[0., 1., 0., 0., 0., 1., 1., 0., 0.]);
    // The shortest turn.
    assert_close(&copy(&[("v", n)]).unwrap(), &[0., 0., -1., 0., 1., 0., 1., 0., 0.]);
    assert_close(&copy(&[("N", n), ("up", n)]).unwrap(), &[0., 0., -1., 0., 1., 0., 1., 0., 0.]);
    assert_close(&copy(&[("N", &[0., 0., -1.])]).unwrap()[6..], &[0., 0., -1.]);
    assert_close(&copy(&[("N", &[0.; 3])]).unwrap(), &[1., 0., 0., 0., 1., 0., 0., 0., 1.]);
    assert_close(&copy(&[("pscale", &[2.]), ("scale", &[1., 3., 0.5]), ("orient", orient)]).unwrap(), &[0., 2., 0., -6., 0., 0., 0., 0., 1.]);
    let wrong = |attributes: &[(&str, &[f32])]| copy(attributes).unwrap_err().to_string();
    assert_eq!(wrong(&[("pscale", &[0.])]), "the scale of point 0 is 0: pscale and scale have to be above 0. To have nothing there, delete the point first");
    assert_eq!(wrong(&[("pscale", &[1., 1.])]), "the point attribute pscale has to hold floats with size 1, and this holds floats with size 2");
    assert_eq!(wrong(&[("N", &[0., f32::NAN, 0.])]), "the point attribute N is not finite for point 0: nothing can be placed there");
}

#[test]
fn copies_take_the_attributes_of_their_points() {
    let shape = set_attribute(&two_triangles(), Level::Point, "Cd", &[1.0, 1.0, 1.0].into()).unwrap();
    let shape = set_attribute(&shape, Level::Primitive, "side", &Field::Number).unwrap();
    let dot = Geometry::from_points(vec![[0.0; 3]]);
    let mut points = Geometry::from_points(vec![[0.0; 3], [5.0, 0.0, 0.0], [9.0, 0.0, 0.0]]);
    points.set_attribute(Level::Point, "name", texts(&["dot", "pair", "dot"])).unwrap();
    points.set_attribute(Level::Point, "id", Attribute::new(1, Values::Int(vec![7, 8, 9])).unwrap()).unwrap();
    points.set_attribute(Level::Point, "pscale", floats(1, &[1., 2., 1.])).unwrap();
    let shapes = [("pair", &shape), ("dot", &dot)];
    let g = copy_named_to_points(&shapes, &points).unwrap();
    assert_eq!(g.positions(), [0., 0., 0., 5., 0., 0., 7., 0., 0., 5., 2., 0., 7., 2., 0., 9., 0., 0.]);
    assert_eq!(g.vertices(), [1, 2, 3, 3, 2, 4]);
    assert_eq!(g.attribute(Level::Point, "id").unwrap().ints().unwrap(), [7, 8, 8, 8, 8, 9]);
    assert_eq!(g.attribute(Level::Point, "name").unwrap().strings().unwrap()[4..], ["pair", "dot"]);
    assert_eq!(g.attribute(Level::Point, "Cd").unwrap().floats().unwrap()[..6], [0., 0., 0., 1., 1., 1.]);
    assert_eq!(g.attribute(Level::Primitive, "side").unwrap().floats().unwrap(), [0., 1.]);
    assert!(g.attribute(Level::Point, "pscale").is_none());
    // Without points there is nothing, but the attributes are the same.
    let none = copy_named_to_points(&shapes, &delete(&points, Level::Point, &1.0.into()).unwrap()).unwrap();
    assert_eq!((none.count(Level::Point), none.count(Level::Primitive)), (0, 0));
    let all = |g: &Geometry, level| g.attributes(level).map(|(name, _)| name.to_string()).collect::<Vec<_>>();
    assert_eq!((all(&none, Level::Point), all(&none, Level::Primitive)), (all(&g, Level::Point), all(&g, Level::Primitive)));

    let wrong = |shapes: &[(&str, &Geometry)], points| copy_named_to_points(shapes, points).unwrap_err().to_string();
    assert_eq!(wrong(&shapes[..1], &points), "there is no shape named dot, for point 0: there are pair");
    assert_eq!(wrong(&[shapes[0], shapes[0]], &points), "there is more than one shape named pair: each one needs its own name");
    assert!(wrong(&shapes, &two_triangles()).starts_with("the points do not say what stands there"));
}

#[test]
fn a_structure_grows_without_overlaps_and_stays_inside() {
    let p = |axis| Field::position().component(axis).abs();
    let growth = Growth { within: Some(Within { field: p(0).max(p(1)).max(p(2)).less_or_equal(5.0), step: 0.5 }), ..checksum::growth() };
    let pipes = grow(&checksum::start(), &checksum::pipes(), &growth).unwrap();
    let count = pipes.count(Level::Point);
    assert_eq!(count, 201);
    let stopped = grow(&checksum::start(), &checksum::pipes(), &Growth { retreat: 0, ..growth.clone() }).unwrap();
    assert!(stopped.count(Level::Point) < count);
    let (at, orient) = (pipes.positions(), pipes.attribute(Level::Point, "orient").unwrap().floats().unwrap());
    // Every pipe is a cell of a lattice, so two in the same one would overlap.
    let mut cells: Vec<[i32; 3]> = at.chunks(3).zip(orient.chunks(4)).map(|(at, q)| {
        assert!((q.iter().map(|x| x * x).sum::<f32>() - 1.0).abs() < 1e-5);
        // Its middle is half a unit along its own X.
        let along = [1.0 - 2.0 * (q[1] * q[1] + q[2] * q[2]), 2.0 * (q[0] * q[1] + q[2] * q[3]), 2.0 * (q[0] * q[2] - q[1] * q[3])];
        std::array::from_fn(|i| ((at[i] + along[i] * 0.5) * 2.0).round() as i32)
    }).collect();
    assert!(cells.iter().flatten().all(|x| x.abs() <= 10));
    cells.sort();
    cells.dedup();
    assert_eq!(cells.len(), count);
    // Another seed is another structure, and no more than asked for.
    let other = grow(&checksum::start(), &checksum::pipes(), &Growth { seed: 2, most: 20, ..growth }).unwrap();
    assert_eq!(other.count(Level::Point), 21);
    assert_ne!(other.positions()[..60], at[..60]);
}

#[test]
fn rails_take_several_pieces_as_far_apart_as_their_clearance_needs() {
    let socket = |name: &str, out, up, length| Socket { name: name.into(), at: [0.0; 3], out, up, length };
    let solid = |size| Solid { center: [0.0; 3], size };
    let kit = [
        Piece { name: "shelf".into(), solid: vec![], sockets: vec![socket("top", [0., 1., 0.], [0., 0., -1.], 4.0)], ..Default::default() },
        Piece {
            name: "vase".into(),
            solid: vec![solid([0.1; 3])],
            clearance: vec![solid([1.5; 3])],
            sockets: vec![socket("base", [0., -1., 0.], [0., 0., -1.], 0.0)],
        },
    ];
    let shelf = named(&[([10.0, 0.0, 0.0], "shelf")]);
    let vases = |along, chance: Field, within: Option<Field>| {
        let choice = Choice { piece: "vase".into(), socket: "base".into(), turns: vec![0.0], weight: 1.0 };
        let rules = vec![Rule { from: "top".into(), along, chance, choices: vec![choice] }];
        let within = within.map(|field| Within { field, step: 0.5 });
        let growth = Growth { seed: 1, rules, most: 100, generations: 9, retreat: 1, from: None, within, inherit: vec![] };
        let g = grow(&shelf, &kit, &growth).unwrap();
        let mut x: Vec<f32> = g.positions()[3..].iter().step_by(3).copied().collect();
        x.sort_by(f32::total_cmp);
        x
    };
    assert_eq!(vases(Along::Middle, 1.0.into(), None), [10.0]);
    assert_eq!(vases(Along::Every(2.0), 1.0.into(), None), [8.0, 10.0, 12.0]);
    assert!(vases(Along::Every(2.0), 0.0.into(), None).is_empty());
    assert!(vases(Along::Random(50), 1.0.into(), None).windows(2).all(|x| x[1] - x[0] > 1.4999));
    let out = |axis| Some(Field::attribute("N").component(axis).greater(0.5));
    assert_eq!((vases(Along::Middle, 1.0.into(), out(1)).len(), vases(Along::Middle, 1.0.into(), out(0)).len()), (1, 0));
    // The chance can change from place to place: with position, with direction, and at random.
    let x = || Field::position().component(0);
    assert_eq!(vases(Along::Every(2.0), x().greater(9.0), None), [10.0, 12.0]);
    assert_eq!(vases(Along::Every(2.0), Field::attribute("N").component(0), None), [0.0; 0]);
    let some = vases(Along::Every(2.0), Field::random(1, 4).greater(0.5), None);
    assert!(!some.is_empty() && some.len() < 3);
    let some = vases(Along::Every(2.0), 1.0.into(), Some(Field::random(1, 4).greater(0.5)));
    assert!(!some.is_empty() && some.len() < 3);
}

#[test]
fn nothing_thicker_than_the_step_is_missed() {
    let socket = |name: &str, out| Socket { name: name.into(), at: [0.0; 3], out, up: [0., 1., 0.], length: 0.0 };
    let solid = |size| vec![Solid { center: [4.0, 0.0, 0.0], size }];
    let kit = [
        Piece { name: "wall".into(), sockets: vec![socket("hole", [1., 0., 0.])], ..Default::default() },
        Piece { name: "pole".into(), solid: solid([8.0, 0.2, 0.2]), sockets: vec![socket("in", [-1., 0., 0.])], ..Default::default() },
        Piece { name: "light".into(), clearance: solid([8.0, 0.2, 0.2]), sockets: vec![socket("in", [-1., 0., 0.])], ..Default::default() },
    ];
    let wall = named(&[([0.0; 3], "wall")]);
    let added = |piece: &str, step, within: Field| {
        let choice = Choice { piece: piece.into(), socket: "in".into(), turns: vec![0.0], weight: 1.0 };
        let rules = vec![Rule { from: "hole".into(), along: Along::Middle, chance: 1.0.into(), choices: vec![choice] }];
        let growth = Growth { seed: 1, rules, most: 9, generations: 1, retreat: 0, from: None, within: Some(Within { field: within, step }), inherit: vec![] };
        grow(&wall, &kit, &growth).map(|g| g.count(Level::Point) - 1)
    };
    let x = || Field::position().component(0);
    for piece in ["pole", "light"] {
        // Something 0.5 thick in the way, wherever it is.
        for i in 0..30 {
            assert_eq!(added(piece, 0.5, (x() - (0.3 + i as f64 * 0.25)).abs().greater(0.25)).unwrap(), 0, "{piece} {i}");
        }
        assert_eq!(added(piece, 0.5, x().less_or_equal(7.9)).unwrap(), 0);
        // It ends exactly here, which is allowed.
        assert_eq!(added(piece, 0.5, x().less_or_equal(8.0)).unwrap(), 1);
    }
    assert_eq!(added("pole", 0.0, x()).unwrap_err().to_string(), "the step of within is 0: it has to be a number above 0");
    assert_eq!(added("pole", 0.01, x()).unwrap_err().to_string(), "the piece pole has a solid or clearance that needs 353241 checks: it can need up to 100000, with a larger step");
}

#[test]
fn a_structure_follows_id_and_not_the_order_of_its_pieces() {
    let places = [[0.0, 0.0, 0.0], [20.0, 0.0, 0.0], [0.0, 20.0, 0.0], [0.0, 0.0, 3.0]];
    let growth = Growth { most: 10000, generations: 8, ..checksum::growth() };
    let from = |order: [usize; 4]| {
        let mut start = named(&order.map(|i| (places[i], "cross")));
        let ids = Attribute::new(1, Values::Int(order.map(|i| 70 - i as i32).to_vec())).unwrap();
        start.set_attribute(Level::Point, "id", ids).unwrap();
        let g = grow(&start, &checksum::pipes(), &growth).unwrap();
        let ids = g.attribute(Level::Point, "id").unwrap().ints().unwrap().to_vec();
        assert_eq!(ids[..4], order.map(|i| 70 - i as i32));
        let mut pieces: Vec<_> = ids.into_iter().zip(g.positions().chunks(3).map(|p| [0, 1, 2].map(|i| p[i].to_bits()))).collect();
        pieces.sort();
        pieces
    };
    let pieces = from([0, 1, 2, 3]);
    assert!(pieces.len() > 50 && pieces.windows(2).all(|two| two[0].0 != two[1].0));
    assert_eq!(pieces, from([2, 0, 3, 1]));
}

#[test]
fn only_the_chosen_pieces_grow() {
    let growth = Growth { generations: 1, ..checksum::growth() };
    let one = grow(&checksum::start(), &checksum::pipes(), &growth).unwrap();
    assert_eq!(one.count(Level::Point), 3);
    let from = |n: f64| Growth { from: Some(Field::Number.greater_or_equal(n)), ..growth.clone() };
    assert_eq!(grow(&one, &checksum::pipes(), &from(1.0)).unwrap().count(Level::Point), 5);
    assert_eq!(grow(&one, &checksum::pipes(), &from(3.0)).unwrap(), one);
}

#[test]
fn mistakes_in_a_kit_are_reported() {
    let (start, kit, growth) = (checksum::start(), checksum::pipes(), checksum::growth());
    let wrong = |change: &dyn Fn(&mut Geometry, &mut Vec<Piece>, &mut Growth)| {
        let (mut start, mut kit, mut growth) = (start.clone(), kit.clone(), growth.clone());
        change(&mut start, &mut kit, &mut growth);
        grow(&start, &kit, &growth).unwrap_err().to_string()
    };
    assert_eq!(wrong(&|_, _, g| g.rules[0].choices[0].piece = "tube".into()), "there is no piece named tube: the kit has cross, straight, elbow");
    assert_eq!(wrong(&|_, _, g| g.rules[0].choices[0].socket = "out".into()), "the piece straight has no socket named out: it has in, end");
    assert_eq!(wrong(&|_, _, g| g.rules[0].from = "side".into()), "no piece of the kit has a socket named side: they have end, in");
    assert_eq!(wrong(&|_, _, g| g.rules[0].along = Along::Every(0.0)), "the distance along a rail is 0: it has to be a number above 0");
    assert_eq!(wrong(&|_, k, _| k[1].sockets[0].up = [-2.0, 0.0, 0.0]), "the socket in of the piece straight has no direction: out and up cannot be 0 or parallel");
    assert_eq!(wrong(&|_, _, g| g.within = Some(Within { field: Field::position(), step: 0.5 })), "the field that selects elements has size 3: it has to be 1, such as one component or the length");
    assert!(wrong(&|s, _, _| *s = Geometry::from_points(vec![[0.0; 3]])).starts_with("the points do not say what stands there"));
    assert_eq!(wrong(&|_, _, g| g.rules[0].along = Along::Every(f64::INFINITY)), "the distance along a rail is inf: it has to be a number above 0");
    let crowded = |along| wrong(&|_, k, g| { k[1].sockets[1].length = 4.0; g.rules[0].along = along });
    assert_eq!(crowded(Along::Every(1e-6)), "end gets 4000001 places along a rail: it can have up to 10000, with a larger distance or a smaller number");
    assert_eq!(crowded(Along::Random(10001)), "end gets 10001 places along a rail: it can have up to 10000, with a larger distance or a smaller number");
    assert_eq!(wrong(&|_, k, _| k.push(k[1].clone())), "there is more than one piece named straight: each one needs its own name");
    assert_eq!(wrong(&|_, _, g| g.rules.push(g.rules[0].clone())), "there is more than one rule for end: put all its choices in the same one");
    assert_eq!(wrong(&|_, k, _| k[1].solid[0].size[1] = -1.0), "the piece straight has a solid or clearance with size [1.0, -1.0, 1.0]: its center and size have to be finite, and no size below 0");
    assert_eq!(wrong(&|_, k, _| k[1].sockets[0].length = -1.0), "the socket in of the piece straight has length -1: its place and length have to be finite, and the length 0 or more");
    assert_eq!(wrong(&|_, _, g| g.rules[0].choices[0].turns.clear()), "the choice of the piece straight has no turns: it needs at least one, such as 0");
    assert_eq!(wrong(&|_, _, g| g.rules[0].choices[0].turns[0] = f64::NAN), "the choice of the piece straight has the turn NaN: it has to be a finite number of degrees");
    assert_eq!(wrong(&|_, _, g| g.rules[0].choices[0].weight = -1.0), "the choice of the piece straight has the weight -1: it has to be finite, and 0 or more");
    assert_eq!(wrong(&|_, _, g| g.rules[0].chance = f64::NAN.into()), "the chance for end is NaN at [0.0, 0.0, 0.5]: it has to be a number, usually from 0 to 1");
    assert_eq!(wrong(&|_, _, g| g.rules[0].chance = Field::position()), "the chance for end has size 3: it has to be 1, such as one component or the length");
    assert_eq!(wrong(&|_, _, g| g.rules[0].chance = Field::attribute("v")), "there is no point attribute named v: the point level has N, P, id");
    let at = |s: &mut Geometry, places: Vec<[f32; 3]>| {
        *s = named(&places.into_iter().map(|at| (at, "cross")).collect::<Vec<_>>());
    };
    assert_eq!(wrong(&|s, _, _| at(s, vec![[0.0; 3], [5.0, f32::NAN, 0.0]])), "the point attribute P is not finite for point 1: nothing can be placed there");
    assert_eq!(wrong(&|s, _, _| at(s, vec![[9.0; 3], [0.5, 0.5, 0.0], [0.0; 3]])), "the pieces at point 1 and point 2 overlap: remove or move one of them before growing");
    // Pieces that touch are fine, also where 32 bits are too few to place them exactly.
    let mut touching = Geometry::default();
    at(&mut touching, (0..50).map(|i| [30000.1 + i as f32, 0.0, 0.0]).collect());
    assert!(grow(&touching, &kit, &Growth { generations: 0, ..growth.clone() }).is_ok());
    assert_eq!(wrong(&|s, _, _| s.set_attribute(Level::Point, "orient", floats(3, &[0.0; 3])).unwrap()), "the point attribute orient has to hold floats with size 4, and this holds floats with size 3");
}

/// Some blocks of the same world, with positions from the middle of the first.
fn neighbors(numbers: &[[i32; 3]]) -> Geometry {
    let moved = |&number: &[i32; 3]| {
        let translate = std::array::from_fn(|i| (number[i] - numbers[0][i]) as f64 * blocks::SIDE);
        transform(&blocks::block(1, number).unwrap(), &Transform { translate, ..Default::default() }).unwrap()
    };
    merge(&numbers.iter().map(moved).collect::<Vec<_>>()).unwrap()
}

#[test]
fn blocks_fit_together_wherever_they_are() {
    for first in [[0, 0, 0], [-1, -1, -1], [50_000_000, -40_000_000, 7]] {
        let numbers: Vec<[i32; 3]> = (0..8).map(|i| [first[0] + (i & 1), first[1] + (i >> 1 & 1), first[2] + (i >> 2)]).collect();
        let together = neighbors(&numbers);
        let none = Growth { generations: 0, rules: vec![], ..checksum::growth() };
        // Growing nothing still checks that no solid or clearance overlaps, also between blocks.
        assert_eq!(grow(&together, &blocks::kit(), &none).unwrap().count(Level::Point), together.count(Level::Point));
        for name in ["pipe", "branch", "lamp"] {
            let names = together.attribute(Level::Point, "name").unwrap().strings().unwrap();
            assert!(names.iter().filter(|other| *other == name).count() > 50, "{name} {first:?}");
        }
    }
    // The check does find overlaps: here a block meets itself, moved a little.
    let twice = neighbors(&[[0, 0, 0], [0, 0, 0]]);
    let none = Growth { generations: 0, rules: vec![], ..checksum::growth() };
    assert!(matches!(grow(&twice, &blocks::kit(), &none), Err(Error::PiecesOverlap { .. })));
}

#[test]
fn a_block_is_always_the_same_and_unlike_others() {
    let first = blocks::block(1, [3, -2, 5]).unwrap();
    let other = blocks::block(1, [4, -2, 5]).unwrap();
    assert_ne!(first, blocks::block(2, [3, -2, 5]).unwrap());
    assert_ne!(first, other);
    assert_eq!(first, blocks::block(1, [3, -2, 5]).unwrap());
}

#[test]
fn pipes_go_on_through_many_blocks_and_do_not_end_more_at_borders() {
    // The pipes along Z, by row, through a long line of blocks.
    let (length, cells) = (60, blocks::CELLS as i32);
    let mut rows = std::collections::BTreeMap::<[i32; 2], Vec<bool>>::new();
    for z in 0..length {
        let block = blocks::block(1, [2, 1, z]).unwrap();
        let (names, orient) = (block.attribute(Level::Point, "name").unwrap(), block.attribute(Level::Point, "orient").unwrap());
        for (i, p) in block.positions().chunks(3).enumerate() {
            if names.strings().unwrap()[i] == "pipe" && orient.floats().unwrap()[i * 4 + 1] != 0.0 {
                let cell = [0, 1, 2].map(|k| (p[k] as f64 / blocks::STEP + 3.5).round() as i32);
                let row = rows.entry([cell[0], cell[1]]).or_insert_with(|| vec![false; (length * cells) as usize]);
                row[(z * cells + cell[2]) as usize] = true;
            }
        }
    }
    let (mut runs, mut pipes, mut ends) = (0, 0, [0; 8]);
    for row in rows.values() {
        pipes += row.iter().filter(|&&pipe| pipe).count();
        for (i, two) in row.windows(2).enumerate() {
            if two[0] != two[1] {
                ends[(i + 1) % 8] += 1;
            }
            runs += usize::from(two[0] && !two[1]);
        }
        runs += usize::from(row[row.len() - 1]);
    }
    println!("{runs} runs, {pipes} pipes, ends by place in the block {ends:?}");
    // More than 5 blocks long, on average.
    assert!(pipes > runs * 40);
    assert!(ends[0] * 3 < ends.iter().sum::<i32>(), "{ends:?}");
}

#[test]
fn the_path_through_the_world_stays_clear() {
    let kit = blocks::kit();
    for z in [0, 9, 4_000_000] {
        let block = blocks::block(1, [0, 0, z]).unwrap();
        let (names, orient) = (block.attribute(Level::Point, "name").unwrap(), block.attribute(Level::Point, "orient").unwrap());
        for (i, p) in block.positions().chunks(3).enumerate() {
            let piece = kit.iter().find(|piece| piece.name == names.strings().unwrap()[i]).unwrap();
            let q: [f32; 4] = std::array::from_fn(|k| orient.floats().unwrap()[i * 4 + k]);
            for solid in &piece.solid {
                // Many points along it, turned like the piece.
                for step in 0..=100 {
                    let v = [solid.center[0] + solid.size[0] * (step as f32 / 100.0 - 0.5), solid.center[1], solid.center[2]];
                    let [x, y, _] = turned(q, v);
                    assert!(((p[0] + x).powi(2) + (p[1] + y).powi(2)).sqrt() > blocks::CLEAR as f32 - 0.02, "{} at {p:?}", piece.name);
                }
            }
        }
    }
}

/// Posts with hooks on their sides, and a wall, which has none.
fn posts(places: &[([f32; 3], &str)]) -> (Geometry, Vec<Piece>) {
    let hook = |x: f32| Socket { name: "hook".into(), at: [x * 0.1, 1.9, 0.0], out: [x, 0., 0.], up: [0., 1., 0.], length: 0.0 };
    let top = Socket { name: "top".into(), at: [0., 2., 0.], out: [0., 1., 0.], up: [0., 0., 1.], length: 0.0 };
    let solid = |size: [f32; 3]| vec![Solid { center: [0.0, size[1] * 0.5, 0.0], size }];
    let kit = vec![
        Piece { name: "post".into(), solid: solid([0.2, 2.0, 0.2]), sockets: vec![hook(1.0), hook(-1.0), top], ..Default::default() },
        Piece { name: "wall".into(), solid: solid([0.1, 3.0, 2.0]), ..Default::default() },
        Piece { name: "curb".into(), solid: solid([0.1, 1.0, 2.0]), ..Default::default() },
        Piece { name: "air".into(), clearance: solid([0.1, 3.0, 2.0]), ..Default::default() },
    ];
    (named(places), kit)
}

fn hanging() -> Hanging {
    Hanging {
        seed: 1,
        from: "hook".into(),
        along: Along::Middle,
        chance: 1.0.into(),
        distance: [1.0, 5.0],
        slack: [0.1, 0.1],
        radius: 0.02,
        most: 2,
        apart: None,
        within: None,
        segments: 16,
    }
}

#[test]
fn a_line_hangs_between_two_places() {
    let (g, kit) = posts(&[([0.0; 3], "post"), ([4.0, 1.0, 0.0], "post")]);
    let line = hang(&g, &kit, &hanging()).unwrap();
    assert_eq!((line.count(Level::Primitive), line.count(Level::Point)), (1, 19));
    assert!(!line.primitives()[0].closed);
    let mut points: Vec<[f64; 3]> = line.positions().chunks(3).map(|p| [0, 1, 2].map(|i| p[i] as f64)).collect();
    points.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let distance = |a: [f64; 3], b: [f64; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt();
    // From one hook to the other, 10 % longer than straight, and below it.
    assert!(distance(points[0], [0.1, 1.9, 0.0]) < 1e-5 && distance(points[18], [3.9, 2.9, 0.0]) < 1e-5);
    let hung = &points[1..18];
    let length: f64 = hung.windows(2).map(|two| distance(two[0], two[1])).sum();
    assert!((length / distance(hung[0], hung[16]) - 1.1).abs() < 1e-4, "{length}");
    assert!(hung[1..16].iter().all(|p| p[1] < 1.9 + (p[0] - 0.12) / 3.76 - 0.05));
    // Without slack it is straight.
    let straight = hang(&g, &kit, &Hanging { slack: [0.0, 0.0], ..hanging() }).unwrap();
    assert!(straight.positions().chunks(3).skip(1).take(17).all(|p| (p[1] - (1.9 + (p[0] - 0.12) / 3.76)).abs() < 1e-4));
}

#[test]
fn a_line_is_not_made_through_anything() {
    let count = |between: &[([f32; 3], &str)], change: &dyn Fn(&mut Hanging)| {
        let (g, kit) = posts(&[&[([0.0; 3], "post"), ([4.0, 0.0, 0.0], "post")], between].concat());
        let mut hanging = hanging();
        change(&mut hanging);
        hang(&g, &kit, &hanging).unwrap().count(Level::Primitive)
    };
    let same = |_: &mut Hanging| {};
    assert_eq!(count(&[], &same), 1);
    assert_eq!(count(&[([2.0, 0.0, 0.0], "wall")], &same), 0);
    assert_eq!(count(&[([2.0, 0.0, 0.0], "air")], &same), 0);
    // The curb is only in the way of what hangs low.
    assert_eq!(count(&[([2.0, 0.0, 0.0], "curb")], &same), 1);
    assert_eq!(count(&[([2.0, 0.0, 0.0], "curb")], &|h| h.slack = [0.3, 0.3]), 0);
    // The wall ends 1 to the side. The line is 0.02 thick in each direction.
    assert_eq!(count(&[([2.0, 0.0, 1.019], "wall")], &same), 0);
    assert_eq!(count(&[([2.0, 0.0, 1.021], "wall")], &same), 1);
    // From the top of a post it would go down through the post itself.
    assert_eq!(count(&[], &|h| h.from = "top".into()), 0);
    assert_eq!(count(&[], &|h| (h.from, h.slack) = ("top".into(), [0.0; 2])), 1);
    let z = || Field::position().component(2);
    assert_eq!(count(&[], &|h| h.within = Some(Within { field: z().less_or_equal(0.021), step: 0.2 })), 1);
    assert_eq!(count(&[], &|h| h.within = Some(Within { field: z().less_or_equal(0.019), step: 0.2 })), 0);
    assert_eq!(count(&[], &|h| h.distance = [1.0, 3.7]), 0);
    assert_eq!(count(&[], &|h| h.chance = 0.0.into()), 0);
}

#[test]
fn lines_are_limited_and_do_not_depend_on_order() {
    let places: Vec<[f32; 3]> = (0..12).map(|i| [(i % 4) as f32 * 2.0, 0.0, (i / 4) as f32 * 2.0]).collect();
    let lines = |order: &[usize], change: &dyn Fn(&mut Hanging)| {
        let (mut g, kit) = posts(&order.iter().map(|&i| (places[i], "post")).collect::<Vec<_>>());
        let ints = |values: Vec<i32>| Attribute::new(1, Values::Int(values)).unwrap();
        g.set_attribute(Level::Point, "id", ints(order.iter().map(|&i| i as i32 * 7).collect())).unwrap();
        g.set_attribute(Level::Point, "row", ints(order.iter().map(|&i| i as i32 / 4).collect())).unwrap();
        let mut hanging = hanging();
        change(&mut hanging);
        let lines = hang(&g, &kit, &hanging).unwrap();
        // The posts of both ends, which are the closest ones.
        let post = |v: u32| {
            let p = &lines.positions()[v as usize * 3..][..3];
            places.iter().position(|q| (p[0] - q[0]).abs() < 0.2 && (p[2] - q[2]).abs() < 0.2).unwrap()
        };
        let mut pairs: Vec<[usize; 2]> = lines.primitives().iter().map(|line| {
            let vertices = &lines.vertices()[line.vertices()];
            let (a, b) = (post(vertices[0]), post(vertices[vertices.len() - 1]));
            [a.min(b), a.max(b)]
        }).collect();
        pairs.sort();
        pairs
    };
    let straight: Vec<usize> = (0..12).collect();
    let all = lines(&straight, &|_| {});
    assert!(all.len() > 4 && all.iter().all(|[a, b]| a != b));
    assert_eq!(all, lines(&[5, 2, 11, 0, 7, 9, 1, 3, 10, 4, 8, 6], &|_| {}));
    assert_ne!(all, lines(&straight, &|h| h.seed = 2));
    let one = lines(&straight, &|h| h.most = 1);
    assert!(!one.is_empty() && (0..12).all(|post| one.iter().flatten().filter(|&&other| other == post).count() <= 1));
    let apart = lines(&straight, &|h| h.apart = Some("row".into()));
    assert!(all.iter().any(|[a, b]| a / 4 == b / 4));
    assert!(!apart.is_empty() && apart.iter().all(|[a, b]| a / 4 != b / 4));
}

#[test]
fn mistakes_in_what_hangs_are_reported() {
    let (g, kit) = posts(&[([0.0; 3], "post"), ([4.0, 0.0, 0.0], "post")]);
    let wrong = |change: &dyn Fn(&mut Hanging)| {
        let mut hanging = hanging();
        change(&mut hanging);
        hang(&g, &kit, &hanging).unwrap_err().to_string()
    };
    assert_eq!(wrong(&|h| h.from = "nail".into()), "no piece of the kit has a socket named nail: they have hook, top");
    assert_eq!(wrong(&|h| h.distance = [5.0, 1.0]), "the distance goes from 5 to 1: both have to be finite and 0 or more, with the lower one first");
    assert_eq!(wrong(&|h| h.slack = [-0.1, 0.1]), "the slack goes from -0.1 to 0.1: both have to be finite and 0 or more, with the lower one first");
    assert_eq!(wrong(&|h| h.radius = 0.0), "the radius is 0: it has to be a number above 0");
    assert_eq!(wrong(&|h| h.segments = 1), "a line cannot have 1 segments: it has to be from 2 to 1000");
    assert_eq!(wrong(&|h| h.apart = Some("run".into())), "there is no point attribute named run: the point level has P, name");
    assert_eq!(wrong(&|h| h.within = Some(Within { field: 1.0.into(), step: 1e-6 })), "the longest line needs 5500000 checks: it can need up to 100000, with a larger step");
    assert_eq!(wrong(&|h| h.within = Some(Within { field: Field::attribute("N"), step: 0.2 })), "there is no point attribute named N: the point level has P, id");
}

#[test]
fn new_pieces_inherit_what_is_asked_for() {
    let mut two = merge([&checksum::start(), &transform(&checksum::start(), &Transform { translate: [0., 0., 9.], ..Default::default() }).unwrap()]).unwrap();
    two.set_attribute(Level::Point, "run", floats(1, &[5.0, 6.0])).unwrap();
    two.set_attribute(Level::Point, "other", floats(1, &[1.0, 1.0])).unwrap();
    let growth = Growth { generations: 4, inherit: vec!["run".into()], ..checksum::growth() };
    let g = grow(&two, &checksum::pipes(), &growth).unwrap();
    let get = |name| g.attribute(Level::Point, name).unwrap().floats().unwrap();
    // They cannot have gone further than halfway.
    assert!(g.count(Level::Point) > 12);
    assert!(g.positions().chunks(3).zip(get("run")).all(|(p, &run)| run == if p[2] < 4.5 { 5.0 } else { 6.0 }));
    assert!(get("other")[2..].iter().all(|&x| x == 0.0));
    let wrong = |name: &str| grow(&two, &checksum::pipes(), &Growth { inherit: vec![name.into()], ..growth.clone() }).unwrap_err().to_string();
    assert_eq!(wrong("id"), "a new piece cannot inherit id: each piece has its own P, orient, name and id");
    assert_eq!(wrong("ran"), "there is no point attribute named ran: the point level has P, name, other, run");
}

#[test]
fn cables_stay_in_their_block_and_out_of_everything() {
    let kit = blocks::kit();
    for number in [[0, 0, 0], [0, 0, 1], [3_000_000, 2, -5]] {
        let pieces = blocks::block(1, number).unwrap();
        let cables = blocks::cables(1, number, &pieces).unwrap();
        assert_eq!(cables, blocks::cables(1, number, &pieces).unwrap());
        assert!(cables.count(Level::Primitive) > 10, "{}", cables.count(Level::Primitive));
        let names = pieces.attribute(Level::Point, "name").unwrap().strings().unwrap();
        let orients = pieces.attribute(Level::Point, "orient").unwrap().floats().unwrap();
        let points: Vec<[f32; 3]> = cables.positions().chunks(3).map(|p| [p[0], p[1], p[2]]).collect();
        for line in cables.primitives() {
            let line = &points[line.vertices()];
            assert!(line.iter().flatten().all(|x| x.abs() <= 10.8));
            // Between the ends, which touch what they are attached to.
            for two in line[1..line.len() - 1].windows(2) {
                for step in 0..10 {
                    let at: [f32; 3] = std::array::from_fn(|i| two[0][i] + (two[1][i] - two[0][i]) * step as f32 / 10.0);
                    if number[0] == 0 {
                        assert!((at[0] * at[0] + at[1] * at[1]).sqrt() > 2.99);
                    }
                    for (i, p) in pieces.positions().chunks(3).enumerate() {
                        let away = [0, 1, 2].map(|k| at[k] - p[k]);
                        // Turned back to the space of the piece.
                        let q = [-orients[i * 4], -orients[i * 4 + 1], -orients[i * 4 + 2], orients[i * 4 + 3]];
                        let local = turned(q, away);
                        for solid in &kit.iter().find(|piece| piece.name == names[i]).unwrap().solid {
                            let beyond = [0, 1, 2].map(|k| ((local[k] - solid.center[k]).abs() - solid.size[k] * 0.5).max(0.0));
                            let distance = beyond.iter().map(|x| x * x).sum::<f32>().sqrt();
                            assert!(distance > 0.0198, "{distance} from a {}", names[i]);
                        }
                    }
                }
            }
        }
    }
}

/// The same number as the WebAssembly build. See `scripts/determinism.mjs`.
#[test]
fn the_result_never_changes() {
    assert_eq!(checksum::checksum(), checksum::EXPECTED);
}

#[test]
fn sine_is_right_for_angles_of_any_size() {
    let angles: [(f64, f64, f64); 9] = [
        (1000000.0, -0.34999350217129294, 0.9367521275331447),
        (-1234567.875, 0.4811407782643116, -0.8766433433792858),
        (1000000000.0, 0.5458434494486996, 0.8378871813639024),
        (1000000000000000.0, 0.8582727931702359, -0.5131937377869703),
        (1e18, -0.9929693207404051, 0.11837199021871073),
        (-3.3e25, -0.9901827625315095, 0.13977874225170428),
        (1e100, -0.3806377310050287, 0.9247242387519338),
        (5.319372648326541e255, 1.0, -4.687165924254628e-19),
        (1.7976931348623157e308, 0.004961954789184062, -0.9999876894265599),
    ];
    for (x, sin, cos) in angles {
        assert!((math::sin(x) - sin).abs() < 4e-16 && (math::cos(x) - cos).abs() < 4e-16, "{x}: {} {}", math::sin(x), math::cos(x));
    }
    // Both ways to do it agree where they meet.
    for i in 0..1000 {
        let x = 999_999.0 + f64::from(i) * 0.002;
        assert!((math::sin(x) - x.sin()).abs() < 1e-14, "{x}");
    }
    assert!(math::sin(f64::INFINITY).is_nan() && math::cos(f64::NAN).is_nan());
}

#[test]
fn mistakes_that_were_accepted_are_reported() {
    let message = |error: Error| error.to_string();
    let error = Attribute::arrays(1, &[u32::MAX, 2], Values::Int(vec![5])).unwrap_err();
    assert_eq!(message(error), "the lengths of the arrays add up to 4294967297 values, and there are 1");
    let error = grid([1, 2, 1], [1.0, f32::NAN, 1.0]).unwrap_err();
    assert_eq!(message(error), "the grid has the spacing [1.0, NaN, 1.0]: it has to be finite, and so do the positions it gives");
    assert!(matches!(grid([9, 1, 1], [3e38, 1.0, 1.0]), Err(Error::InvalidSpacing { .. })));
    let error = grid([u32::MAX, u32::MAX, 1], [1.0; 3]).unwrap_err();
    assert_eq!(message(error), "the grid has 18446744065119617025 points: that is more than fit in memory, or than 4294967295, which is the most there can be");
    let line = grid([4, 1, 1], [1.0; 3]).unwrap();
    let root = || Field::position().component(0).sqrt();
    let error = delete(&line, Level::Point, &root()).unwrap_err();
    assert_eq!(message(error), "the field that selects elements is NaN for point 0: compare it with a number, because comparisons with NaN are false");
    assert_eq!(delete(&line, Level::Point, &root().greater(0.0)).unwrap().positions(), [-1.5, 0.0, 0.0, -0.5, 0.0, 0.0]);
    let within = Some(Within { field: root(), step: 0.5 });
    let error = grow(&checksum::start(), &checksum::pipes(), &Growth { within, ..checksum::growth() }).unwrap_err();
    assert!(message(error).starts_with("the field of within is NaN at [-"));
}

#[test]
fn adding_in_place_leaves_copies_alone() {
    let mut g = two_triangles();
    g.set_attribute(Level::Primitive, "side", floats(1, &[1.0, 2.0])).unwrap();
    g.set_attribute(Level::Vertex, "list", Attribute::arrays(1, &[1, 0, 1, 0, 0, 0], Values::Int(vec![7, 8])).unwrap()).unwrap();
    g.set_attribute(Level::Point, "size", floats(1, &[1.0; 4]).with_default(Values::Float(vec![3.0])).unwrap()).unwrap();
    let before = g.clone();
    let same = before.clone();
    g.add_points(&[[5.0, 6.0, 7.0]]);
    g.add_primitive(&[0, 1, 4], true).unwrap();
    assert_eq!(before, same);
    assert_eq!(g.positions()[12..], [5.0, 6.0, 7.0]);
    assert_eq!(g.attribute(Level::Point, "size").unwrap().floats().unwrap()[3..], [1.0, 3.0]);
    assert_eq!(g.attribute(Level::Primitive, "side").unwrap().floats().unwrap(), [1.0, 2.0, 0.0]);
    let list = g.attribute(Level::Vertex, "list").unwrap();
    assert_eq!((list.count(), list.range(2), list.range(8)), (9, 1..2, 2..2));
}

#[test]
fn long_chains_stay_exact() {
    let socket = |name: &str, at, out| Socket { name: name.into(), at, out, up: [0., 1., 0.], length: 0.0 };
    let (start, end) = (socket("in", [0.0; 3], [-1., 0., 0.]), socket("end", [1., 0., 0.], [1., 0., 0.]));
    let side = socket("end", [0.5, 0.0, 0.5], [0., 0., 1.]);
    let piece = |name: &str, sockets| Piece { name: name.into(), sockets, ..Default::default() };
    let kit = [piece("straight", vec![start.clone(), end]), piece("elbow", vec![start, side])];
    let mut first = named(&[([0.0; 3], "straight")]);
    first.set_attribute(Level::Point, "orient", floats(4, &[0.1, 0.2, 0.3, 0.9])).unwrap();
    // Nothing fills space here, so a chain never ends.
    let chain = grow(&first, &kit, &Growth { most: 2000, generations: 2000, retreat: 0, ..checksum::growth() }).unwrap();
    assert_eq!(chain.count(Level::Point), 2001);
    let names = chain.attribute(Level::Point, "name").unwrap().strings().unwrap();
    let at: Vec<[f64; 3]> = chain.positions().chunks(3).map(|p| [0, 1, 2].map(|k| f64::from(p[k]))).collect();
    for (i, two) in at.windows(2).enumerate() {
        let distance = (0..3).map(|k| (two[1][k] - two[0][k]).powi(2)).sum::<f64>().sqrt();
        let right = if names[i] == "straight" { 1.0 } else { 0.5f64.sqrt() };
        assert!((distance - right).abs() < 1e-4, "{i}: {distance}");
    }
}

#[test]
fn growing_in_steps_loses_nothing_far_away() {
    let socket = |x: f32, z: f32| Socket { name: "side".into(), at: [x * 0.35, 0.0, z * 0.35], out: [x, 0.0, z], up: [0., 1., 0.], length: 0.0 };
    let solid = vec![Solid { center: [0.0; 3], size: [0.7, 0.1, 0.7] }];
    let sockets = vec![socket(1.0, 0.0), socket(-1.0, 0.0), socket(0.0, 1.0), socket(0.0, -1.0)];
    let kit = [Piece { name: "tile".into(), solid, sockets, ..Default::default() }];
    let choices = vec![Choice { piece: "tile".into(), socket: "side".into(), turns: vec![0.0], weight: 1.0 }];
    let rules = vec![Rule { from: "side".into(), along: Along::Middle, chance: 1.0.into(), choices }];
    for x in [0.0, 300.1, 2000.1, 30000.1, 900000.1] {
        let start = named(&[([x, 0.0, x * 0.77], "tile")]);
        let growth = |generations| Growth { generations, rules: rules.clone(), most: 1000, retreat: 0, ..checksum::growth() };
        assert_eq!(grow(&start, &kit, &growth(10)).unwrap().count(Level::Point), 221, "{x}");
        // Where rounding is almost as much as a tile is thick, steps cannot be as good.
        if x > 100_000.0 {
            continue;
        }
        let steps = (0..10).fold(start, |g, _| grow(&g, &kit, &growth(1)).unwrap());
        assert_eq!(steps.count(Level::Point), 221, "{x}");
    }
}

#[test]
fn growth_says_why_places_stay_empty() {
    let pipes = checksum::pipes();
    let report = |kit: &[Piece], change: &dyn Fn(&mut Growth)| {
        let mut growth = Growth { retreat: 0, ..checksum::growth() };
        change(&mut growth);
        let (g, report) = kit::grow(&checksum::start(), kit, &growth).unwrap();
        let rule = report.rules[0].clone();
        assert_eq!(rule.joined, g.count(Level::Point) - 1);
        if report.stopped != Stopped::Most {
            assert_eq!(rule.places, rule.joined + rule.skipped + rule.empty);
        }
        (rule, report.stopped, report.to_string())
    };
    // The sockets of the first piece look into it.
    let mut inwards = pipes.clone();
    inwards[0].sockets.iter_mut().for_each(|socket| socket.out = socket.out.map(|x| -x));
    let (rule, stopped, text) = report(&inwards, &|_| {});
    assert_eq!((rule.places, rule.empty, rule.misses), (2, 2, Misses { own: 10, others: 0, outside: 0 }));
    assert_eq!(stopped, Stopped::Finished);
    assert_eq!(text, "end: 2 places, 0 with a piece, 0 left out by the chance, 2 where nothing fits. Of the tries that did not fit, \
        10 overlap the piece they join, 0 overlap others, and 0 are not within. A socket probably looks the wrong way, or is inside a \
        solid or clearance\nIt stopped because every place was tried");
    let outside = Within { field: Field::position().component(0).greater(100.0), step: 0.5 };
    let (rule, ..) = report(&pipes, &|g| g.within = Some(outside.clone()));
    assert_eq!((rule.empty, rule.misses), (2, Misses { own: 0, others: 0, outside: 10 }));
    let (rule, stopped, _) = report(&pipes, &|g| g.rules[0].chance = 0.0.into());
    assert_eq!((rule.places, rule.skipped, stopped), (2, 2, Stopped::Finished));
    let (rule, stopped, text) = report(&pipes, &|g| g.generations = 1);
    assert_eq!((rule.places, rule.joined, stopped), (2, 2, Stopped::Generations));
    assert!(text.ends_with("It stopped after the last generation, with places left"));
    let (rule, stopped, _) = report(&pipes, &|g| g.most = 1);
    assert_eq!((rule.places, rule.joined, stopped), (2, 1, Stopped::Most));
    // Exactly as many as there are places for is not too few.
    assert_eq!(report(&pipes, &|g| (g.most, g.generations) = (2, 1)).1, Stopped::Generations);
    // A long one meets itself. Pieces that are taken back are counted apart.
    let (_, report) = kit::grow(&checksum::start(), &pipes, &Growth { most: 5000, ..checksum::growth() }).unwrap();
    assert!(report.rules[0].misses.others > 0 && report.rules[0].misses.own == 0 && report.rules[0].taken_back > 0, "{report}");
    // A rule for sockets that no piece there has.
    let (_, report) = kit::grow(&checksum::start(), &pipes, &Growth { rules: vec![Rule { from: "in".into(), ..checksum::growth().rules[0].clone() }], ..checksum::growth() }).unwrap();
    assert!(report.to_string().starts_with("in: no places, because no piece that could grow has a socket with this name"));
}

#[test]
fn hanging_says_why_there_are_no_more_lines() {
    let report = |between: &[([f32; 3], &str)], change: &dyn Fn(&mut Hanging)| {
        let (g, kit) = posts(&[&[([0.0; 3], "post"), ([4.0, 0.0, 0.0], "post")], between].concat());
        let mut hanging = hanging();
        change(&mut hanging);
        let (lines, report) = kit::hang(&g, &kit, &hanging).unwrap();
        assert_eq!(lines.count(Level::Primitive), report.lines);
        let (places, misses) = (report.places - report.skipped, report.misses);
        let pairs = report.lines + report.apart + report.distance + report.taken + misses.own + misses.others + misses.outside;
        assert_eq!(pairs, places * places.saturating_sub(1) / 2);
        report
    };
    // Two hooks on each post: one pair looks at each other, and the others are behind a post.
    let open = report(&[], &|_| {});
    assert_eq!((open.places, open.apart, open.lines), (4, 2, 1));
    assert_eq!(report(&[([2.0, 0.0, 0.0], "wall")], &|_| {}).lines, 0);
    assert!(report(&[([2.0, 0.0, 0.0], "wall")], &|_| {}).misses.others > 0);
    assert_eq!(report(&[], &|h| h.distance = [0.0, 1.0]).distance, 4);
    assert_eq!(report(&[], &|h| h.chance = 0.0.into()).skipped, 4);
    let nowhere = report(&[], &|h| h.within = Some(Within { field: 0.0.into(), step: 0.2 }));
    assert!(nowhere.misses.outside > 0 && nowhere.lines == 0);
    assert!(nowhere.to_string().starts_with("0 lines between 4 places, with 0 left out by the chance. Of the other pairs of places, 2 are on"));
}
