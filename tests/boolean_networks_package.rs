//! Verifies the conservative `BooleanNetworks` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn boolean_networks_boolean_networks_stays_unevaluated() {
    assert!(handles("BooleanNetworks"));
    assert!(symbolic("with(BooleanNetworks)").contains("BooleanNetworks"));
    let out = symbolic("BooleanNetworks[BooleanNetworks]()");
    assert!(out.starts_with("BooleanNetworks(BooleanNetworks"), "unexpected: {out}");
}

#[test]
fn boolean_networks_boolean_network_stays_unevaluated() {
    assert!(handles("BooleanNetwork"));
    assert!(symbolic("with(BooleanNetworks)").contains("BooleanNetwork"));
    let out = symbolic("BooleanNetworks[BooleanNetwork]()");
    assert!(out.starts_with("BooleanNetworks(BooleanNetwork"), "unexpected: {out}");
}

#[test]
fn boolean_networks_state_transition_graph_stays_unevaluated() {
    assert!(handles("StateTransitionGraph"));
    assert!(symbolic("with(BooleanNetworks)").contains("StateTransitionGraph"));
    let out = symbolic("BooleanNetworks[StateTransitionGraph]()");
    assert!(out.starts_with("BooleanNetworks(StateTransitionGraph"), "unexpected: {out}");
}

#[test]
fn boolean_networks_attractors_stays_unevaluated() {
    assert!(handles("Attractors"));
    assert!(symbolic("with(BooleanNetworks)").contains("Attractors"));
    let out = symbolic("BooleanNetworks[Attractors]()");
    assert!(out.starts_with("BooleanNetworks(Attractors"), "unexpected: {out}");
}

#[test]
fn boolean_networks_basins_of_attraction_stays_unevaluated() {
    assert!(handles("BasinsOfAttraction"));
    assert!(symbolic("with(BooleanNetworks)").contains("BasinsOfAttraction"));
    let out = symbolic("BooleanNetworks[BasinsOfAttraction]()");
    assert!(out.starts_with("BooleanNetworks(BasinsOfAttraction"), "unexpected: {out}");
}

#[test]
fn boolean_networks_synchronous_update_stays_unevaluated() {
    assert!(handles("SynchronousUpdate"));
    assert!(symbolic("with(BooleanNetworks)").contains("SynchronousUpdate"));
    let out = symbolic("BooleanNetworks[SynchronousUpdate]()");
    assert!(out.starts_with("BooleanNetworks(SynchronousUpdate"), "unexpected: {out}");
}

#[test]
fn boolean_networks_asynchronous_update_stays_unevaluated() {
    assert!(handles("AsynchronousUpdate"));
    assert!(symbolic("with(BooleanNetworks)").contains("AsynchronousUpdate"));
    let out = symbolic("BooleanNetworks[AsynchronousUpdate]()");
    assert!(out.starts_with("BooleanNetworks(AsynchronousUpdate"), "unexpected: {out}");
}
