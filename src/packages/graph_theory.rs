//! Conservative `GraphTheory` package.
//!
//! Graphs are represented as `Graph(vertices, edges)` or
//! `Digraph(vertices, edges)` terms, where vertices is a list (or set) and
//! edges is a list of two-element lists. A vertex count `Graph(n, edges)` is
//! also accepted and expands to the integer vertices `1..n`. Algorithms in
//! this module work on unweighted graphs; unsupported forms stay unevaluated.

use std::collections::VecDeque;

use crate::symbolic::pipeline::Term;
use crate::symbolic::value::{Rat, Value};

/// Commands owned by this package.
pub const COMMANDS: &[&str] = &[
    "Graph",
    "Digraph",
    "AdjacencyMatrix",
    "IncidenceMatrix",
    "ShortestPath",
    "AllPairsShortestPath",
    "IsConnected",
    "ConnectedComponents",
    "CliqueNumber",
    "ChromaticNumber",
    "MaxMatching",
    "MaximumMatching",
    "EulerianCycle",
    "FindEulerianCycle",
    "HamiltonianPath",
    "FindHamiltonianPath",
    "DrawGraph",
    "IsTree",
    "DegreeSequence",
    "VertexNeighbors",
    "Neighbors",
];

/// An unweighted graph with indexed vertices and edge pairs.
#[derive(Clone, Debug)]
struct GraphData {
    vertices: Vec<Term>,
    edges: Vec<(usize, usize)>,
    directed: bool,
}

/// Dispatch a `GraphTheory` command.
#[must_use]
pub fn command(name: &str, children: &[Term]) -> Option<Term> {
    match name {
        "Graph" => Some(graph_term(&parse_graph_args(children, false)?)),
        "Digraph" => Some(graph_term(&parse_graph_args(children, true)?)),
        "AdjacencyMatrix" => adjacency_matrix(children),
        "IncidenceMatrix" => incidence_matrix(children),
        "ShortestPath" => shortest_path(children),
        "AllPairsShortestPath" => all_pairs_shortest_path(children),
        "IsConnected" => is_connected(children),
        "ConnectedComponents" => connected_components(children),
        "CliqueNumber" => clique_number(children),
        "ChromaticNumber" => chromatic_number(children),
        "MaxMatching" | "MaximumMatching" => max_matching(children),
        "EulerianCycle" | "FindEulerianCycle" => eulerian_cycle(children),
        "HamiltonianPath" | "FindHamiltonianPath" => hamiltonian_path(children),
        "DrawGraph" => draw_graph(children),
        "IsTree" => is_tree(children),
        "DegreeSequence" => degree_sequence(children),
        "VertexNeighbors" | "Neighbors" => vertex_neighbors(children),
        _ => None,
    }
}

fn graph_term(graph: &GraphData) -> Term {
    let name = if graph.directed { "Digraph" } else { "Graph" };
    let vertices = Term::Call("list".to_owned(), graph.vertices.clone());
    let edges = graph
        .edges
        .iter()
        .map(|(u, v)| {
            Term::Call(
                "list".to_owned(),
                vec![graph.vertices[*u].clone(), graph.vertices[*v].clone()],
            )
        })
        .collect();
    Term::Call(name.to_owned(), vec![vertices, Term::Call("list".to_owned(), edges)])
}

/// Read the graph object from a command argument.
fn parse_graph(term: &Term) -> Option<GraphData> {
    match term {
        Term::Call(name, args) if name == "Graph" => parse_graph_args(args, false),
        Term::Call(name, args) if name == "Digraph" => parse_graph_args(args, true),
        _ => None,
    }
}

