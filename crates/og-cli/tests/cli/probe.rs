use super::*;
use serde_json::{Value, json};

/// `og probe capture_views` writes each frame beside --out as
/// `<stem>-<view>.png` and prints its path in place of the base64, as
/// `capture`'s png: the frames never reach stdout.
#[test]
fn capture_views_writes_each_frame_beside_out_and_prints_its_path() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    // Two "PNGs" of different bytes, base64: "PNG0" and "PNG1".
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut ws = tungstenite::accept(stream).unwrap();
        let call: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
        assert_eq!(call["method"], json!("capture_views"));
        let frame = |view: u32, png: &str| json!({"view": view, "width": 2, "height": 2, "scale": 1, "png": png});
        let answer = json!({"jsonrpc": "2.0", "id": call["id"], "result": {
            "tick": 7, "frames": [frame(0, "UE5HMA=="), frame(1, "UE5HMQ==")]
        }});
        ws.send(tungstenite::Message::text(answer.to_string()))
            .unwrap();
        let _ = ws.read();
    });
    let dir = TempDir::new("og-probe-views");
    let out = dir.join("shot.png");
    let run = og()
        .args(["probe", "capture_views", r#"{"views": []}"#, "--port"])
        .arg(port.to_string())
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    server.join().unwrap();
    assert!(run.status.success(), "{}", text(&run));
    let printed: Value = serde_json::from_slice(&run.stdout).unwrap();
    for (i, bytes) in [b"PNG0", b"PNG1"].iter().enumerate() {
        let file = dir.join(format!("shot-{i}.png"));
        assert_eq!(&std::fs::read(&file).unwrap(), bytes);
        let frame = &printed["frames"][i];
        assert_eq!(frame["png"], json!(file.to_string_lossy()), "{printed}");
        assert_eq!(frame["view"], json!(i));
    }
    assert_eq!(printed["tick"], json!(7));
    assert!(!out.exists(), "nothing is written at --out itself");
}

/// `og probe` reports `refused: true` in `--json` mode while preserving raw `null`
/// without `--json`, and `og schema` + `--fields` + `og game status|stop` work cleanly.
#[test]
fn probe_refusal_schema_fields_and_game_status_contracts() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        for _ in 0..2 {
            let (stream, _) = listener.accept().unwrap();
            let mut ws = tungstenite::accept(stream).unwrap();
            let call: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
            ws.send(tungstenite::Message::text(
                json!({"jsonrpc":"2.0","id":call["id"],"result":null}).to_string(),
            ))
            .unwrap();
            let _ = ws.read();
        }
    });

    // Without --json: raw `null`, exit 0 (platform contract).
    let raw = og()
        .args(["probe", "entity", r#"{"id":"missing"}"#, "--port"])
        .arg(port.to_string())
        .output()
        .unwrap();
    assert!(raw.status.success(), "{}", text(&raw));
    assert_eq!(
        serde_json::from_slice::<Value>(&raw.stdout).unwrap(),
        Value::Null
    );

    // With --json: structured `{ ok: true, refused: true, value: null }`.
    let structured = og()
        .args(["probe", "entity", r#"{"id":"missing"}"#, "--port"])
        .arg(port.to_string())
        .arg("--json")
        .output()
        .unwrap();
    server.join().unwrap();
    assert!(structured.status.success(), "{}", text(&structured));
    let val: Value = serde_json::from_slice(&structured.stdout).unwrap();
    assert_eq!(val["ok"], true);
    assert_eq!(val["refused"], true);
    assert_eq!(val["value"], Value::Null);

    // `og schema` lists actions & 54 probe methods; `--fields` projects keys.
    let list = og()
        .args(["schema", "--json", "--fields", "ok,probeMethods"])
        .output()
        .unwrap();
    assert!(list.status.success(), "{}", text(&list));
    let listed: Value = serde_json::from_slice(&list.stdout).unwrap();
    assert_eq!(listed["ok"], true);
    assert!(
        listed.get("actions").is_none(),
        "--fields must prune actions"
    );
    assert_eq!(listed["probeMethods"].as_array().unwrap().len(), 54);

    let one = og()
        .args(["schema", "probe.table_patch", "--json"])
        .output()
        .unwrap();
    assert!(one.status.success(), "{}", text(&one));
    let one_val: Value = serde_json::from_slice(&one.stdout).unwrap();
    assert_eq!(one_val["method"], "table_patch");

    // `og game status` and `og game stop` on an unmanaged port report clean JSON.
    let dir = TempDir::new("og-game-status");
    std::fs::write(dir.join("og-project.json"), r#"{"engine":"0.9.0"}"#).unwrap();
    let status = og()
        .args(["game", "status", "--port", "59991", "--json", "--project"])
        .arg(&dir)
        .output()
        .unwrap();
    assert!(status.status.success(), "{}", text(&status));
    let st: Value = serde_json::from_slice(&status.stdout).unwrap();
    assert_eq!(st["running"], false);

    let stop = og()
        .args(["game", "stop", "--port", "59991", "--json", "--project"])
        .arg(&dir)
        .output()
        .unwrap();
    assert!(stop.status.success(), "{}", text(&stop));
    let sp: Value = serde_json::from_slice(&stop.stdout).unwrap();
    assert_eq!(sp["method"], "not-managed");
}
