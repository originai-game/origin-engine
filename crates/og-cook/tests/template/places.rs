use super::*;
use og_ai::nav::{NavMesh, cooked::BundleNav};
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
        ..Default::default()
    };
    let report = cook_project(root, &options).map_err(|e| e.to_string())?;
    match report.ok() {
        true => Ok(()),
        false => Err(format!("{:?}", report.errors())),
    }
}

/// Each use, by nothing but its name, is a building one can play in: a lit,
/// furnished scene, a navmesh and spots a body walks to from its start.
#[test]
fn a_place_is_whole_from_its_use_alone() {
    let root = crate::temp::TempDir::new("places");
    crate::init_project(&root);
    for (use_, goals) in [
        (
            "tavern",
            &["counter-1", "stool-1", "hearth-1", "stove-1", "bed-5"][..],
        ),
        ("house", &["chair-1", "hearth-1", "stove-1", "bed-1"]),
        ("shop", &["counter-1"]),
    ] {
        for seed in 0..4 {
            cook(&root, &format!("{{use:'{use_}',seed:{seed}}}"))
                .unwrap_or_else(|e| panic!("{use_} {seed}: {e}"));
        }
        let bundle = Bundle::open(&root.join("cooked")).unwrap();
        let scene = bundle.load_scene("base/inn").unwrap();
        for thing in goals {
            let name = format!("base/inn/{thing}");
            assert!(
                scene.entities.iter().any(|e| e.name == name),
                "{use_}: {name}"
            );
        }
        let bytes = bundle.read("base/inn#nav").unwrap();
        let (meta, tiles) = bundle.navmesh("base/inn#nav", &bytes).unwrap();
        let links = bundle.navmesh_links("base/inn#nav", &bytes).unwrap();
        assert!(links.iter().all(|(_, l)| l.open), "its doors stand open");
        let mesh = NavMesh::from_tiles(meta, tiles).unwrap().with_links(links);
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
            let path = mesh.find_path(place("start"), place(spot), Vec3::new(0.7, 0.5, 0.7));
            assert!(path.is_some_and(|p| p.complete), "{use_}: no way to {spot}");
        }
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
