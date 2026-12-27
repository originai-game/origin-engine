//! Position-only vertex animation textures for shadow and velocity reads.
//! A frame is shared across members and views. Linear skinning commutes
//! with frame interpolation; lit normals still use the exact cofactor of
//! the interpolated skin, not a blend of endpoint normals.

use super::CrowdFrame;
use crate::RenderScene;
use crate::skin::VertexBakes;

pub(crate) fn plan(
    scene: &RenderScene,
    frame: &mut CrowdFrame,
    first: usize,
    eligible: impl Fn(usize) -> bool,
) -> VertexBakes {
    // What the last plan placed stays where it is: who plays what turns from
    // frame to frame, and a plan that followed would skin the frames again.
    let mut plan = std::mem::take(&mut frame.vat).kept(scene);
    let ends: Vec<usize> = (frame.crowds.iter().skip(1))
        .map(|c| c.info[3] as usize)
        .chain([frame.clips.len()])
        .collect();
    for (c, end) in frame.crowds.iter_mut().zip(ends) {
        // One indirect instance record serves every part of a level.
        // Only a single part can name its own position stream. A hook
        // also needs the original local position and previous normal.
        if c.info[0] != 1 || c.members[1] < 32 {
            continue;
        }
        let base = c.info[3] as usize;
        for level in 0..c.lod[1] as usize {
            let draw = &frame.draws[c.members[3] as usize + level];
            if !eligible(draw.material) {
                continue;
            }
            let mesh = draw.mesh;
            let skin = scene.skins()[mesh].as_ref().unwrap();
            let stride = skin.weights.len();
            let ids = frame.clip_ids[base..end].iter().map(|&id| id as usize);
            for (id, row) in ids.zip(&mut frame.clips[base..end]) {
                let frames = row.info[2] as usize;
                // A clip used only as a previous or outgoing pose goes
                // through joint skinning, never through the VAT fetch.
                if row.info[3] == 0 || stride == 0 {
                    continue;
                }
                let Some(offset) = plan.reserve(scene, mesh, id, stride.saturating_mul(frames))
                else {
                    continue;
                };
                row.vat[level] = (first + offset) as u32;
                c.vertices[level] = stride as u32;
            }
        }
    }
    frame.vat = plan.clone();
    plan
}

#[test]
fn shared_frames_keep_fractional_phase_and_unweighted_vertices() {
    use crate::{BakedClip, Crowd, CrowdMember, CrowdPart, MeshData, SkinData, Vertex};
    use glam::{Mat4, Vec3};
    let mut scene = RenderScene::new();
    let mesh = scene.add_skinned_mesh(
        MeshData {
            vertices: [Vec3::X, Vec3::Y, Vec3::Z]
                .map(|p| Vertex {
                    position: p.to_array(),
                    ..Default::default()
                })
                .to_vec(),
            indices: vec![0, 1, 2],
        },
        SkinData {
            joints: vec![[0, 1, 0, 0]; 3],
            weights: vec![[1., 3., 0., 0.], [0.; 4], [1., 0., 0., 0.]],
        },
    );
    let material = scene.add_material(Default::default());
    scene.objects.baked_clips.push(BakedClip {
        joints: 2,
        frames: [
            Mat4::IDENTITY,
            Mat4::IDENTITY,
            Mat4::from_translation(Vec3::X * 4.),
            Mat4::from_translation(Vec3::Y * 8.),
        ]
        .into(),
        of: None,
    });
    scene.objects.baked_clips.push(BakedClip {
        joints: 3,
        frames: [Mat4::IDENTITY; 9].into(),
        of: None,
    });
    let mut crowd = Crowd {
        parts: vec![CrowdPart {
            levels: vec![mesh],
            material,
            level_materials: vec![],
        }],
        members: vec![CrowdMember::new(Mat4::IDENTITY, 0, 0.25); 32],
        ..Default::default()
    };
    crowd.members[0].pose.previous_clip = 1;
    crowd.members[0].pose.previous_frame = 1.75;
    let pending = scene.add_mesh(scene.mesh(mesh).unwrap().clone());
    let mut loading = crowd.clone();
    loading.parts.push(CrowdPart {
        levels: vec![pending],
        material,
        level_materials: vec![],
    });
    let mut frame = CrowdFrame::default();
    super::build(
        &mut frame,
        &[loading, crowd.clone(), crowd],
        &scene.objects.baked_clips,
        &|m| {
            Some(super::MeshInfo {
                revision: 0,
                deferred: m == pending.index(),
                skinned: m != pending.index(),
                index_count: 3,
                joints: &[],
            })
        },
        1,
        &|_| false,
        true,
        1.,
        (&Default::default(), 1080.),
    )
    .unwrap();
    assert_eq!(frame.draws.len(), 2);
    assert_eq!(frame.draws[0].crowd, 1);
    assert_eq!(frame.members.len(), 64);
    frame.place_clips(&|id| [0, 4][id as usize]);
    let cut = super::record(&frame.members[0], &frame.clips, 0, 1);
    assert_eq!(cut.morph1, [1., 7., 0.75, -3.]);
    let data = plan(&scene, &mut frame, 39, |_| true).positions(&scene);
    assert_eq!(data.len(), 6);
    assert_eq!(frame.clips[0].vat[0], 39);
    assert_eq!(frame.clips[1].vat[0], 0);
    assert_eq!(frame.clips[2].vat[0], 39);
    let at = |i: usize| Vec3::from_slice(&data[i]).lerp(Vec3::from_slice(&data[3 + i]), 0.25);
    assert_eq!(at(0), Vec3::new(1.25, 1.5, 0.));
    assert_eq!(at(1), Vec3::Y);
    assert_eq!(at(2), Vec3::X + Vec3::Z);
}
