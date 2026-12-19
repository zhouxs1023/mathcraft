//! Conservative `Geometry` package for plane analytic geometry.
//!
//! Maple's `geometry` package builds named objects.  This evaluator keeps those
//! objects as inert constructor terms, for example `point(A, [x, y])` and
//! `line(l, [A, B])`, so a later command can read the definition without a
//! mutable session.  Queries accept those terms directly and build exact
//! symbolic answers; malformed, optioned, or unsupported forms stay unevaluated.
//!
//! `point`, `line`, and `circle` are ambiguous next to the existing
//! `plottools` exports of the same names, so they are reached through the
//! package-qualified spelling `Geometry[point](...)`, and so on.

#![allow(dead_code)]

use crate::dag::symbol::OpKind;
use crate::symbolic::identity;
use crate::symbolic::normal;
use crate::symbolic::pipeline::{Term, collapse};

/// Commands exported as unqualified names.
///
/// The three constructor names shared with `plottools` are intentionally
/// absent; they remain available through `Geometry[Name](...)`.
pub const COMMANDS: &[&str] = &[
    "Angle",
    "FindAngle",
    "AreParallel",
    "ArePerpendicular",
    "centroid",
    "circumcenter",
    "circumcircle",
    "distance",
    "incenter",
    "incircle",
    "midpoint",
    "orthocenter",
    "segment",
    "triangle",
];

/// Dispatch a `Geometry` command.
#[must_use]
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "point" => point(children),
        "line" => line(children),
        "circle" => circle(children),
        "triangle" => triangle(children),
        "segment" => segment(children),
        "angle" | "Angle" | "FindAngle" => angle(children),
        "distance" => distance(children),
        "ArePerpendicular" => are_perpendicular(children),
        "AreParallel" => are_parallel(children),
        "midpoint" => midpoint(children),
        "circumcircle" => circumcircle(children),
        "incircle" => incircle(children),
        "centroid" => centroid(children),
        "orthocenter" => orthocenter(children),
        "circumcenter" => circumcenter(children),
        "incenter" => incenter(children),
        _ => None,
    }
}

fn point(children: &[Term]) -> Option<Term> {
    let (name, coordinates): (Term, Vec<Term>) = match children {
        [name, list] => (object_name(name)?, list_items(list)?.to_vec()),
        [name, x, y] => (object_name(name)?, vec![x.clone(), y.clone()]),
        _ => return None,
    };
    let [x, y] = coordinates.as_slice() else {
        return None;
    };
    Some(point_term(name, x.clone(), y.clone()))
}

fn line(children: &[Term]) -> Option<Term> {
    let (name, start, end) = parse_two_points(children)?;
    Some(line_term(name, &start, &end))
}

fn circle(children: &[Term]) -> Option<Term> {
    let name = object_name(children.first()?)?;
    let data = match &children[1..] {
        [list] => {
            let items = list_items(list)?;
            match items {
                [a, b, c] => CircleData::ThreePoints(
                    parse_point(a)?,
                    parse_point(b)?,
                    parse_point(c)?,
                ),
                [a, b] => {
                    if let (Some(first), Some(second)) = (parse_point(a), parse_point(b)) {
                        CircleData::Diameter(first, second)
                    } else {
                        CircleData::CenterRadius(parse_point(a)?, fold(b.clone()))
                    }
                }
                _ => return None,
            }
        }
        [center, radius] => CircleData::CenterRadius(parse_point(center)?, fold(radius.clone())),
        _ => return None,
    };
    Some(circle_term(name, &data))
}

fn triangle(children: &[Term]) -> Option<Term> {
    let name = object_name(children.first()?)?;
    let vertices: Vec<Term> = match &children[1..] {
        [list] => list_items(list)?.to_vec(),
        [a, b, c] => vec![a.clone(), b.clone(), c.clone()],
        _ => return None,
    };
    let [a, b, c] = vertices.as_slice() else {
        return None;
    };
    let vertices = [parse_point(a)?, parse_point(b)?, parse_point(c)?];
    Some(triangle_term(name, &vertices))
}

