use super::content::error_at;
use super::*;

#[cfg(windows)]
#[test]
fn incremental_check_passes_typescript_paths_for_both_files() {
    let root = PathBuf::from(r"\\?\D:\my game");
    let target = Target {
        config: root.join("tsconfig.json"),
        root,
    };
    let info = target.root.join(r".og\check\state.tsbuildinfo");
    let checker = Checker {
        tool: Tool::Tsrs,
        path: Some("tsrs.exe".into()),
        version: "test".into(),
    };
    let command = checker.command_for(&target, 1, Some(&info));
    let args: Vec<_> = command.get_args().map(|a| a.to_string_lossy()).collect();
    assert!(
        args.windows(2)
            .any(|a| a == ["-p", "D:/my game/tsconfig.json"])
    );
    assert!(args.windows(2).any(|a| a
        == [
            "--tsBuildInfoFile",
            "D:/my game/.og/check/state.tsbuildinfo"
        ]));
}

fn empty_report() -> Report {
    Report {
        tool: "tsrs",
        version: "test".into(),
        config: "tsconfig.json".into(),
        ms: 0.0,
        diagnostics: Vec::new(),
        raw: String::new(),
    }
}

#[test]
fn icon_names_follow_engine_controls_and_const_menu_items_only() {
    let hud = r#"import { RadialMenu, Button, AbilitySlot } from '@origingame/engine/ui/controls';
const wheelItems = [
  { icon: "fast-forward" },
  { icon: "play" },
] as const;
import { Icon as Glyph } from '@origingame/engine/ui';
const evidence = { icon: 'base/ui/ledger' };
function Local(Glyph) { return <Glyph name="unrelated" />; }
const hud = <>
  <RadialMenu items={wheelItems} />
  <RadialMenu items={wheelItems} />
  <AbilitySlot icon="base/ui/dodge" />
  <Glyph name={current()} /><Glyph name="chevronLeft" />
  <Glyph name="missing" /><Button leadingIcon={`typo`} trailingIcon="book" />
</>;"#;
    let mut report = empty_report();
    icons::check_files(
        Path::new("game"),
        &[("game/src/hud.tsx".into(), hud.into())],
        &mut report,
    );
    assert_eq!(report.diagnostics.len(), 3, "{}", report.raw);
    assert!(
        report
            .raw
            .contains("src/hud.tsx(3,12): error OG9107: unknown icon `fast-forward`")
    );
    for (d, name) in report
        .diagnostics
        .iter()
        .zip(["fast-forward", "missing", "typo"])
    {
        assert_eq!(d.code, 9107);
        assert!(d.message.contains(name));
    }
}

#[test]
fn a_part_the_skin_lacks_is_an_error_where_it_is_named() {
    let check = |skin: &str| {
        let files = [
            (
                "hud.tsx".into(),
                r#"import { Text } from '@origingame/engine/ui';
import { MenuList, KeyHints } from '@origingame/engine/ui/controls';
import { Car } from './car.tsx';
const hud = <><Text part="sign" /><MenuList part={cold() ? "order" : "ordr"} /><KeyHints keyPart="key-badge" /><Car part="wheel" /></>;"#
                    .into(),
            ),
            ("skin.ts".into(), skin.into()),
        ];
        let mut report = empty_report();
        parts::check_files(Path::new("."), &files, &mut report);
        report.raw
    };
    let raw = check(
        "import type { Skin } from '@origingame/engine/ui';
        export const SKIN: Skin = { parts: { order: {}, 'sign': { pieces: {} } } };",
    );
    assert_eq!(raw.lines().count(), 1, "{raw}");
    assert!(raw.starts_with("hud.tsx(4,"), "{raw}");
    assert!(raw.contains("OG9108: the skin has no part `ordr`"), "{raw}");
    // A skin written where it is given needs no type to be read.
    let inline = check(
        "import { setSkin } from '@origingame/engine/ui';
        export const dress = (world) => setSkin(world, { parts: { order: {}, sign: {} } });",
    );
    assert_eq!(inline, raw);
    // Parts taken in from elsewhere are not read, so none can be called missing.
    let open = check(
        "import type { Skin } from '@origingame/engine/ui';
        export const SKIN: Skin = { parts: { ...shared } };",
    );
    assert_eq!(open, "");
}

