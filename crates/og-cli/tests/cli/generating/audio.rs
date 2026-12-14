use super::*;

/// Float source samples follow the same clamping, channel order and sound
/// encoding as an authored WAV, rather than a parallel generator codec.
#[test]
fn generated_pcm_cooks_as_an_authored_sound() {
    let root = TempDir::new("og-generated-sound");
    let assets = root.join("assets");
    std::fs::create_dir_all(&assets).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/main.ts"), "export default {};\n").unwrap();
    std::fs::write(root.join("og-project.json"), r#"{"engine":"0.9.0"}"#).unwrap();
    std::fs::write(root.join("project.ts"), "import {defineProject} from '@origingame/engine/author'; export default defineProject({name:'pcm',id:'pcm',entry:'src/main.ts'});").unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(root.join("content/made.ts"), "import {file} from '@origingame/engine/author'; export default file.sound({rate: 22050, channels: 2, samples: Float32Array.from({length: 600}, (_, i) => [-2, 0.25, 0.5, -0.75, 2, -0.5][i % 6])});").unwrap();
    let mut writer = hound::WavWriter::create(
        assets.join("authored.wav"),
        hound::WavSpec {
            channels: 2,
            sample_rate: 22050,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )
    .unwrap();
    for _ in 0..100 {
        for sample in [-32767i16, 8192, 16384, -24575, 32767, -16384] {
            writer.write_sample(sample).unwrap();
        }
    }
    writer.finalize().unwrap();
    std::fs::write(root.join("content/authored.ts"), "import {file} from '@origingame/engine/author';export default file.import({kind:'sound',source:'assets/authored.wav'});").unwrap();
    let cook = || {
        og().args(["cook", ".", "--json"])
            .current_dir(&root)
            .output()
            .unwrap()
    };
    let out = cook();
    assert!(out.status.success(), "{}", text(&out));
    let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
    let made = bundle.load_sound("base/made").unwrap().decode().unwrap();
    let authored = bundle
        .load_sound("base/authored")
        .unwrap()
        .decode()
        .unwrap();
    assert_eq!(
        (made.sample_rate, made.channels, made.samples.len()),
        (22050, 2, 600)
    );
    assert_eq!(made.samples, authored.samples);
    assert!(cook().status.success());
    assert_eq!(
        og_cook::runtime::Bundle::open(&root.join("cooked"))
            .unwrap()
            .load_sound("base/made")
            .unwrap()
            .decode()
            .unwrap()
            .samples,
        authored.samples,
    );
    // Cross the automatic QOA streaming boundary with a compact typed buffer.
    // The graph and planner must agree about the real last chunk.
    std::fs::write(root.join("content/long.ts"), "import {file} from '@origingame/engine/author'; export default file.sound({rate:192000,channels:1,samples:new Float32Array(2600000).fill(0.25)});").unwrap();
    std::fs::write(root.join("project.ts"), "import {defineProject,ref} from '@origingame/engine/author'; export default defineProject({name:'pcm',id:'pcm',entry:'src/main.ts',roots:[ref('base/long#chunk3')]});").unwrap();
    let streamed = cook();
    assert!(streamed.status.success(), "{}", text(&streamed));
    let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
    assert!(bundle.read("base/long#chunk3").is_ok());
    assert!(bundle.read("base/long#chunk4").is_err());
    std::fs::remove_file(root.join("content/long.ts")).unwrap();
    std::fs::write(root.join("project.ts"), "import {defineProject} from '@origingame/engine/author'; export default defineProject({name:'pcm',id:'pcm',entry:'src/main.ts'});").unwrap();
    for source in [
        "({rate: 22050, channels: 2, samples: [0, 0.5, 1]})",
        "({rate: 7999, channels: 1, samples: [0]})",
        "({rate: 22050, channels: 3, samples: [0, 0, 0]})",
        "({rate: 22050, channels: 1, samples: []})",
    ] {
        std::fs::write(
            root.join("content/made.ts"),
            format!("import {{file}} from '@origingame/engine/author'; export default file.sound({source});"),
        )
        .unwrap();
        let out = cook();
        assert!(
            !out.status.success(),
            "accepted invalid PCM {source}: {}",
            text(&out)
        );
    }
    std::fs::remove_file(root.join("content/made.ts")).unwrap();
    std::fs::write(assets.join("made.ogt"), "type sound\n---\n").unwrap();
    let old = cook();
    assert!(!old.status.success());
    assert!(
        text(&old).contains("OGT authoring is removed"),
        "{}",
        text(&old)
    );
    std::fs::remove_file(assets.join("made.ogt")).unwrap();
    std::fs::write(root.join("content/sampled.ts"), "import {file} from '@origingame/engine/author'; export default file.sfx({layers:[{sample:{kind:'file',source:'assets/authored.wav',looping:true,reference:440},freq:880,attack:0,sustain:0.01,decay:0,gain:1}]});").unwrap();
    std::fs::write(root.join("content/sample-pcm.ts"), "import {file} from '@origingame/engine/author'; export default file.sfx({layers:[{sample:{kind:'pcm',samples:Float32Array.from({length:300},(_,i)=>[-24575/65536,-8191/65536,16383/65536][i%3]),rate:22050,looping:true,reference:440},freq:880,attack:0,sustain:0.01,decay:0,gain:1}]});").unwrap();
    let out = cook();
    assert!(out.status.success(), "{}", text(&out));
    let decoded = || {
        og_cook::runtime::Bundle::open(&root.join("cooked"))
            .unwrap()
            .load_sound("base/sampled")
            .unwrap()
            .decode()
            .unwrap()
            .samples
    };
    let first = decoded();
    assert!(first.iter().any(|&v| v != 0));
    let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
    assert_eq!(
        first,
        bundle
            .load_sound("base/sample-pcm")
            .unwrap()
            .decode()
            .unwrap()
            .samples
    );
    // Changing only the recording must invalidate the sample-based synth,
    // including an existing shared-cache entry for the unchanged declaration.
    let mut writer = hound::WavWriter::create(
        assets.join("authored.wav"),
        hound::WavSpec {
            channels: 1,
            sample_rate: 8000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )
    .unwrap();
    for _ in 0..8 {
        writer.write_sample(0i16).unwrap();
    }
    writer.finalize().unwrap();
    std::fs::write(root.join("content/zero.ts"), "import {file} from '@origingame/engine/author'; export default file.sfx({layers:[{sample:{kind:'pcm',samples:[0],rate:8000,looping:true},attack:0,sustain:0.01,decay:0,gain:1}]});").unwrap();
    let out = cook();
    assert!(out.status.success(), "{}", text(&out));
    assert_ne!(first, decoded());
    let silence = og_cook::runtime::Bundle::open(&root.join("cooked"))
        .unwrap()
        .load_sound("base/zero")
        .unwrap()
        .decode()
        .unwrap();
    assert_eq!(decoded(), silence.samples);

    // Distinct canonical IDs let the authored declaration and listening WAV
    // coexist while describing the same sound.
    let zap_source = r#"import { file } from '@origingame/engine/author';
export default file.sfx({ layers: [{freq:1500,slide:-5,sustain:0.04,decay:0.16,duty:0.2,gain:0.3}], seed: 23, pitch: 1.17, length: 0.6, volume: 0.65 });"#;
    let apply_req = serde_json::json!({
        "ops": [{
            "op": "write",
            "path": "content/zap.ts",
            "content": zap_source
        }]
    });
    let applied = og()
        .args(["apply", "--input", &apply_req.to_string(), "--json"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(applied.status.success(), "{}", text(&applied));
    let generated = og()
        .args([
            "export",
            "sfx",
            "--layers",
            r#"{"freq":1500,"slide":-5,"sustain":0.04,"decay":0.16,"duty":0.2,"gain":0.3}"#,
            "--out",
            "assets/listening-zap.wav",
            "--seed",
            "23",
            "--pitch",
            "1.17",
            "--length",
            "0.6",
            "--volume",
            "0.65",
        ])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(generated.status.success(), "{}", text(&generated));
    std::fs::write(root.join("content/recording.ts"), "import {file} from '@origingame/engine/author';export default file.import({kind:'sound',source:'assets/listening-zap.wav'});").unwrap();
    let out = cook();
    assert!(out.status.success(), "{}", text(&out));
    let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
    assert_eq!(
        bundle
            .load_sound("base/zap")
            .unwrap()
            .decode()
            .unwrap()
            .samples,
        bundle
            .load_sound("base/recording")
            .unwrap()
            .decode()
            .unwrap()
            .samples
    );

    for (source, message) in [
        ("{}", "layers"),
        ("{layers:[]}", "layers"),
        ("{preset:'coin',layers:[{}]}", "preset"),
        ("{layers:[{sustain:31}]}", "above the 30 s limit"),
        (
            "{layers:[{sample:{kind:'pcm',samples:[0],rate:8000},fmIndex:1}]}",
            "sample layers reject FM",
        ),
        ("{layers:[{freq:0}]}", "/layers"),
        (
            "{layers:[{sample:{kind:'file',source:'../authored.wav'}}]}",
            "sample.source",
        ),
    ] {
        std::fs::write(root.join("content/bad.ts"), format!("import {{file}} from '@origingame/engine/author'; export default file.sfx({source});")).unwrap();
        let out = cook();
        assert!(!out.status.success(), "accepted {source}");
        assert!(text(&out).contains(message), "{}", text(&out));
    }
    std::fs::remove_file(root.join("content/bad.ts")).unwrap();
    std::fs::write(assets.join("old.ogt"), "type sfx\n---\npreset \"click\"\n").unwrap();
    let out = cook();
    assert!(!out.status.success());
    assert!(
        text(&out).contains("sfx OGT authoring is removed"),
        "{}",
        text(&out)
    );
}