fn segment(children: &[Term]) -> Option<Term> {
    let (name, start, end) = parse_two_points(children)?;
    Some(segment_term(name, &start, &end))
}

fn direction_terms(term: &Term) -> Option<(Term, Term)> {
    if let Some(line) = parse_line(term) {
        return Some(direction(&line));
    }
    let segment = parse_segment(term)?;
    Some((
        sub(segment.end.x.clone(), segment.start.x.clone()),
        sub(segment.end.y.clone(), segment.start.y.clone()),
    ))
}

fn angle(children: &[Term]) -> Option<Term> {
    let [first, second] = children else {
        return None;
    };
    let (ax, ay) = direction_terms(first)?;
    let (bx, by) = direction_terms(second)?;
    let cross = cross_terms(ax.clone(), ay.clone(), bx.clone(), by.clone());
    let dot = add_all(vec![mul(ax.clone(), bx.clone()), mul(ay.clone(), by.clone())]);
    if is_zero(&cross) {
        return Some(number(0));
    }
    if is_zero(&dot) {
        return Some(Term::Op(OpKind::Div, vec![Term::Const("pi"), number(2)]));
    }
    let first_length_squared = add_all(vec![square(ax), square(ay)]);
    let second_length_squared = add_all(vec![square(bx), square(by)]);
    let cosine = div(
        sqrt(square(dot)),
        sqrt(mul(first_length_squared, second_length_squared)),
    );
    Some(Term::Call("arccos".to_owned(), vec![cosine]))
}

fn point_line_distance(point: &PointData, line: &LineData) -> Option<Term> {
    let (dx, dy) = direction(line);
    if is_zero(&add_all(vec![square(dx.clone()), square(dy.clone())])) {
        return None;
    }
    let vx = sub(point.x.clone(), line.start.x.clone());
    let vy = sub(point.y.clone(), line.start.y.clone());
    let cross = cross_terms(dx.clone(), dy.clone(), vx, vy);
    let denominator = add_all(vec![square(dx), square(dy)]);
    Some(sqrt(div(square(cross), denominator)))
}

fn distance(children: &[Term]) -> Option<Term> {
    let [first, second] = children else {
        return None;
    };
    if let (Some(a), Some(b)) = (parse_point(first), parse_point(second)) {
        let squared = add_all(vec![
            square(sub(a.x, b.x)),
            square(sub(a.y, b.y)),
        ]);
        return Some(sqrt(squared));
    }
    if let (Some(point), Some(line)) = (parse_point(first), parse_line(second)) {
        return point_line_distance(&point, &line);
    }
    if let (Some(line), Some(point)) = (parse_line(first), parse_point(second)) {
        return point_line_distance(&point, &line);
    }
    None
}

fn boolean(value: bool) -> Term {
    Term::Var(if value { "true" } else { "false" }.to_owned())
}

fn are_perpendicular(children: &[Term]) -> Option<Term> {
    let [first, second] = children else {
        return None;
    };
    let (ax, ay) = direction_terms(first)?;
    let (bx, by) = direction_terms(second)?;
    let dot = add_all(vec![mul(ax, bx), mul(ay, by)]);
    if is_zero(&dot) {
        Some(boolean(true))
    } else if is_nonzero(&dot) {
        Some(boolean(false))
    } else {
        None
    }
}

fn midpoint(children: &[Term]) -> Option<Term> {
    let name = object_name(children.first()?)?;
    let (start, end) = match &children[1..] {
        [segment] => {
            let segment = parse_segment(segment)?;
            (segment.start, segment.end)
        }
        [first, second] => (parse_point(first)?, parse_point(second)?),
        _ => return None,
    };
    Some(point_term(
        name,
        div(add_all(vec![start.x, end.x]), number(2)),
        div(add_all(vec![start.y, end.y]), number(2)),
    ))
}

