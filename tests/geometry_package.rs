//! Verifies the conservative `Geometry` package surface.

use mathcraft::symbolic::builtins::constant_name;
use mathcraft::symbolic::pipeline::{Term, evaluate};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| {
        constant_name(name)
            .map(Term::Const)
            .unwrap_or_else(|| Term::Var(name.to_owned()))
    };
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn geometry_package_registers_unambiguous_exports() {
    let exports = symbolic("with(Geometry)");
    for name in [
        "angle",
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
    ] {
        assert!(exports.contains(name), "{exports}");
    }
    assert!(symbolic("Geometry[Unknown](A)").starts_with("Geometry("));
}

#[test]
fn geometry_point_constructor() {
    assert_eq!(symbolic("Geometry[point](A, [1, 2])"), "point(A, [1, 2])");
    assert_eq!(symbolic("Geometry[point](B, x, y)"), "point(B, [x, y])");
    assert!(symbolic("Geometry[point](A, [1, 2, 3])").starts_with("Geometry("));
    assert!(symbolic("Geometry[point](1, [1, 2])").starts_with("Geometry("));
}

#[test]
fn geometry_line_constructor() {
    assert_eq!(
        symbolic(
            "Geometry[line](l, [Geometry[point](A, [0, 0]), Geometry[point](B, [1, 1])])"
        ),
        "line(l, [point(A, [0, 0]), point(B, [1, 1])])"
    );
    assert_eq!(
        symbolic(
            "Geometry[line](m, Geometry[point](A, [0, 0]), Geometry[point](B, [2, 0]))"
        ),
        "line(m, [point(A, [0, 0]), point(B, [2, 0])])"
    );
    assert!(symbolic("Geometry[line](l, [[0, 0], [1, 1]])").starts_with("Geometry("));
    assert!(symbolic("Geometry[line](l, [A, B, C])").starts_with("Geometry("));
}

#[test]
fn geometry_circle_constructor() {
    let a = "Geometry[point](A, [0, 0])";
    let b = "Geometry[point](B, [2, 0])";
    let c = "Geometry[point](C, [0, 2])";
    assert_eq!(
        symbolic(&format!("Geometry[circle](c, [{a}, {b}, {c}])")),
        "circle(c, [point(A, [0, 0]), point(B, [2, 0]), point(C, [0, 2])])"
    );
    assert_eq!(
        symbolic(&format!("Geometry[circle](d, [{a}, {b}])")),
        "circle(d, [point(A, [0, 0]), point(B, [2, 0])])"
    );
    assert_eq!(
        symbolic(&format!("Geometry[circle](q, [{a}, 5])")),
        "circle(q, [point(A, [0, 0]), 5])"
    );
    assert!(symbolic("Geometry[circle](c, [A, B])").starts_with("Geometry("));
    assert!(symbolic("Geometry[circle](c, [A, B, C, D])").starts_with("Geometry("));
}

#[test]
fn geometry_triangle_constructor() {
    let a = "Geometry[point](A, [0, 0])";
    let b = "Geometry[point](B, [4, 0])";
    let c = "Geometry[point](C, [0, 3])";
    assert_eq!(
        symbolic(&format!("triangle(T, [{a}, {b}, {c}])")),
        "triangle(T, [point(A, [0, 0]), point(B, [4, 0]), point(C, [0, 3])])"
    );
    assert_eq!(
        symbolic(&format!("triangle(U, {a}, {b}, {c})")),
        "triangle(U, [point(A, [0, 0]), point(B, [4, 0]), point(C, [0, 3])])"
    );
    assert!(symbolic("triangle(T, [A, B])").starts_with("triangle("));
    assert!(symbolic("triangle(T, [3, 4, 5])").starts_with("triangle("));
}

#[test]
fn geometry_segment_constructor() {
    let a = "Geometry[point](A, [0, 0])";
    let b = "Geometry[point](B, [3, 4])";
    assert_eq!(
        symbolic(&format!("segment(s, [{a}, {b}])")),
        "segment(s, [point(A, [0, 0]), point(B, [3, 4])])"
    );
    assert_eq!(
        symbolic(&format!("segment(t, {a}, {b})")),
        "segment(t, [point(A, [0, 0]), point(B, [3, 4])])"
    );
    assert!(symbolic("segment(s, [A])").starts_with("segment("));
}

