//! Verifies the conservative `DynamicSystems` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn dynamic_systems_zero_stays_unevaluated() {
    assert!(handles("Zero"));
    assert!(symbolic("with(DynamicSystems)").contains("Zero"));
    let out = symbolic("DynamicSystems[Zero](sys)");
    assert!(out.starts_with("DynamicSystems(Zero"), "unexpected: {out}");
}

#[test]
fn dynamic_systems_pole_stays_unevaluated() {
    assert!(handles("Pole"));
    assert!(symbolic("with(DynamicSystems)").contains("Pole"));
    let out = symbolic("DynamicSystems[Pole](sys)");
    assert!(out.starts_with("DynamicSystems(Pole"), "unexpected: {out}");
}

#[test]
fn dynamic_systems_feedback_stays_unevaluated() {
    assert!(handles("Feedback"));
    assert!(symbolic("with(DynamicSystems)").contains("Feedback"));
    let out = symbolic("DynamicSystems[Feedback](G, H)");
    assert!(out.starts_with("DynamicSystems(Feedback"), "unexpected: {out}");
}

#[test]
fn dynamic_systems_pid_stays_unevaluated() {
    assert!(handles("PID"));
    assert!(symbolic("with(DynamicSystems)").contains("PID"));
    let out = symbolic("DynamicSystems[PID](1, 0.5, 0.1, s)");
    assert!(out.starts_with("DynamicSystems(PID"), "unexpected: {out}");
}

#[test]
fn dynamic_systems_impulse_response_stays_unevaluated() {
    assert!(handles("ImpulseResponse"));
    assert!(symbolic("with(DynamicSystems)").contains("ImpulseResponse"));
    let out = symbolic("DynamicSystems[ImpulseResponse](sys)");
    assert!(
        out.starts_with("DynamicSystems(ImpulseResponse"),
        "unexpected: {out}"
    );
}

#[test]
fn dynamic_systems_step_response_stays_unevaluated() {
    assert!(handles("StepResponse"));
    assert!(symbolic("with(DynamicSystems)").contains("StepResponse"));
    let out = symbolic("DynamicSystems[StepResponse](sys)");
    assert!(
        out.starts_with("DynamicSystems(StepResponse"),
        "unexpected: {out}"
    );
}

#[test]
fn dynamic_systems_nichols_plot_stays_unevaluated() {
    assert!(handles("NicholsPlot"));
    assert!(symbolic("with(DynamicSystems)").contains("NicholsPlot"));
    let out = symbolic("DynamicSystems[NicholsPlot](sys)");
    assert!(
        out.starts_with("DynamicSystems(NicholsPlot"),
        "unexpected: {out}"
    );
}

#[test]
fn dynamic_systems_nyquist_plot_stays_unevaluated() {
    assert!(handles("NyquistPlot"));
    assert!(symbolic("with(DynamicSystems)").contains("NyquistPlot"));
    let out = symbolic("DynamicSystems[NyquistPlot](sys)");
    assert!(
        out.starts_with("DynamicSystems(NyquistPlot"),
        "unexpected: {out}"
    );
}

#[test]
fn dynamic_systems_bode_plot_stays_unevaluated() {
    assert!(handles("BodePlot"));
    assert!(symbolic("with(DynamicSystems)").contains("BodePlot"));
    let out = symbolic("DynamicSystems[BodePlot](sys)");
    assert!(out.starts_with("DynamicSystems(BodePlot"), "unexpected: {out}");
}

#[test]
fn dynamic_systems_transfer_function_stays_unevaluated() {
    assert!(handles("TransferFunction"));
    assert!(symbolic("with(DynamicSystems)").contains("TransferFunction"));
    let out = symbolic("DynamicSystems[TransferFunction]([1], [1, 2, 1], s)");
    assert!(
        out.starts_with("DynamicSystems(TransferFunction"),
        "unexpected: {out}"
    );
}

#[test]
fn dynamic_systems_state_space_stays_unevaluated() {
    assert!(handles("StateSpace"));
    assert!(symbolic("with(DynamicSystems)").contains("StateSpace"));
    let out = symbolic("DynamicSystems[StateSpace]([1,2], [1], [1], [0])");
    assert!(
        out.starts_with("DynamicSystems(StateSpace"),
        "unexpected: {out}"
    );
}

#[test]
fn dynamic_systems_package_exports_all_requested_commands() {
    let exports = symbolic("with(DynamicSystems)");
    for name in [
        "StateSpace",
        "TransferFunction",
        "BodePlot",
        "NyquistPlot",
        "NicholsPlot",
        "StepResponse",
        "ImpulseResponse",
        "PID",
        "Feedback",
        "Pole",
        "Zero",
    ] {
        assert!(handles(name), "{name} should be owned by DynamicSystems");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn dynamic_systems_package_is_registered() {
    assert!(handles("DynamicSystems"));
    assert!(symbolic("with(DynamicSystems)").starts_with('['));
}
