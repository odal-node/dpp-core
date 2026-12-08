//! Model-based checks for BOM edge validation on directed acyclic graphs.

use std::collections::HashSet;

use proptest::prelude::*;

use super::super::bom::{ComponentEdges, EdgeRejection, check_edge};
use crate::passport::PassportId;

fn graph_cases() -> impl Strategy<Value = (Vec<Vec<usize>>, usize, usize, usize)> {
    (2usize..=9)
        .prop_flat_map(|node_count| {
            (
                Just(node_count),
                prop::collection::vec(any::<bool>(), 81),
                any::<usize>(),
                any::<usize>(),
                1usize..=6,
            )
        })
        .prop_map(|(node_count, bits, parent, child, depth_cap)| {
            let mut adjacency = vec![Vec::new(); node_count];
            if node_count >= 7 {
                for (from, to) in [(0, 3), (0, 1), (1, 2), (2, 3), (3, 4), (4, 5)] {
                    adjacency[from].push(to);
                }
                for from in 6..node_count {
                    for to in (from + 1)..(node_count - 1) {
                        if bits[from * 9 + to] {
                            adjacency[from].push(to);
                        }
                    }
                }
            } else {
                for from in 0..node_count {
                    for to in (from + 1)..node_count {
                        if bits[from * 9 + to] {
                            adjacency[from].push(to);
                        }
                    }
                }
            }
            for children in &mut adjacency {
                children.sort_unstable();
                children.dedup();
            }

            (
                adjacency,
                if node_count >= 7 {
                    node_count - 1
                } else {
                    parent % node_count
                },
                if node_count >= 7 {
                    0
                } else {
                    child % node_count
                },
                if node_count >= 7 { 5 } else { depth_cap },
            )
        })
}

fn component_edges(adjacency: &[Vec<usize>], ids: &[PassportId]) -> ComponentEdges {
    adjacency
        .iter()
        .enumerate()
        .filter(|(_, children)| !children.is_empty())
        .map(|(node, children)| {
            (
                ids[node],
                children.iter().map(|&child| ids[child]).collect(),
            )
        })
        .collect()
}

fn reachable(adjacency: &[Vec<usize>], start: usize, target: usize) -> bool {
    let mut visited = HashSet::new();
    let mut pending = vec![start];
    while let Some(node) = pending.pop() {
        if node == target {
            return true;
        }
        if visited.insert(node) {
            pending.extend(adjacency[node].iter().copied());
        }
    }
    false
}

fn longest_path(adjacency: &[Vec<usize>], node: usize, memo: &mut [Option<usize>]) -> usize {
    if let Some(depth) = memo[node] {
        return depth;
    }
    let depth = adjacency[node]
        .iter()
        .map(|&child| longest_path(adjacency, child, memo))
        .max()
        .unwrap_or(0)
        + 1;
    memo[node] = Some(depth);
    depth
}

fn model_result(
    adjacency: &[Vec<usize>],
    parent: usize,
    child: usize,
    depth_cap: usize,
) -> Result<(), EdgeRejection> {
    if parent == child || reachable(adjacency, child, parent) {
        return Err(EdgeRejection::Cycle);
    }
    let depth = longest_path(adjacency, child, &mut vec![None; adjacency.len()]);
    if depth > depth_cap {
        Err(EdgeRejection::DepthExceeded)
    } else {
        Ok(())
    }
}

fn reversed(adjacency: &[Vec<usize>]) -> Vec<Vec<usize>> {
    adjacency
        .iter()
        .map(|children| children.iter().rev().copied().collect())
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 256,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn check_edge_matches_the_dag_model(
        (adjacency, parent, child, depth_cap) in graph_cases(),
    ) {
        let ids: Vec<_> = (0..adjacency.len()).map(|_| PassportId::new()).collect();
        for ordered in [adjacency.clone(), reversed(&adjacency)] {
            let edges = component_edges(&ordered, &ids);
            prop_assert_eq!(
                check_edge(&edges, ids[parent], ids[child], depth_cap),
                model_result(&adjacency, parent, child, depth_cap),
            );
        }
    }

    #[test]
    fn adjacency_order_does_not_change_the_decision(
        (adjacency, parent, child, depth_cap) in graph_cases(),
    ) {
        let ids: Vec<_> = (0..adjacency.len()).map(|_| PassportId::new()).collect();
        let forward = component_edges(&adjacency, &ids);
        let backward = component_edges(&reversed(&adjacency), &ids);
        prop_assert_eq!(
            check_edge(&forward, ids[parent], ids[child], depth_cap),
            check_edge(&backward, ids[parent], ids[child], depth_cap),
        );
    }
}
