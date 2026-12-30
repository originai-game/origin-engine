//! The material style's made surface (`MaterialStyle::surface`, the IDL's
//! `MaterialStyle.surface`): off at zero, and where it is on a lit ball
//! takes its bumps (its normal bent in the mesh's own space) instead of
//! drawing as the plain material. And a physical material's maps, bound as
//! they came or packed, with near detail over them or none. And the debug
//! views of a surface's light, in the frame's exposure. And the style's line
//! along a wall's corner. And a material shader's surface, solid or cut, and
//! that no pass leaves a hole in one.

use glam::{Mat4, Vec3};
use og_render::{
    AlphaMode, Antialias, Background, Camera, ColorSpace, DebugView, Exposure, InstanceFx,
    Material, MaterialShader, MaterialStyle, MaterialSurface, MeshData, Mips, ParamKind,
    RenderDesc, RenderScene, ShaderMode, ShaderParam, StandardMaterial, TextureData, Vertex,
    render_to_rgba, shapes,
};

fn ball(style: MaterialStyle) -> RenderScene {
    let mut scene = RenderScene::new();
    let ball = scene.add_mesh(shapes::sphere(48, 32));
    let clay = scene.add_material(Material {
        base_color: [0.7, 0.45, 0.3, 1.0],
        roughness: 0.8,
        ..Default::default()
    });
    scene.add_instance(ball, clay, Mat4::from_scale(Vec3::splat(2.0)));
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 0.4, 3.2),
        target: Vec3::ZERO,
        ..Default::default()
    };
    scene.look.stylise.material = style;
    scene
}

#[test]
#[ignore = "requires GPU"]
fn a_made_surface_bends_a_lit_ball_and_is_off_at_zero_strength() {
    let desc = RenderDesc {
        width: 192,
        height: 144,
        ..Default::default()
    };
    let plain = render_to_rgba(&desc, &ball(MaterialStyle::default())).expect(
        "a GPU adapter: a GPU test, run where there is one (OG_RENDERER=none takes it away)",
    );
    let clay = |strength: f32| MaterialStyle {
        surface: MaterialSurface::Clay,
        surface_strength: strength,
        ..Default::default()
    };
    // Off at zero: a surface at strength 0 is the plain frame, byte for byte.
    let zero = render_to_rgba(&desc, &ball(clay(0.0))).expect("renders");
    assert_eq!(plain.pixels, zero.pixels, "strength 0 changed the frame");
    // On: the surface shader must run. The character of its shading is
    // reviewed on captures, not scored by a pixel-roughness threshold.
    let made = render_to_rgba(&desc, &ball(clay(1.0))).expect("renders");
    assert_ne!(made.pixels, plain.pixels, "strength 1 left the surface off");
}