fn parse_graph_args(children: &[Term], directed: bool) -> Option<GraphData> {
    let (vertices_term, edges_term) = match children {
        [edges] => (None, edges),
        [vertices, edges] => (Some(vertices), edges),
        _ => return None,
    };
    let mut vertices = match vertices_term {
        Some(term) => parse_vertices(term)?,
        None => Vec::new(),
    };
    let explicit = vertices_term.is_some();
    let edge_terms = list_items(edges_term)?;
    let mut edges = Vec::new();
    for edge in edge_terms {
        let endpoints = list_items(edge)?;
        if endpoints.len() != 2 {
            return None;
        }
        let u = vertex_index(&mut vertices, &endpoints[0], explicit)?;
        let v = vertex_index(&mut vertices, &endpoints[1], explicit)?;
        let ordered = if directed || u <= v { (u, v) } else { (v, u) };
        if !edges.contains(&ordered) {
            edges.push(ordered);
        }
    }
    Some(GraphData {
        vertices,
        edges,
        directed,
    })
}

fn parse_vertices(term: &Term) -> Option<Vec<Term>> {
    match term {
        Term::Call(name, items) if name == "list" || name == "set" => Some(items.clone()),
        Term::Num(Value::Exact(value)) if value.den == 1 && value.num >= 0 => {
            let count = usize::try_from(value.num).ok()?;
            (count <= 4096).then(|| {
                (1..=count)
                    .map(|i| Term::Num(Value::Exact(Rat::from_int(i as i128))))
                    .collect()
            })
        }
        _ => None,
    }
}

fn vertex_index(vertices: &mut Vec<Term>, vertex: &Term, explicit: bool) -> Option<usize> {
    if let Some(index) = vertices.iter().position(|v| v == vertex) {
        return Some(index);
    }
    if explicit {
        return None;
    }
    vertices.push(vertex.clone());
    Some(vertices.len() - 1)
}

fn list_items(term: &Term) -> Option<&[Term]> {
    match term {
        Term::Call(name, args) if name == "list" || name == "set" => Some(args),
        _ => None,
    }
}

fn list_term(items: Vec<Term>) -> Term {
    Term::Call("list".to_owned(), items)
}

fn set_term(items: Vec<Term>) -> Term {
    Term::Call("set".to_owned(), items)
}

fn vertex_index_existing(vertices: &[Term], vertex: &Term) -> Option<usize> {
    vertices.iter().position(|v| v == vertex)
}

fn neighbors(graph: &GraphData, vertex: usize) -> Vec<usize> {
    let mut result = Vec::new();
    for &(u, v) in &graph.edges {
        if u == vertex && !result.contains(&v) {
            result.push(v);
        }
        if !graph.directed && v == vertex && !result.contains(&u) {
            result.push(u);
        }
    }
    result
}

fn bfs_distances(graph: &GraphData, start: usize) -> Vec<Option<usize>> {
    let mut distances = vec![None; graph.vertices.len()];
    distances[start] = Some(0);
    let mut queue = VecDeque::from([start]);
    while let Some(vertex) = queue.pop_front() {
        for next in neighbors(graph, vertex) {
            if distances[next].is_none() {
                distances[next] = Some(distances[vertex].unwrap_or(0) + 1);
                queue.push_back(next);
            }
        }
    }
    distances
}

fn underlying_neighbors(graph: &GraphData, vertex: usize) -> Vec<usize> {
    let mut result = Vec::new();
    for &(u, v) in &graph.edges {
        if u == vertex && !result.contains(&v) {
            result.push(v);
        }
        if v == vertex && !result.contains(&u) {
            result.push(u);
        }
    }
    result
}

fn connected_components_indices(graph: &GraphData) -> Vec<Vec<usize>> {
    let mut seen = vec![false; graph.vertices.len()];
    let mut components = Vec::new();
    for start in 0..graph.vertices.len() {
        if seen[start] {
            continue;
        }
        let mut component = Vec::new();
        let mut queue = VecDeque::from([start]);
        seen[start] = true;
        while let Some(vertex) = queue.pop_front() {
            component.push(vertex);
            for next in underlying_neighbors(graph, vertex) {
                if !seen[next] {
                    seen[next] = true;
                    queue.push_back(next);
                }
            }
        }
        components.push(component);
    }
    components
}

/// Maximum vertex count for the exhaustive clique search. Larger graphs stay
/// unevaluated instead of attempting an exponential enumeration.
const MAX_CLIQUE_VERTICES: usize = 18;

