//! Verifies the conservative `GraphTheory` package surface.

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
fn graph_constructors_build_graph_objects() {
    assert_eq!(
        symbolic("Graph([a, b, c], [[a, b], [b, c]])"),
        "Graph([a, b, c], [[a, b], [b, c]])"
    );
    assert_eq!(
        symbolic("Digraph([a, b], [[a, b]])"),
        "Digraph([a, b], [[a, b]])"
    );
    assert_eq!(
        symbolic("Graph(3, [[1, 2]])"),
        "Graph([1, 2, 3], [[1, 2]])"
    );
}

#[test]
fn graph_constructors_infer_vertices_and_normalize_edges() {
    assert_eq!(
        symbolic("Graph([[b, a], [c, b]])"),
        "Graph([b, a, c], [[b, a], [b, c]])"
    );
}

#[test]
fn graph_package_dispatch_and_unsupported_forms() {
    assert_eq!(
        symbolic("GraphTheory[Graph]([a, b], [[a, b]])"),
        "Graph([a, b], [[a, b]])"
    );
    let exports = symbolic("with(GraphTheory)");
    assert!(exports.contains("Graph"), "{exports}");
    assert!(exports.contains("Digraph"), "{exports}");
    assert!(symbolic("Graph([a, b], [[a, b, c]])").starts_with("Graph("));
    assert!(symbolic("Graph(unknown)").starts_with("Graph("));
}

#[test]
fn graph_matrices() {
    assert_eq!(
        symbolic("AdjacencyMatrix(Graph([a, b, c], [[a, b], [b, c]]))"),
        "Matrix(Vector(0, 1, 0), Vector(1, 0, 1), Vector(0, 1, 0))"
    );
    assert_eq!(
        symbolic("IncidenceMatrix(Graph([a, b, c], [[a, b], [b, c]]))"),
        "Matrix(Vector(1, 0), Vector(1, 1), Vector(0, 1))"
    );
    assert_eq!(
        symbolic("IncidenceMatrix(Digraph([a, b], [[a, b]]))"),
        "Matrix(Vector(-1), Vector(1))"
    );
    assert!(symbolic("AdjacencyMatrix(a)").starts_with("AdjacencyMatrix("));
}

#[test]
fn graph_shortest_paths() {
    assert_eq!(
        symbolic("ShortestPath(Graph([a, b, c, d], [[a, b], [b, c], [c, d], [a, d]]), a, c)"),
        "[a, b, c]"
    );
    assert_eq!(
        symbolic("GraphTheory[ShortestPath](Digraph([a, b, c], [[a, b], [b, c], [c, a]]), c, b)"),
        "[c, a, b]"
    );
    assert_eq!(
        symbolic("ShortestPath(Graph([a, b, c], [[a, b]]), a, c)"),
        "[]"
    );
    assert!(symbolic("ShortestPath(Graph([a, b], [[a, b]]), a)").starts_with("ShortestPath("));
    assert!(symbolic("ShortestPath(Graph([a, b], [[a, b]]), a, missing)").starts_with("ShortestPath("));
}

#[test]
fn graph_all_pairs_shortest_paths() {
    assert_eq!(
        symbolic("AllPairsShortestPath(Graph([a, b, c], [[a, b], [b, c]]))"),
        "Matrix(Vector(0, 1, 2), Vector(1, 0, 1), Vector(2, 1, 0))"
    );
    let cycle = symbolic(
        "GraphTheory[AllPairsShortestPath](Digraph([a, b, c, d], [[a, b], [b, c], [c, a]]))",
    );
    assert_eq!(
        cycle,
        "Matrix(Vector(0, 1, 2, infinity), Vector(2, 0, 1, infinity), Vector(1, 2, 0, infinity), Vector(infinity, infinity, infinity, 0))"
    );
    assert!(symbolic("AllPairsShortestPath(Graph([a, b]), a)").starts_with("AllPairsShortestPath("));
}

#[test]
fn graph_connectivity_predicate() {
    assert_eq!(
        symbolic("IsConnected(Graph([a, b, c], [[a, b], [b, c]]))"),
        "true"
    );
    assert_eq!(
        symbolic("IsConnected(Graph([a, b, c], [[a, b]]))"),
        "false"
    );
    assert_eq!(
        symbolic("GraphTheory[IsConnected](Digraph([a, b], [[a, b]]))"),
        "true"
    );
    assert!(symbolic("IsConnected(Graph([a, b]), a)").starts_with("IsConnected("));
}

