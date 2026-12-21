//! Verifies the Maple-style plotting commands return inert descriptors.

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
fn plot_command() {
    let out = symbolic("plot(sin(x), x=0..2*Pi)");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
    let out = symbolic("plots[plot](x^2, x=-1..1)");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn plot3d_command() {
    let out = symbolic("plot3d(x*y, x=0..1, y=0..1)");
    assert!(out.starts_with("PLOT3D("), "unexpected: {out}");
}

#[test]
fn display_command() {
    let out = symbolic("display(plot(sin(x), x=0..1))");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn animate_command() {
    let out = symbolic("animate(sin(k*x), k=0..1)");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn animate3d_command() {
    let out = symbolic("animate3d(sin(k*x*y), x=0..1, y=0..1, k=0..1)");
    assert!(out.starts_with("PLOT3D("), "unexpected: {out}");
    let out = symbolic("plots[animate3d](x^2+y^2+k, x=0..1, y=0..1, k=0..2)");
    assert!(out.starts_with("PLOT3D("), "unexpected: {out}");
}

#[test]
fn pointplot_command() {
    let out = symbolic("pointplot([[1,2],[3,4]])");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn pointplot3d_command() {
    let out = symbolic("pointplot3d([[1,2,3],[4,5,6]])");
    assert!(out.starts_with("PLOT3D("), "unexpected: {out}");
}

#[test]
fn polarplot_command() {
    let out = symbolic("polarplot(sin(2*theta), theta=0..2*Pi)");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn parametricplot_command() {
    let out = symbolic("parametricplot([cos(t),sin(t),t=0..2*Pi])");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
    let out = symbolic("plots[parametricplot]([t^2,t^3,t=0..1])");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
    let out = symbolic("parametricplot(cos(t), sin(t))");
    assert!(!out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn contourplot_command() {
    let out = symbolic("contourplot(x^2+y^2, x=0..1, y=0..1)");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn contourplot3d_command() {
    let out = symbolic("contourplot3d(x*y*z, x=0..1, y=0..1, z=0..1)");
    assert!(out.starts_with("PLOT3D("), "unexpected: {out}");
}

#[test]
fn implicitplot_command() {
    let out = symbolic("implicitplot(x^2+y^2=1, x=0..1, y=0..1)");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn implicitplot3d_command() {
    let out = symbolic("implicitplot3d(x^2+y^2+z^2=1, x=0..1, y=0..1, z=0..1)");
    assert!(out.starts_with("PLOT3D("), "unexpected: {out}");
}

#[test]
fn fieldplot_command() {
    let out = symbolic("fieldplot([y,-x], x=0..1, y=0..1)");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn fieldplot3d_command() {
    let out = symbolic("fieldplot3d([y,z,x], x=0..1, y=0..1, z=0..1)");
    assert!(out.starts_with("PLOT3D("), "unexpected: {out}");
}

#[test]
fn gradplot_command() {
    let out = symbolic("gradplot(x^2+y^2, x=0..1, y=0..1)");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn spacecurve_command() {
    let out = symbolic("spacecurve([cos(t),sin(t),t], t=0..1)");
    assert!(out.starts_with("PLOT3D("), "unexpected: {out}");
}

#[test]
fn tubeplot_command() {
    let out = symbolic("tubeplot([cos(t),sin(t),t], t=0..1)");
    assert!(out.starts_with("PLOT3D("), "unexpected: {out}");
}

#[test]
fn listplot_command() {
    let out = symbolic("listplot([1,2,3])");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn listplot3d_command() {
    let out = symbolic("listplot3d([[1,2],[3,4]])");
    assert!(out.starts_with("PLOT3D("), "unexpected: {out}");
}

#[test]
fn matrixplot_command() {
    let out = symbolic("matrixplot([[1,2],[3,4]])");
    assert!(out.starts_with("PLOT3D("), "unexpected: {out}");
}

#[test]
fn densityplot_command() {
    let out = symbolic("densityplot(x^2+y^2, x=0..1, y=0..1)");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn logplot_command() {
    let out = symbolic("logplot(x, x=0..1)");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn semilogplot_command() {
    let out = symbolic("semilogplot(x, x=0..1)");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn loglogplot_command() {
    let out = symbolic("loglogplot(x, x=0..1)");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn textplot_command() {
    let out = symbolic("textplot([[1,2],[3,4]])");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn textplot3d_command() {
    let out = symbolic("textplot3d([[1,2,3],[4,5,6]])");
    assert!(out.starts_with("PLOT3D("), "unexpected: {out}");
    let out = symbolic("plots[textplot3d]([[0,0,0,\"o\"]])");
    assert!(out.starts_with("PLOT3D("), "unexpected: {out}");
}

#[test]
fn arrow_command() {
    let out = symbolic("arrow([0,0],[1,1])");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn inequal_command() {
    let out = symbolic("inequal(x+y<1, x=0..1, y=0..1)");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn odeplot_command() {
    let out = symbolic("odeplot(sol, [x,y], 0..1)");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn complexplot_command() {
    let out = symbolic("complexplot(sin(z), z=0..1)");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn dualaxisplot_command() {
    let out = symbolic("dualaxisplot(sin(x), cos(x))");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn setoptions_command() {
    let out = symbolic("setoptions(axes=none)");
    assert!(out.starts_with("setoptions"), "unexpected: {out}");
}

#[test]
fn setoptions3d_command() {
    let out = symbolic("setoptions3d(axes=none)");
    assert!(out.starts_with("setoptions3d"), "unexpected: {out}");
}

#[test]
fn line_command() {
    let out = symbolic("line([0,0],[1,1])");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn point_command() {
    let out = symbolic("point([1,2])");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn circle_command() {
    let out = symbolic("circle([0,0],1)");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn rectangle_command() {
    let out = symbolic("rectangle([0,0],[1,1])");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn polygon_command() {
    let out = symbolic("polygon([[0,0],[1,0],[0,1]])");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn polygonplot_command() {
    let out = symbolic("polygonplot([[0,0],[1,0],[0,1]])");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
    let out = symbolic("plots[polygonplot]([[0,0],[2,0],[1,1]])");
    assert!(out.starts_with("PLOT("), "unexpected: {out}");
}

#[test]
fn polygonplot3d_command() {
    let out = symbolic("polygonplot3d([[0,0,0],[1,0,0],[0,1,0]])");
    assert!(out.starts_with("PLOT3D("), "unexpected: {out}");
    let out = symbolic("plots[polygonplot3d]([[0,0,0],[1,0,0],[0,1,1]])");
    assert!(out.starts_with("PLOT3D("), "unexpected: {out}");
}

#[test]
fn sphere_command() {
    let out = symbolic("sphere([0,0,0],1)");
    assert!(out.starts_with("PLOT3D("), "unexpected: {out}");
}

#[test]
fn cylinder_command() {
    let out = symbolic("cylinder([0,0,0],1)");
    assert!(out.starts_with("PLOT3D("), "unexpected: {out}");
}

#[test]
fn cone_command() {
    let out = symbolic("cone([0,0,0],1)");
    assert!(out.starts_with("PLOT3D("), "unexpected: {out}");
}

#[test]
fn cube_command() {
    let out = symbolic("cube([0,0,0])");
    assert!(out.starts_with("PLOT3D("), "unexpected: {out}");
}