fn circumcenter_coordinates(vertices: &[PointData; 3]) -> Option<(Term, Term)> {
    let [a, b, c] = vertices;
    let determinant = add_all(vec![
        mul(a.x.clone(), sub(b.y.clone(), c.y.clone())),
        mul(b.x.clone(), sub(c.y.clone(), a.y.clone())),
        mul(c.x.clone(), sub(a.y.clone(), b.y.clone())),
    ]);
    let denominator = mul(number(2), determinant);
    if is_zero(&denominator) {
        return None;
    }
    let a_norm = add_all(vec![square(a.x.clone()), square(a.y.clone())]);
    let b_norm = add_all(vec![square(b.x.clone()), square(b.y.clone())]);
    let c_norm = add_all(vec![square(c.x.clone()), square(c.y.clone())]);
    let x_numerator = add_all(vec![
        mul(a_norm.clone(), sub(b.y.clone(), c.y.clone())),
        mul(b_norm.clone(), sub(c.y.clone(), a.y.clone())),
        mul(c_norm.clone(), sub(a.y.clone(), b.y.clone())),
    ]);
    let y_numerator = add_all(vec![
        mul(a_norm, sub(c.x.clone(), b.x.clone())),
        mul(b_norm, sub(a.x.clone(), c.x.clone())),
        mul(c_norm, sub(b.x.clone(), a.x.clone())),
    ]);
    Some((
        div(x_numerator, denominator.clone()),
        div(y_numerator, denominator),
    ))
}

fn squared_distance(a: &PointData, b: &PointData) -> Term {
    add_all(vec![
        square(sub(a.x.clone(), b.x.clone())),
        square(sub(a.y.clone(), b.y.clone())),
    ])
}

fn incenter(children: &[Term]) -> Option<Term> {
    let [name, object] = children else {
        return None;
    };
    let name = object_name(name)?;
    let vertices: [PointData; 3] = if let Some(triangle) = parse_triangle(object) {
        triangle.vertices
    } else {
        let items = list_items(object)?;
        let [a, b, c] = items else {
            return None;
        };
        [parse_point(a)?, parse_point(b)?, parse_point(c)?]
    };
    let (x, y, _) = incenter_data(&vertices)?;
    Some(point_term(name, x, y))
}

fn circumcenter(children: &[Term]) -> Option<Term> {
    let [name, object] = children else {
        return None;
    };
    let name = object_name(name)?;
    let vertices: [PointData; 3] = if let Some(triangle) = parse_triangle(object) {
        triangle.vertices
    } else {
        let items = list_items(object)?;
        let [a, b, c] = items else {
            return None;
        };
        [parse_point(a)?, parse_point(b)?, parse_point(c)?]
    };
    let (x, y) = circumcenter_coordinates(&vertices)?;
    Some(point_term(name, x, y))
}

fn orthocenter(children: &[Term]) -> Option<Term> {
    let [name, triangle_term] = children else {
        return None;
    };
    let name = object_name(name)?;
    let triangle = parse_triangle(triangle_term)?;
    let (ox, oy) = circumcenter_coordinates(&triangle.vertices)?;
    let [a, b, c] = &triangle.vertices;
    let hx = sub(
        add_all(vec![a.x.clone(), b.x.clone(), c.x.clone()]),
        mul(number(2), ox),
    );
    let hy = sub(
        add_all(vec![a.y.clone(), b.y.clone(), c.y.clone()]),
        mul(number(2), oy),
    );
    Some(point_term(name, hx, hy))
}

