use sator::operations::{delete, grid, set_attribute};
use sator::{Attribute, Error, Field, Geometry, Level, Values, math};

#[path = "../examples/checksum.rs"]
mod checksum;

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
    let g = grid([2, 3, 1], [1.0, 2.0, 5.0]);
    assert_eq!(g.count(Level::Point), 6);
    assert_eq!(g.positions()[..9], [-0.5, -2.0, 0.0, 0.5, -2.0, 0.0, -0.5, 0.0, 0.0]);
    assert_eq!(grid([0, 3, 1], [1.0; 3]).count(Level::Point), 0);
}

#[test]
fn deleting_by_distance_makes_a_tunnel() {
    let distance = Field::vector([Field::position().component(0), Field::position().component(1)]).length();
    let g = delete(&grid([10, 10, 4], [1.0; 3]), Level::Point, &distance.less(4.0)).unwrap();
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
    let g = set_attribute(&grid([8, 1, 1], [1.0; 3]), Level::Point, "id", &Field::Number).unwrap();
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
    let g = grid([2, 1, 1], [1.0; 3]);
    let zero = || Field::position() * 0.0;
    for field in [zero() / zero(), (zero() - 1.0).sqrt(), -(zero() / zero())] {
        assert!(numbers(&g, &field).iter().all(|x| x.to_bits() == 0x7FC0_0000));
    }
    let g = grid([1, 1, 1], [f32::INFINITY; 3]);
    assert!(g.positions().iter().all(|x| x.to_bits() == 0x7FC0_0000));
}

#[test]
fn setting_never_replaces_text_or_arrays() {
    let mut g = Geometry::from_points(vec![[0.0; 3]; 2]);
    let text = Attribute::new(1, Values::String(vec!["a".into(), "b".into()])).unwrap();
    let list = Attribute::arrays(1, &[2, 0], Values::Float(vec![1.0, 2.0])).unwrap();
    g.set_attribute(Level::Point, "name", text).unwrap();
    g.set_attribute(Level::Point, "list", list).unwrap();
    for (name, reason) in [("name", "it holds text"), ("list", "it holds arrays")] {
        let error = set_attribute(&g, Level::Point, name, &1.0.into()).unwrap_err();
        assert_eq!(error, Error::UnsuitableAttribute { name: name.into(), reason });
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
    assert_eq!(error, Error::AttributeSize { name: "weight".into(), size: 1, found: 3 });
    assert_eq!(error.to_string(), "the attribute weight has size 1 and the field has size 3: to replace it, remove it first");
    g.remove_attribute(Level::Point, "weight");
    let replaced = set_attribute(&g, Level::Point, "weight", &Field::position()).unwrap();
    assert_eq!(replaced.attribute(Level::Point, "weight").unwrap().size(), 3);

    // The position cannot be removed, so its error does not suggest it.
    let error = set_attribute(&g, Level::Point, "P", &1.0.into()).unwrap_err();
    assert_eq!(error, Error::UnsuitableAttribute { name: "P".into(), reason: "a position is 3 floats" });
}

#[test]
fn noise_is_smooth_and_zero_at_whole_coordinates() {
    let line = set_attribute(&grid([200, 1, 1], [0.05; 3]), Level::Point, "P", &(Field::position() + 0.5 * 0.05)).unwrap();
    let values = numbers(&line, &Field::noise(Field::position() + [0.0, 0.3, 0.7], 1));
    assert!(values.windows(2).all(|w| (w[0] - w[1]).abs() < 0.2));
    assert!(values.iter().all(|x| x.abs() <= 1.1) && values.iter().any(|x| x.abs() > 0.2));
    assert!(numbers(&grid([3, 3, 3], [1.0; 3]), &Field::noise(Field::position(), 1)).iter().all(|&x| x == 0.0));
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
    let g = two_triangles();
    let set = |level, field: Field| set_attribute(&g, level, "out", &field).unwrap_err();
    assert_eq!(set(Level::Primitive, Field::position()), Error::MissingAttribute { name: "P".into(), level: Level::Primitive });
    assert_eq!(set(Level::Point, Field::position() + [1.0, 2.0]), Error::SizeMismatch { left: 3, right: 2 });
    assert!(set_attribute(&g, Level::Point, "P", &1.0.into()).is_err());
    assert!(delete(&g, Level::Detail, &1.0.into()).is_err());
    assert!(two_triangles().add_primitive(&[9], true).is_err());
}

/// The same number as the WebAssembly build. See `scripts/determinism.mjs`.
#[test]
fn the_result_never_changes() {
    assert_eq!(checksum::checksum(), checksum::EXPECTED);
}
