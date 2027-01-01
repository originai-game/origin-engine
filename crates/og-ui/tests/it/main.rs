#[global_allocator]
static HEAP: og_core::alloc::Counting<std::alloc::System> =
    og_core::alloc::Counting(std::alloc::System);

#[path = "../support/mod.rs"]
mod support;

#[path = "../checkpoint.rs"]
mod checkpoint;
#[path = "../contracts.rs"]
mod contracts;
#[path = "../density.rs"]
mod density;
#[path = "../feedback.rs"]
mod feedback;
#[path = "../frame_allocations.rs"]
mod frame_allocations;
#[path = "../paint_tables.rs"]
mod paint_tables;
#[path = "../placed.rs"]
mod placed;
#[path = "../shrink.rs"]
mod shrink;
#[path = "../ui_invariants.rs"]
mod ui_invariants;