/// Maximum vertex count for the exhaustive matching dynamic program.
const MAX_MATCHING_VERTICES: usize = 20;

fn underlying_adjacency_masks(graph: &GraphData) -> Vec<u64> {
    let mut masks = vec![0_u64; graph.vertices.len()];
    for &(u, v) in &graph.edges {
        masks[u] |= 1_u64 << v;
        masks[v] |= 1_u64 << u;
    }
    masks
}

fn is_clique(mask: u64, adjacency: &[u64]) -> bool {
    let mut remaining = mask;
    while remaining != 0 {
        let bit = remaining & remaining.wrapping_neg();
        let vertex = bit.trailing_zeros() as usize;
        if adjacency[vertex] & (mask ^ bit) != (mask ^ bit) {
            return false;
        }
        remaining ^= bit;
    }
    true
}

fn max_clique_size(adjacency: &[u64]) -> usize {
    let n = adjacency.len();
    let mut best = 0;
    for mask in 1_u64..(1_u64 << n) {
        if mask.count_ones() as usize > best && is_clique(mask, adjacency) {
            best = mask.count_ones() as usize;
        }
    }
    best
}

fn colored_neighbor_mask(vertex: usize, adjacency: &[u64], colors: &[usize]) -> u32 {
    let mut mask = 0_u32;
    let mut neighbors = adjacency[vertex];
    while neighbors != 0 {
        let bit = neighbors & neighbors.wrapping_neg();
        let neighbor = bit.trailing_zeros() as usize;
        let color = colors[neighbor];
        if color != usize::MAX {
            mask |= 1_u32 << color;
        }
        neighbors ^= bit;
    }
    mask
}

fn colorable(adjacency: &[u64], color_count: usize) -> bool {
    fn search(adjacency: &[u64], color_count: usize, colors: &mut [usize], colored: usize) -> bool {
        if colored == colors.len() {
            return true;
        }
        let mut best_vertex = usize::MAX;
        let mut best_score = (0_usize, 0_usize);
        for (vertex, &color) in colors.iter().enumerate() {
            if color != usize::MAX {
                continue;
            }
            let score = (
                colored_neighbor_mask(vertex, adjacency, colors).count_ones() as usize,
                adjacency[vertex].count_ones() as usize,
            );
            if best_vertex == usize::MAX || score > best_score {
                best_vertex = vertex;
                best_score = score;
            }
        }
        let used = colored_neighbor_mask(best_vertex, adjacency, colors);
        // Color permutations are equivalent, so only introduce the next new color.
        let limit = color_count.min(used.count_ones() as usize + 1);
        for color in 0..limit {
            if used & (1_u32 << color) == 0 {
                colors[best_vertex] = color;
                if search(adjacency, color_count, colors, colored + 1) {
                    return true;
                }
                colors[best_vertex] = usize::MAX;
            }
        }
        false
    }

    let mut colors = vec![usize::MAX; adjacency.len()];
    search(adjacency, color_count, &mut colors, 0)
}

fn bool_term(value: bool) -> Term {
    Term::Var(if value { "true" } else { "false" }.to_owned())
}

fn int_term(value: i128) -> Term {
    Term::Num(Value::Exact(Rat::from_int(value)))
}

fn matrix_term_terms(rows: &[Vec<Term>]) -> Term {
    let rows = rows
        .iter()
        .map(|row| Term::Call("Vector".to_owned(), row.clone()))
        .collect();
    Term::Call("Matrix".to_owned(), rows)
}

fn matrix_term(rows: &[Vec<i128>]) -> Term {
    let rows = rows
        .iter()
        .map(|row| row.iter().map(|&v| int_term(v)).collect())
        .collect::<Vec<Vec<Term>>>();
    matrix_term_terms(&rows)
}

fn adjacency_matrix(children: &[Term]) -> Option<Term> {
    let [graph] = children else { return None };
    let graph = parse_graph(graph)?;
    let n = graph.vertices.len();
    let mut entries = vec![vec![0_i128; n]; n];
    for &(u, v) in &graph.edges {
        entries[u][v] += 1;
        if !graph.directed && u != v {
            entries[v][u] += 1;
        }
    }
    Some(matrix_term(&entries))
}

