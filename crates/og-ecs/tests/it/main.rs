#[global_allocator]
static HEAP: og_core::alloc::Counting<std::alloc::System> =
    og_core::alloc::Counting(std::alloc::System);

#[path = "../bouncing_boxes.rs"]
mod bouncing_boxes;
#[path = "../core_contracts.rs"]
mod core_contracts;
#[path = "../snapshot.rs"]
mod snapshot;