fn centroid(children: &[Term]) -> Option<Term> {
    let [name, objects] = children else {
        return None;
    };
    let name = object_name(name)?;
    let points: Vec<PointData> = if let Some(triangle) = parse_triangle(objects) {
        triangle.vertices.to_vec()
    } else {
        list_items(objects)?
            .iter()
            .map(parse_point)
            .collect::<Option<Vec<_>>>()?
    };
    if points.is_empty() {
        return None;
    }
    let count = number(points.len() as i128);
    Some(point_term(
        name,
        div(
            add_all(points.iter().map(|p| p.x.clone()).collect()),
            count.clone(),
        ),
        div(add_all(points.iter().map(|p| p.y.clone()).collect()), count),
    ))
}

fn incenter_data(vertices: &[PointData; 3]) -> Option<(Term, Term, Term)> {
    let [a, b, c] = vertices;
    let opposite_a = sqrt(squared_distance(b, c));
    let opposite_b = sqrt(squared_distance(c, a));
    let opposite_c = sqrt(squared_distance(a, b));
    let perimeter = add_all(vec![opposite_a.clone(), opposite_b.clone(), opposite_c.clone()]);
    if is_zero(&perimeter) {
        return None;
    }
    let x = div(
        add_all(vec![
            mul(opposite_a.clone(), a.x.clone()),
            mul(opposite_b.clone(), b.x.clone()),
            mul(opposite_c.clone(), c.x.clone()),
        ]),
        perimeter.clone(),
    );
    let y = div(
        add_all(vec![
            mul(opposite_a, a.y.clone()),
            mul(opposite_b, b.y.clone()),
            mul(opposite_c, c.y.clone()),
        ]),
        perimeter.clone(),
    );
    let doubled_area = sqrt(square(cross_terms(
        sub(b.x.clone(), a.x.clone()),
        sub(b.y.clone(), a.y.clone()),
        sub(c.x.clone(), a.x.clone()),
        sub(c.y.clone(), a.y.clone()),
    )));
    Some((x, y, div(doubled_area, perimeter)))
}

fn incircle(children: &[Term]) -> Option<Term> {
    let name = object_name(children.first()?)?;
    let (triangle_term, center_name) = match &children[1..] {
        [triangle] => (triangle, generated_name(&name, "center")),
        [triangle, option] => (triangle, center_name_option(option)?),
        _ => return None,
    };
    let triangle = parse_triangle(triangle_term)?;
    let (x, y, radius) = incenter_data(&triangle.vertices)?;
    let center = PointData {
        name: center_name,
        x: x.clone(),
        y: y.clone(),
    };
    Some(circle_term(&name, &CircleData::CenterRadius(center, radius)))
}

fn circumcircle(children: &[Term]) -> Option<Term> {
    let name = object_name(children.first()?)?;
    let (triangle_term, center_name) = match &children[1..] {
        [triangle] => (triangle, generated_name(&name, "center")),
        [triangle, option] => (triangle, center_name_option(option)?),
        _ => return None,
    };
    let triangle = parse_triangle(triangle_term)?;
    let (x, y) = circumcenter_coordinates(&triangle.vertices)?;
    let center = PointData {
        name: center_name,
        x: x.clone(),
        y: y.clone(),
    };
    let first = &triangle.vertices[0];
    let radius = sqrt(add_all(vec![
        square(sub(x, first.x.clone())),
        square(sub(y, first.y.clone())),
    ]));
    Some(circle_term(&name, &CircleData::CenterRadius(center, radius)))
}

fn are_parallel(children: &[Term]) -> Option<Term> {
    let [first, second] = children else {
        return None;
    };
    let (ax, ay) = direction_terms(first)?;
    let (bx, by) = direction_terms(second)?;
    let cross = cross_terms(ax, ay, bx, by);
    if is_zero(&cross) {
        Some(boolean(true))
    } else if is_nonzero(&cross) {
        Some(boolean(false))
    } else {
        None
    }
}

#[derive(Clone, Debug)]
struct PointData {
    name: Term,
    x: Term,
    y: Term,
}

#[derive(Clone, Debug)]
struct LineData {
    name: Term,
    start: PointData,
    end: PointData,
}

