use super::*;

/// The public offline executor: dependencies and parameters invalidate a
/// content key, moving a project does not, and ambient authority is absent.
#[test]
fn script_tracks_its_closed_inputs_and_rejects_ambient_authority() {
    let root = TempDir::new("og-script");
    let run = |name: &str, params: &str| {
        og().args([
            "process",
            "script",
            name,
            "--params",
            params,
            "--input",
            "bytes=input.bin",
            "--json",
        ])
        .current_dir(&root)
        .output()
        .unwrap()
    };
    let value = |out: &Output| -> serde_json::Value {
        assert!(out.status.success(), "{}", text(out));
        terminal_json(out)
    };
    std::fs::write(root.join("input.bin"), [7, 11]).unwrap();
    std::fs::write(root.join("shape.ts"), "export const offset: number = 3;\n").unwrap();
    std::fs::write(root.join("main.ts"), r#"
        import {offset} from './shape.ts';
        export default ({params, inputs}: {params: {scale: number}; inputs: Record<string, number[]>}) =>
            new Float32Array([offset * params.scale, inputs.bytes[1], Math.sin(0.7), 2 ** 0.3]);
    "#).unwrap();
    let first = value(&run("main.ts", "{\"scale\":2}"));
    assert_eq!(first["data"][0], 6.0);
    assert_eq!(first["data"][1], 11.0);
    assert_eq!(first, value(&run("main.ts", "{\"scale\":2}")));
    assert_eq!(first, value(&run("main.ts", "{\"scale\":2.0}")));
    assert_ne!(first["key"], value(&run("main.ts", "{\"scale\":4}"))["key"]);
    std::fs::write(root.join("shape.ts"), "export const offset: number = 5;\n").unwrap();
    let changed = value(&run("main.ts", "{\"scale\":2}"));
    assert_ne!(first["key"], changed["key"]);
    assert_eq!(changed["data"][0], 10.0);
    std::fs::write(root.join("input.bin"), [7, 13]).unwrap();
    let input = value(&run("main.ts", "{\"scale\":2}"));
    assert_ne!(changed["key"], input["key"]);
    assert_eq!(input["data"][1], 13.0);
    let moved = TempDir::new("og-script-moved");
    for file in ["main.ts", "shape.ts", "input.bin"] {
        std::fs::copy(root.join(file), moved.join(file)).unwrap();
    }
    let output = og()
        .args([
            "process",
            "script",
            "main.ts",
            "--params",
            "{\"scale\":2}",
            "--input",
            "bytes=input.bin",
            "--json",
        ])
        .current_dir(&moved)
        .output()
        .unwrap();
    assert_eq!(input, value(&output));

    // Type declarations have no executable dependency in the cook realm.
    std::fs::write(
        root.join("types.d.ts"),
        "export interface Point { x: number }\n",
    )
    .unwrap();
    std::fs::write(root.join("data.ts"), r#"
        import type {Point} from './types.d.ts';
        export default () => {
            const point: Point = {x: 7};
            const shared = {x: point.x};
            const record = Object.assign(Object.create(null), {z: null, a: false});
            return {second: shared, first: shared, record, samples: new Float32Array([3, -7, 11]).subarray(1)};
        };
    "#).unwrap();
    let data = value(&run("data.ts", "{}"));
    assert_eq!(
        data["data"],
        serde_json::json!({
            "first": {"x": 7}, "second": {"x": 7},
            "record": {"a": false, "z": null}, "samples": [-7, 11]
        })
    );
    std::fs::remove_file(root.join("types.d.ts")).unwrap();
    assert_eq!(data, value(&run("data.ts", "{}")));

    std::fs::write(root.join("mechanisms.ts"), r#"
        import {procgen} from '@origingame/engine/generate';
        export default () => {
            const h = procgen.heightmap({columns: 3, rows: 2, size: {x: 11, y: 7}}, new Float32Array([117, 119, 123, 127, 131, 137]));
            const w = procgen.wfc({width: 3, height: 1, tiles: [
                {weight: 1, up: 0, right: 1, down: 0, left: 2, rotations: false},
                {weight: 1, up: 0, right: 2, down: 0, left: 1, rotations: false},
            ], fixed: [{x: 0, y: 0, tile: 0, quarterTurns: 0}]});
            if (!h.ok || !w.ok) throw new Error('mechanism refused');
            if (!(h.value.heights instanceof Float32Array) || !(w.value.tiles instanceof Uint32Array)) throw new Error('lost typed buffers');
            return {heights: h.value.heights.subarray(1, 5), tiles: w.value.tiles};
        };
    "#).unwrap();
    let mechanisms = value(&run("mechanisms.ts", "{}"));
    assert_eq!(
        mechanisms["data"]["heights"],
        serde_json::json!([119, 123, 127, 131])
    );
    assert_eq!(mechanisms["data"]["tiles"], serde_json::json!([0, 1, 0]));

    std::fs::write(root.join("channels.ts"), r#"
        import {procgen} from '@origingame/engine/generate';
        export default () => {
            const heights = Float32Array.from({length:15}, (_, i) => 100+i);
            const preserve = new Float32Array(15);
            preserve[7] = 0.5; preserve[8] = 1;
            const line = {points:[{x:-4,y:80,z:0},{x:4,y:72,z:0}],width:4,depth:2,river:true};
            const desc = (lines) => ({columns:5, rows:3, size:{x:8,y:4},
                stages:[{kind:'channels', lines}, {kind:'preserve', border:1}]});
            const result = procgen.heightmap(desc([line]), heights, preserve);
            if (!result.ok) throw new Error(result.reason);
            const rising = procgen.heightmap(desc([{...line,points:[{x:0,y:0,z:0},{x:1,y:1,z:0}]}]), heights, preserve);
            const malformed = procgen.heightmap(desc([line]), heights, new Float32Array(14));
            return {heights:result.value.heights, length:result.value.riverLength, rising:rising.ok, malformed:malformed.ok};
        };
    "#).unwrap();
    let channels = value(&run("channels.ts", "{}"));
    assert_eq!(
        channels["data"]["heights"],
        serde_json::json!([
            100, 101, 102, 103, 104, 105, 76, 90.5, 108, 109, 110, 111, 112, 113, 114
        ])
    );
    assert_eq!(channels["data"]["length"], 8);
    assert_eq!(channels["data"]["rising"], false);
    assert_eq!(channels["data"]["malformed"], false);

    std::fs::write(root.join("constraints.ts"), r#"
        import {procgen} from '@origingame/engine/generate';
        export default () => {
            const require = (v, message) => {if (!v) throw new Error(message)};
            const tiles = [0,1].map(() => ({weight:1,up:0,right:0,down:0,left:0,rotations:false}));
            const w = procgen.wfc({width:2,height:2,tiles,allowed:[[1],[0],[0,1],[1]]});
            require(w.ok && w.value.tiles[0] === 1 && w.value.tiles[1] === 0 && w.value.tiles[3] === 1, 'allowed WFC domains');
            require(!procgen.wfc({width:2,height:2,tiles,allowed:[[1],[0],[0,1],[1]],fixed:[{x:0,y:0,tile:0}]}).ok, 'conflicting fixed cell must fail');
            require(!procgen.wfc({width:1,height:1,tiles,allowed:[[]]}).ok, 'empty domain must fail');
            const polygon = (x0,y0,x1,y1) => [{x:x0,y:y0},{x:x1,y:y0},{x:x1,y:y1},{x:x0,y:y1}];
            const retained = [{x:.5,y:.5},{x:6,y:.5}];
            const p = procgen.poissonDisk({seed:13,width:8,height:6,radius:.7,region:polygon(.25,.25,7.75,5.75),holes:[polygon(.5,2,1.5,3)],points:retained,columns:4,rows:1,density:new Float32Array([1,0,1,1]),radii:new Float32Array([.7,1,1.4,2]),maxPoints:100});
            require(p.ok && p.value.length > 5, 'constrained Poisson must place points');
            require(p.value.slice(0,2).every((p,i) => p.x === retained[i].x && p.y === retained[i].y), 'retained point ordering');
            const radius = p => [.7,1,1.4,2][Math.min(3,Math.floor(p.x/2))];
            for (let i=0;i<p.value.length;i++) {
                const a = p.value[i];
                require(a.x>=.25 && a.x<7.75 && a.y>=.25 && a.y<5.75 && !(a.x>=2 && a.x<4) && !(a.x>=.5 && a.x<1.5 && a.y>=2 && a.y<3), 'region, hole and density must constrain samples');
                for(let j=0;j<i;j++) {const b=p.value[j]; require(Math.hypot(a.x-b.x,a.y-b.y)+1e-6>=Math.max(radius(a),radius(b)), 'symmetric variable separation');}
            }
            require(!procgen.poissonDisk({width:8,height:6,radius:1,points:[{x:1,y:1},{x:1.1,y:1}]}).ok, 'overlapping retained points must fail');
            const mask = Uint8Array.from({length:14*9}, (_,i) => i%14===7 && Math.floor(i/14)!==5 ? 0 : 1);
            const rooms = [{x:1,y:1,width:2,height:2},{x:10,y:1,width:2,height:3}];
            const b = procgen.bsp({seed:5,width:14,height:9,minRoom:2,maxRoom:3,depth:2,padding:1,corridor:1,mask,rooms});
            require(b.ok && rooms.every((r,i) => Object.entries(r).every(([k,v]) => b.value.rooms[i][k]===v)), 'BSP retained rooms');
            require(b.value.cells.every((v,i) => !v || mask[i]), 'BSP must not carve exclusions');
            const floor = Array.from(b.value.cells).findIndex(v=>v!==0), seen=new Set([floor]), queue=[floor];
            for(let k=0;k<queue.length;k++) {const i=queue[k]; for(const j of [i-14,i+14,...(i%14 ? [i-1]:[]),...(i%14<13 ? [i+1]:[])]) if(j>=0 && j<126 && b.value.cells[j] && !seen.has(j)){seen.add(j);queue.push(j);}}
            require(seen.size===b.value.cells.reduce((n,v)=>n+Number(v!==0),0), 'every BSP floor must remain connected');
            mask[5*14+7]=0;
            require(!procgen.bsp({width:14,height:9,minRoom:2,maxRoom:3,depth:2,padding:1,corridor:1,mask,rooms}).ok, 'disconnected mask must fail');
            const f = procgen.fracture({positions:new Float32Array([0,0,0,2,0,0,0,2,0,0,0,2]),indices:new Uint32Array([0,2,1,0,1,3,0,3,2,1,2,3]),sites:[{x:.2,y:.2,z:.2},{x:1,y:.2,z:.2}]});
            require(f.ok && f.value.pieces.length===2 && Math.abs(f.value.pieces.reduce((n,p)=>n+p.volume,0)-4/3)<1e-5, 'authored fracture sites must partition the original volume');
            const sites = [{x:3,y:0,z:0},{x:0,y:4,z:3}];
            const flat = procgen.worley(0,0,0,0,false,sites).value, solid=procgen.worley(0,0,0,0,true,sites).value;
            require(flat.x===3 && flat.y===4 && solid.x===3 && solid.y===5, 'authored Worley distances must use declared dimensions');
            const path=[{x:-2,y:0,z:1},{x:-1,y:2,z:1},{x:1,y:3,z:-1}];
            const plant=procgen.plant({levels:0,path,levelsSpec:[{segments:4}],leaves:{count:1,start:.5,end:.5,sizeVariance:0},leafMesh:{positions:new Float32Array([0,0,0,1,0,0,0,1,0]),uvs:new Float32Array([0,0,1,0,0,1]),colors:new Float32Array([1,1,1,.25,1,1,1,.5,1,1,1,.75])}});
            require(plant.ok && plant.value.leafCount===1 && plant.value.leaves.indices.length===3, 'custom foliage must replace the primitive');
            // The trunk's foot adds a ring under the ground and one above the first centre.
            for(let ring=0;ring<3;ring++) for(let axis=0;axis<3;axis++) {
                let centre=0;for(let v=0;v<4;v++)centre+=plant.value.wood.positions[([1,3,4][ring]*5+v)*3+axis]/4;
                require(Math.abs(centre-path[ring][['x','y','z'][axis]])<1e-5,'authored trunk ring centre');
            }
            require(plant.value.leaves.colors[3]===.25 && plant.value.leaves.colors[7]===.5 && plant.value.leaves.colors[11]===.75, 'custom foliage alpha must survive');
            return {verified:true};
        };
    "#).unwrap();
    assert_eq!(
        value(&run("constraints.ts", "{}"))["data"]["verified"],
        true
    );

    let exported = og()
        .args([
            "process",
            "script",
            "mechanisms.ts",
            "--out",
            "out/nested/result.json",
            "--json",
        ])
        .current_dir(&root)
        .output()
        .unwrap();
    assert_eq!(value(&exported)["data"], serde_json::Value::Null);
    let published = std::fs::read(root.join("out/nested/result.json")).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&published).unwrap(),
        mechanisms["data"]
    );

    for code in [
        "export default () => Date.now()",
        "export default () => Math.random()",
        "export default () => fetch('https://example.invalid')",
        "export default () => process.env.HOME",
        "import fs from 'node:fs'; export default () => fs.readFileSync('/etc/passwd')",
        "export default () => (()=>{}).constructor('return 1')()",
        "export default () => eval('2 ** 0.3')",
        "export default async () => [1]",
        "export default () => [Infinity]",
        "export default () => ({nested: {missing: undefined}})",
        "export default () => [undefined]",
        "export default () => ({nested: () => 1})",
        "export default () => ({nested: Symbol('lost')})",
        "export default () => ({nested: 1n})",
        "export default () => ({nested: new Map([['lost', 7]])})",
        "export default () => ({nested: new Set([7])})",
        "export default () => ({nested: new (class {x = 7})()})",
        "export default () => ({nested: Promise.resolve(7)})",
        "export default () => ({nested: new DataView(new ArrayBuffer(8))})",
        "export default () => new (class extends Float32Array {})([7])",
        "export default () => Object.assign(new Float32Array([7]), {lost: 11})",
        "export default () => ({nested: {[Symbol('lost')]: 7}})",
        "export default () => ({nested: {get x() {return 7}}})",
        "export default () => ({nested: {toJSON() {return 7}}})",
        "export default () => ({nested: Object.defineProperty({}, 'lost', {value: 7})})",
        "export default () => {const a = {}; a.self = a; return a}",
        "export default () => Array(2)",
        "export default () => Object.assign([7], {lost: 11})",
        "export default () => {if (false) import('./shape.ts'); return 7}",
        "await Promise.resolve(); export default () => 7",
        "for await (const x of []) {} export default () => 7",
        "export default () => { while (true) {} }",
    ] {
        std::fs::write(root.join("denied.ts"), code).unwrap();
        let out = run("denied.ts", "{}");
        assert!(
            !out.status.success(),
            "accepted forbidden generator {code}: {}",
            text(&out)
        );
        let error = terminal_json(&out);
        assert_eq!(error["ok"], false, "partial result for {code}: {error}");
        assert!(
            error.get("data").is_none(),
            "partial result for {code}: {error}"
        );
        assert!(
            error.get("key").is_none(),
            "partial result for {code}: {error}"
        );
    }
    std::fs::write(
        root.join("denied.ts"),
        "export default () => ({nested: {missing: undefined}})",
    )
    .unwrap();
    assert!(
        terminal_json(&run("denied.ts", "{}"))["error"]["message"]
            .as_str()
            .unwrap()
            .contains("denied.ts: Error: $[\"nested\"][\"missing\"]")
    );
    std::fs::write(
        root.join("denied.ts"),
        "// source position\nexport default () => import('./shape.ts')",
    )
    .unwrap();
    assert!(text(&run("denied.ts", "{}")).contains("denied.ts:2:22: dynamic import"));
    let refused = og()
        .args([
            "process",
            "script",
            "denied.ts",
            "--out",
            "out/nested/result.json",
            "--json",
        ])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(!refused.status.success());
    assert_eq!(
        std::fs::read(root.join("out/nested/result.json")).unwrap(),
        published
    );
    let out = run("../outside.ts", "{}");
    assert!(!out.status.success());
    assert!(text(&out).contains("leaves its input root"));

    // A descriptor is evaluated, never called, in the same closed realm.
    use og_cook::cook::generator::{Program, Spec};
    let authored = "import {offset} from './shape.ts'; globalThis.count = (globalThis.count ?? 0) + 1; export default {offset, count: globalThis.count, samples: new Float32Array([3, -7])};";
    std::fs::write(root.join("value.ts"), authored).unwrap();
    let first = Program::prepare_value(&root, "value.ts").unwrap();
    let expected = serde_json::json!({"offset": 5, "count": 1, "samples": [3, -7]});
    assert_eq!(first.run().unwrap(), expected);
    assert_eq!(first.run().unwrap(), expected);
    std::fs::write(root.join("other.ts"), authored).unwrap();
    assert_eq!(
        Program::prepare_value(&root, "other.ts")
            .unwrap()
            .run()
            .unwrap(),
        expected
    );
    std::fs::copy(root.join("value.ts"), moved.join("value.ts")).unwrap();
    assert_eq!(
        first.key,
        Program::prepare_value(&moved, "value.ts").unwrap().key
    );
    std::fs::write(root.join("shape.ts"), "export const offset = 19;").unwrap();
    let changed = Program::prepare_value(&root, "value.ts").unwrap();
    assert_ne!(first.key, changed.key);
    assert_eq!(changed.run().unwrap()["offset"], 19);

    // Warming the callable cache must not let a function pass as source data.
    std::fs::write(root.join("call.ts"), "export default () => ({x: 7});").unwrap();
    let callable = Program::prepare(
        &root,
        "",
        &Spec {
            script: "call.ts".into(),
            params: serde_json::json!({}),
            seed: 0,
            inputs: Default::default(),
        },
    )
    .unwrap();
    assert_eq!(callable.run().unwrap(), serde_json::json!({"x": 7}));
    let data = Program::prepare_value(&root, "call.ts").unwrap();
    assert_ne!(callable.key, data.key);
    assert!(data.run().is_err());
}

/// Author streams use the engine sequence without shared draw state, including
/// forks, helper imports, separate realms and warm action-cache results.
#[test]
fn author_rng_is_explicit_and_independent() {
    use og_cook::cook::generator::Program;
    use serde_json::json;
    let root = TempDir::new("og-author-rng");
    std::fs::write(root.join("helper.ts"), "import {rng as create} from '@origingame/engine/author'; export const first = (seed: number) => create(seed).next();").unwrap();
    let source = r#"
        import * as og from '@origingame/engine/author';
        import {first} from './helper.ts';
        const parent = og.rng(42);
        const before = parent.fork('区域🦊');
        const one = parent.next();
        const childOne = before.next();
        const after = parent.fork('区域🦊');
        export default {
            seed: parent.seed,
            draws: [one, parent.next(), parent.next()],
            fork: [before.seed, childOne, before.next(), after.next(), after.next()],
            other: parent.fork('other').next(),
            independent: first(42),
            zero: first(0),
            max: first(4294967295),
            maxSeed: og.rng(4294967295).seed,
        };
    "#;
    std::fs::write(root.join("first.ts"), source).unwrap();
    std::fs::write(root.join("second.ts"), source).unwrap();
    let first = Program::prepare_value(&root, "first.ts").unwrap();
    let second = Program::prepare_value(&root, "second.ts").unwrap();
    // Main stream values are the existing Web substrate vectors; fork values
    // were independently computed with UTF-16 units, not UTF-8 or codepoints.
    let expected = json!({
        "seed": 42,
        "draws": [0.09396462352015078, 0.5757808552589267, 0.19534794357605278],
        "fork": [2981131337_u32, 0.7657625777646899, 0.4455386148765683,
            0.7657625777646899, 0.4455386148765683],
        "other": 0.7984659534413368,
        "independent": 0.09396462352015078,
        "zero": 0.479614513926208,
        "max": 0.3764090109616518,
        "maxSeed": 4294967295_u32,
    });
    std::thread::scope(|scope| {
        let a = scope.spawn(|| first.run().unwrap());
        let b = scope.spawn(|| second.run().unwrap());
        assert_eq!(a.join().unwrap(), expected);
        assert_eq!(b.join().unwrap(), expected);
    });
    assert_eq!(first.run().unwrap(), expected);

    for expression in [
        "rng()",
        "rng(-1)",
        "rng(4294967296)",
        "rng(0.25)",
        "rng(NaN)",
        "rng(Infinity)",
        "rng('42')",
        "rng(null)",
        "rng(true)",
        "rng(42).fork(7)",
        "rng(42)",
        "Math.random()",
    ] {
        std::fs::write(
            root.join("invalid.ts"),
            format!(
                "import {{rng}} from '@origingame/engine/author'; export default {expression};"
            ),
        )
        .unwrap();
        assert!(
            Program::prepare_value(&root, "invalid.ts")
                .unwrap()
                .run()
                .is_err(),
            "accepted {expression}"
        );
    }
    // A TS assertion cannot bypass the numeric check above. The declaration
    // separately catches missing/non-number seeds, wrong labels and mutation.
    std::fs::write(
        root.join("contract.ts"),
        format!(
            r#"
        import {{rng, type Rng}} from {};
        const stream: Rng = rng(42).fork('区域🦊');
        const value: number = stream.next();
        const seed: number = stream.seed;
        // @ts-expect-error A seed is mandatory.
        rng();
        // @ts-expect-error No string coercion.
        rng('42');
        // @ts-expect-error Labels are strings.
        stream.fork(7);
        // @ts-expect-error The seed is immutable.
        stream.seed = 7;
        // @ts-expect-error The draw operation is immutable.
        stream.next = () => 0;
    "#,
            json!(repo().join("packages/engine/src/author.js"))
        ),
    )
    .unwrap();
    let check = Command::new("tsrs")
        .args([
            "--ignoreConfig",
            "--strict",
            "--skipLibCheck",
            "--noEmit",
            "--target",
            "esnext",
            "--module",
            "esnext",
            "--moduleResolution",
            "bundler",
            "contract.ts",
        ])
        .current_dir(&root)
        .output()
        .expect("the pinned tsrs checker must be installed");
    assert!(check.status.success(), "{}", text(&check));
}

/// The author input capability snapshots only literal, tracked dependencies;
/// helpers, cache hits and separate realms observe the same closed inputs.
#[test]
fn author_inputs_are_captured_before_evaluation() {
    use og_cook::cook::generator::Program;
    let root = TempDir::new("og-author-inputs");
    let moved = TempDir::new("og-author-inputs-moved");
    let helper = "import {input as source} from '@origingame/engine/author'; export {procgen as pure} from '@origingame/engine/author'; export const lines = () => source.text('lines.csv'); export const local = (input: {bytes(p: string): number}) => input.bytes('not-a-file');";
    let entry = "import * as og from '@origingame/engine/author'; import {lines, local} from './lib/helper.ts'; const bytes = og.input.bytes('./samples.bin'); bytes[0] = 99; export default {bytes: og.input.bytes('samples.bin'), lines: lines(), local: local({bytes: () => 37}), distance: og.procgen.worley(0, 0, 0, 0, false, [{x:3,y:4,z:0},{x:8,y:15,z:0}]).value.x};";
    let expected = serde_json::json!({"bytes": [5, 191, 7, 255], "lines": "\u{feff}北,17\r\n", "local": 37, "distance": 5});
    for dir in [&root, &moved] {
        std::fs::create_dir_all(dir.join("lib")).unwrap();
        std::fs::write(dir.join("lib/helper.ts"), helper).unwrap();
        std::fs::write(dir.join("value.ts"), entry).unwrap();
        std::fs::write(dir.join("samples.bin"), [5, 191, 7, 255]).unwrap();
        std::fs::write(dir.join("lines.csv"), "\u{feff}北,17\r\n").unwrap();
    }
    let first = Program::prepare_value(&root, "value.ts").unwrap();
    // Even removing the files cannot make an already prepared realm do I/O.
    std::fs::remove_file(root.join("samples.bin")).unwrap();
    assert_eq!(first.run().unwrap(), expected);
    assert_eq!(first.run().unwrap(), expected);
    let relocated = Program::prepare_value(&moved, "value.ts").unwrap();
    assert_eq!(first.key, relocated.key);
    assert_eq!(relocated.run().unwrap(), expected);
    std::fs::write(moved.join("unrelated.bin"), [81]).unwrap();
    assert_eq!(
        relocated.key,
        Program::prepare_value(&moved, "value.ts").unwrap().key
    );
    std::fs::write(moved.join("samples.bin"), [13, 191, 7, 255]).unwrap();
    let changed = Program::prepare_value(&moved, "value.ts").unwrap();
    assert_ne!(changed.key, first.key);
    assert_eq!(
        changed.run().unwrap()["bytes"],
        serde_json::json!([13, 191, 7, 255])
    );
    std::fs::write(moved.join("lines.csv"), "南,29\n").unwrap();
    let changed_text = Program::prepare_value(&moved, "value.ts").unwrap();
    assert_ne!(changed_text.key, changed.key);
    assert_eq!(changed_text.run().unwrap()["lines"], "南,29\n");

    for expression in [
        "input.bytes('samples' + '.bin')",
        "input.text(`lines.csv`)",
        "input.bytes('samples.bin', 1)",
        "input.bytes?.('samples.bin')",
        "input['bytes']('samples.bin')",
        "(() => {const read = input.bytes; return read('samples.bin')})()",
        "(() => {const alias = input; return alias.text('lines.csv')})()",
    ] {
        std::fs::write(
            root.join("denied.ts"),
            format!(
                "import {{input}} from '@origingame/engine/author';\nexport default {expression};"
            ),
        )
        .unwrap();
        let error = Program::prepare_value(&root, "denied.ts")
            .err()
            .expect(expression);
        assert!(error.contains("denied.ts:2:"), "{expression}: {error}");
    }
    for code in [
        "import * as og from '@origingame/engine/author'; const alias = og; export default alias.input.text('lines.csv');",
        "import * as og from '@origingame/engine/author'; export default og['input'].text('lines.csv');",
        "export {input} from '@origingame/engine/author';",
        "export * from '@origingame/engine/author';",
        "import {input} from '@origingame/engine/author'; export {input};",
    ] {
        std::fs::write(root.join("denied.ts"), code).unwrap();
        assert!(
            Program::prepare_value(&root, "denied.ts").is_err(),
            "{code}"
        );
    }
    for (path, reason) in [
        ("../outside.bin", "leaves its input root"),
        ("absent.bin", "absent.bin"),
        ("lines.csv", "requires UTF-8"),
    ] {
        std::fs::write(root.join("lines.csv"), [0xff]).unwrap();
        std::fs::write(root.join("denied.ts"), format!("import {{input}} from '@origingame/engine/author'; export default input.text('{path}');")).unwrap();
        let error = Program::prepare_value(&root, "denied.ts")
            .err()
            .expect(path);
        assert!(error.contains(reason), "{path}: {error}");
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(root.join("lines.csv"), root.join("linked.csv")).unwrap();
        std::fs::write(root.join("denied.ts"), "import {input} from '@origingame/engine/author'; export default input.bytes('linked.csv');").unwrap();
        let error = Program::prepare_value(&root, "denied.ts").err().unwrap();
        assert!(error.contains("cannot follow symlinks"), "{error}");
    }
}