/// A bumped, polished floor in a wall's shadow, the sun low behind that: no
/// bump glitters, whichever way it is turned.
#[test]
#[ignore = "requires GPU"]
fn a_bumped_floor_in_the_shade_has_no_glitter_of_the_sun() {
    let brightest = |walled: bool| {
        let mut scene = RenderScene::new();
        scene.lighting.environment.background = og_render::Background::Color(Vec3::ZERO);
        scene.lighting.environment.intensity = 0.0;
        scene.lighting.light.direction_to_light = Vec3::new(0.0, 0.2, -1.0).normalize();
        scene.lighting.light.intensity = 20.0;
        scene.look.post.tonemap = og_render::Tonemap::None;
        scene.look.post.bloom = None;
        scene.look.post.gi = None;
        let bumps = scene.add_texture(TextureData {
            width: 32,
            height: 32,
            rgba: (0..32 * 32u32)
                .flat_map(|i| {
                    let lean = |k: u32| (i.wrapping_mul(k) >> 7) as u8 % 160 + 48;
                    [lean(2_654_435_761), lean(1_597_334_677), 220, 255]
                })
                .collect(),
            color_space: ColorSpace::Linear,
            mips: Mips::Generate,
        });
        let floor = scene.add_mesh(shapes::plane(8.0, 2.0));
        let polished = scene.add_material(Material {
            base_color: [0.1, 0.1, 0.1, 1.0],
            roughness: 0.3,
            normal_texture: Some(bumps),
            ..Default::default()
        });
        scene.add_instance(floor, polished, Mat4::IDENTITY);
        if walled {
            let wall = scene.add_mesh(shapes::cuboid(Vec3::new(60.0, 40.0, 1.0)));
            scene.add_instance(wall, polished, Mat4::from_translation(Vec3::Z * -6.0));
        }
        scene.frame.camera = Camera {
            position: Vec3::new(0.0, 0.8, 3.5),
            target: Vec3::new(0.0, 0.0, 0.5),
            exposure: Exposure::Manual { ev: 0.0 },
            ..Default::default()
        };
        let desc = RenderDesc {
            width: 384,
            height: 256,
            ..Default::default()
        };
        let image = render_to_rgba(&desc, &scene).expect("renders");
        // The floor alone, under the picture's middle.
        let under = image.pixels.len() / 2;
        let floor = image.pixels[under..].as_chunks::<4>().0;
        floor.iter().map(|p| p[1]).max().unwrap()
    };
    assert!(brightest(false) > 100, "the sun lights the floor");
    let shaded = brightest(true);
    assert!(shaded < 4, "{shaded} of 255 in the shade");
}

/// A physical ball whose occlusion, roughness and metalness are one
/// texture (`shared`: bound as its pack) or two alike (packed).
fn mapped(shared: bool, near_detail: bool) -> RenderScene {
    let mut scene = ball(MaterialStyle::default());
    // Each channel a pattern of its own: one read as another shows.
    let texels = |of: fn(u32, u32) -> [u8; 3]| TextureData {
        width: 64,
        height: 64,
        rgba: (0..64 * 64)
            .flat_map(|i| {
                let [r, g, b] = of(i % 64 / 8, i / 64 / 8);
                [r, g, b, 255]
            })
            .collect(),
        color_space: ColorSpace::Linear,
        mips: Mips::Generate,
    };
    let orm = |x: u32, y: u32| {
        [
            90 + (x * 20) as u8,
            40 + (y * 28) as u8,
            (x + y) as u8 % 2 * 255,
        ]
    };
    let first = scene.add_texture(texels(orm)).slot();
    let second = scene.add_texture(texels(orm)).slot();
    let fine = scene.add_texture(texels(|x, y| {
        [64 + x as u8 % 2 * 128, 64 + y as u8 % 2 * 128, 200]
    }));
    let detail = |slot: u32| if near_detail { slot } else { 0 };
    let material = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.7, 0.45, 0.3),
        metalness: 1.0,
        roughness: 1.0,
        metalnessMap: first,
        roughnessMap: first,
        aoMap: if shared { first } else { second },
        heightMap: detail(first),
        detailNormalMap: detail(fine.slot()),
        sheen: 0.3,
        ..Default::default()
    });
    scene.objects.instances[0].material = material;
    scene
}

#[test]
#[ignore = "requires GPU"]
fn one_map_bound_as_it_came_draws_as_its_pack_with_near_detail_and_without() {
    let desc = RenderDesc {
        width: 192,
        height: 144,
        ..Default::default()
    };
    let draw = |shared, near| render_to_rgba(&desc, &mapped(shared, near)).expect("renders");
    // The channel furthest from its own in the other frame.
    let apart = |a: &og_render::RgbaImage, b: &og_render::RgbaImage| {
        let pairs = a.pixels.iter().zip(&b.pixels);
        pairs.map(|(a, b)| a.abs_diff(*b)).max().unwrap()
    };
    let (flat, near) = (draw(true, false), draw(true, true));
    let plain = apart(&flat, &draw(false, false));
    let detailed = apart(&near, &draw(false, true));
    assert!(
        plain.max(detailed) <= 2,
        "{plain}, with near detail {detailed}"
    );
    let shown = apart(&flat, &near);
    assert!(shown > 20, "the near detail is not drawn: {shown}");
}

