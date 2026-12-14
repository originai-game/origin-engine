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
    let mut plan = VertexBakes::default();
    let n = frame.played.len();
    for c in &mut frame.crowds {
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
            for (id, row) in frame.clips[base..base + n].iter_mut().enumerate() {
                let frames = row.info[2] as usize;
                if frames == 0 || stride == 0 {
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
        frames: vec![
            Mat4::IDENTITY,
            Mat4::IDENTITY,
            Mat4::from_translation(Vec3::X * 4.),
            Mat4::from_translation(Vec3::Y * 8.),
        ],
    });
    let crowd = Crowd {
        parts: vec![CrowdPart {
            levels: vec![mesh],
            material,
            level_materials: vec![],
        }],
        members: vec![CrowdMember::new(Mat4::IDENTITY, 0, 0.25); 32],
        ..Default::default()
    };
    let mut frame = CrowdFrame::default();
    super::build(
        &mut frame,
        &[crowd.clone(), crowd],
        &scene.objects.baked_clips,
        &|_| {
            Some(super::MeshInfo {
                skinned: true,
                index_count: 3,
                joints: &[],
            })
        },
        1,
        &|_| false,
        true,
        1.,
    )
    .unwrap();
    let data = plan(&scene, &mut frame, 12, |_| true).positions(&scene);
    assert_eq!(data.len(), 6);
    assert_eq!(frame.clips[0].vat[0], 12);
    assert_eq!(frame.clips[1].vat[0], 12);
    let at = |i: usize| Vec3::from_slice(&data[i]).lerp(Vec3::from_slice(&data[3 + i]), 0.25);
    assert_eq!(at(0), Vec3::new(1.25, 1.5, 0.));
    assert_eq!(at(1), Vec3::Y);
    assert_eq!(at(2), Vec3::X + Vec3::Z);
}