#[test]
fn geometry_angle_between_directions() {
    let a = "Geometry[point](A, [0, 0])";
    let b = "Geometry[point](B, [2, 0])";
    let c = "Geometry[point](C, [0, 0])";
    let d = "Geometry[point](D, [3, 0])";
    let e = "Geometry[point](P, [0, 0])";
    let f = "Geometry[point](Q, [0, 4])";
    let horizontal = format!("Geometry[line](l, [{a}, {b}])");
    let parallel = format!("Geometry[line](m, [{c}, {d}])");
    let vertical = format!("Geometry[line](n, [{e}, {f}])");
    assert_eq!(symbolic(&format!("angle({horizontal}, {parallel})")), "0");
    assert_eq!(symbolic(&format!("FindAngle({horizontal}, {vertical})")), "pi/2");
    assert!(symbolic("angle(A, B)").starts_with("angle("));
}

#[test]
fn geometry_distance() {
    let origin = "Geometry[point](A, [0, 0])";
    let p = "Geometry[point](B, [3, 4])";
    let diagonal = "Geometry[point](C, [1, 1])";
    assert_eq!(symbolic(&format!("distance({origin}, {p})")), "5");
    assert_eq!(symbolic(&format!("distance({origin}, {diagonal})")), "sqrt(2)");
    let line = format!(
        "Geometry[line](l, [Geometry[point](L, [0, 0]), Geometry[point](R, [5, 0])])"
    );
    assert_eq!(
        symbolic(&format!("distance({p}, {line})")),
        "4"
    );
    assert!(symbolic("distance(A, B)").starts_with("distance("));
}

#[test]
fn geometry_are_perpendicular() {
    let horizontal = "Geometry[line](l, [Geometry[point](A, [0, 0]), Geometry[point](B, [2, 0])])";
    let vertical = "Geometry[line](m, [Geometry[point](C, [0, 0]), Geometry[point](D, [0, 3])])";
    let diagonal = "Geometry[line](n, [Geometry[point](P, [0, 0]), Geometry[point](Q, [1, 1])])";
    assert_eq!(symbolic(&format!("ArePerpendicular({horizontal}, {vertical})")), "true");
    assert_eq!(symbolic(&format!("ArePerpendicular({horizontal}, {diagonal})")), "false");
    assert!(symbolic("ArePerpendicular(A, B)").starts_with("ArePerpendicular("));
    assert!(symbolic(&format!("ArePerpendicular({horizontal}, {vertical}, cond)")).starts_with("ArePerpendicular("));
}

#[test]
fn geometry_are_parallel() {
    let horizontal = "Geometry[line](l, [Geometry[point](A, [0, 0]), Geometry[point](B, [2, 0])])";
    let scaled = "Geometry[line](m, [Geometry[point](C, [1, 5]), Geometry[point](D, [5, 5])])";
    let vertical = "Geometry[line](n, [Geometry[point](P, [0, 0]), Geometry[point](Q, [0, 3])])";
    assert_eq!(symbolic(&format!("AreParallel({horizontal}, {scaled})")), "true");
    assert_eq!(symbolic(&format!("AreParallel({horizontal}, {vertical})")), "false");
    assert!(symbolic("AreParallel(A, B)").starts_with("AreParallel("));
}

#[test]
fn geometry_midpoint() {
    let a = "Geometry[point](A, [0, 0])";
    let b = "Geometry[point](B, [4, 2])";
    assert_eq!(
        symbolic(&format!("midpoint(M, {a}, {b})")),
        "point(M, [2, 1])"
    );
    let segment = format!("segment(s, [{a}, {b}])");
    assert_eq!(
        symbolic(&format!("midpoint(N, {segment})")),
        "point(N, [2, 1])"
    );
    assert!(symbolic("midpoint(M, A)").starts_with("midpoint("));
}