#[test]
fn graph_connected_components() {
    assert_eq!(
        symbolic("ConnectedComponents(Graph([a, b, c, d], [[a, b], [c, d]]))"),
        "[[a, b], [c, d]]"
    );
    assert_eq!(
        symbolic("GraphTheory[ConnectedComponents](Digraph([a, b, c], [[a, b]]))"),
        "[[a, b], [c]]"
    );
    assert!(symbolic("ConnectedComponents(Graph([a, b]), a)").starts_with("ConnectedComponents("));
}

#[test]
fn graph_clique_number() {
    assert_eq!(
        symbolic("CliqueNumber(Graph([a, b, c], [[a, b], [b, c], [a, c]]))"),
        "3"
    );
    assert_eq!(
        symbolic("CliqueNumber(Graph([a, b, c], [[a, b], [b, c]]))"),
        "2"
    );
    assert_eq!(
        symbolic("GraphTheory[CliqueNumber](Digraph([a, b, c], [[a, b], [b, a], [b, c]]))"),
        "2"
    );
    assert!(symbolic("CliqueNumber(Graph([a, b]), a)").starts_with("CliqueNumber("));
}

#[test]
fn graph_chromatic_number() {
    assert_eq!(
        symbolic("ChromaticNumber(Graph([a, b, c], [[a, b], [b, c], [a, c]]))"),
        "3"
    );
    assert_eq!(
        symbolic("ChromaticNumber(Graph([a, b, c], [[a, b], [b, c]]))"),
        "2"
    );
    assert_eq!(symbolic("ChromaticNumber(Graph([a, b], []))"), "1");
    assert_eq!(
        symbolic("GraphTheory[ChromaticNumber](Graph([a, b, c, d], [[a, b], [c, d]]))"),
        "2"
    );
    assert!(symbolic("ChromaticNumber(Digraph([a, b], [[a, b]]))").starts_with("ChromaticNumber("));
    assert!(symbolic("ChromaticNumber(Graph([a, b]), col)").starts_with("ChromaticNumber("));
}

#[test]
fn graph_max_matching() {
    assert_eq!(
        symbolic("MaxMatching(Graph([a, b, c, d], [[a, b], [b, c], [c, d]]))"),
        "{[a, b], [c, d]}"
    );
    let triangle = symbolic("MaximumMatching(Graph([a, b, c], [[a, b], [b, c], [a, c]]))");
    assert!(
        ["{[a, b]}", "{[b, c]}", "{[a, c]}"].contains(&triangle.as_str()),
        "{triangle}"
    );
    let digraph = symbolic("GraphTheory[MaxMatching](Digraph([a, b, c], [[a, b], [b, c]]))");
    assert!(
        ["{[a, b]}", "{[b, c]}"].contains(&digraph.as_str()),
        "{digraph}"
    );
    assert_eq!(symbolic("MaxMatching(Graph([a, b], []))"), "{}");
    assert!(symbolic("MaxMatching(Graph([a, b]), a)").starts_with("MaxMatching("));
    let exports = symbolic("with(GraphTheory)");
    assert!(exports.contains("MaxMatching"), "{exports}");
    assert!(exports.contains("MaximumMatching"), "{exports}");
}

#[test]
fn graph_eulerian_cycle() {
    assert_eq!(
        symbolic("EulerianCycle(Graph([a, b, c], [[a, b], [b, c], [a, c]]))"),
        "[a, c, b, a]"
    );
    assert_eq!(
        symbolic("EulerianCycle(Graph([a, b, c, d], [[a, b], [b, c], [c, d], [d, a]]))"),
        "[a, d, c, b, a]"
    );
    assert_eq!(
        symbolic("GraphTheory[FindEulerianCycle](Digraph([a, b, c], [[a, b], [b, c], [c, a]]))"),
        "[a, b, c, a]"
    );
    assert_eq!(symbolic("EulerianCycle(Graph([a, b], []))"), "[]");
    assert!(symbolic("EulerianCycle(Graph([a, b, c], [[a, b], [b, c]]))").starts_with("EulerianCycle("));
    assert!(symbolic("EulerianCycle(Digraph([a, b], [[a, b]]))").starts_with("EulerianCycle("));
    assert!(symbolic(
        "EulerianCycle(Graph([a, b, c, d, e, f], [[a, b], [b, c], [a, c], [d, e], [e, f], [d, f]]))"
    )
    .starts_with("EulerianCycle("));
    let exports = symbolic("with(GraphTheory)");
    assert!(exports.contains("EulerianCycle"), "{exports}");
    assert!(exports.contains("FindEulerianCycle"), "{exports}");
}

