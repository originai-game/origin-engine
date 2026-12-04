use super::*;

/// Checked tileset data, cross-module atlas references and embedded imported
/// tilesets retain their meaning through bundle loading and world snapshots.
#[test]
fn typed_tilesets_preserve_shapes_animation_terrain_and_import_bindings() {
    use og_tilemap::{Collision, Filter, TilemapAsset, Tileset, TilesetRef};
    let root = crate::temp::TempDir::new("typed-tileset");
    crate::init_project(&root);
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "project.ts",
        "import {defineProject} from '@origingame/engine/author';export default defineProject({name:'tiles',id:'tiles',entry:'src/main.ts',modules:[{id:'north',root:'modules/north',dependsOn:['base']}]});",
    );
    std::fs::create_dir_all(root.join("assets")).unwrap();
    image::RgbaImage::from_pixel(53, 31, image::Rgba([17, 83, 149, 255]))
        .save(root.join("assets/atlas.png"))
        .unwrap();
    crate::declare_import(&root, "atlas", "texture", "assets/atlas.png");
    write("modules/north/lib/timing.ts", "export const hold=0.375;");
    let declaration = "import {file,ref} from '@origingame/engine/author';\nimport {hold} from '../lib/timing.ts';\nexport default file.tileset({texture:ref('base/atlas'),tileWidth:7,tileHeight:11,columns:3,rows:2,margin:2,spacing:1,filter:'linear',conform:{kind:'off'},tiles:{0:{collision:{kind:'rect',x:-1,y:0,w:9,h:11}},2:{collision:{kind:'rect',x:1,y:3,w:4,h:5},polygons:[[[-2,1],[3,2],[1,9]]],animation:{frames:[4,1],durations:[0.125,hold]}}},terrains:[{name:'泥😀',mode:'blob47',default:5,edgeFilled:false,rules:{0:1,7:4}},{name:'edges',mode:'bitmask16',default:2,rules:{9:3}}]});";
    write("modules/north/content/tiles.ts", declaration);
    write(
        "modules/north/assets/map.tmj",
        r#"{"type":"map","orientation":"orthogonal","width":2,"height":1,"tilewidth":7,"tileheight":11,"tilesets":[{"firstgid":1,"source":"external.tsx"},{"firstgid":10,"name":"内蔵","image":"atlas.png","tilewidth":7,"tileheight":11,"columns":3,"tilecount":6,"margin":2,"spacing":1,"tiles":[{"id":1,"properties":[{"name":"solid","type":"bool","value":true}],"animation":[{"tileid":4,"duration":125},{"tileid":2,"duration":375}]}]}],"layers":[{"type":"tilelayer","name":"outside","width":2,"height":1,"data":[1,3]},{"type":"tilelayer","name":"inside","width":2,"height":1,"data":[11,10]}]}"#,
    );
    write(
        "modules/north/content/map.ts",
        "import {file,ref} from '@origingame/engine/author';export default file.import({kind:'tilemap',source:'assets/map.tmj',tilesets:{'external.tsx':ref('north/tiles')},textures:{'atlas.png':ref('base/atlas')}});",
    );
    let options = CookOptions::default();
    let mut previous = None;
    for _ in 0..2 {
        let report = cook_project(&root, &options).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let b = Bundle::open(&root.join("cooked")).unwrap();
        let bytes = b.read("north/tiles").unwrap();
        if let Some(old) = previous {
            assert_eq!(
                old,
                bytes.to_vec(),
                "a warm cook changed native tileset bytes"
            );
        }
        previous = Some(bytes.to_vec());
        let t = b.tileset("north/tiles", &bytes).unwrap();
        assert_eq!(
            (t.texture.as_str(), t.filter),
            ("base/atlas", Filter::Linear)
        );
        assert_eq!(
            (
                t.tile_width,
                t.tile_height,
                t.columns,
                t.rows,
                t.margin,
                t.spacing
            ),
            (7, 11, 3, 2, 2, 1)
        );
        assert_eq!(t.collision(0), Some(Collision::Full));
        assert_eq!(
            t.collision(2),
            Some(Collision::Rect {
                x: 1.0,
                y: 3.0,
                w: 4.0,
                h: 5.0
            })
        );
        assert_eq!(
            t.tiles[&2].polygons,
            [[[-2.0, 1.0], [3.0, 2.0], [1.0, 9.0]]]
        );
        let anim = t.tiles[&2].anim.as_ref().unwrap();
        assert_eq!(anim.frames, [4, 1]);
        assert_eq!(anim.durations, [0.125, 0.375]);
        assert_eq!(
            (
                t.terrains[0].name.as_str(),
                t.terrains[0].default,
                t.terrains[0].edge_filled
            ),
            ("泥😀", 5, false)
        );
        assert_eq!(t.terrains[0].rules, BTreeMap::from([(0, 1), (7, 4)]));
        assert_eq!(t.terrains[1].rules, BTreeMap::from([(9, 3)]));
        let mut native = Vec::new();
        t.encode(&mut native);
        assert_eq!(Tileset::decode(&native).unwrap(), t);
        for end in 0..native.len() {
            assert!(
                Tileset::decode(&native[..end]).is_err(),
                "accepted truncated tileset at {end}"
            );
        }
        native.push(0);
        assert!(Tileset::decode(&native).is_err());
        let map = b.load_tilemap("north/map").unwrap();
        assert!(matches!(&map.tilesets[0], TilesetRef::Asset(id) if id=="north/tiles"));
        let TilesetRef::Embedded(embedded) = &map.tilesets[1] else {
            panic!("missing embedded tileset")
        };
        assert_eq!(
            (embedded.texture.as_str(), embedded.columns, embedded.rows),
            ("base/atlas", 3, 2)
        );
        assert_eq!(embedded.collision(1), Some(Collision::Full));
        assert_eq!(embedded.tiles[&1].anim.as_ref().unwrap().frames, [4, 2]);
        assert_eq!(
            embedded.tiles[&1].anim.as_ref().unwrap().durations,
            [0.125, 0.375]
        );
        assert_eq!(map.layers[0].cells, [1, 3]);
        assert_eq!(map.layers[1].cells, [2, 1]);
        let mut snapshot = Vec::new();
        map.encode(&mut snapshot);
        assert_eq!(TilemapAsset::decode(&snapshot).unwrap(), map);
    }
    write("modules/north/lib/timing.ts", "export const hold=0.625;");
    assert!(cook_project(&root, &options).unwrap().ok());
    assert_eq!(
        Bundle::open(&root.join("cooked"))
            .unwrap()
            .load_tileset("north/tiles")
            .unwrap()
            .tiles[&2]
            .anim
            .as_ref()
            .unwrap()
            .durations,
        [0.125, 0.625]
    );
    for (from, to, expected) in [
        ("frames:[4,1]", "frames:[6,1]", "names tile 6"),
        ("durations:[0.125,hold]", "durations:[hold]", "duration"),
        ("0:1,7:4", "0:1,2:4", "mask"),
        ("base/atlas", "base/missing", "base/missing"),
    ] {
        write(
            "modules/north/content/tiles.ts",
            &declaration.replace(from, to),
        );
        let error = match cook_project(&root, &options) {
            Err(e) => e.to_string(),
            Ok(report) => format!("{:?}", report.errors()),
        };
        assert!(error.contains(expected), "{error}");
        assert!(error.contains("content/tiles.ts:3"), "{error}");
    }
    write("modules/north/content/tiles.ts", declaration);
    crate::declare_import(
        &root.join("modules/north"),
        "map",
        "tilemap",
        "assets/map.tmj",
    );
    let error = cook_project(&root, &options).err().unwrap().to_string();
    assert!(error.contains("external.tsx"), "{error}");
    std::fs::remove_file(root.join("modules/north/content/map.ts")).unwrap();
    std::fs::remove_file(root.join("modules/north/assets/map.tmj")).unwrap();
    write("assets/old.ogt", "type tileset\n---\n");
    assert!(
        !cook_project(&root, &options).unwrap().ok(),
        "old tileset author parser accepted input"
    );
    std::fs::remove_file(root.join("assets/old.ogt")).unwrap();
    write(
        "project.ts",
        &std::fs::read_to_string(root.join("project.ts"))
            .unwrap()
            .replace("name:'tiles'", "name:'Tiles',look:{$ogRef:'base/look'}"),
    );
    write(
        "content/look.ts",
        "import {file} from '@origingame/engine/author'; export default file.look({ArtPixels:{unit:2}, ArtPalette:{maxColors:64,rampSteps:6}});",
    );
    for (conform, expected) in [("kind:'off'", (7, 11)), ("kind:'size',size:4", (3, 4))] {
        let source = declaration.replace("kind:'off'", conform);
        write("modules/north/content/tiles.ts", &source);
        for _ in 0..2 {
            let report = cook_project(&root, &options).unwrap();
            assert!(report.ok(), "{:?}", report.errors());
            let t = Bundle::open(&root.join("cooked"))
                .unwrap()
                .load_tileset("north/tiles")
                .unwrap();
            assert_eq!((t.tile_width, t.tile_height), expected);
            assert_eq!(t.collision(0), Some(Collision::Full));
            assert_eq!(t.tiles[&2].anim.as_ref().unwrap().durations, [0.125, 0.625]);
            if expected == (3, 4) {
                assert!(
                    Bundle::open(&root.join("cooked"))
                        .unwrap()
                        .read("base/atlas#index")
                        .is_ok(),
                    "palette conformance must retain the derived index texture"
                );
            }
            assert_eq!(
                std::fs::read_to_string(root.join("modules/north/content/tiles.ts")).unwrap(),
                source,
                "conformance changed author source"
            );
        }
    }
}