#[derive(Clone, Debug)]
struct SegmentData {
    name: Term,
    start: PointData,
    end: PointData,
}

#[derive(Clone, Debug)]
struct TriangleData {
    name: Term,
    vertices: [PointData; 3],
}

#[derive(Clone, Debug)]
enum CircleData {
    ThreePoints(PointData, PointData, PointData),
    Diameter(PointData, PointData),
    CenterRadius(PointData, Term),
}

fn fold(term: Term) -> Term {
    let simplified = identity::simplify(&normal::normal(&term));
    match collapse(&simplified) {
        Ok(Some(value)) => Term::Num(value),
        _ => simplified,
    }
}

fn add_all(terms: Vec<Term>) -> Term {
    fold(Term::Op(OpKind::Add, terms))
}

fn sub(left: Term, right: Term) -> Term {
    fold(Term::Op(OpKind::Sub, vec![left, right]))
}

fn mul(left: Term, right: Term) -> Term {
    fold(Term::Op(OpKind::Mul, vec![left, right]))
}

fn div(left: Term, right: Term) -> Term {
    fold(Term::Op(OpKind::Div, vec![left, right]))
}

fn square(term: Term) -> Term {
    fold(Term::Op(
        OpKind::Pow,
        vec![term, Term::Num(crate::symbolic::value::Value::from_int(2))],
    ))
}

fn sqrt(term: Term) -> Term {
    fold(Term::Call("sqrt".to_owned(), vec![term]))
}

fn number(value: i128) -> Term {
    Term::Num(crate::symbolic::value::Value::from_int(value))
}

fn is_zero(term: &Term) -> bool {
    match fold(term.clone()) {
        Term::Num(value) => value.is_zero(),
        _ => false,
    }
}

fn is_nonzero(term: &Term) -> bool {
    match fold(term.clone()) {
        Term::Num(value) => !value.is_zero(),
        _ => false,
    }
}

fn list_items(term: &Term) -> Option<&[Term]> {
    match term {
        Term::Call(name, items) if name == "list" || name == "set" => Some(items),
        _ => None,
    }
}

fn list_term(items: Vec<Term>) -> Term {
    Term::Call("list".to_owned(), items)
}

fn object_name(term: &Term) -> Option<Term> {
    match term {
        Term::Var(name) => Some(Term::Var(name.clone())),
        _ => None,
    }
}

fn name_text(term: &Term) -> Option<&str> {
    match term {
        Term::Var(name) => Some(name.as_str()),
        _ => None,
    }
}

fn parse_point(term: &Term) -> Option<PointData> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if name != "point" || args.len() != 2 {
        return None;
    }
    let name = object_name(&args[0])?;
    let coordinates = list_items(&args[1])?;
    let [x, y] = coordinates else {
        return None;
    };
    Some(PointData {
        name,
        x: fold(x.clone()),
        y: fold(y.clone()),
    })
}

fn point_term(name: Term, x: Term, y: Term) -> Term {
    Term::Call(
        "point".to_owned(),
        vec![name, list_term(vec![fold(x), fold(y)])],
    )
}

fn parse_line(term: &Term) -> Option<LineData> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if name != "line" || args.len() != 2 {
        return None;
    }
    let name = object_name(&args[0])?;
    let endpoints = list_items(&args[1])?;
    let [start, end] = endpoints else {
        return None;
    };
    Some(LineData {
        name,
        start: parse_point(start)?,
        end: parse_point(end)?,
    })
}

fn line_term(name: Term, start: &PointData, end: &PointData) -> Term {
    Term::Call(
        "line".to_owned(),
        vec![name, list_term(vec![start.clone().into(), end.clone().into()])],
    )
}

fn parse_segment(term: &Term) -> Option<SegmentData> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if name != "segment" || args.len() != 2 {
        return None;
    }
    let name = object_name(&args[0])?;
    let endpoints = list_items(&args[1])?;
    let [start, end] = endpoints else {
        return None;
    };
    Some(SegmentData {
        name,
        start: parse_point(start)?,
        end: parse_point(end)?,
    })
}

