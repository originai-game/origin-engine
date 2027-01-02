use super::*;
use og_ai::nav::{Filter, NavMesh, cooked::BundleNav};
use og_core::glam::Vec3;

fn cook(root: &std::path::Path, place: &str) -> Result<(), String> {
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(
        root.join("content/inn.ts"),
        format!(
            "import {{file}} from '@origingame/engine/author';export default file.place({place});"
        ),
    )
    .unwrap();
    let options = CookOptions {
        schemas: og_cook::cook::engine_schemas(),
        // No one looks at it, and its textures are most of its cook.
        texture: TextureOptions {
            uastc_level: 0,
            uastc_rdo: None,
            zstd: false,
            mipmaps: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let report = cook_project(root, &options).map_err(|e| e.to_string())?;
    match report.ok() {
        true => Ok(()),
        false => Err(format!("{:?}", report.errors())),
    }
}

/// Ways a window could light up wrong (og.WindowLight): two rooms share a
/// number or one has two, two panes of a storey are alike, a pane's picture
/// is not upright and whole on it, or rooms past the count given are named.
fn panes_name_the_rooms_behind_them(
    bundle: &Bundle,
    whose: &str,
    room_at: &dyn Fn(Vec3) -> Option<String>,
) {
    let mut numbers = std::collections::BTreeMap::new();
    let scene = bundle.load_scene("base/inn").unwrap();
    for id in (scene.entities.iter().filter_map(|e| e.instance.as_deref()))
        .filter(|m| m.contains("#storey-"))
    {
        let model = bundle.load_model(id).unwrap();
        let mut seen = std::collections::BTreeSet::new();
        for p in &model.primitives {
            let rooms = model.materials[p.material].surface.window_rooms;
            if rooms == 0 {
                continue;
            }
            let v = &p.mesh(0).vertices;
            for (n, pane) in v.chunks(4).enumerate() {
                let cell = |k: usize| {
                    pane.iter()
                        .map(|v| v.uv[k] / 2.0)
                        .fold(9e9, f32::min)
                        .round()
                };
                let (room, own) = (cell(0), cell(1));
                assert!(
                    room < rooms as f32,
                    "{whose}: {id} names room {room} of {rooms}"
                );
                assert!(
                    seen.insert(own as u32),
                    "{whose}: {id} has pane {own} twice"
                );
                let high = pane.iter().map(|v| v.position[1]).fold(f32::MIN, f32::max);
                for v in pane {
                    let at = [v.uv[0] - 2.0 * room, v.uv[1] - 2.0 * own];
                    assert!(
                        at.iter().all(|t| t.abs() < 1e-3 || (t - 1.0).abs() < 1e-3),
                        "{at:?}"
                    );
                    assert_eq!(
                        at[1] > 0.5,
                        v.position[1] > high - 1e-3,
                        "{whose}: {id} pane {n}"
                    );
                }
                let mid = pane.iter().map(|v| Vec3::from(v.position)).sum::<Vec3>() / 4.0;
                let within = mid - Vec3::from(pane[0].normal) * 0.5;
                let Some(behind) = room_at(within) else {
                    panic!("{whose}: no room behind a pane at {mid}");
                };
                let was = numbers.insert(behind.clone(), room as u32);
                assert!(was.is_none_or(|w| w == room as u32), "{whose}: {behind}");
            }
        }
    }
    assert!(!numbers.is_empty(), "{whose} has no windows");
    let apart: std::collections::BTreeSet<_> = numbers.values().collect();
    assert_eq!(apart.len(), numbers.len(), "{whose}: {numbers:?}");
}

/// Each use, by nothing but its name, is a building one can play in: a lit,
/// furnished scene, a navmesh and spots a body walks to from its start.
#[test]
fn a_place_is_whole_from_its_use_alone() {
    let root = crate::temp::TempDir::new("places");
    crate::init_project(&root);
    for (use_, fires, goals) in [
        (
            "tavern",
            true,
            &["counter-1", "stool-1", "hearth-1", "stove-1", "bed-5"][..],
        ),
        ("house", false, &["chair-1", "hearth-1", "stove-1", "bed-1"]),
        ("shop", true, &["counter-1"]),
    ] {
        cook(&root, &format!("{{use:'{use_}',seed:3,fires:{fires}}}"))
            .unwrap_or_else(|e| panic!("{use_}: {e}"));
        let bundle = Bundle::open(&root.join("cooked")).unwrap();
        let scene = bundle.load_scene("base/inn").unwrap();
        for thing in goals {
            let name = format!("base/inn/{thing}");
            assert!(
                scene.entities.iter().any(|e| e.name == name),
                "{use_}: {name}"
            );
        }
        // A hearth's fire is an effect that plays from the start or waits to
        // be lit, with no light beside it.
        let named = |n: &str| scene.entities.iter().position(|e| e.name == n);
        assert!(named("base/inn/hearth-1/light-0").is_none(), "{use_}");
        if let Some(fire) = named("base/inn/hearth-1/fire") {
            let vfx = scene.components.iter().find(|c| c.name == "og.Vfx");
            let vfx = vfx.unwrap();
            let start = vfx.schema.field_index("startTick").unwrap();
            let start = og_core::Layout::of(&vfx.schema).range(start);
            let start = u32::from_le_bytes(vfx.get(fire).unwrap()[start].try_into().unwrap());
            assert_eq!(start, if fires { 0 } else { u32::MAX }, "{use_}");
        } else {
            assert_eq!(use_, "shop", "its hearth has no fire");
        }
        let bytes = bundle.read("base/inn#nav").unwrap();
        let (meta, tiles) = bundle.navmesh("base/inn#nav", &bytes).unwrap();
        let links = bundle.navmesh_links("base/inn#nav", &bytes).unwrap();
        let shut = links.iter().filter(|(_, l)| !l.open).count();
        assert_eq!(shut, 1, "{use_}: its front door alone is shut");
        let mesh = NavMesh::from_tiles(meta, tiles).unwrap().with_links(links);
        let opens = Filter {
            doors: true,
            ..Default::default()
        };
        let way = |from, to, near| mesh.find_path_filtered(from, to, near, &opens);
        let bytes = bundle.read("base/inn#spots").unwrap();
        let spots = bundle.table("base/inn#spots", &bytes).unwrap();
        let schema = &spots.schema;
        let at = schema.field_index("position").unwrap();
        let offset = og_core::Layout::of(schema).range(at).start;
        let size = og_core::Layout::of(schema)
            .range(schema.field_index("size").unwrap())
            .start;
        let vector = |id: &str, offset: usize| {
            let row = (spots.rows.iter().find(|r| r.id == id)).unwrap_or_else(|| panic!("{id}"));
            let axis = |k: usize| {
                let i = offset + 4 * k;
                f32::from_le_bytes(row.bytes[i..i + 4].try_into().unwrap())
            };
            Vec3::new(axis(0), axis(1), axis(2))
        };
        let place = |id: &str| vector(id, offset);
        // Straight in from the start is the first room, not a kitchen.
        let entered = (spots.rows.iter().filter(|r| r.id.starts_with("room-0-")))
            .filter(|r| {
                let half = vector(&r.id, size).x / 2.0;
                (place("start").x - place(&r.id).x).abs() < half
            })
            .max_by(|a, b| {
                let front = |id: &str| place(id).z + vector(id, size).z / 2.0;
                front(&a.id).total_cmp(&front(&b.id))
            });
        assert_eq!(entered.map(|r| r.id.as_str()), Some("room-0-0"), "{use_}");
        for spot in goals {
            let shut = mesh.find_path(place("start"), place(spot), Vec3::new(0.7, 0.5, 0.7));
            assert!(
                !shut.is_some_and(|p| p.complete),
                "{use_}: {spot} through a shut door"
            );
            let path = way(place("start"), place(spot), Vec3::new(0.7, 0.5, 0.7));
            assert!(path.is_some_and(|p| p.complete), "{use_}: no way to {spot}");
        }
        // No way leads up on a bed: that is no step an og.Character takes.
        let transforms = (scene.components.iter())
            .find(|c| c.name == "og.Transform")
            .unwrap();
        for (i, e) in scene.entities.iter().enumerate() {
            if !e
                .name
                .strip_prefix("base/inn/bed-")
                .is_some_and(|n| !n.contains('/'))
            {
                continue;
            }
            let bytes = transforms.get(i).unwrap();
            let axis = |k: usize| f32::from_le_bytes(bytes[4 * k..4 * k + 4].try_into().unwrap());
            let top = Vec3::new(axis(0), axis(1) + 0.45, axis(2));
            let path = way(place("start"), top, Vec3::new(0.3, 0.2, 0.3));
            assert!(
                !path.is_some_and(|p| p.complete),
                "{use_}: up on {}",
                e.name
            );
        }
        panes_name_the_rooms_behind_them(&bundle, use_, &|p| {
            let within = |id: &str| {
                let (d, s) = ((p - place(id)).abs(), vector(id, size));
                2.0 * d.x <= s.x + 0.01 && 2.0 * d.z <= s.z + 0.01
            };
            let up = |id: &str| place(id).y <= p.y;
            (spots.rows.iter().map(|r| r.id.clone()))
                .filter(|id| id.starts_with("room-") && within(id) && up(id))
                .max_by(|a, b| place(a).y.total_cmp(&place(b).y))
        });
        // Enemies come from its rooms and yard, never from before its door.
        let field = |row: &og_core::table::Row, name: &str, k: usize| {
            let i = og_core::Layout::of(schema)
                .range(schema.field_index(name).unwrap())
                .start
                + 4 * k;
            <[u8; 4]>::try_from(&row.bytes[i..i + 4]).unwrap()
        };
        let mut from = [0, 0];
        for row in spots.rows.iter().filter(|r| r.id.starts_with("spawn-")) {
            let id = &row.id;
            let axis = |name: &str, k: usize| f32::from_le_bytes(field(row, name, k));
            let (at, size) = (place(id), [axis("size", 0), axis("size", 2)]);
            let off = place("start") - at;
            assert!(
                2.0 * off.x.abs() > size[0] || 2.0 * off.z.abs() > size[1],
                "{use_}: {id} holds the start"
            );
            // Bodies 0.8 m apart that fit whole in the box, at the very most.
            let holds = u32::from_le_bytes(field(row, "capacity", 0)) as f32;
            assert!(
                holds >= 1.0 && holds * 0.55 <= (size[0] + 0.8) * (size[1] + 0.8),
                "{use_}: {id} holds {holds}"
            );
            let steps = |k: usize| {
                (0..=(size[k] / 0.2) as usize).map(move |i| i as f32 * 0.2 - size[k] / 2.0)
            };
            let walks = steps(0).any(|x| {
                steps(1).any(|z| {
                    let to = at + Vec3::new(x, 0.0, z);
                    way(place("start"), to, Vec3::new(0.1, 0.15, 0.1)).is_some_and(|p| p.complete)
                })
            });
            assert!(walks, "{use_}: no way to {id}");
            from[usize::from(id.starts_with("spawn-yard-"))] += 1;
        }
        assert!(from[0] >= 2 && from[1] == 3, "{use_}: {from:?} spawn areas");
    }
}

#[test]
fn a_place_too_small_for_its_use_is_refused_naming_the_room_and_what_it_lacks() {
    let root = crate::temp::TempDir::new("places-small");
    crate::init_project(&root);
    let e = cook(&root, "{use:'tavern',size:[7,6],storeys:1}").expect_err("refused");
    assert!(
        e.contains("content/inn.ts") && e.contains("has no place for its"),
        "{e}"
    );
}

/// A street by nothing but its name: buildings on both sides, each to walk
/// into from the street's start by its own doors, all on one navmesh with a
/// link to every door, their rooms' things in sub-scenes of their own and the
/// roadway where traffic finds it.
#[test]
fn a_street_is_one_walk_into_every_building_along_it() {
    let root = crate::temp::TempDir::new("places-street");
    crate::init_project(&root);
    cook(&root, "{use:'street',seed:3}").unwrap_or_else(|e| panic!("{e}"));
    let buildings = walked(&root);
    assert!(driven(&root), "no roadway for traffic");
    assert!((6..=9).contains(&buildings.len()), "{buildings:?}");
}

/// The same of a village, on slopes that rise several metres across it: the
/// ground is level under each house and its yard comes down to the lane.
#[test]
fn a_village_on_a_slope_is_one_walk_into_every_building() {
    let root = crate::temp::TempDir::new("places-village");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(
        root.join("content/hills.ts"),
        "import {file} from '@origingame/engine/author';export default file.terrain({generate:{
            size:{x:320,y:320},columns:641,rows:641,seed:21,
            noise:{minHeight:0,maxHeight:26,octaves:4,frequency:1.6,gain:0.38},stages:[]},
            layers:[{color:[0.1,0.1,0.05]},{color:[0.2,0.15,0.1]}]});",
    )
    .unwrap();
    cook(
        &root,
        "{use:'village',seed:3,plan:{terrain:{terrain:{$ogRef:'base/hills'}}}}",
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let buildings = walked(&root);
    assert!(driven(&root), "no roadway for traffic");
    assert_eq!(buildings.len(), 12, "{buildings:?}");
}