/// The mean of a debug view of the ball's light, under a light `stops` darker
/// and an exposure as much higher.
fn light_view(view: DebugView, stops: f32) -> f32 {
    let mut scene = ball(MaterialStyle::default());
    // Half a metal: as much for the reflections as for the diffuse light.
    scene.objects.instances[0].material = scene.add_material(Material {
        metallic: 0.5,
        ..Default::default()
    });
    // From the camera's side.
    scene.lighting.light.direction_to_light = Vec3::new(0.4, 0.6, 1.0);
    scene.lighting.light.intensity *= (-stops).exp2();
    scene.lighting.environment.intensity *= (-stops).exp2();
    scene.frame.camera.exposure = Exposure::Manual { ev: stops };
    scene.frame.debug = view;
    let desc = RenderDesc {
        width: 192,
        height: 144,
        ..Default::default()
    };
    let image = render_to_rgba(&desc, &scene).expect("renders");
    // The ball alone: the background has no light to show.
    let ball = (60..84).flat_map(|y| (84..108).map(move |x| (y * 192 + x) * 4));
    let sum: u32 = (ball.flat_map(|at| &image.pixels[at..at + 3]))
        .map(|&v| u32::from(v))
        .sum();
    sum as f32 / (24 * 24 * 3) as f32
}

#[test]
#[ignore = "requires GPU"]
fn the_light_views_show_a_night_as_the_exposure_does() {
    for view in [
        DebugView::Direct,
        DebugView::IblDiffuse,
        DebugView::IblSpecular,
        DebugView::Clay,
    ] {
        let (day, night) = (light_view(view, 0.0), light_view(view, 8.0));
        assert!(day > 4.0, "{view:?} shows no light by day: {day}");
        assert!(
            (day - night).abs() < 2.0,
            "{view:?} is {day} by day and {night} by night"
        );
    }
}

/// Mud lies on a thing's coat and on its glass: under a full cover of it a
/// lacquered ball and a clear one look as a plain one does.
#[test]
#[ignore = "requires GPU"]
fn mud_hides_a_clear_coat_and_what_shows_through_glass() {
    let desc = RenderDesc {
        width: 192,
        height: 144,
        ..Default::default()
    };
    let drawn = |clearcoat: f32, transmission: f32, mud: f32| {
        let mut scene = ball(MaterialStyle::default());
        scene.objects.instances[0].material = scene.add_standard_material(StandardMaterial {
            color: Vec3::splat(0.15),
            roughness: 0.4,
            clearcoat,
            clearcoatRoughness: 0.04,
            transmission,
            ..Default::default()
        });
        scene.frame.camera.exposure = Exposure::Manual { ev: 0.0 };
        scene.objects.instances[0].fx.worn = 1;
        scene.objects.worn = vec![og_render::Worn {
            mud,
            mud_line: 10.0,
            ..Default::default()
        }];
        render_to_rgba(&desc, &scene).expect("renders").pixels
    };
    // How many of its channels are off by more than a shade.
    let differ = |a: &[u8], b: &[u8]| a.iter().zip(b).filter(|(a, b)| a.abs_diff(**b) > 6).count();
    let (clean, muddy) = (drawn(0.0, 0.0, 0.0), drawn(0.0, 0.0, 1.0));
    for (what, coat, clear) in [("coat", 1.0, 0.0), ("glass", 0.0, 1.0)] {
        let shows = differ(&drawn(coat, clear, 0.0), &clean);
        let left = differ(&drawn(coat, clear, 1.0), &muddy);
        assert!(shows > 1000, "{what}: {shows} channels show it clean");
        assert!(
            left * 20 < shows,
            "{what}: {left} of {shows} show it under mud"
        );
    }
}