#[test]
fn graph_hamiltonian_path() {
    assert_eq!(
        symbolic("HamiltonianPath(Graph([a, b, c], [[a, b], [b, c]]))"),
        "[a, b, c]"
    );
    assert_eq!(
        symbolic("GraphTheory[FindHamiltonianPath](Digraph([a, b, c], [[a, b], [b, c]]))"),
        "[a, b, c]"
    );
    assert_eq!(
        symbolic("HamiltonianPath(Graph([a, b, c], [[a, b], [b, c], [a, c]]))"),
        "[a, b, c]"
    );
    assert!(symbolic("HamiltonianPath(Graph([a, b, c], [[a, b]]))").starts_with("HamiltonianPath("));
    assert!(symbolic("HamiltonianPath(Graph([a, b, c], [[a, b]]), a)").starts_with("HamiltonianPath("));
    let exports = symbolic("with(GraphTheory)");
    assert!(exports.contains("HamiltonianPath"), "{exports}");
    assert!(exports.contains("FindHamiltonianPath"), "{exports}");
}

#[test]
fn graph_is_tree() {
    assert_eq!(symbolic("IsTree(Graph([a, b, c], [[a, b], [b, c]]))"), "true");
    assert_eq!(symbolic("IsTree(Graph([a, b, c], [[a, b], [a, c], [b, c]]))"), "false");
    assert_eq!(symbolic("IsTree(Graph([a, b, c], [[a, b]]))"), "false");
    assert_eq!(symbolic("GraphTheory[IsTree](Graph([a, b], [[a, b]]))"), "true");
    assert!(symbolic("IsTree(Digraph([a, b], [[a, b]]))").starts_with("IsTree("));
    assert!(symbolic("IsTree(Graph([a, b]), a)").starts_with("IsTree("));
    let exports = symbolic("with(GraphTheory)");
    assert!(exports.contains("IsTree"), "{exports}");
}

#[test]
fn graph_degree_sequence() {
    assert_eq!(symbolic("DegreeSequence(Graph([a, b, c], [[a, b], [b, c]]))"), "[1, 2, 1]");
    assert_eq!(symbolic("GraphTheory[DegreeSequence](Digraph([a, b, c], [[a, b], [b, c], [c, a]]))"), "[2, 2, 2]");
    assert_eq!(symbolic("DegreeSequence(Graph([a, b], [[a, a]]))"), "[2, 0]");
    assert!(symbolic("DegreeSequence(Graph([a, b]), a)").starts_with("DegreeSequence("));
    let exports = symbolic("with(GraphTheory)");
    assert!(exports.contains("DegreeSequence"), "{exports}");
}

#[test]
fn graph_vertex_neighbors() {
    assert_eq!(symbolic("VertexNeighbors(Graph([a, b, c], [[a, b], [b, c]]), b)"), "[a, c]");
    assert_eq!(symbolic("Neighbors(Graph([a, b, c], [[a, b], [b, c]]))"), "[[b], [a, c], [b]]");
    assert_eq!(symbolic("VertexNeighbors(Digraph([a, b, c], [[a, b], [b, c]]), b)"), "[a, c]");
    assert!(symbolic("VertexNeighbors(Graph([a, b], [[a, b]]), missing)").starts_with("VertexNeighbors("));
    assert!(symbolic("VertexNeighbors(Graph([a, b], [[a, b]]), a, b)").starts_with("VertexNeighbors("));
    let exports = symbolic("with(GraphTheory)");
    assert!(exports.contains("VertexNeighbors"), "{exports}");
    assert!(exports.contains("Neighbors"), "{exports}");
}

#[test]
fn graph_draw_graph() {
    assert_eq!(
        symbolic("DrawGraph(Graph([a, b], [[a, b]]))"),
        "PLOT(DrawGraph(Graph([a, b], [[a, b]])))"
    );
    assert_eq!(
        symbolic("GraphTheory[DrawGraph](Digraph([a, b], [[a, b]]))"),
        "PLOT(DrawGraph(Digraph([a, b], [[a, b]])))"
    );
    assert!(symbolic("DrawGraph(Graph([a, b], [[a, b]]), style=spring)").starts_with("DrawGraph("));
    assert!(symbolic("DrawGraph([Graph([a], [])])").starts_with("DrawGraph("));
    let exports = symbolic("with(GraphTheory)");
    assert!(exports.contains("DrawGraph"), "{exports}");
}
