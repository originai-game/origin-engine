use super::*;
use serde_json::{Value, json};
use std::io::Write;
use std::process::Stdio;
use std::sync::{Arc, Barrier};

/// Both transports preserve caller-relative files while selecting a project;
/// MCP exposes exactly 5 orthogonal tools (< 5 KiB), runs calls concurrently,
/// and returns only declared image outputs validated under project root or caller cwd.
#[test]
fn external_paths_and_inspection_images_cross_the_command_boundary() {
    let dir = TempDir::new("og-transport");
    let game = dir.join("game");
    let sub = game.join("src");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::write(game.join("og-project.json"), r#"{"engine":"0.9.0"}"#).unwrap();
    let image = image::RgbaImage::from_pixel(7, 5, image::Rgba([80, 120, 200, 255]));
    image.save(dir.join("input.png")).unwrap();
    image::RgbaImage::from_pixel(2, 3, image::Rgba([200, 40, 60, 255]))
        .save(game.join("input.png"))
        .unwrap();
    for (cwd, input, selected) in [
        (dir.as_path(), "input.png", true),
        (sub.as_path(), "../../input.png", false),
    ] {
        let mut cmd = og();
        cmd.current_dir(cwd).args([
            "inspect",
            "compare",
            input,
            input,
            "--sheet",
            "result.png",
            "--json",
        ]);
        if selected {
            cmd.arg("--project").arg(&game);
        }
        let out = cmd.output().unwrap();
        assert!(out.status.success(), "{}", text(&out));
        let result: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(result["width"], 7, "{result}");
        assert_eq!(result["height"], 5, "{result}");
        assert!(cwd.join("result.png").is_file());
    }
    assert!(!game.join("result.png").exists());

    // Prepare a real tiny PNG for mock probe capture response.
    let mut png_bytes = Vec::new();
    image
        .write_to(
            &mut std::io::Cursor::new(&mut png_bytes),
            image::ImageFormat::Png,
        )
        .unwrap();
    let png_b64 = og_core::base64::encode(&png_bytes);

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut ws = tungstenite::accept(stream).unwrap();
        let call: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
        assert_eq!(call["method"], "capture");
        ws.send(tungstenite::Message::text(
            json!({"jsonrpc":"2.0","id":call["id"],"result":{
                "tick": 3, "width": 7, "height": 5, "png": png_b64
            }})
            .to_string(),
        ))
        .unwrap();
        let _ = ws.read();
    });

    let mut child = og()
        .arg("mcp")
        .current_dir(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    writeln!(
        input,
        "{}",
        json!({"jsonrpc":"2.0","id":0,"method":"tools/list"})
    )
    .unwrap();
    for (id, name, arguments) in [
        (
            1,
            "inspect",
            json!({"target":"compare","project":game,"args":{"reference":"input.png","render":"input.png","sheet":"same.png","flip":"same.png"}}),
        ),
        (
            2,
            "inspect",
            json!({"target":"sprite","project":game,"args":{"input":"input.png","out":"sprite.png"}}),
        ),
        (
            3,
            "execute",
            json!({"code":"export default og.probe.capture({});","port":port,"project":game}),
        ),
    ] {
        writeln!(
            input,
            "{}",
            json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":name,"arguments":arguments}})
        )
        .unwrap();
    }
    drop(input);
    let out = child.wait_with_output().unwrap();
    server.join().unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let mut responses: Vec<Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect();
    responses.sort_by_key(|r| r["id"].as_u64().unwrap());
    assert_eq!(responses.len(), 4);

    // Check tools/list: exact 5 tools and < 5 KiB.
    let list_result = &responses[0]["result"];
    let tools = list_result["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 5, "{list_result}");
    let list_bytes = serde_json::to_string(list_result).unwrap().len();
    assert!(list_bytes < 5 * 1024, "tools/list too large: {list_bytes}");

    // All 3 tool calls succeed and inline exactly 1 PNG each (even with cwd != project).
    for response in &responses[1..] {
        assert_eq!(response["result"]["isError"], false, "{response}");
        let blocks = response["result"]["content"].as_array().unwrap();
        let images: Vec<_> = blocks.iter().filter(|b| b["type"] == "image").collect();
        assert_eq!(images.len(), 1, "{response}");
        assert_eq!(images[0]["mimeType"], "image/png");
        assert!(images[0]["data"].as_str().unwrap().starts_with("iVBOR"));
    }
    assert!(dir.join("same.png").is_file());
    assert!(dir.join("sprite.png").is_file());
    assert!(!game.join("sprite.png").exists());
}

/// Concurrent MCP `tools/call` requests execute in parallel without blocking each other.
#[test]
fn mcp_dispatches_tool_calls_concurrently() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let barrier = Arc::new(Barrier::new(2));

    // Accept two concurrent WebSocket clients; both MUST arrive before either replies.
    let server = std::thread::spawn(move || {
        let mut threads = Vec::new();
        for _ in 0..2 {
            let (stream, _) = listener.accept().unwrap();
            let b = Arc::clone(&barrier);
            threads.push(std::thread::spawn(move || {
                let mut ws = tungstenite::accept(stream).unwrap();
                let call: Value =
                    serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
                b.wait();
                ws.send(tungstenite::Message::text(
                    json!({"jsonrpc":"2.0","id":call["id"],"result":42}).to_string(),
                ))
                .unwrap();
                let _ = ws.read();
            }));
        }
        for t in threads {
            t.join().unwrap();
        }
    });

    let mut child = og()
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for id in [10, 11] {
        writeln!(
            stdin,
            "{}",
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "method": "tools/call",
                "params": {
                    "name": "execute",
                    "arguments": { "code": "export default og.probe.tick();", "port": port, "timeoutMs": 5000 }
                }
            })
        )
        .unwrap();
    }
    drop(stdin);
    let out = child.wait_with_output().unwrap();
    server.join().unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let mut responses: Vec<Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    responses.sort_by_key(|r| r["id"].as_u64().unwrap());
    assert_eq!(responses.len(), 2);
    assert_eq!(responses[0]["result"]["structuredContent"]["value"], 42);
    assert_eq!(responses[1]["result"]["structuredContent"]["value"], 42);
}