/// What the wheels throw comes down behind them and on the tail, low, and
/// leaves the nose nearly clean.
#[test]
#[ignore = "requires GPU"]
fn a_cars_mud_lies_on_its_tail_and_not_on_its_nose() {
    let desc = RenderDesc {
        width: 192,
        height: 144,
        ..Default::default()
    };
    // How much light the upper and the lower half of the picture are off by from
    // a clean one's, of a thing that drives along `ahead` (0: that has no wheels).
    let drawn = |mud: f32, ahead: f32| {
        let mut scene = ball(MaterialStyle::default());
        scene.objects.instances[0].material = scene.add_standard_material(StandardMaterial {
            color: Vec3::splat(0.02),
            ..Default::default()
        });
        scene.frame.camera.exposure = Exposure::Manual { ev: 0.0 };
        scene.objects.instances[0].fx.worn = 1;
        scene.objects.worn = vec![og_render::Worn {
            mud,
            mud_line: 10.0,
            wheels: og_render::Wheels {
                rear: [0.0, -0.4, -0.3 * ahead],
                base: 0.6,
                ahead: [0.0, 0.0, ahead],
                half_track: 0.4,
                up: Vec3::Y.to_array(),
                radius: 0.2 * ahead.abs(),
            },
            ..Default::default()
        }];
        render_to_rgba(&desc, &scene).expect("renders").pixels
    };
    let clean = drawn(0.0, 0.0);
    let lies = |ahead: f32| {
        let off = |(a, b): (&u8, &u8)| u64::from(a.abs_diff(*b));
        let (muddy, half) = (drawn(0.7, ahead), clean.len() / 2);
        let [over, under] = [0..half, half..clean.len()]
            .map(|r| clean[r.clone()].iter().zip(&muddy[r]).map(off).sum::<u64>());
        (over, under)
    };
    // The eye is on +z: it sees the tail of what drives away from it.
    let (even, tail, nose) = (lies(0.0), lies(-1.0), lies(1.0));
    assert!(tail.1 > 3 * nose.1, "tail {tail:?}, nose {nose:?}");
    assert!(
        2 * tail.1 > even.1,
        "tail {tail:?}, without wheels {even:?}"
    );
    let share = |a: u64, b: u64| a as f64 / b as f64;
    assert!(
        share(tail.0, even.0) < 0.8 * share(tail.1, even.1),
        "tail {tail:?}, without wheels {even:?}"
    );
}