fn segment_term(name: Term, start: &PointData, end: &PointData) -> Term {
    Term::Call(
        "segment".to_owned(),
        vec![name, list_term(vec![start.clone().into(), end.clone().into()])],
    )
}

impl From<PointData> for Term {
    fn from(point: PointData) -> Self {
        point_term(point.name, point.x, point.y)
    }
}

fn parse_triangle(term: &Term) -> Option<TriangleData> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if name != "triangle" || args.len() != 2 {
        return None;
    }
    let name = object_name(&args[0])?;
    let vertices = list_items(&args[1])?;
    let [a, b, c] = vertices else {
        return None;
    };
    Some(TriangleData {
        name,
        vertices: [parse_point(a)?, parse_point(b)?, parse_point(c)?],
    })
}

fn triangle_term(name: Term, vertices: &[PointData; 3]) -> Term {
    Term::Call(
        "triangle".to_owned(),
        vec![
            name,
            list_term(vertices.iter().cloned().map(Into::into).collect()),
        ],
    )
}

fn circle_term(name: Term, data: &CircleData) -> Term {
    let items = match data {
        CircleData::ThreePoints(a, b, c) => {
            vec![a.clone().into(), b.clone().into(), c.clone().into()]
        }
        CircleData::Diameter(a, b) => vec![a.clone().into(), b.clone().into()],
        CircleData::CenterRadius(center, radius) => {
            vec![center.clone().into(), radius.clone()]
        }
    };
    Term::Call("circle".to_owned(), vec![name, list_term(items)])
}

fn parse_circle(term: &Term) -> Option<CircleData> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if name != "circle" || args.len() != 2 {
        return None;
    }
    object_name(&args[0])?;
    let items = list_items(&args[1])?;
    match items {
        [a, b, c] => Some(CircleData::ThreePoints(
            parse_point(a)?,
            parse_point(b)?,
            parse_point(c)?,
        )),
        [a, b] => {
            if let (Some(first), Some(second)) = (parse_point(a), parse_point(b)) {
                Some(CircleData::Diameter(first, second))
            } else {
                Some(CircleData::CenterRadius(parse_point(a)?, fold(b.clone())))
            }
        }
        _ => None,
    }
}

fn parse_two_points(children: &[Term]) -> Option<(Term, PointData, PointData)> {
    let (name, endpoints): (Term, Vec<Term>) = match children {
        [name, list] => (object_name(name)?, list_items(list)?.to_vec()),
        [name, first, second] => (object_name(name)?, vec![first.clone(), second.clone()]),
        _ => return None,
    };
    let [first, second] = endpoints.as_slice() else {
        return None;
    };
    Some((name, parse_point(first)?, parse_point(second)?))
}

fn direction(line: &LineData) -> (Term, Term) {
    (
        sub(line.end.x.clone(), line.start.x.clone()),
        sub(line.end.y.clone(), line.start.y.clone()),
    )
}

fn cross_terms(ax: Term, ay: Term, bx: Term, by: Term) -> Term {
    sub(mul(ax, by), mul(ay, bx))
}

fn center_name_option(term: &Term) -> Option<Term> {
    let Term::Call(name, args) = term else {
        return None;
    };
    if name != "eq" || args.len() != 2 {
        return None;
    }
    let key = match &args[0] {
        Term::Var(key) => key.as_str(),
        Term::Call(quoted, inner) if quoted == "uneval" => name_text(&inner[0])?,
        _ => return None,
    };
    (key == "centername").then(|| object_name(&args[1])).flatten()
}

fn generated_name(base: &Term, suffix: &str) -> Term {
    match name_text(base) {
        Some(name) => Term::Var(format!("{name}_{suffix}")),
        None => Term::Var(suffix.to_owned()),
    }
}
