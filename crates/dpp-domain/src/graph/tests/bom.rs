//! Bill-of-materials graph construction and traversal.
// LAYOUT-DEVIATION(rule 11): the model oracle lives separately from the named BOM examples.

use super::super::bom::*;
use crate::passport::PassportId;

fn id() -> PassportId {
    PassportId::new()
}

#[test]
fn independent_child_is_accepted() {
    let edges = ComponentEdges::new();
    let (parent, child) = (id(), id());
    assert_eq!(check_edge(&edges, parent, child, DEFAULT_DEPTH_CAP), Ok(()));
}

#[test]
fn self_edge_is_a_cycle() {
    let edges = ComponentEdges::new();
    let p = id();
    assert_eq!(
        check_edge(&edges, p, p, DEFAULT_DEPTH_CAP),
        Err(EdgeRejection::Cycle)
    );
}

#[test]
fn direct_back_edge_is_a_cycle() {
    // child already lists parent as one of its components.
    let (parent, child) = (id(), id());
    let mut edges = ComponentEdges::new();
    edges.insert(child, vec![parent]);
    assert_eq!(
        check_edge(&edges, parent, child, DEFAULT_DEPTH_CAP),
        Err(EdgeRejection::Cycle)
    );
}

#[test]
fn transitive_back_edge_is_a_cycle() {
    // child → mid → parent : adding parent → child closes the loop.
    let (parent, child, mid) = (id(), id(), id());
    let mut edges = ComponentEdges::new();
    edges.insert(child, vec![mid]);
    edges.insert(mid, vec![parent]);
    assert_eq!(
        check_edge(&edges, parent, child, DEFAULT_DEPTH_CAP),
        Err(EdgeRejection::Cycle)
    );
}

#[test]
fn shared_subcomponent_diamond_is_not_a_cycle() {
    // child → {a, b}, and both a and b → leaf. A diamond, not a cycle.
    let (parent, child, a, b, leaf) = (id(), id(), id(), id(), id());
    let mut edges = ComponentEdges::new();
    edges.insert(child, vec![a, b]);
    edges.insert(a, vec![leaf]);
    edges.insert(b, vec![leaf]);
    assert_eq!(check_edge(&edges, parent, child, DEFAULT_DEPTH_CAP), Ok(()));
}

#[test]
fn subtree_deeper_than_cap_is_refused() {
    // A straight chain child → n1 → n2 … deeper than the cap.
    let parent = id();
    let chain: Vec<PassportId> = (0..8).map(|_| id()).collect();
    let mut edges = ComponentEdges::new();
    for pair in chain.windows(2) {
        edges.insert(pair[0], vec![pair[1]]);
    }
    assert_eq!(
        check_edge(&edges, parent, chain[0], 3),
        Err(EdgeRejection::DepthExceeded)
    );
    // A cap that comfortably covers the chain accepts it.
    assert_eq!(check_edge(&edges, parent, chain[0], 32), Ok(()));
}

#[test]
fn pre_existing_cycle_in_edges_still_terminates() {
    // The adjacency itself already contains a loop (x → y → x). The check
    // must terminate via the visited set rather than spin forever; since the
    // unrelated `parent` is not reachable from the loop, it is safe to add.
    let (parent, x, y) = (id(), id(), id());
    let mut edges = ComponentEdges::new();
    edges.insert(x, vec![y]);
    edges.insert(y, vec![x]);
    assert_eq!(check_edge(&edges, parent, x, 32), Ok(()));
}

/// A sub-assembly six levels deep on its longest path, whose deepest component is
/// also reached by a shorter one: `child` holds `x` directly and through
/// `y → z`, and `x` holds `l1 → l2`. The longest path is child, y, z, x, l1, l2.
/// `direct_first` lists `x` before `y` under `child`.
fn diamond_with_unequal_paths(direct_first: bool) -> (ComponentEdges, PassportId) {
    let (child, x, y, z, l1, l2) = (id(), id(), id(), id(), id(), id());
    let mut edges = ComponentEdges::new();
    edges.insert(child, if direct_first { vec![x, y] } else { vec![y, x] });
    edges.insert(y, vec![z]);
    edges.insert(z, vec![x]);
    edges.insert(x, vec![l1]);
    edges.insert(l1, vec![l2]);
    (edges, child)
}

#[test]
fn depth_is_the_longest_path_whatever_the_order() {
    // A walk that marks `x` visited when it first meets it by the short path never
    // measures the long one: such a walk accepts this sub-assembly when it takes `x`
    // first and refuses it when it takes `y` first.
    for direct_first in [true, false] {
        let (edges, child) = diamond_with_unequal_paths(direct_first);
        assert_eq!(
            check_edge(&edges, id(), child, 5),
            Err(EdgeRejection::DepthExceeded),
            "six levels exceed a cap of five, direct_first = {direct_first}"
        );
        assert_eq!(
            check_edge(&edges, id(), child, 6),
            Ok(()),
            "six levels fit a cap of six, direct_first = {direct_first}"
        );
    }
}

#[test]
fn a_reachable_parent_is_a_cycle_beside_a_chain_deeper_than_the_cap() {
    // `child` holds `parent` directly and, beside it, a chain deeper than the cap.
    // Both reasons apply, and the cycle is the one reported, in either order.
    let (parent, child) = (id(), id());
    let chain: Vec<PassportId> = (0..6).map(|_| id()).collect();
    for parent_first in [true, false] {
        let mut edges = ComponentEdges::new();
        edges.insert(
            child,
            if parent_first {
                vec![parent, chain[0]]
            } else {
                vec![chain[0], parent]
            },
        );
        for pair in chain.windows(2) {
            edges.insert(pair[0], vec![pair[1]]);
        }
        assert_eq!(
            check_edge(&edges, parent, child, 3),
            Err(EdgeRejection::Cycle),
            "parent_first = {parent_first}"
        );
    }
}

#[test]
fn a_parent_deeper_than_the_cap_is_still_a_cycle() {
    // child → n1 → … → n7 → parent, with a cap of 3: `parent` is reachable, so the
    // edge would close a cycle, however far past the cap it sits.
    let (parent, child) = (id(), id());
    let mut path = vec![child];
    path.extend((0..7).map(|_| id()));
    path.push(parent);
    let mut edges = ComponentEdges::new();
    for pair in path.windows(2) {
        edges.insert(pair[0], vec![pair[1]]);
    }
    assert_eq!(
        check_edge(&edges, parent, child, 3),
        Err(EdgeRejection::Cycle)
    );
}