#[test]
fn an_opening_the_picture_lacks_is_an_error_where_it_is_named() {
    let files = [
        (
            "hud.tsx".into(),
            r#"import { Show } from '@origingame/engine/ui';
import { Opening, Plate } from '@origingame/engine/ui/controls';
import { Own } from './own.tsx';
const hud = <>
<Plate part="boss"><Opening name="health" /><Show when={on()}><Opening name="title" /></Show></Plate>
<Plate part="boss"><Opening name="helth"><Plate part="plain"><Opening name="health" /></Plate></Opening></Plate>
<Plate part="made"><Opening name="any" /></Plate>
<Plate part="boss"><Own><Opening name="its" /></Own><Opening name={pick()} /></Plate>
<Plate part="boss" {...rest}><Opening name="other" /></Plate>
</>;"#
                .into(),
        ),
        (
            "skin.ts".into(),
            "import type { Skin } from '@origingame/engine/ui';
const BOSS = { src: 'b', size: [9, 9], open: { health: [0, 0, 1, 1] }, face: { title: [0, 0, 1, 1] } };
export const SKIN: Skin = { parts: { boss: { art: BOSS }, plain: { class: '' }, made: socket('m') } };"
                .into(),
        ),
    ];
    let mut report = empty_report();
    parts::check_files(Path::new("."), &files, &mut report);
    let told: Vec<_> = report
        .diagnostics
        .iter()
        .map(|d| {
            (
                d.code,
                d.line,
                d.message.split('`').nth(1),
                d.message.split('`').nth(3),
            )
        })
        .collect();
    assert_eq!(
        told,
        [
            (9109, Some(6), Some("boss"), Some("helth")),
            (9109, Some(6), Some("plain"), Some("health")),
        ],
        "{}",
        report.raw
    );
}

#[test]
fn icon_names_respect_custom_atlases_across_files() {
    let check = |icons: &str| {
        let files = [
            (
                "hud.tsx".into(),
                r#"import * as UI from '@origingame/engine/ui';
                const hud = <><UI.Icon name="gate"/><UI.Icon name={'typo'}/></>;"#
                    .into(),
            ),
            (
                "setup.ts".into(),
                format!("const icons = {icons}; og.ui.configure(world, {{ icons }});"),
            ),
        ];
        let mut report = empty_report();
        icons::check_files(Path::new("."), &files, &mut report);
        report.diagnostics
    };
    let grid = check("{ texture, names: ['gate'] }");
    assert_eq!(grid.len(), 1);
    assert!(grid[0].message.contains("typo"));
    assert!(check("{ font: customFont }").is_empty());
    assert!(check("loadAtlas()").is_empty());
    assert_eq!(check("null").len(), 2);
}

