//! Valknut OS core library.
//!
//! This crate provides the foundational building blocks for Valknut, an
//! AI-native distributed operating system. The initial surface is intentionally
//! small: it models a cluster of compute nodes that can be registered,
//! discovered, and scheduled onto. It gives the project something runnable and
//! testable while the larger system is designed.

use std::collections::BTreeMap;

/// The role a node plays within a Valknut cluster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeRole {
    /// Coordinates scheduling and cluster membership.
    Control,
    /// Executes workloads assigned by the control plane.
    Worker,
}

impl NodeRole {
    /// Human-readable label for the role.
    pub fn label(self) -> &'static str {
        match self {
            NodeRole::Control => "control",
            NodeRole::Worker => "worker",
        }
    }
}

/// A single compute node participating in the cluster.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub id: String,
    pub role: NodeRole,
    /// Available scheduling capacity, in abstract compute units.
    pub capacity: u32,
}

impl Node {
    /// Create a new node with the given identifier, role, and capacity.
    pub fn new(id: impl Into<String>, role: NodeRole, capacity: u32) -> Self {
        Node {
            id: id.into(),
            role,
            capacity,
        }
    }
}

/// An in-memory registry of the nodes that form a Valknut cluster.
#[derive(Debug, Default)]
pub struct Cluster {
    nodes: BTreeMap<String, Node>,
}

impl Cluster {
    /// Create an empty cluster.
    pub fn new() -> Self {
        Cluster {
            nodes: BTreeMap::new(),
        }
    }

    /// Register a node. Returns `true` if it was newly added, `false` if an
    /// existing node with the same id was replaced.
    pub fn register(&mut self, node: Node) -> bool {
        self.nodes.insert(node.id.clone(), node).is_none()
    }

    /// Total number of registered nodes.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the cluster has no nodes.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Nodes in deterministic (id-sorted) order.
    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.nodes.values()
    }

    /// Sum of the capacity across all worker nodes.
    pub fn worker_capacity(&self) -> u32 {
        self.nodes
            .values()
            .filter(|n| n.role == NodeRole::Worker)
            .map(|n| n.capacity)
            .sum()
    }

    /// Pick the worker with the most available capacity, if any.
    pub fn schedule(&self) -> Option<&Node> {
        self.nodes
            .values()
            .filter(|n| n.role == NodeRole::Worker)
            .max_by_key(|n| n.capacity)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_labels_are_stable() {
        assert_eq!(NodeRole::Control.label(), "control");
        assert_eq!(NodeRole::Worker.label(), "worker");
    }

    #[test]
    fn register_reports_new_versus_replaced() {
        let mut cluster = Cluster::new();
        assert!(cluster.register(Node::new("n1", NodeRole::Worker, 4)));
        assert!(!cluster.register(Node::new("n1", NodeRole::Worker, 8)));
        assert_eq!(cluster.len(), 1);
    }

    #[test]
    fn worker_capacity_ignores_control_nodes() {
        let mut cluster = Cluster::new();
        cluster.register(Node::new("ctrl", NodeRole::Control, 100));
        cluster.register(Node::new("w1", NodeRole::Worker, 4));
        cluster.register(Node::new("w2", NodeRole::Worker, 6));
        assert_eq!(cluster.worker_capacity(), 10);
    }

    #[test]
    fn schedule_picks_highest_capacity_worker() {
        let mut cluster = Cluster::new();
        cluster.register(Node::new("ctrl", NodeRole::Control, 100));
        cluster.register(Node::new("w1", NodeRole::Worker, 4));
        cluster.register(Node::new("w2", NodeRole::Worker, 12));
        cluster.register(Node::new("w3", NodeRole::Worker, 8));
        assert_eq!(cluster.schedule().map(|n| n.id.as_str()), Some("w2"));
    }

    #[test]
    fn empty_cluster_schedules_nothing() {
        let cluster = Cluster::new();
        assert!(cluster.is_empty());
        assert!(cluster.schedule().is_none());
    }
}