#[test]
fn geometry_circumcircle() {
    let a = "Geometry[point](A, [0, 0])";
    let b = "Geometry[point](B, [4, 0])";
    let c = "Geometry[point](C, [0, 3])";
    let d = "Geometry[point](D, [8, 0])";
    let triangle = format!("triangle(T, [{a}, {b}, {c}])");
    assert_eq!(
        symbolic(&format!("circumcircle(cc, {triangle})")),
        "circle(cc, [point(cc_center, [2, 3/2]), 5/2])"
    );
    assert_eq!(
        symbolic(&format!("circumcircle(cd, {triangle}, centername=OO)")),
        "circle(cd, [point(OO, [2, 3/2]), 5/2])"
    );
    let collinear = format!("triangle(U, [{a}, {b}, {d}])");
    assert!(symbolic(&format!("circumcircle(cc, {collinear})")).starts_with("circumcircle("));
}

#[test]
fn geometry_incircle() {
    let a = "Geometry[point](A, [0, 0])";
    let b = "Geometry[point](B, [4, 0])";
    let c = "Geometry[point](C, [0, 3])";
    let triangle = format!("triangle(T, [{a}, {b}, {c}])");
    assert_eq!(
        symbolic(&format!("incircle(ic, {triangle})")),
        "circle(ic, [point(ic_center, [1, 1]), 1])"
    );
    assert_eq!(
        symbolic(&format!("incircle(ii, {triangle}, centername=II)")),
        "circle(ii, [point(II, [1, 1]), 1])"
    );
    assert!(symbolic("incircle(ic, T)").starts_with("incircle("));
}

#[test]
fn geometry_centroid() {
    let a = "Geometry[point](A, [0, 0])";
    let b = "Geometry[point](B, [4, 0])";
    let c = "Geometry[point](C, [0, 3])";
    let triangle = format!("triangle(T, [{a}, {b}, {c}])");
    assert_eq!(
        symbolic(&format!("centroid(G, {triangle})")),
        "point(G, [4/3, 1])"
    );
    assert_eq!(
        symbolic(&format!("centroid(H, [{a}, {b}])")),
        "point(H, [2, 0])"
    );
    assert!(symbolic("centroid(G, A)").starts_with("centroid("));
}

#[test]
fn geometry_orthocenter() {
    let a = "Geometry[point](A, [0, 0])";
    let b = "Geometry[point](B, [4, 0])";
    let c = "Geometry[point](C, [0, 3])";
    let triangle = format!("triangle(T, [{a}, {b}, {c}])");
    assert_eq!(
        symbolic(&format!("orthocenter(H, {triangle})")),
        "point(H, [0, 0])"
    );
    assert!(symbolic("orthocenter(H, A)").starts_with("orthocenter("));
}

#[test]
fn geometry_circumcenter() {
    let a = "Geometry[point](A, [0, 0])";
    let b = "Geometry[point](B, [4, 0])";
    let c = "Geometry[point](C, [0, 3])";
    let triangle = format!("triangle(T, [{a}, {b}, {c}])");
    assert_eq!(
        symbolic(&format!("circumcenter(O, {triangle})")),
        "point(O, [2, 3/2])"
    );
    assert_eq!(
        symbolic(&format!("circumcenter(P, [{a}, {b}, {c}])")),
        "point(P, [2, 3/2])"
    );
    assert!(symbolic("circumcenter(O, A)").starts_with("circumcenter("));
}

#[test]
fn geometry_incenter() {
    let a = "Geometry[point](A, [0, 0])";
    let b = "Geometry[point](B, [4, 0])";
    let c = "Geometry[point](C, [0, 3])";
    let triangle = format!("triangle(T, [{a}, {b}, {c}])");
    assert_eq!(
        symbolic(&format!("incenter(K, {triangle})")),
        "point(K, [1, 1])"
    );
    assert_eq!(
        symbolic(&format!("incenter(L, [{a}, {b}, {c}])")),
        "point(L, [1, 1])"
    );
    assert!(symbolic("incenter(K, A)").starts_with("incenter("));
}