#[test]
fn error_at_resolves_line_and_col_for_og9115_through_og9118() {
    let dir = std::env::temp_dir().join(format!("og-check-loc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("content/strings")).unwrap();
    std::fs::write(
        dir.join("content/strings/ui.en.ts"),
        "export default {\n  play: \"Play\",\n  greet: \"Hi {name}\",\n};\n",
    )
    .unwrap();

    let mut report = empty_report();
    // Embedded path:line:col message (e.g. prefab OG9115).
    error_at(
        &dir,
        &mut report,
        9115,
        None,
        None,
        "content/prefabs/hero.ts:12:4: orphaned override".into(),
    );
    // Needle lookup in file on disk (e.g. i18n OG9117).
    error_at(
        &dir,
        &mut report,
        9117,
        Some("content/strings/ui.en.ts".into()),
        Some("greet"),
        "en: `greet` requires argument {name}".into(),
    );
    assert_eq!(report.diagnostics.len(), 2);
    assert_eq!(
        (
            report.diagnostics[0].file.as_deref(),
            report.diagnostics[0].line,
            report.diagnostics[0].col
        ),
        (Some("content/prefabs/hero.ts"), Some(12), Some(4))
    );
    assert_eq!(
        (
            report.diagnostics[1].file.as_deref(),
            report.diagnostics[1].line,
            report.diagnostics[1].col
        ),
        (Some("content/strings/ui.en.ts"), Some(3), Some(3))
    );
    assert!(
        report
            .raw
            .contains("content/strings/ui.en.ts(3,3): error OG9117:")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn run_incremental_checks_code_contracts_like_og_check() {
    let dir = std::env::temp_dir().join(format!("og-check-dev-parity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("src/main.ts"),
        "let leakyCounter = 0;\nexport function tick() { leakyCounter += 1; }\n",
    )
    .unwrap();
    let project = Project::open(&dir.join("src/main.ts")).unwrap();
    let mut report = empty_report();
    let _ = run_incremental(&project, &mut report);
    assert!(
        report.diagnostics.iter().any(|d| d.code == 9101),
        "expected OG9101 module state diagnostic, got {:?}",
        report.diagnostics
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_timeline_or_a_beat_the_skin_lacks_is_an_error_where_it_is_named() {
    let hud = r#"import { Beat, Timeline } from '@origingame/engine/ui/controls';
const hud = <>
<Timeline name="won"><Beat name="title" /><View><Beat name="titel" /></View></Timeline>
<Timeline name="wun"><Beat name="any" /></Timeline>
<Timeline name="made"><Beat name="any" /></Timeline>
</>;"#;
    let told = |timelines: &str| -> Vec<(u32, String)> {
        let skin = format!(
            "import type {{ Skin }} from '@origingame/engine/ui';
export const SKIN: Skin = {{ timelines: {timelines}, parts: {{}} }};"
        );
        let files = [("hud.tsx".into(), hud.to_owned()), ("skin.ts".into(), skin)];
        let mut report = empty_report();
        parts::check_files(Path::new("."), &files, &mut report);
        report
            .diagnostics
            .iter()
            .map(|d| (d.line.unwrap(), format!("{} {}", d.code, d.message)))
            .collect()
    };
    let found = told("{ won: { title: { at: 0 } }, made: beats() }");
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(
        found[0].0 == 3
            && found[0]
                .1
                .starts_with("9110 the skin's timeline `won` has no beat `titel`"),
        "{found:?}"
    );
    assert!(
        found[1].0 == 4
            && found[1]
                .1
                .starts_with("9110 the skin has no timeline `wun`"),
        "{found:?}"
    );
    // Timelines taken in from elsewhere are not read, so none can be called missing.
    assert!(told("{ ...shared }").is_empty());
}

#[test]
fn a_phone_game_is_told_the_actions_no_thumb_can_reach() {
    let unreached = |hud: &str| {
        let files = [
            (
                "main.ts".into(),
                "for (const w of [world]) { og.input.defineAction(w, { name: 'attack', bindings: [] }); og.input.defineAction(w, { name: 'dodge', bindings: [] }); og.input.defineAction(w, { name: 'map', bindings: [] }); }".to_owned(),
            ),
            (
                "hud.tsx".into(),
                format!("import {{ Hud, InputGlyph, KeyHints, TouchButton }} from '@origingame/engine/ui/controls';\n{hud}"),
            ),
        ];
        touch::unreached(&files).map(|f| f["actions"].clone())
    };
    // A key shown for an action is no way to do it.
    assert_eq!(
        unreached(
            "const ACTIONS = [{ action: 'attack', label: 'a', icon: 'i' }];
            const hud = <><Hud actions={ACTIONS} /><InputGlyph action=\"dodge\" /><KeyHints hints={[{ action: 'dodge', label: 'd' }]} /><TouchButton action={'map'} label=\"m\" /></>;"
        ),
        Some(serde_json::json!(["dodge"]))
    );
    // A HUD draws none by itself; what the game puts in it counts.
    assert_eq!(
        unreached("const hud = <Hud />;"),
        Some(serde_json::json!(["attack", "dodge", "map"]))
    );
    // An action chosen at run time may be any of them.
    assert_eq!(
        unreached("const hud = <TouchButton action={pick()} label=\"m\" />;"),
        None
    );
}

#[test]
fn a_phone_game_is_told_of_actions_its_own_functions_declare() {
    let unreached = |hud: &str| {
        let files = [
            (
                "src/input.ts".into(),
                "const def = (name: string, kind: string, bindings: object[]) => must(og.input.defineAction(world, { name, kind: kind as never, bindings: bindings as never }));
                def('jet', 'button', [{ control: 'Space' }, { control: 'pad.a' }]);
                def('gas', 'axis', [{ negative: 'pad.leftTrigger', positive: 'pad.rightTrigger' }]);
                def('rudder', 'axis', [{ negative: 'KeyA', positive: 'KeyD' }]);
                def('walk', 'axis2', [{ up: 'KeyW', down: 'KeyS', left: 'KeyA', right: 'KeyD' }]);
                def('pan', 'axis2', [{ up: 'ArrowUp', down: 'ArrowDown', left: 'ArrowLeft', right: 'ArrowRight' }]);
                def('gaze', 'axis2', [{ control: 'mouse.xy' }, { up: 'KeyI', down: 'KeyK', left: 'KeyJ', right: 'KeyL' }]);
                def('zoom', 'axis', [{ control: 'wheel.y' }]);
                def('point', 'button', [{ control: 'mouse.left' }, { control: 'touch' }]);
                export function button({ id, key }: { id: string; key: string }) { act({ name: id, bindings: [{ control: key }] }); }
                function act(desc: object) { og.input.defineAction(world, { actionMap: 'play', ...desc }); }"
                    .to_owned(),
            ),
            (
                "src/main.ts".into(),
                "import { button as add } from './input.ts';\nadd({ id: 'winch', key: 'KeyE' });".to_owned(),
            ),
            (
                "src/hud.tsx".into(),
                format!("import {{ Hud, TouchButton, VirtualJoystick }} from '@origingame/engine/ui/controls';\nimport {{ TouchPrimitive }} from '@origingame/engine/ui';\n{hud}"),
            ),
        ];
        touch::unreached(&files).map(|f| f["actions"].clone())
    };
    // A socket that shows a key is on no phone.
    let hud =
        "const hud = <Hud actions={[{ action: 'jet', label: 'j', icon: 'i', only: 'keys' }]} />;";
    assert_eq!(
        unreached(hud),
        Some(serde_json::json!([
            "jet", "pan", "rudder", "walk", "winch", "zoom"
        ]))
    );
    // Left to itself a HUD gives the camera's drag and no more.
    assert_eq!(
        unreached(
            "const hud = <Hud touch={() => <><VirtualJoystick action=\"walk\" /><TouchPrimitive.Root kind=\"button\" action=\"jet\" /></>} />;"
        ),
        Some(serde_json::json!(["pan", "rudder", "winch", "zoom"]))
    );
    assert_eq!(
        unreached("const hud = <Hud move=\"pan\" look={false} />;"),
        Some(serde_json::json!([
            "gaze", "jet", "rudder", "walk", "winch", "zoom"
        ]))
    );
    assert_eq!(
        unreached(
            "const hud = <><Hud actions={[{ action: 'jet', label: 'j', icon: 'i' }]} /><TouchButton action=\"winch\" label=\"w\" /><TouchButton action=\"rudder\" label=\"r\" /><TouchButton action=\"zoom\" label=\"z\" /><Hud move=\"pan\" /><Hud move=\"walk\" /></>;"
        ),
        None
    );
}

#[test]
fn a_design_the_project_lacks_is_an_error_where_it_is_named() {
    let files = [(
        "skin.ts".into(),
        "import type { Skin } from '@origingame/engine/ui';
export const SKIN: Skin = { parts: {}, designs: { playing: 'design/none.png' } };"
            .into(),
    )];
    let mut report = empty_report();
    parts::check_files(Path::new("."), &files, &mut report);
    assert_eq!(report.diagnostics.len(), 1, "{}", report.raw);
    assert_eq!(
        (report.diagnostics[0].code, report.diagnostics[0].line),
        (9112, Some(2))
    );
}

/// Each of these stopped a game at its start, minutes after the check passed it.
#[test]
fn a_binding_to_no_control_is_an_error_where_it_is_written() {
    let source = r#"const STEER = "pad.leftStickX";
og.input.defineAction(world, { name: "steer", kind: "axis", bindings: [{ control: STEER }, { control: "pad.leftX" }] });
og.input.defineAction(world, { name: "jump", kind: "button", bindings: [{ control: "Space" }, { negative: "KeyA", positive: "KeyD" }] });
define("walk", { kind: "axis", bindings: [{ negative: "KeyA", positive: "KeyD" }, { control: chosen() }, {}] });
define("look", { bindings: [{ control: "mouse.xy" }, { control: "mouse.xz" }] });
for (const [name, bindings] of [["brake", [{ control: "KeyS" }, { control: "pad.leftTriger" }]], ["gauge", [{ control: "slider" }]]]) define(name, { bindings });
"#;
    let mut report = empty_report();
    let files = [("input.ts".into(), source.to_owned())];
    names::check_files(Path::new("."), &files, None, &mut report);
    let lines: Vec<_> = (report.diagnostics.iter())
        .map(|d| (d.code, d.line.unwrap(), d.col.unwrap()))
        .collect();
    assert_eq!(
        lines,
        [(9123, 2, 72), (9123, 3, 95), (9123, 5, 54), (9123, 6, 65)]
    );
    let first = &report.diagnostics[0].message;
    assert!(first.contains("pad.leftStickX"), "{first}");
}
