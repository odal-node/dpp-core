//! Bill-of-materials graph checks over local passport component edges.
//!
//! Pure and greenfield. A host builds the *local* adjacency — each passport
//! id mapped to the ids of the component passports it holds in the same repo —
//! and this module decides whether a new `parent → child` edge is safe to add.
//!
//! A cross-operator component reference cannot be resolved to a local id without
//! a network fetch, so its cycle safety is necessarily a verify-time concern,
//! not an insertion-time guarantee. This module therefore only ever reasons over
//! the local subgraph; the recursive verify walk (built on top of this) is what
//! catches a cycle that only closes across operators.

use std::collections::{HashMap, HashSet};

use crate::passport::PassportId;

/// Adjacency of the local component graph: each passport id to the ids of its
/// direct, locally-held component passports.
pub type ComponentEdges = HashMap<PassportId, Vec<PassportId>>;

/// The default maximum BOM depth for a `child` sub-assembly (the child itself is
/// depth 1). Deep enough for pack → module → cell and then some.
pub const DEFAULT_DEPTH_CAP: usize = 6;

/// Why a `parent → child` component edge was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeRejection {
    /// `child` already reaches `parent`, so the edge would close a cycle.
    Cycle,
    /// `child`'s sub-assembly is more than `depth_cap` levels deep on its longest
    /// path (the child itself is level 1); nesting it under `parent` would exceed
    /// the maximum modelled BOM depth.
    DepthExceeded,
}

/// Decide whether the edge `parent → child` may be added to the local component
/// graph `edges` (adjacency: passport id → its direct local component ids).
///
/// Refuses with [`EdgeRejection::Cycle`] if `parent` is `child` or is reachable
/// from `child` at any depth, and otherwise with [`EdgeRejection::DepthExceeded`]
/// if the longest path down from `child` (the child itself is depth 1) is longer
/// than `depth_cap`. `Cycle` is decided first, so it is the answer whenever both
/// apply.
///
/// The answer depends on the graph and not on the order of its adjacency lists.
/// Depth is the longest path to the bottom of the sub-assembly, not the length of
/// whichever path a walk happens to take first to a shared component: a
/// sub-assembly reached both directly and through a deeper branch counts at the
/// deeper position.
///
/// One depth-first walk over `child`'s reachable subgraph decides both. It enters
/// each node once and reads each edge twice at most, so its cost is linear in the
/// size of that subgraph whatever `depth_cap` is. A cycle already in `edges` that does not reach
/// `parent` still terminates: the edge that closes it is not followed. Depth is
/// exact on an acyclic subgraph, which is what a graph built only from edges this
/// function accepted is. Through a pre-existing cycle it is the length of one
/// simple path, and can fall short of the longest.
pub fn check_edge(
    edges: &ComponentEdges,
    parent: PassportId,
    child: PassportId,
    depth_cap: usize,
) -> Result<(), EdgeRejection> {
    if parent == child {
        return Err(EdgeRejection::Cycle);
    }
    // A post-order walk. `depth` holds, for each finished node, the longest path
    // down from it with the node itself counted. `walking` holds the nodes on the
    // current path: an edge back to one of them closes a cycle already in `edges`,
    // and is not followed. A frame is a node and the index of its next child.
    let mut depth: HashMap<PassportId, usize> = HashMap::new();
    let mut walking: HashSet<PassportId> = HashSet::from([child]);
    let mut stack = vec![(child, 0_usize)];
    while let Some(frame) = stack.last_mut() {
        let node = frame.0;
        let children = edges.get(&node).map_or(&[][..], Vec::as_slice);
        if let Some(&next) = children.get(frame.1) {
            frame.1 += 1;
            if next == parent {
                return Err(EdgeRejection::Cycle);
            }
            if !depth.contains_key(&next) && walking.insert(next) {
                stack.push((next, 0));
            }
        } else {
            let below = children
                .iter()
                .filter_map(|c| depth.get(c))
                .max()
                .copied()
                .unwrap_or(0);
            depth.insert(node, below + 1);
            walking.remove(&node);
            stack.pop();
        }
    }
    if depth.get(&child).is_some_and(|&levels| levels > depth_cap) {
        return Err(EdgeRejection::DepthExceeded);
    }
    Ok(())
}