fn incidence_matrix(children: &[Term]) -> Option<Term> {
    let [graph] = children else { return None };
    let graph = parse_graph(graph)?;
    let mut entries = vec![vec![0_i128; graph.edges.len()]; graph.vertices.len()];
    for (column, &(u, v)) in graph.edges.iter().enumerate() {
        if graph.directed {
            entries[u][column] = -1;
            entries[v][column] = 1;
        } else {
            entries[u][column] = 1;
            entries[v][column] = 1;
        }
    }
    Some(matrix_term(&entries))
}

fn shortest_path(children: &[Term]) -> Option<Term> {
    let [graph_term, from, to] = children else { return None };
    let graph = parse_graph(graph_term)?;
    let start = vertex_index_existing(&graph.vertices, from)?;
    let goal = vertex_index_existing(&graph.vertices, to)?;
    let mut previous = vec![None; graph.vertices.len()];
    let mut seen = vec![false; graph.vertices.len()];
    seen[start] = true;
    let mut queue = VecDeque::from([start]);
    while let Some(vertex) = queue.pop_front() {
        if vertex == goal {
            break;
        }
        for next in neighbors(&graph, vertex) {
            if !seen[next] {
                seen[next] = true;
                previous[next] = Some(vertex);
                queue.push_back(next);
            }
        }
    }
    if !seen[goal] {
        return Some(list_term(Vec::new()));
    }
    let mut path = Vec::new();
    let mut current = Some(goal);
    while let Some(vertex) = current {
        path.push(graph.vertices[vertex].clone());
        current = previous[vertex];
    }
    path.reverse();
    Some(list_term(path))
}

fn all_pairs_shortest_path(children: &[Term]) -> Option<Term> {
    let [graph_term] = children else { return None };
    let graph = parse_graph(graph_term)?;
    let rows = (0..graph.vertices.len())
        .map(|source| {
            bfs_distances(&graph, source)
                .into_iter()
                .map(|distance| {
                    distance.map_or_else(
                        || Term::Const("infinity"),
                        |value| int_term(value as i128),
                    )
                })
                .collect()
        })
        .collect::<Vec<Vec<Term>>>();
    Some(matrix_term_terms(&rows))
}

fn is_connected(children: &[Term]) -> Option<Term> {
    let [graph_term] = children else { return None };
    let graph = parse_graph(graph_term)?;
    Some(bool_term(connected_components_indices(&graph).len() == 1))
}

fn connected_components(children: &[Term]) -> Option<Term> {
    let [graph_term] = children else { return None };
    let graph = parse_graph(graph_term)?;
    let components = connected_components_indices(&graph)
        .into_iter()
        .map(|component| {
            list_term(
                component
                    .into_iter()
                    .map(|index| graph.vertices[index].clone())
                    .collect(),
            )
        })
        .collect();
    Some(list_term(components))
}

fn clique_number(children: &[Term]) -> Option<Term> {
    let [graph_term] = children else { return None };
    let graph = parse_graph(graph_term)?;
    let n = graph.vertices.len();
    if n > MAX_CLIQUE_VERTICES {
        return None;
    }
    let adjacency = underlying_adjacency_masks(&graph);
    Some(int_term(max_clique_size(&adjacency) as i128))
}

fn chromatic_number(children: &[Term]) -> Option<Term> {
    let [graph_term] = children else { return None };
    let graph = parse_graph(graph_term)?;
    // Maple's ChromaticNumber is defined for undirected unweighted graphs.
    if graph.directed || graph.vertices.len() > MAX_CLIQUE_VERTICES {
        return None;
    }
    let adjacency = underlying_adjacency_masks(&graph);
    let lower_bound = max_clique_size(&adjacency);
    for color_count in lower_bound..=graph.vertices.len() {
        if colorable(&adjacency, color_count) {
            return Some(int_term(color_count as i128));
        }
    }
    None
}

