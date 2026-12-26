p='/home/user/workspace/repo/crates/og-render/src/systems/water/river.rs'; s=open(p).read()
i=s.index("        let level = row[edge].position[1];\n        let under = ground[k]"); j=s.index("/// A river's ribbon and flow map on the GPU",i)
s=s[:i]+"""        let level = row[edge].position[1];
        let lower = ground[k].map_or(0.0, |ground| (level - ground).max(0.0));
        // Ground a hair under the water's level is where it ends: the ribbon
        // meets it there. It goes a skirt under what lies a skirt lower.
        let falls = (lower / SKIRT_DEPTH).min(1.0);
        let sinks = if lip {
            1.0
        } else if k != 0 && k != last {
            0.0
        } else if edge.abs_diff(k) == 1 {
            1.0 - ((depths[edge] - UNMET[0]) / (UNMET[1] - UNMET[0])).clamp(0.0, 1.0)
        } else {
            1.0
        };
        row[k].position[1] = level - lower * falls - SKIRT_DEPTH * falls.max(sinks);
        // Down to lower ground it faces the way it goes, not up.
        let [a, b] = [edge, k].map(|k| Vec3::from(row[k].position));
        let out = (b - a).with_y(0.0);
        let slope = out * (falls * (lower + SKIRT_DEPTH) / out.length_squared().max(1e-6));
        let normal = Vec3::from(row[edge].normal);
        row[k].normal = (normal + slope * normal.y).normalize().to_array();
    }
}

"""+s[j:]
a="""fn a_pool_beside_lower_ground_leaves_no_edge_in_the_air() {
"""
assert a in s
i=s.index("    let bed = |p: Vec3| match p.z {\n        z if z > 4.5 => 5.0,"); j=s.index("/// The river's deepest mid-stream depth",i)
s=s[:i]+"""    let made = |beside: f32| {
        let bed = |p: Vec3| match p.z {
            z if z > 4.5 => beside,
            z if z < -4.0 => 11.0,
            _ => 9.0,
        };
        let river = River::over_bed(&stations, Some(&bed)).unwrap();
        let mut sweep = sweep(&river, Course::of(&river, &[]));
        let made = ribbon(&river, &mut sweep);
        let rows = made.vertices.as_chunks::<SECTION>().0.iter();
        rows.flat_map(|row| [row[0], row[SECTION - 1]])
            .filter(|v| v.position[2] > 0.0)
            .collect::<Vec<_>>()
    };
    for skirt in made(5.0) {
        assert!(skirt.position[1] < 5.0, "{:?}", skirt.position);
    }
    // Ground a hair under the water is its edge: no notch is cut into it.
    for skirt in made(9.98) {
        assert!(skirt.position[1] > 9.97, "{:?}", skirt.position);
        assert!(skirt.normal[1] > 0.99, "{:?}", skirt.normal);
    }
}

"""+s[j:]
open(p,'w').write(s)
