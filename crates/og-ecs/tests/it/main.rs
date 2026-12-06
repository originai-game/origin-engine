#[global_allocator]
static HEAP: og_core::alloc::Counting<std::alloc::System> =
    og_core::alloc::Counting(std::alloc::System);

#[path = "../bouncing_boxes.rs"]
mod bouncing_boxes;
#[path = "../snapshot.rs"]
mod snapshot;
#[path = "../v2_core.rs"]
mod v2_core;