fn max_matching(children: &[Term]) -> Option<Term> {
    let [graph_term] = children else { return None };
    let graph = parse_graph(graph_term)?;
    let n = graph.vertices.len();
    if n > MAX_MATCHING_VERTICES {
        return None;
    }
    let adjacency = underlying_adjacency_masks(&graph)
        .into_iter()
        .map(|mask| mask as usize)
        .collect::<Vec<usize>>();
    let count = 1_usize << n;
    let mut best = vec![0_usize; count];
    for mask in 1..count {
        let bit = mask & mask.wrapping_neg();
        let vertex = bit.trailing_zeros() as usize;
        let without = mask ^ bit;
        let mut value = best[without];
        let mut neighbors = adjacency[vertex] & without;
        while neighbors != 0 {
            let other_bit = neighbors & neighbors.wrapping_neg();
            value = value.max(1 + best[without ^ other_bit]);
            neighbors ^= other_bit;
        }
        best[mask] = value;
    }

    let mut remaining = count - 1;
    let mut matched = Vec::new();
    while remaining != 0 {
        let bit = remaining & remaining.wrapping_neg();
        let vertex = bit.trailing_zeros() as usize;
        let without = remaining ^ bit;
        if best[remaining] == best[without] {
            remaining = without;
            continue;
        }
        let mut neighbors = adjacency[vertex] & without;
        let mut chosen = None;
        while neighbors != 0 {
            let other_bit = neighbors & neighbors.wrapping_neg();
            if 1 + best[without ^ other_bit] == best[remaining] {
                chosen = Some(other_bit);
                break;
            }
            neighbors ^= other_bit;
        }
        let other_bit = chosen?;
        let other = other_bit.trailing_zeros() as usize;
        matched.push((vertex.min(other), vertex.max(other)));
        remaining = without ^ other_bit;
    }

    let edges = matched
        .into_iter()
        .map(|(u, v)| {
            list_term(vec![graph.vertices[u].clone(), graph.vertices[v].clone()])
        })
        .collect();
    Some(set_term(edges))
}

fn eulerian_cycle(children: &[Term]) -> Option<Term> {
    let [graph_term] = children else { return None };
    let graph = parse_graph(graph_term)?;
    if graph.edges.is_empty() {
        return Some(list_term(Vec::new()));
    }

    let n = graph.vertices.len();
    let mut out_degree = vec![0_usize; n];
    let mut in_degree = vec![0_usize; n];
    for &(u, v) in &graph.edges {
        out_degree[u] += 1;
        in_degree[v] += 1;
        if !graph.directed {
            out_degree[v] += 1;
            in_degree[u] += 1;
        }
    }
    for vertex in 0..n {
        if graph.directed {
            if out_degree[vertex] != in_degree[vertex] {
                return None;
            }
        } else if out_degree[vertex] % 2 != 0 {
            return None;
        }
    }

    let start = out_degree.iter().position(|&degree| degree != 0)?;
    let mut seen = vec![false; n];
    let mut queue = VecDeque::from([start]);
    seen[start] = true;
    while let Some(vertex) = queue.pop_front() {
        for next in underlying_neighbors(&graph, vertex) {
            if !seen[next] {
                seen[next] = true;
                queue.push_back(next);
            }
        }
    }
    for vertex in 0..n {
        if (out_degree[vertex] != 0 || in_degree[vertex] != 0) && !seen[vertex] {
            return None;
        }
    }

    let mut adjacency = vec![Vec::new(); n];
    for (id, &(u, v)) in graph.edges.iter().enumerate() {
        adjacency[u].push((v, id));
        if !graph.directed {
            adjacency[v].push((u, id));
        }
    }
    let mut used = vec![false; graph.edges.len()];
    let mut stack = vec![start];
    let mut circuit = Vec::new();
    while let Some(vertex) = stack.pop() {
        let unused = loop {
            match adjacency[vertex].pop() {
                Some((next, id)) if !used[id] => break Some((next, id)),
                Some(_) => continue,
                None => break None,
            }
        };
        if let Some((next, id)) = unused {
            used[id] = true;
            stack.push(vertex);
            stack.push(next);
        } else {
            circuit.push(vertex);
        }
    }
    if circuit.len() != graph.edges.len() + 1 || used.iter().any(|&flag| !flag) {
        return None;
    }
    circuit.reverse();
    Some(list_term(
        circuit
            .into_iter()
            .map(|index| graph.vertices[index].clone())
            .collect(),
    ))
}

