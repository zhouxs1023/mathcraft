//! Conservative `GraphTheory` package.
//!
//! Graphs are represented as `Graph(vertices, edges)` or
//! `Digraph(vertices, edges)` terms, where vertices is a list (or set) and
//! edges is a list of two-element lists. A vertex count `Graph(n, edges)` is
//! also accepted and expands to the integer vertices `1..n`. Algorithms in
//! this module work on unweighted graphs; unsupported forms stay unevaluated.

use crate::symbolic::pipeline::Term;
use crate::symbolic::value::{Rat, Value};

/// Commands owned by this package.
pub const COMMANDS: &[&str] = &["Graph", "Digraph"];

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
#[allow(dead_code)]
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

#[allow(dead_code)]
fn bool_term(value: bool) -> Term {
    Term::Var(if value { "true" } else { "false" }.to_owned())
}

#[allow(dead_code)]
fn int_term(value: usize) -> Term {
    Term::Num(Value::Exact(Rat::from_int(value as i128)))
}
