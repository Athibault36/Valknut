//! Valknut OS bootstrap binary.
//!
//! Boots a small in-memory cluster and prints its state. This is a starting
//! point that exercises the core library end to end.

use valknut::{Cluster, Node, NodeRole};

fn main() {
    println!(
        "Valknut OS v{} — booting node registry",
        env!("CARGO_PKG_VERSION")
    );

    let mut cluster = Cluster::new();
    cluster.register(Node::new("control-0", NodeRole::Control, 0));
    cluster.register(Node::new("worker-a", NodeRole::Worker, 8));
    cluster.register(Node::new("worker-b", NodeRole::Worker, 16));
    cluster.register(Node::new("worker-c", NodeRole::Worker, 4));

    println!("Registered {} nodes:", cluster.len());
    for node in cluster.nodes() {
        println!(
            "  - {:<10} role={:<7} capacity={}",
            node.id,
            node.role.label(),
            node.capacity
        );
    }

    println!("Total worker capacity: {} units", cluster.worker_capacity());

    match cluster.schedule() {
        Some(node) => println!(
            "Scheduler would place next workload on '{}' ({} units free)",
            node.id, node.capacity
        ),
        None => println!("No worker nodes available to schedule onto"),
    }
}
