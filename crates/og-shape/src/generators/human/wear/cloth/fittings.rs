//! Cut fittings on the folded top. Keeping the same surface coordinates on
//! both sides of a cut lets the cloth and the fittings share bend samples.
use super::{Body, Collar, DVec3, Piece, Sheet, Top, heaviest, mix, sew, smooth, vertex_normals};
use std::collections::BTreeMap;

impl Piece {
    pub(super) fn fit(&mut self, b: &Body<'_>, top: &Top, at: &[DVec3]) {
        let cloth_end = self.vertices.len();
        let normals = vertex_normals(at, b.faces.as_flattened());
        let arm = |i: usize| b.arms[0][i] + b.arms[1][i];
        let mut cut = |name: &'static str,
                       bones: Option<[u16; 2]>,
                       gap: f64,
                       field: &dyn Fn(DVec3, f64) -> f64,
                       band: &dyn Fn(DVec3, f64) -> f64| {
            let outside: Vec<_> = at
                .iter()
                .zip(&normals)
                .map(|(&p, &n)| p + gap * n)
                .collect();
            let faces: Vec<_> = b
                .faces
                .iter()
                .copied()
                .filter(|t| {
                    t.iter().any(|&i| {
                        let i = i as usize;
                        field(outside[i], arm(i)) > -0.03
                    })
                })
                .collect();
            let mut sheet = Sheet::finer(&outside, &faces);
            let values = |s: &Sheet, f: &dyn Fn(DVec3, f64) -> f64| {
                s.at.iter()
                    .zip(&s.rows)
                    .map(|(&p, row)| f(p, row.iter().map(|&(i, w)| w * arm(i as usize)).sum()))
                    .collect()
            };
            sheet.split(&mut values(&sheet, field));
            let mut bands = values(&sheet, band);
            let mut trim = sheet.split(&mut bands);
            let edges: Vec<_> = bands.into_iter().map(|d| [d, 1.0, 1.0]).collect();
            let start = self.vertices.len() as u32;
            for mut v in sew(&mut sheet, &mut trim, &edges, &[0.0; 3], 0.0025) {
                v.rigid = bones.map(|j| j[usize::from(v.at.x < 0.0)]);
                self.vertices.push(v);
            }
            for (part, faces) in [(name, sheet.faces), ("edging", trim)] {
                for t in faces {
                    self.fittings
                        .entry(part)
                        .or_default()
                        .push(t.map(|i| i + start));
                }
            }
        };
        let mut stop = f64::NEG_INFINITY;
        if let Some(belt) = top.belt {
            let y = b.waist + belt.height;
            let half = belt.width * 0.5;
            stop = y + half + 0.015;
            let front = b.head("spine").z;
            let band = |p: DVec3, arm: f64| (half - (p.y - y).abs()).min(0.5 - arm);
            // A belt crossing the join between the waist and a rigid plate
            // must turn as a loop with its buckle, not stretch across it.
            cut(
                "belt",
                top.armor.map(|_| [b.bone("spine"); 2]),
                0.009,
                &band,
                &|_, _| 1.0,
            );
            cut(
                "buckle",
                Some([b.bone("spine"); 2]),
                0.017,
                &|p, a| {
                    band(p, a)
                        .min(0.73 * belt.width - p.x.abs())
                        .min(p.z - front)
                },
                &|_, _| 1.0,
            );
        }
        let Some(plate) = top.armor else { return };
        let hem = mix(b.armpit, b.waist, plate.length).max(stop);
        let neck = Collar::new(
            b,
            &super::super::Neck {
                width: 0.19,
                front: 0.27,
                back: 0.12,
                shape: 2.5,
                band: 0.0,
            },
        );
        let edge = |p: DVec3, arm: f64| (p.y - hem).min(neck.inside(p)).min((0.47 - arm) * 0.085);
        cut(
            "armor",
            Some([b.bone("upperChest"); 2]),
            plate.clearance,
            &edge,
            &|p, a| edge(p, a) - 0.009,
        );
        // Each successive lame slips beneath the previous one. The arm's
        // direction, not world height, determines where its lip sits.
        let shoulders = ["left", "right"].map(|side| {
            let root = b.head(&format!("{side}UpperArm"));
            (
                root,
                (b.head(&format!("{side}LowerArm")) - root).normalize(),
            )
        });
        for layer in 0..plate.shoulder_layers {
            let end = 0.046 + 0.035 * f64::from(layer);
            let start = if layer == 0 { -0.061 } else { end - 0.044 };
            let lip = |p: DVec3, _: f64| {
                let (root, way) = shoulders[usize::from(p.x < 0.0)];
                let along = (p - root).dot(way);
                (end - along)
                    .min(along - start)
                    .min(p.y - root.y + 0.026 - way.y * along)
            };
            let gap = plate.clearance + 0.004 * f64::from(plate.shoulder_layers - layer);
            cut(
                "armor",
                Some([b.bone("leftUpperArm"), b.bone("rightUpperArm")]),
                gap,
                &lip,
                &|p, a| lip(p, a) - 0.006,
            );
        }
        // Spread the change of frame over the trunk. Confine it to the
        // narrow space above the belt and a deep bend stretches one row.
        let chest = b.bone("upperChest");
        let reach = (b.armpit - b.waist).clamp(0.2, 0.3);
        for (i, &p) in at.iter().enumerate() {
            let hold = smooth((p.y - hem) / reach + 0.64)
                * smooth((neck.inside(p) + 0.04) / 0.04)
                * (1.0 - smooth((arm(i) - 0.47) / 0.3));
            if hold == 0.0 {
                continue;
            }
            let mut weights = BTreeMap::from([(chest, hold)]);
            for (j, w) in self.joints[i].into_iter().zip(self.weights[i]) {
                *weights.entry(j).or_default() += f64::from(w) * (1.0 - hold);
            }
            (self.joints[i], self.weights[i]) = heaviest(&weights);
            for shape in &mut self.shapes {
                shape.positions[i] *= 1.0 - hold;
                shape.normals[i] *= 1.0 - hold;
            }
        }
        // Tuck the cloth inward under the lower rim, leaving the plate and
        // the belt on the original outer surface.
        for v in &mut self.vertices[..cloth_end] {
            let a = v.row.iter().map(|&(i, w)| arm(i as usize) * w).sum::<f64>();
            let tuck = smooth(1.0 - (v.at.y - hem + 0.015).abs() / 0.10);
            let out = v
                .row
                .iter()
                .map(|&(i, w)| normals[i as usize] * w)
                .sum::<DVec3>();
            v.at -= 0.009 * tuck * (1.0 - smooth(a / 0.3)) * out;
        }
    }
}
