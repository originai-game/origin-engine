use super::super::{Generator, Input, Mode, gait::tests::database};
use super::*;
use std::sync::Arc;

pub(super) fn captures(key: &str) -> Result<Array, String> {
    let (dtype, shape, numbers) = match key {
        "jump_entry" => ("<i4", vec![2], vec![0., 30.]),
        "jump_takeoff" => ("<i4", vec![2], vec![3., 33.]),
        "jump_land" => ("<i4", vec![2], vec![13., 43.]),
        "jump_release" => ("<i4", vec![2], vec![16., 46.]),
        "jump_ends" => ("<i4", vec![60], [vec![30.; 30], vec![60.; 30]].concat()),
        "jump_height" => ("<f4", vec![2], vec![0.34, 0.16]),
        "jump_distance" => ("<f4", vec![2], vec![0., 1.9]),
        "jump_entry_speed" => ("<f4", vec![2], vec![0., 0.1]),
        "jump_takeoff_speed" => ("<f4", vec![2], vec![0., 3.]),
        "jump_stand_com_z" => ("<f4", vec![], vec![1.]),
        "jump_root_z" => (
            "<f4",
            vec![60],
            (0..60)
                .map(|i| {
                    if (13..16).contains(&(i % 30)) {
                        0.7
                    } else {
                        1.
                    }
                })
                .collect(),
        ),
        "jump_root_local" => ("<f4", vec![60, 4], [1., 0., 0., 0.].repeat(60)),
        "jump_joints" => ("<f4", vec![60, 1], vec![0.; 60]),
        "jump_step_xy" => ("<f4", vec![60, 2], vec![0.; 120]),
        "jump_step_yaw" => ("<f4", vec![60], vec![0.; 60]),
        "jump_features" => ("<f4", vec![60, 12], vec![0.; 720]),
        _ => return Err(key.into()),
    };
    Ok(Array {
        dtype: dtype.into(),
        shape,
        numbers,
        strings: vec![],
    })
}

#[test]
fn invalid_target_rows_identify_the_field_and_zero_based_row() {
    for (key, i, value, row) in [
        ("jump_land", 1, 60., 1),
        ("jump_release", 1, 44., 1),
        ("jump_features", 25, f64::NAN, 2),
        ("jump_ends", 8, 19., 8),
    ] {
        let error = database()
            .read_jumps(|k| {
                let mut a = captures(k)?;
                if k == key {
                    a.numbers[i] = value;
                }
                Ok(a)
            })
            .unwrap_err();
        assert!(error.contains(&format!("{key} row {row}:")), "{error}");
    }
}

#[test]
fn ordinary_jump_keeps_every_frame_and_pose_with_target_table() {
    let make = |extra| {
        let mut db = database();
        db.modes = [0, 192, 192, 256, 256];
        db.ends[..192].fill(192);
        db.until[192..].fill(238);
        if extra {
            db.read_jumps(captures).unwrap();
        }
        Generator::new(Arc::new(db))
    };
    let (mut old, mut new) = (make(false), make(true));
    let mut starts = 0;
    for t in 0..1800 {
        let cmd = Input {
            jump: t % 90 == 5,
            ..Default::default()
        };
        let before = old.mode();
        old.step(cmd);
        new.step(cmd);
        starts += usize::from(before == Mode::Stand && old.mode() == Mode::Jump);
        assert_eq!(
            (old.frame(), old.mode()),
            (new.frame(), new.mode()),
            "tick {t}"
        );
        assert_eq!(
            old.pose().iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
            new.pose().iter().map(|x| x.to_bits()).collect::<Vec<_>>()
        );
    }
    assert_eq!(starts, 20);
}
