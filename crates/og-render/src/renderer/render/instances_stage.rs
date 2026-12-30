//! The instances' stage: under GPU culling the culling's encode (its sorted
//! instances to its own buffer) and the camera's blended list moved past
//! them (the other passes' lists move in their upload steps, `ListsMoved`);
//! then the records a draw reads and the debris step, and the sorted
//! instances' scratch given back.

use super::*;

pub(super) struct UploadInstancesInputs<'a> {
    pub scene: &'a RenderScene,
    pub cam: &'a frame::CameraFrame,
    pub batches: &'a [Batch],
    pub ahead: &'a [Batch],
    pub transforms: Vec<instances::GpuTransform>,
    pub spheres: Vec<(Vec3, f32)>,
    pub submission: Vec<u32>,
    pub origins: &'a [u32],
    pub debris_instances: &'a FxHashMap<u32, (usize, Mat4)>,
    pub debris_saved_spheres: &'a [(u32, (Vec3, f32))],
    pub sorted: u32,
    pub vis: &'a FrameVisibility,
    pub gpu_cull: bool,
    pub max_passes: usize,
    pub auxiliary_instances: bool,
    pub previous_valid: bool,
    pub object_motion: bool,
    pub objects_moved: bool,
    pub sorted_still: bool,
    pub sorted_revisions: instances::InstanceRevisions,
    pub sorted_changed: Option<&'a [u32]>,
    pub prepass: bool,
    pub skinned_gpu: bool,
    pub skinned_batches: &'a [Batch],
    pub skinned_plain: usize,
    pub skinned_data: &'a [crate::skin::SkinnedInstanceGpu],
    pub skinned: &'a SkinnedFrame,
    pub blended_list: &'a mut DrawList,
    /// The sorted transforms' [`instances::Sorted::content`].
    pub content: u64,
}

pub(super) struct UploadInstancesOutputs {
    pub cull_commands: Vec<wgpu::CommandBuffer>,
    pub gpu_counts: Option<(Option<cull_gpu::GpuCounts>, u32)>,
    pub instance_upload_bytes: u64,
    pub debris_commands: Option<wgpu::CommandBuffer>,
}

impl Renderer {
    /// Encodes the GPU culling and uploads the frame's instance records.
    #[allow(clippy::too_many_lines)]
    pub(super) fn upload_instances(
        &mut self,
        UploadInstancesInputs {
            scene,
            cam,
            batches,
            ahead,
            transforms,
            mut spheres,
            submission,
            origins,
            debris_instances,
            debris_saved_spheres,
            sorted,
            vis,
            gpu_cull,
            max_passes,
            auxiliary_instances,
            previous_valid,
            object_motion,
            objects_moved,
            sorted_still,
            sorted_revisions,
            sorted_changed,
            prepass,
            skinned_gpu,
            skinned_batches,
            skinned_plain,
            skinned_data,
            skinned,
            blended_list,
            content,
        }: UploadInstancesInputs<'_>,
    ) -> UploadInstancesOutputs {
        // Upload instances, previous transforms, skinned data, strips and
        // sprites. With GPU culling the sorted instances go to its buffer and
        // this one holds only the transparent draws.
        let copy_counts = self.rw.visibility.culling_counts;
        let (cull_commands, gpu_counts) = if gpu_cull {
            #[cfg(feature = "frame-bench")]
            let start = og_lanes::bench::now();
            let (commands, counts) = self.encode_gpu_cull(GpuCullInputs {
                scene,
                batches,
                ahead,
                transforms: &transforms,
                origins,
                sorted,
                vis,
                max_passes,
                auxiliary_instances,
                previous_valid,
                object_motion,
                objects_moved,
                sorted_still,
                sorted_revisions,
                sorted_changed,
                prepass,
                skinned: skinned_gpu.then_some(cull_gpu::SkinnedCull {
                    batches: &skinned_batches[..skinned_plain],
                    records: skinned_data,
                    boxes: &skinned.boxes,
                }),
                cam,
                copy_counts,
                content,
            });
            #[cfg(feature = "frame-bench")]
            og_lanes::bench::span("encode_gpu_cull", start, og_lanes::bench::now());
            // The cull record's opaque and skinned verdicts are the camera
            // pass's words, read back after the frame (cull_record.rs).
            // Crowd counters alone produce no per-instance words to wait for.
            if (sorted != 0 || (skinned_gpu && !skinned.origins.is_empty()))
                && let Some(f) = self
                    .rw
                    .visibility
                    .records
                    .as_mut()
                    .and_then(|r| r.frame.as_mut())
            {
                let slot = f
                    .gpu
                    .get_or_insert_with(|| crate::visibility::cull_record::GpuSlots {
                        sorted: Vec::new(),
                        base: sorted,
                        skinned: Vec::new(),
                    });
                slot.sorted.clear();
                slot.sorted.extend_from_slice(&origins[..sorted as usize]);
                slot.base = sorted;
                slot.skinned.clear();
                if skinned_gpu {
                    slot.skinned.extend_from_slice(&skinned.origins);
                }
            }
            // The CPU-culled lists sit after the sorted instances, in this buffer.
            ListsMoved { gpu_cull, sorted }.apply(std::iter::once(blended_list));
            (commands, Some(counts))
        } else {
            if let Some(m) = self.rw.visibility.meshlet.as_mut() {
                m.frame.clear();
            }
            (Vec::new(), None)
        };
        // The records a draw reads and the debris step (instance_uploads.rs).
        self.rw.instances.last_changed_scratch.clear();
        self.rw.instances.last_changed_valid = sorted_changed.is_some();
        if let Some(c) = sorted_changed {
            self.rw.instances.last_changed_scratch.extend_from_slice(c);
        }
        #[cfg(feature = "frame-bench")]
        let start = og_lanes::bench::now();
        let (instance_upload_bytes, debris_commands) =
            self.upload_instance_records(InstanceUploadInputs {
                scene,
                batches,
                transforms: &transforms,
                origins,
                debris_instances,
                sorted,
                gpu_cull,
                auxiliary_instances,
                previous_valid,
            });
        #[cfg(feature = "frame-bench")]
        og_lanes::bench::span("upload_records", start, og_lanes::bench::now());
        for &(s, old) in debris_saved_spheres {
            spheres[s as usize] = old;
        }
        self.rw
            .instances
            .sorted
            .restore(transforms, spheres, submission);
        UploadInstancesOutputs {
            cull_commands,
            gpu_counts,
            instance_upload_bytes,
            debris_commands,
        }
    }
}