fn hamiltonian_path(children: &[Term]) -> Option<Term> {
    let [graph_term] = children else { return None };
    let graph = parse_graph(graph_term)?;
    let n = graph.vertices.len();
    if n > MAX_CLIQUE_VERTICES {
        return None;
    }
    if n == 0 {
        return Some(list_term(Vec::new()));
    }

    let adjacency = if graph.directed {
        let mut masks = vec![0_u64; n];
        for &(u, v) in &graph.edges {
            masks[u] |= 1_u64 << v;
        }
        masks
    } else {
        underlying_adjacency_masks(&graph)
    };

    fn search(adjacency: &[u64], used: u64, vertex: usize, path: &mut Vec<usize>) -> bool {
        if path.len() == adjacency.len() {
            return true;
        }
        let mut neighbors = adjacency[vertex] & !used;
        while neighbors != 0 {
            let bit = neighbors & neighbors.wrapping_neg();
            let next = bit.trailing_zeros() as usize;
            path.push(next);
            if search(adjacency, used | bit, next, path) {
                return true;
            }
            path.pop();
            neighbors ^= bit;
        }
        false
    }

    for start in 0..n {
        let mut path = vec![start];
        if search(&adjacency, 1_u64 << start, start, &mut path) && path.len() == n {
            return Some(list_term(
                path.into_iter()
                    .map(|index| graph.vertices[index].clone())
                    .collect(),
            ));
        }
    }
    None
}

fn vertex_neighbors(children: &[Term]) -> Option<Term> {
    match children {
        [graph_term] => {
            let graph = parse_graph(graph_term)?;
            let neighbors = graph
                .vertices
                .iter()
                .enumerate()
                .map(|(index, _)| {
                    let items = underlying_neighbors(&graph, index)
                        .into_iter()
                        .map(|neighbor| graph.vertices[neighbor].clone())
                        .collect();
                    list_term(items)
                })
                .collect();
            Some(list_term(neighbors))
        }
        [graph_term, vertex] => {
            let graph = parse_graph(graph_term)?;
            let index = vertex_index_existing(&graph.vertices, vertex)?;
            let items = underlying_neighbors(&graph, index)
                .into_iter()
                .map(|neighbor| graph.vertices[neighbor].clone())
                .collect();
            Some(list_term(items))
        }
        _ => None,
    }
}

fn degree_sequence(children: &[Term]) -> Option<Term> {
    let [graph_term] = children else { return None };
    let graph = parse_graph(graph_term)?;
    let mut degrees = vec![0_i128; graph.vertices.len()];
    for &(u, v) in &graph.edges {
        if u == v {
            degrees[u] += 2;
        } else {
            degrees[u] += 1;
            degrees[v] += 1;
        }
    }
    Some(list_term(degrees.into_iter().map(int_term).collect()))
}

fn is_tree(children: &[Term]) -> Option<Term> {
    let [graph_term] = children else { return None };
    let graph = parse_graph(graph_term)?;
    if graph.directed {
        return None;
    }
    if graph.vertices.is_empty() {
        return Some(bool_term(false));
    }
    let n = graph.vertices.len();
    let is_connected = connected_components_indices(&graph).len() == 1;
    Some(bool_term(is_connected && graph.edges.len() == n - 1))
}

fn draw_graph(children: &[Term]) -> Option<Term> {
    let [graph_term] = children else { return None };
    let _graph = parse_graph(graph_term)?;
    Some(Term::Call(
        "PLOT".to_owned(),
        vec![Term::Call("DrawGraph".to_owned(), vec![graph_term.clone()])],
    ))
}