/// A tile set's tiles conform to `ArtPixels.unit` texels per metre of the
/// width its map draws a tile (the map's `unit`), the same whichever of a
/// flipbook and a tile set cutting its texture alike sorts first.
#[test]
fn conformed_tiles_take_the_contract_density_at_their_maps_unit() {
    for (sheet, tiles) in [("a_sheet", "z_tiles"), ("z_sheet", "a_tiles")] {
        let root = crate::temp::TempDir::new("tile-density");
        crate::init_project(&root);
        let write = |file: &str, text: &str| {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write(
            "project.ts",
            "import {defineProject} from '@origingame/engine/author';export default defineProject({name:'Tiles',id:'tiles',entry:'src/main.ts',look:{$ogRef:'base/look'}});",
        );
        write(
            "content/look.ts",
            "import {file} from '@origingame/engine/author'; export default file.look({ArtPixels:{unit:2}});",
        );
        std::fs::create_dir_all(root.join("assets")).unwrap();
        image::RgbaImage::from_fn(64, 16, |x, _| {
            image::Rgba(if x < 32 {
                [40, 160, 60, 255]
            } else {
                [120, 70, 40, 255]
            })
        })
        .save(root.join("assets/ground.png"))
        .unwrap();
        crate::declare_import(&root, "ground", "texture", "assets/ground.png");
        write(
            &format!("content/{sheet}.ts"),
            "import {file,ref} from '@origingame/engine/author';export default file.flipbook({texture:ref('base/ground'),grid:{size:[64,16]}});",
        );
        write(
            &format!("content/{tiles}.ts"),
            "import {file,ref} from '@origingame/engine/author';export default file.tileset({texture:ref('base/ground'),tileWidth:64,tileHeight:16,columns:1,rows:1});",
        );
        write(
            "content/map.ts",
            &format!(
                "import {{file,ref}} from '@origingame/engine/author';export default file.tilemap({{width:2,height:1,tileWidth:64,tileHeight:16,unit:8,tilesets:[ref('base/{tiles}')],layers:[{{name:'ground',tileset:0,cells:[1,1]}}]}});"
            ),
        );
        let report = cook_project(&root, &CookOptions::default()).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let t = Bundle::open(&root.join("cooked"))
            .unwrap()
            .load_tileset(&format!("base/{tiles}"))
            .unwrap();
        // 2 texels a metre over an 8 m tile, 4:1.
        assert_eq!(
            (t.tile_width, t.tile_height),
            (16, 4),
            "{sheet} and {tiles}"
        );
    }
    // A tile set reading a flip book's packed #sheet, one frame of two
    // tiles, conforms the same.
    let root = crate::temp::TempDir::new("tile-density-sheet");
    crate::init_project(&root);
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "project.ts",
        "import {defineProject} from '@origingame/engine/author';export default defineProject({name:'Tiles',id:'tiles',entry:'src/main.ts',look:{$ogRef:'base/look'}});",
    );
    write(
        "content/look.ts",
        "import {file} from '@origingame/engine/author'; export default file.look({ArtPixels:{unit:2}});",
    );
    std::fs::create_dir_all(root.join("assets")).unwrap();
    image::RgbaImage::from_fn(64, 16, |x, _| {
        image::Rgba(if x < 32 {
            [40, 160, 60, 255]
        } else {
            [120, 70, 40, 255]
        })
    })
    .save(root.join("assets/ground.png"))
    .unwrap();
    write(
        "content/sheet.ts",
        "import {file} from '@origingame/engine/author';export default file.flipbook({sources:[{source:'assets/ground.png',clip:'tiles'}],padding:0});",
    );
    write(
        "content/tiles.ts",
        "import {file,ref} from '@origingame/engine/author';export default file.tileset({texture:ref('base/sheet#sheet'),tileWidth:32,tileHeight:16,columns:2,rows:1});",
    );
    write(
        "content/map.ts",
        "import {file,ref} from '@origingame/engine/author';export default file.tilemap({width:2,height:1,tileWidth:32,tileHeight:16,unit:8,tilesets:[ref('base/tiles')],layers:[{name:'ground',tileset:0,cells:[1,2]}]});",
    );
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let b = Bundle::open(&root.join("cooked")).unwrap();
    let t = b.load_tileset("base/tiles").unwrap();
    // 2 texels a metre over an 8 m tile, 2:1; the frame spans both tiles.
    assert_eq!((t.tile_width, t.tile_height), (16, 8));
    let sheet = og_anim::cooked::BundleAnim::load_flipbook(&b, "base/sheet").unwrap();
    assert_eq!((sheet.size, sheet.frames[0].rect), ([32, 8], [0, 0, 32, 8]));
}
