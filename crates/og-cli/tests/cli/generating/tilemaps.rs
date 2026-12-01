use super::*;

/// Checked TS cells use the native map compiler, preserve metadata, and
/// invalidate warm outputs when a tracked helper/input changes.
#[test]
fn generated_tilemap_cooks_loads_and_rejects_invalid_grids() {
    let root = TempDir::new("og-generated-map");
    let assets = root.join("assets");
    std::fs::create_dir_all(&assets).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/main.ts"), "export default {};\n").unwrap();
    std::fs::write(root.join("og-project.json"), r#"{"engine":"0.9.0"}"#).unwrap();
    std::fs::write(root.join("project.ts"), "import {defineProject} from '@origingame/engine/author'; export default defineProject({name:'map',id:'map',entry:'src/main.ts'});").unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(root.join("content/tiles.ts"), "import {file} from '@origingame/engine/author';export default file.tileset({tileWidth:8,tileHeight:8,columns:3,rows:1});").unwrap();
    let map = r#"import {file,ref,input} from '@origingame/engine/author';
import {last} from '../lib/grid.ts';
export default file.tilemap({width:3,height:2,tileWidth:8,tileHeight:16,unit:3,
 tilesets:[ref('base/tiles')],layers:[
 {name:'cells',tileset:0,cells:new Uint32Array([input.bytes('assets/cell.bin')[0]+1,0,0x80000003,2,1,last]),z:4,parallax:[0.6,0.8],offset:[1.25,-2.5],opacity:0.75,visible:false,collision:true,colliderLayers:4,colliderMask:3,cellColliders:true,repeatX:true,repeatY:true,lit:false},
 {name:'manual',tileset:0,cells:[3,0,1,2,3,0]}],
 objects:[{name:'门',kind:'door',x:1.5,y:-4.25,width:2.5,height:6,properties:{target:'庭院'}}]});"#;
    std::fs::write(root.join("content/map.ts"), map).unwrap();
    std::fs::create_dir_all(root.join("lib")).unwrap();
    std::fs::write(root.join("lib/grid.ts"), "export const last=3;").unwrap();
    std::fs::write(assets.join("cell.bin"), [0]).unwrap();
    let cook = || {
        og().args(["cook", ".", "--json"])
            .current_dir(&root)
            .output()
            .unwrap()
    };
    let loaded = || {
        og_cook::runtime::Bundle::open(&root.join("cooked"))
            .unwrap()
            .load_tilemap("base/map")
            .unwrap()
    };
    let out = cook();
    assert!(out.status.success(), "{}", text(&out));
    let first = loaded();
    assert_eq!((first.width, first.height), (3, 2));
    assert_eq!(first.tile_size().to_array(), [3.0, 6.0]);
    // Stored cells distinguish tile zero from empty, preserve flips, and
    // catch transposed rows or an accidental second id+1 conversion.
    assert_eq!(first.layers[0].cells, [1, 0, 0x80000003, 2, 1, 3]);
    assert_eq!(first.layers[1].cells, [3, 0, 1, 2, 3, 0]);
    assert_eq!(first.layers[0].z, 4);
    assert_eq!(first.layers[0].parallax.to_array(), [0.6, 0.8]);
    let layer = &first.layers[0];
    assert_eq!(layer.offset.to_array(), [1.25, -2.5]);
    assert_eq!(layer.opacity, 0.75);
    assert!(!layer.visible && !layer.lit);
    assert!(layer.collision && layer.cell_colliders && layer.repeat_x && layer.repeat_y);
    assert_eq!((layer.collider_layers, layer.collider_mask), (4, 3));
    let object = &first.objects[0];
    assert_eq!((&*object.name, &*object.kind), ("门", "door"));
    assert_eq!(
        [object.x, object.y, object.width, object.height],
        [1.5, -4.25, 2.5, 6.0]
    );
    assert_eq!(object.properties, [("target".into(), "庭院".into())]);
    let out = cook();
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(loaded(), first);
    std::fs::write(assets.join("cell.bin"), [2]).unwrap();
    let out = cook();
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(loaded().layers[0].cells, [3, 0, 0x80000003, 2, 1, 3]);
    std::fs::write(root.join("lib/grid.ts"), "export const last=2;").unwrap();
    assert!(cook().status.success());
    assert_eq!(loaded().layers[0].cells, [3, 0, 0x80000003, 2, 1, 2]);
    for orientation in ["orthogonal", "isometric", "staggered", "hex", "hexFlat"] {
        std::fs::write(
            root.join("content/map.ts"),
            map.replace("width:3,", &format!("orientation:'{orientation}',width:3,")),
        )
        .unwrap();
        let out = cook();
        assert!(out.status.success(), "{}", text(&out));
        assert_eq!(loaded().orientation.name(), orientation);
    }
    for (old, new) in [
        ("cells:[3,0,1,2,3,0]", "cells:[3,0,1]"),
        ("name:'manual'", "name:'cells'"),
        ("tileset:0", "tileset:1"),
        ("0x80000003", "0x20000003"),
        ("width:3,height:2", "width:0,height:2"),
        ("width:3,height:2", "width:4294967295,height:4294967295"),
        ("opacity:0.75", "opacity:1.25"),
        ("collision:true", "collision:false"),
        ("ref('base/tiles')", "ref('base/missing')"),
    ] {
        let source = map.replace(old, new);
        assert_ne!(source, map);
        std::fs::write(root.join("content/map.ts"), &source).unwrap();
        let out = cook();
        assert!(
            !out.status.success(),
            "accepted invalid map {source}: {}",
            text(&out)
        );
        assert!(text(&out).contains("content/map.ts"), "{}", text(&out));
    }
    std::fs::remove_file(root.join("content/map.ts")).unwrap();
    std::fs::write(assets.join("map.ogt"), "type tilemap\n---\n").unwrap();
    let out = cook();
    assert!(!out.status.success());
    assert!(
        text(&out).contains("OGT authoring is removed"),
        "{}",
        text(&out)
    );
}
