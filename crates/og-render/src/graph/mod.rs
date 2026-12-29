//! Strongly-typed Texture + Buffer + Compute + Raster RenderGraph v2.
//!
//! Replaces the stringly-typed `frame/graph.rs`, `post/plan/names.rs`, and
//! manual `binds_nothing` table with zero-allocation `Copy` handles
//! ([`GraphTarget`], [`GraphBuffer`]), automatic `touches_transients`
//! derivation, O(N) dependency resolution over both textures and buffers,
//! [`TransientLayoutKey`] caching, and automatic `wgpu-flash` barrier
//! synthesis ([`barrier`]).

pub mod barrier;
pub mod compile;
pub mod node;
pub mod resources;

pub use crate::post::plan::pass::FramePass;
pub use barrier::{BarrierGuard, BarrierOp, PassBarriers};
pub use compile::{GraphPlan, PassBuilder, RenderGraph};
pub use node::{PreGraphPredicates, PreGraphRuntimeFlags};
pub use resources::{
    BufferAccess, GraphBuffer, GraphError, GraphTarget, PassKey, PassKind, TargetDesc,
    TransientLayoutKey,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Background, RenderScene};

    fn desc(usage: wgpu::TextureUsages) -> TargetDesc {
        TargetDesc {
            width: 64,
            height: 64,
            layers: 1,
            format: wgpu::TextureFormat::Rgba16Float,
            samples: 1,
            usage,
        }
    }

    #[test]
    fn aliases_compatible_targets_by_merging_usage_bits() {
        let mut g = RenderGraph::new();
        let a = GraphTarget::Custom(0);
        let b = GraphTarget::Custom(1);
        let out = GraphTarget::Output;
        g.transient(
            a,
            desc(wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING),
        );
        g.transient(
            b,
            desc(
                wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
            ),
        );
        g.import(out);
        g.pass(PassKey::Custom(0), PassKind::Raster, &[], &[a]);
        g.pass(PassKey::Custom(1), PassKind::Raster, &[a], &[out]);
        g.pass(PassKey::Custom(2), PassKind::Raster, &[out], &[b]);
        g.pass(PassKey::Custom(3), PassKind::Raster, &[b], &[out]);
        let plan = g.compile().unwrap();
        assert_eq!(plan.physical().len(), 1);
        assert_eq!(plan.slot(a), plan.slot(b));
        assert!(
            plan.physical()[0]
                .usage
                .contains(wgpu::TextureUsages::COPY_SRC)
        );
    }

    #[test]
    fn culls_passes_that_reach_no_root() {
        let mut g = RenderGraph::new();
        let tex =
            desc(wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
        let culled = GraphTarget::Custom(0);
        let dead_tex = GraphTarget::Custom(1);
        g.transient(culled, tex);
        g.transient(dead_tex, tex);
        g.import(GraphTarget::Output);
        g.pass(
            PassKey::Custom(0),
            PassKind::Raster,
            &[culled],
            &[GraphTarget::Output],
        );
        g.pass(PassKey::Custom(1), PassKind::Raster, &[], &[culled]);
        g.pass(PassKey::Custom(2), PassKind::Raster, &[], &[dead_tex]);
        let plan = g.compile_culled(&[GraphTarget::Output]).unwrap();
        assert_eq!(
            plan.ordered_keys(),
            vec![PassKey::Custom(1), PassKey::Custom(0)]
        );
        assert_eq!(plan.physical().len(), 1);
        assert_eq!(plan.slot(dead_tex), None);
    }

    #[test]
    fn pure_2d_scene_queues_zero_pre_graph_compute_passes() {
        let mut scene = RenderScene::new();
        scene.lighting.environment.background = Background::Color(glam::Vec3::ZERO);
        let preds = PreGraphPredicates::from_scene(&scene);
        assert_eq!(
            preds.active_count(),
            0,
            "pure 2D scene must queue 0 pre-graph 3D compute passes, got {:?}",
            preds.active_passes()
        );
    }

    #[test]
    fn buffer_dependencies_order_compute_before_raster_and_synthesize_barriers() {
        let mut g = RenderGraph::new();
        let hdr = GraphTarget::Hdr;
        g.transient(
            hdr,
            desc(wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING),
        );
        g.import(GraphTarget::Output);
        g.import_buffer(GraphBuffer::ParticleState);
        g.import_buffer(GraphBuffer::OitArena);

        // Declare Raster consumer BEFORE Compute producer to prove buffer RAW DAG reorders them,
        // and verify automatic BarrierOp::RasterStorageBuffer synthesis for OitArena.
        g.add_pass(PassKey::Frame(FramePass::Main), PassKind::Raster)
            .write(hdr)
            .read_buf(GraphBuffer::ParticleState, BufferAccess::StorageRead)
            .write_buf(GraphBuffer::OitArena, BufferAccess::StorageReadWrite);
        g.add_pass(PassKey::Frame(FramePass::Particles), PassKind::Compute)
            .write_buf(GraphBuffer::ParticleState, BufferAccess::StorageWrite);
        g.pass(
            PassKey::Frame(FramePass::Tonemap),
            PassKind::Raster,
            &[hdr],
            &[GraphTarget::Output],
        );

        let plan = g.compile_culled(&[GraphTarget::Output]).unwrap();
        assert_eq!(
            plan.ordered_keys(),
            vec![
                PassKey::Frame(FramePass::Particles),
                PassKey::Frame(FramePass::Main),
                PassKey::Frame(FramePass::Tonemap),
            ]
        );
        let main_barriers = plan.barriers_for(PassKey::Frame(FramePass::Main)).unwrap();
        assert!(main_barriers.ops.contains(&BarrierOp::RasterStorageBuffer {
            buffer: GraphBuffer::OitArena,
            state: wgpu::BufferUses::STORAGE_READ_WRITE,
        }));
    }

    #[test]
    fn transient_layout_key_ignores_dynamic_non_transient_passes() {
        let build = |local_faces: u32, with_cover: bool| {
            let mut g = RenderGraph::new();
            let tex =
                desc(wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
            g.import(GraphTarget::Cascades);
            g.import(GraphTarget::LocalShadows);
            g.import(GraphTarget::Output);
            g.import_buffer(GraphBuffer::CoverField);
            g.transient(GraphTarget::Hdr, tex);

            let mut passes = Vec::new();
            if with_cover {
                passes.push(FramePass::CoverField);
                g.add_pass(PassKey::Frame(FramePass::CoverField), PassKind::Compute)
                    .write_buf(GraphBuffer::CoverField, BufferAccess::StorageWrite)
                    .side_effect();
            }
            for i in 0..local_faces {
                let p = FramePass::LocalFace(i);
                passes.push(p);
                g.pass(
                    PassKey::Frame(p),
                    PassKind::Raster,
                    &[],
                    &[GraphTarget::LocalShadows],
                );
            }
            passes.push(FramePass::Main);
            g.pass(
                PassKey::Frame(FramePass::Main),
                PassKind::Raster,
                &[GraphTarget::LocalShadows],
                &[GraphTarget::Hdr],
            );
            passes.push(FramePass::Tonemap);
            g.pass(
                PassKey::Frame(FramePass::Tonemap),
                PassKind::Raster,
                &[GraphTarget::Hdr],
                &[GraphTarget::Output],
            );
            let plan = g
                .compile_culled(&[GraphTarget::Output, GraphTarget::LocalShadows])
                .unwrap();
            TransientLayoutKey::from_plan(&passes, &plan, None, 0, [0; 2])
        };

        let key_a = build(1, false);
        let key_b = build(4, true);
        assert_eq!(
            key_a, key_b,
            "adding dynamic LocalFace passes or CoverField must not invalidate TransientLayoutKey"
        );
        assert_eq!(
            key_a.transient_passes,
            vec![FramePass::Main, FramePass::Tonemap]
        );
    }

    #[test]
    fn culls_unread_compute_pass_unless_side_effect_or_buffer_root() {
        let mut g = RenderGraph::new();
        let tex =
            desc(wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
        let hdr = GraphTarget::Hdr;
        let dead_tex = GraphTarget::Custom(0);
        g.transient(hdr, tex);
        g.transient(dead_tex, tex);
        g.import(GraphTarget::Output);
        g.import_buffer(GraphBuffer::CoverField);
        g.import_buffer(GraphBuffer::WindField);
        g.import_buffer(GraphBuffer::ExposureHistogram);

        // Unread compute pass without side_effect -> culled.
        g.add_pass(PassKey::Custom(1), PassKind::Compute)
            .write_buf(GraphBuffer::CoverField, BufferAccess::StorageWrite);
        // Side-effect compute pass -> kept.
        g.add_pass(PassKey::Custom(2), PassKind::Compute)
            .write_buf(GraphBuffer::WindField, BufferAccess::StorageReadWrite)
            .side_effect();
        // Mixed dead-texture + root-buffer pass -> kept via buf_roots.
        g.add_pass(PassKey::Custom(3), PassKind::Compute)
            .write(dead_tex)
            .write_buf(
                GraphBuffer::ExposureHistogram,
                BufferAccess::StorageReadWrite,
            );
        // Out-of-order consumer before producer, plus duplicate write/read on hdr.
        g.add_pass(PassKey::Custom(4), PassKind::Raster)
            .read(hdr)
            .read(hdr)
            .write(GraphTarget::Output);
        g.add_pass(PassKey::Custom(5), PassKind::Raster)
            .write(hdr)
            .write(hdr);

        let plan = g
            .compile_culled_with_buffers(&[GraphTarget::Output], &[GraphBuffer::ExposureHistogram])
            .unwrap();
        let keys = plan.ordered_keys();
        assert!(!keys.contains(&PassKey::Custom(1)));
        assert!(keys.contains(&PassKey::Custom(2)));
        assert!(keys.contains(&PassKey::Custom(3)));
        let pos5 = keys.iter().position(|&k| k == PassKey::Custom(5)).unwrap();
        let pos4 = keys.iter().position(|&k| k == PassKey::Custom(4)).unwrap();
        assert!(pos5 < pos4);
    }
}