/// A desert by nothing but its name, with a village of another entry on its
/// land: each is whole, and one walks from either's start.
#[test]
fn a_village_lies_on_a_desert_s_own_land() {
    let root = crate::temp::TempDir::new("places-desert");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(
        root.join("content/wild.ts"),
        "import {file} from '@origingame/engine/author';
         export default file.place({use:'desert',seed:3,land:{size:512}});",
    )
    .unwrap();
    cook(
        &root,
        "{use:'village',seed:3,plan:{buildings:[{use:'house'}],count:3,lanes:[{points:[[-190,-200],[-180,-110],[-185,-30]]}],terrain:{terrain:{$ogRef:'base/wild#terrain'}}}}",
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(walked(&root).len(), 3);
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let scene = bundle.load_scene("base/wild").unwrap();
    for thing in ["land", "cactus-1", "shrub-1", "stone-1", "boulder-1"] {
        let name = format!("base/wild/{thing}");
        assert!(scene.entities.iter().any(|e| e.name == name), "{name}");
    }
    // Its cook refuses a start with no way down the bed (navmesh::Reach).
    assert!(bundle.read("base/wild#nav").is_ok());
    for (place, says) in [
        ("{use:'desert',storeys:2}", "a desert has no storeys"),
        ("{use:'house',land:{size:512}}", "only a desert has one"),
    ] {
        let e = cook(&root, place).expect_err(place);
        assert!(e.contains("content/inn.ts") && e.contains(says), "{e}");
    }
}

/// A dungeon is one walk from the land to every chamber, the lair's by its
/// door alone: that is shut and no use opens it, and the key lies this side.
#[test]
fn a_dungeon_s_lair_is_behind_a_locked_door_and_its_key_before_it() {
    let root = crate::temp::TempDir::new("places-dungeon");
    crate::init_project(&root);
    cook(&root, "{use:'dungeon',seed:3,plan:{count:4}}").unwrap_or_else(|e| panic!("{e}"));
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let bytes = bundle.read("base/inn#nav").unwrap();
    let (meta, tiles) = bundle.navmesh("base/inn#nav", &bytes).unwrap();
    let links = bundle.navmesh_links("base/inn#nav", &bytes).unwrap();
    let [(door, link)] = &links[..] else {
        panic!("{} doors", links.len());
    };
    assert!(!link.open, "the lair's door stands open");
    let shut = NavMesh::from_tiles(meta, tiles)
        .unwrap()
        .with_links(links.clone());
    let mut open = shut.clone();
    assert!(open.set_link_open(*door, true));

    let places = positions(&bundle);
    let walks = |mesh: &NavMesh, to: &str| {
        mesh.find_path(places["start"], places[to], Vec3::new(0.7, 0.5, 0.7))
            .is_some_and(|p| p.complete)
    };
    let rooms = || (places.keys().map(String::as_str)).filter(|id| id.starts_with("room-"));
    assert_eq!(rooms().count(), 4);
    for id in rooms() {
        assert!(walks(&open, id), "no way to {id}");
    }
    let behind: Vec<_> = rooms().filter(|id| !walks(&shut, id)).collect();
    assert_eq!(behind.len(), 1, "behind the locked door: {behind:?}");
    assert!(walks(&shut, "key"), "the key lies behind its own door");

    let scene = bundle.load_scene("base/inn").unwrap();
    let leaf = (scene.entities.iter())
        .position(|e| e.name.ends_with("/door"))
        .expect("a door");
    let usable = (scene.components.iter())
        .find(|c| c.name == "og.Interactable")
        .expect("a door one uses");
    let disabled = og_core::Layout::of(&usable.schema)
        .range(usable.schema.field_index("disabled").expect("locked"))
        .start;
    let bytes = usable.get(leaf).expect("the door is used");
    assert_eq!(bytes[disabled], 1, "its door opens without the key");
}

/// Where each spot of the place is.
fn positions(bundle: &Bundle) -> std::collections::BTreeMap<String, Vec3> {
    let bytes = bundle.read("base/inn#spots").unwrap();
    let spots = bundle.table("base/inn#spots", &bytes).unwrap();
    let position = og_core::Layout::of(&spots.schema)
        .range(spots.schema.field_index("position").unwrap())
        .start;
    (spots.rows.iter())
        .map(|r| {
            let axis = |k: usize| {
                let i = position + 4 * k;
                f32::from_le_bytes(r.bytes[i..i + 4].try_into().unwrap())
            };
            (r.id.to_string(), Vec3::new(axis(0), axis(1), axis(2)))
        })
        .collect()
}

/// A castle's walk is reached from before its gate while that stands open and
/// not when it is shut, and goes on from every tower to the next, over the
/// gate too, without coming down; and each building in the ward has its door.
#[test]
fn a_castle_s_walk_goes_round_on_its_walls() {
    let root = crate::temp::TempDir::new("places-castle");
    crate::init_project(&root);
    cook(&root, "{use:'castle',seed:1,plan:{towers:5,ward:[44,40]}}")
        .unwrap_or_else(|e| panic!("{e}"));
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let bytes = bundle.read("base/inn#nav").unwrap();
    let (meta, tiles) = bundle.navmesh("base/inn#nav", &bytes).unwrap();
    let links = bundle.navmesh_links("base/inn#nav", &bytes).unwrap();
    let mesh = NavMesh::from_tiles(meta, tiles)
        .unwrap()
        .with_links(links.clone());
    let mut shut = mesh.clone();
    for (door, _) in &links {
        assert!(shut.set_link_open(*door, false));
    }
    let places = positions(&bundle);
    let way = |mesh: &NavMesh, from: &str, to: &str| {
        mesh.find_path(places[from], places[to], Vec3::new(0.5, 0.5, 0.5))
            .filter(|p| p.complete)
    };
    for i in 0..5 {
        let (guard, next) = (format!("guard-{i}"), format!("guard-{}", (i + 1) % 5));
        assert!(way(&mesh, "start", &guard).is_some(), "no way to {guard}");
        assert!(way(&shut, "start", &guard).is_none(), "in by a shut gate");
        let up = places[&guard].y;
        let on = way(&shut, &guard, &next).unwrap_or_else(|| panic!("{guard} to {next}"));
        let low = on.points.iter().fold(f32::MAX, |y, p| y.min(p.y));
        assert!(
            low > up - 0.5,
            "from {guard} to {next} one comes down to {low}"
        );
    }
    assert!(walked(&root).contains(&"keep".to_string()));
}

/// A castle on a desert's own land stands on it, no ground of its own under
/// it: the land is level from the ward out past the walls, and nothing of the
/// desert's stands there.
#[test]
fn a_castle_levels_the_land_it_stands_on() {
    let root = crate::temp::TempDir::new("places-castle-land");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(
        root.join("content/wild.ts"),
        "import {file} from '@origingame/engine/author';
         export default file.place({use:'desert',seed:3,land:{size:512}});",
    )
    .unwrap();
    let plan = "towers:5,ward:[44,40],at:[-150,-120]";
    let on = "terrain:{terrain:{$ogRef:'base/wild#terrain'}}";
    // Its cook refuses one whose gate, walk or towers no one can walk to.
    cook(
        &root,
        &format!("{{use:'castle',seed:1,plan:{{{plan},{on}}}}}"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert!(walked(&root).contains(&"keep".to_string()));
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let scene = bundle.load_scene("base/inn").unwrap();
    assert!(!scene.entities.iter().any(|e| e.name == "base/inn/ground"));
    let places = positions(&bundle);
    let towers: Vec<Vec3> = (0..5).map(|i| places[&format!("tower-{i}")]).collect();
    let middle = towers.iter().sum::<Vec3>() / 5.0;
    let flat = |p: Vec3| p.with_y(0.0);
    let asked = Vec3::new(-150.0, 0.0, -120.0);
    assert!(flat(middle).distance(asked) < 12.0, "{middle}");
    let bytes = bundle.read("base/inn#nav").unwrap();
    let (meta, tiles) = bundle.navmesh("base/inn#nav", &bytes).unwrap();
    let mesh = NavMesh::from_tiles(meta, tiles).unwrap();
    for t in &towers {
        let out = (*t - middle).with_y(0.0).normalize();
        let past = *t + out * 10.0;
        let way = mesh.find_path(places["start"], past, Vec3::new(0.3, 0.1, 0.3));
        assert!(way.is_some_and(|p| p.complete), "no level ground at {past}");
    }
    let id = "base/wild#instances";
    let grown = bundle.instance_set(id, &bundle.read(id).unwrap()).unwrap();
    assert!(grown.instances.len() > 500);
    for i in &grown.instances {
        let p = Vec3::from(i.position);
        let off = |t: &Vec3| flat(*t).distance(flat(p));
        assert!(
            off(&middle) > 20.0 && towers.iter().all(|t| off(t) > 10.0),
            "{p} by a tower"
        );
    }
    for (place, says) in [
        (format!("{{use:'castle',plan:{{{plan}}}}}"), "it names none"),
        (
            format!("{{use:'dungeon',plan:{{{on}}}}}"),
            "only a village or a castle",
        ),
    ] {
        let e = cook(&root, &place).expect_err(&place);
        assert!(e.contains("content/inn.ts") && e.contains(says), "{e}");
    }
}

/// The buildings of the place cooked at `root`, each with a way in from
/// where one starts by its own front door alone.
fn walked(root: &std::path::Path) -> Vec<String> {
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let scene = bundle.load_scene("base/inn").unwrap();
    let buildings: Vec<String> = (scene.entities.iter())
        .filter_map(|e| e.name.strip_prefix("base/inn/")?.strip_suffix("/rooms"))
        .map(str::to_owned)
        .collect();
    assert!(
        !(scene.entities.iter()).any(|e| e.name.contains("/hearth-")),
        "rooms are drawn from afar"
    );
    let bytes = bundle.read("base/inn#nav").unwrap();
    let (meta, tiles) = bundle.navmesh("base/inn#nav", &bytes).unwrap();
    let links = bundle.navmesh_links("base/inn#nav", &bytes).unwrap();
    let doors = (scene.entities.iter())
        .filter(|e| e.name.contains("/door-"))
        .count();
    let ids: std::collections::BTreeSet<u32> = links.iter().map(|(id, _)| *id).collect();
    assert_eq!((links.len(), ids.len()), (doors, doors));
    let door = |id: u32| links.iter().find(|(i, _)| *i == id).unwrap().1.clone();
    // Whoever opens doors, but for the one shut below.
    let all = links.iter().cloned().map(|(id, mut l)| {
        l.open = true;
        (id, l)
    });
    let open = NavMesh::from_tiles(meta, tiles)
        .unwrap()
        .with_links(all.collect());

    let bytes = bundle.read("base/inn#spots").unwrap();
    let spots = bundle.table("base/inn#spots", &bytes).unwrap();
    let schema = &spots.schema;
    let at = |name: &str| {
        og_core::Layout::of(schema)
            .range(schema.field_index(name).unwrap())
            .start
    };
    let word = |row: &og_core::table::Row, i: usize| -> [u8; 4] {
        row.bytes[i..i + 4].try_into().unwrap()
    };
    let place = |row: &og_core::table::Row| {
        let axis = |k: usize| f32::from_le_bytes(word(row, at("position") + 4 * k));
        Vec3::new(axis(0), axis(1), axis(2))
    };
    let start = place(spots.rows.iter().find(|r| r.id == "start").unwrap());
    let near = Vec3::new(0.7, 0.5, 0.7);
    for name in &buildings {
        let row = (spots.rows.iter())
            .find(|r| r.id == format!("{name}/room-0-0"))
            .unwrap_or_else(|| panic!("{name} has no room"));
        // Its spots name its own front door: shut it and no way leads in to
        // where one stands beyond it, and the ways to the others stay.
        let link = u32::from_le_bytes(word(row, at("link")));
        let outer = door(link);
        let room = place(row);
        let beyond = if room.distance(outer.start) < room.distance(outer.end) {
            outer.start
        } else {
            outer.end
        };
        let walks = |mesh: &NavMesh| {
            mesh.find_path(start, beyond, near)
                .is_some_and(|p| p.complete)
        };
        assert!(walks(&open), "{name}: no way in");
        let mut shut = open.clone();
        assert!(shut.set_link_open(link, false));
        assert!(!walks(&shut), "{name}: in by another's door {link}");
        let rooms = format!("base/inn#{name}#rooms");
        assert!(
            (bundle.load_scene(&rooms).unwrap().entities.iter())
                .any(|e| e.name.starts_with(&format!("base/inn/{name}/"))),
            "{rooms}"
        );
    }
    buildings
}

/// Whether traffic finds a roadway in the place cooked at `root`.
fn driven(root: &std::path::Path) -> bool {
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let id = og_cook::format::world_semantics_id("base/inn");
    bundle.read(&id).is_ok()
}

#[test]
fn a_street_with_no_lot_for_one_of_its_buildings_is_refused_naming_it() {
    let root = crate::temp::TempDir::new("places-street-small");
    crate::init_project(&root);
    let e = cook(
        &root,
        "{use:'street',plan:{buildings:[{use:'tavern',size:[30,12]},{use:'house'}]}}",
    )
    .expect_err("refused");
    assert!(
        e.contains("content/inn.ts") && e.contains("tavern of 30 by 12 m"),
        "{e}"
    );
}
