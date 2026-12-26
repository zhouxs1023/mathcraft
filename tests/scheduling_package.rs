//! Verifies the conservative `Scheduling` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn scheduling_scheduling_stays_unevaluated() {
    assert!(handles("Scheduling"));
    assert!(symbolic("with(Scheduling)").contains("Scheduling"));
    let out = symbolic("Scheduling[Scheduling]()");
    assert!(out.starts_with("Scheduling(Scheduling"), "unexpected: {out}");
}

#[test]
fn scheduling_job_shop_stays_unevaluated() {
    assert!(handles("JobShop"));
    assert!(symbolic("with(Scheduling)").contains("JobShop"));
    let out = symbolic("Scheduling[JobShop]()");
    assert!(out.starts_with("Scheduling(JobShop"), "unexpected: {out}");
}

#[test]
fn scheduling_flow_shop_stays_unevaluated() {
    assert!(handles("FlowShop"));
    assert!(symbolic("with(Scheduling)").contains("FlowShop"));
    let out = symbolic("Scheduling[FlowShop]()");
    assert!(out.starts_with("Scheduling(FlowShop"), "unexpected: {out}");
}

#[test]
fn scheduling_makespan_stays_unevaluated() {
    assert!(handles("Makespan"));
    assert!(symbolic("with(Scheduling)").contains("Makespan"));
    let out = symbolic("Scheduling[Makespan]()");
    assert!(out.starts_with("Scheduling(Makespan"), "unexpected: {out}");
}

#[test]
fn scheduling_schedule_plot_stays_unevaluated() {
    assert!(handles("SchedulePlot"));
    assert!(symbolic("with(Scheduling)").contains("SchedulePlot"));
    let out = symbolic("Scheduling[SchedulePlot]()");
    assert!(out.starts_with("Scheduling(SchedulePlot"), "unexpected: {out}");
}

#[test]
fn scheduling_resource_constraint_stays_unevaluated() {
    assert!(handles("ResourceConstraint"));
    assert!(symbolic("with(Scheduling)").contains("ResourceConstraint"));
    let out = symbolic("Scheduling[ResourceConstraint]()");
    assert!(out.starts_with("Scheduling(ResourceConstraint"), "unexpected: {out}");
}