/// Of a room's corner that leans across the picture, its two walls joined by
/// `turns` flat strips over `across` metres: the rows, of those it crosses,
/// that show a line along it.
fn lined_rows(turns: u32, across: f32) -> (usize, usize) {
    let mut scene = RenderScene::new();
    scene.lighting.environment.background = og_render::Background::Color(Vec3::ONE);
    scene.look.post.tonemap = og_render::Tonemap::None;
    scene.look.post.bloom = None;
    scene.look.stylise.material = MaterialStyle {
        outline_width: 3.0,
        outline_folds: 1.0,
        ..Default::default()
    };
    // The corner seen from above: along x, round the arc, then towards the eye.
    let arc = |k: u32| {
        let a = k as f32 / turns as f32 * std::f32::consts::FRAC_PI_2;
        Vec3::new(across * a.sin(), 0.0, across * (1.0 - a.cos()))
    };
    let mut profile = vec![Vec3::X * -2.0];
    profile.extend((0..=turns).map(arc));
    profile.push(Vec3::new(across, 0.0, 2.0));
    let mut walls = MeshData {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    for side in profile.windows(2) {
        let along = (side[1] - side[0]).normalize();
        let first = walls.vertices.len() as u32;
        for (at, y) in [(0, -2.0), (1, -2.0), (1, 2.0), (0, 2.0)] {
            walls.vertices.push(Vertex {
                tangent: [0.0; 4],
                position: (side[at] + Vec3::Y * y).to_array(),
                normal: along.cross(Vec3::Y).to_array(),
                uv: [0.0; 2],
                color: [1.0; 4],
            });
        }
        walls.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }
    let walls = scene.add_mesh(walls);
    let white = scene.add_material(Material {
        base_color: [1.0; 4],
        roughness: 1.0,
        ..Default::default()
    });
    scene.add_instance(walls, white, Mat4::from_rotation_z(0.15));
    scene.frame.camera = Camera {
        position: Vec3::new(-1.6, 0.0, 2.6),
        target: Vec3::ZERO,
        exposure: Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    let desc = RenderDesc {
        width: 320,
        height: 240,
        ..Default::default()
    };
    let image = render_to_rgba(&desc, &scene).expect("renders");
    let pixels = image.pixels.as_chunks::<4>().0;
    let rows: Vec<_> = pixels.chunks(320).skip(40).take(160).collect();
    let inked = |row: &&&[[u8; 4]]| row[80..240].iter().any(|p| p[1] < 40);
    (rows.iter().filter(inked).count(), rows.len())
}

/// A corner keeps its line in every row whether its walls meet sharply or
/// over a bevel about a pixel wide, which a row samples or misses; one
/// rounded over many pixels has none.
#[test]
#[ignore = "requires GPU"]
fn a_corners_line_is_unbroken_and_a_rounded_one_has_none() {
    for (turns, across) in [(1, 0.0001), (1, 0.008), (1, 0.014), (2, 0.014)] {
        let (inked, rows) = lined_rows(turns, across);
        assert_eq!(inked, rows, "{turns} strips over {across} m broke the line");
    }
    let (inked, _) = lined_rows(24, 0.6);
    assert_eq!(inked, 0, "a rounded corner drew a line");
}

/// Three sheets behind one another, added in this order or the other, each
/// with a material shader that leaves holes in it or none, in a material
/// that cuts by its alpha or is solid. The shader's normal is what its
/// colour left it.
fn sheets(mode: ShaderMode, holes: bool, cuts: bool, far_first: bool) -> Vec<u8> {
    let code = match mode {
        ShaderMode::Full { .. } => {
            "fn fragment(f: FragmentInput, p: Params) -> SurfaceOutput {
               var s = standard_surface(f);
               let wave = sin(f.local * 9.0);
               s.color.a = select(1.0, 0.0, p.holes > 0.5 && wave.x * wave.y > 0.3);
               s.normal = normalize(f.normal + 0.6 * vec3<f32>(wave.y, wave.x, 0.0));
               return s;
             }"
        }
        _ => {
            "var<private> wave: vec3<f32>;
             fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {
               wave = sin(h.local * 9.0);
               return vec4<f32>(c.rgb, select(1.0, 0.0, p.holes > 0.5 && wave.x * wave.y > 0.3));
             }
             fn surface_normal(h: Hook, p: Params, n: vec3<f32>) -> vec3<f32> {
               return normalize(n + 0.6 * vec3<f32>(wave.y, wave.x, 0.0));
             }"
        }
    };
    let mut scene = RenderScene::new();
    let sheet = scene.add_mesh(shapes::cuboid(Vec3::new(3.0, 3.0, 0.05)));
    let shader = scene.add_shader(MaterialShader {
        name: "sheets".into(),
        code: code.into(),
        params: vec![ShaderParam {
            name: "holes".into(),
            kind: ParamKind::Float,
            default: [f32::from(u8::from(holes)), 0.0, 0.0, 0.0],
        }],
        mode,
    });
    let mut layers = [
        ([0.8, 0.1, 0.1, 1.0], 0.0),
        ([0.1, 0.8, 0.1, 1.0], -0.4),
        ([0.1, 0.1, 0.8, 1.0], -0.8),
    ];
    if far_first {
        layers.reverse();
    }
    for (base_color, z) in layers {
        let material = scene.add_material(Material {
            base_color,
            roughness: 0.4,
            alpha_mode: match cuts {
                true => AlphaMode::Mask { cutoff: 0.5 },
                false => AlphaMode::Opaque,
            },
            ..Default::default()
        });
        assert!(scene.set_material_shader(material, Some(shader)));
        // (Aside, so that its holes are not behind the last one's.)
        let at = Vec3::new(z * 0.45, z * 0.3, z);
        scene.add_instance(sheet, material, Mat4::from_translation(at));
    }
    scene.frame.camera = Camera {
        position: Vec3::new(0.3, 0.4, 3.0),
        target: Vec3::ZERO,
        ..Default::default()
    };
    let desc = RenderDesc {
        width: 192,
        height: 144,
        antialias: Antialias::Off,
        ..Default::default()
    };
    render_to_rgba(&desc, &scene).expect("renders").pixels
}

/// A solid material with a shader draws as one whose alpha test cuts nothing,
/// to the light the prepass's normals bring, and one that is cut shows the
/// nearest sheet of each pixel whichever was drawn first.
#[test]
#[ignore = "requires GPU"]
fn a_material_shaders_surface_is_the_same_however_it_is_cut() {
    for mode in [ShaderMode::Hooks, ShaderMode::Full { lit: true }] {
        let solid = sheets(mode, false, false, false);
        let tested = sheets(mode, false, true, false);
        assert!(solid == tested, "{mode:?}: solid is not as cut nowhere");
        let near_first = sheets(mode, true, true, false);
        let far_first = sheets(mode, true, true, true);
        // (Where two faces of a sheet meet, a shade; another sheet is a colour.)
        let apart = (near_first.iter().zip(&far_first)).map(|(a, b)| a.abs_diff(*b));
        assert!(apart.max() < Some(16), "{mode:?}: the order shows");
        assert!(near_first != tested, "{mode:?}: no hole is cut");
    }
}

/// The prepass cuts and places a body as the lit pass does: before a green
/// wall that fills the view, each pixel is the one's or the other's, and it is
/// the same picture whichever of the two is drawn first.
#[test]
#[ignore = "requires GPU"]
fn no_pass_leaves_a_hole_in_a_body() {
    let offset = "fn vertex_offset(h: Hook, p: Params) -> vec3<f32> {
        let at = h.world + h.origin;
        return h.normal * 0.2 * sin(at.x * 7.3 + h.time * 1.7) * cos(at.y * 9.1 - h.time) / (1.0 + 0.1 * at.z * at.z);
      }";
    let vertex = "fn vertex(v: VertexInput, model: mat4x4<f32>, p: Params) -> VertexOutput {
        var o = standard_vertex(v, model);
        o.world += o.normal * 0.2 * sin(o.world.x * 7.3 + camera().time * 1.7) * cos(o.world.y * 9.1);
        return o;
      }";
    let alpha = |keep: &str| {
        format!(
            "fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {{
               return vec4<f32>(c.rgb, select(0.0, 1.0, {keep}));
             }}"
        )
    };
    let (under, over) = (alpha("c.g < 0.2"), alpha("c.g > 0.2"));
    let plain = "fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> { return c; }";
    let full = ShaderMode::Full { lit: true };
    let whole = InstanceFx::NONE;
    let tinted = InstanceFx {
        tint: Vec3::new(1.0, 0.25, 1.0),
        ..whole
    };
    let half = InstanceFx {
        reveal: 0.5,
        ..whole
    };
    let (dusty, grained) = (
        InstanceFx { worn: 1, ..half },
        InstanceFx { grain: 0.2, ..half },
    );
    // The body's shader, whether it cuts by its alpha, its look, and whether
    // it shows whole, in part or not at all.
    let cases = [
        (
            "moved",
            Some((offset, ShaderMode::Hooks)),
            false,
            whole,
            1.0,
        ),
        ("moved, full", Some((vertex, full)), false, whole, 1.0),
        (
            "kept by its tint",
            Some((&*under, ShaderMode::Hooks)),
            true,
            tinted,
            1.0,
        ),
        (
            "cut by its tint",
            Some((&*over, ShaderMode::Hooks)),
            true,
            tinted,
            0.0,
        ),
        ("fading", Some((plain, ShaderMode::Hooks)), false, half, 0.5),
        (
            "dissolving",
            Some((plain, ShaderMode::Hooks)),
            false,
            grained,
            0.5,
        ),
        (
            "fading under dust",
            Some((plain, ShaderMode::Hooks)),
            false,
            dusty,
            0.5,
        ),
        ("fading under dust, no shader", None, false, dusty, 0.5),
    ];
    let mut wrong = Vec::new();
    for (what, shader, cuts, fx, shown) in cases {
        for coat in [0.0, 0.5] {
            let drawn = |body_first: bool| {
                let mut scene = RenderScene::new();
                let ball = scene.add_mesh(shapes::sphere(48, 32));
                let slab = scene.add_mesh(shapes::cuboid(Vec3::new(20.0, 20.0, 0.1)));
                for body in [body_first, !body_first] {
                    let material = scene.add_standard_material(StandardMaterial {
                        color: if body {
                            Vec3::new(0.8, 0.3, 0.05)
                        } else {
                            Vec3::new(0.05, 0.6, 0.05)
                        },
                        roughness: 0.9,
                        clearcoat: if body { coat } else { 0.0 },
                        alphaTest: if body && cuts { 0.5 } else { 0.0 },
                        ..Default::default()
                    });
                    // (The wall has a shader where the body has one, else
                    // it is always drawn first.)
                    let wall = shader.map(|_| (plain, ShaderMode::Hooks));
                    if let Some((code, mode)) = if body { shader } else { wall } {
                        let shader = scene.add_shader(MaterialShader {
                            name: "body".into(),
                            code: code.into(),
                            params: Vec::new(),
                            mode,
                        });
                        assert!(scene.set_material_shader(material, Some(shader)));
                    }
                    if !body {
                        scene.add_instance(slab, material, Mat4::from_translation(Vec3::Z * -3.0));
                        continue;
                    }
                    scene.add_instance(ball, material, Mat4::from_scale(Vec3::splat(2.0)));
                    scene.objects.instances.last_mut().expect("the body").fx = fx;
                }
                scene.objects.worn = vec![og_render::Worn {
                    dust: 0.6,
                    ..Default::default()
                }];
                scene.lighting.environment.background = Background::Color(Vec3::Z);
                scene.frame.camera = Camera {
                    position: Vec3::new(0.0, 0.0, 3.2),
                    target: Vec3::ZERO,
                    ..Default::default()
                };
                let desc = RenderDesc {
                    width: 192,
                    height: 144,
                    antialias: Antialias::Off,
                    ..Default::default()
                };
                render_to_rgba(&desc, &scene).expect("renders").pixels
            };
            let (near_first, far_first) = (drawn(true), drawn(false));
            let count = |of: fn(&[u8]) -> bool| {
                [&near_first, &far_first].map(|all| all.chunks(4).filter(|&p| of(p)).count())
            };
            let holes = count(|p| p[2] >= p[0].max(p[1]));
            let body = count(|p| p[0] > p[1]);
            let other = (near_first.chunks(4).zip(far_first.chunks(4)))
                .filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 16))
                .count();
            // (The ball covers about a third of the picture.)
            let right = body.iter().all(|&n| {
                let share = n as f32 / (192.0 * 144.0);
                (0.2 * shown..=0.6 * shown).contains(&share)
            });
            if holes != [0, 0] || other > 0 || !right {
                wrong.push(format!(
                    "{what}, coat {coat}: {holes:?} holes, {body:?} of the body, {other} by the order"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
