//! What og.Camera cuts to is there in the first frame that shows it: the
//! display waits for a cell the cut brings in, whose frames are drawn out of its
//! sight meanwhile, and shows it whole. One the
//! camera walks up to fades in.
use og_render::{RenderScene, RgbaImage};
use og_runtime::*;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::rc::Rc;

struct Files;
impl Hooks for Files {
    fn dispatch(&self, _: &Dispatch) -> Result<Value, String> {
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        std::fs::read(path).map_or_else(|e| Fetch::Failed(e.to_string()), Fetch::Ready)
    }
}

/// Each frame: where its camera stands, whether it cut there, how much of each
/// model it draws, and whether the display shows it.
type Frames = Rc<RefCell<Vec<(f32, bool, Vec<f32>, bool)>>>;
struct Drawn(Frames);
impl RenderBackend for Drawn {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        let frame = &scene.frame;
        let parts = scene.objects.instances.iter().map(|i| i.fx.reveal);
        let at = frame.camera.position.x;
        let drawn = (at, frame.camera_cut, parts.collect(), !frame.unseen);
        self.0.borrow_mut().push(drawn);
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

#[test]
fn a_cut_shows_what_its_cells_spawn_whole_in_its_first_frame() {
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("camera-cut-{}", std::process::id()));
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    crate::mip_tail::write_model(&root, "table", 1, "");
    std::fs::write(
        root.join("content/room.ts"),
        "import {file,ref} from '@origingame/engine/author';export default file.scene({entities:[{name:'table',components:{'og.Transform':{},'og.Model':{asset:ref('base/table')}}}]});",
    )
    .unwrap();
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    set_hooks(Rc::new(Files));
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    // The frames from the one due when the camera went from 0 to `to`.
    let run = |to: f32, room: f32, visited: bool| {
        og_host_begin_bundle();
        let game = og_game_game(Some(&encode(json!({"seed": 5}))));
        let engine = og_engine_create(game, &encode(json!({"root": root}))).unwrap();
        let frames = Frames::default();
        set_render_backend(engine, Some(Box::new(Drawn(frames.clone())))).unwrap();
        let scene = og_load_scene(engine, "base/room".into()).unwrap();
        let at = json!({"position": {"x": room, "y": 0, "z": 0}});
        let cell = og_world_spawn(engine, Some(&encode(at))).unwrap() as f64;
        let streamed = encode(json!({"scene": scene, "load": 10.0}));
        og_world_insert(engine, cell, "og.StreamCell".into(), Some(&streamed)).unwrap();
        let stand = |x: f32| {
            let camera = encode(json!({"position": {"x": x, "y": 0, "z": 0}}));
            og_engine_write_resource(engine, "og.Camera".into(), &camera).unwrap();
        };
        // A room visited before: its table's textures are there.
        stand(if visited { to } else { 0.0 });
        for _ in 0..2 {
            assert!(og_engine_frame(engine, 1000.0 / 60.0).ok);
        }
        while !og_present_opening(engine).whole {
            assert!(og_engine_frame(engine, 0.0).ok);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        stand(0.0);
        for _ in 0..4 {
            assert!(og_engine_frame(engine, 1000.0 / 60.0).ok);
        }
        frames.borrow_mut().clear();
        stand(to);
        // One before the next tick, then a tick each.
        for elapsed in [0.0, 1000.0 / 60.0, 1000.0 / 60.0] {
            assert!(og_engine_frame(engine, elapsed).ok);
        }
        assert!(og_engine_destroy(engine));
        frames.take()
    };
    let whole = |cut| (1000.0, cut, vec![1.0], true);
    let unseen = (1000.0, true, vec![], false);
    let room = [unseen, whole(true), whole(false)];
    assert_eq!(run(1000.0, 1000.0, true), room);
    // Nothing to wait for there.
    let empty = |cut| (1000.0, cut, vec![], true);
    let there = [empty(true), empty(false), empty(false)];
    assert_eq!(run(1000.0, 5000.0, false), there);
    let walked = run(8.0, 15.0, true);
    assert_eq!(walked.len(), 3);
    assert!(walked.iter().all(|(_, cut, ..)| !cut), "{walked:?}");
    assert!(walked[1].2[0] < 1.0, "no fade: {walked:?}");
    std::fs::remove_dir_all(root).unwrap();
}
