use super::*;
use serde_json::{Value, json};
use std::io::Write;
use std::process::Stdio;

/// Both transports preserve caller-relative files while selecting a project;
/// MCP returns only declared image outputs, once each, not echoed inputs.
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

    image.save(dir.join("sheet.png")).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let sheet_dir = dir.to_path_buf();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut ws = tungstenite::accept(stream).unwrap();
        let call: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
        ws.send(tungstenite::Message::text(
            json!({"jsonrpc":"2.0","id":call["id"],"result":{
                "out":sheet_dir,"images":[sheet_dir.join("sheet.png")]
            }})
            .to_string(),
        ))
        .unwrap();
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
    for (id, name, arguments) in [
        (
            1,
            "inspect",
            json!({"target":"compare","args":{"reference":"input.png","render":"input.png","sheet":"same.png","flip":"same.png","project":game}}),
        ),
        (
            2,
            "inspect",
            json!({"target":"sprite","args":{"input":"input.png","out":"sprite.png","project":game}}),
        ),
        (
            3,
            "probe",
            json!({"request":{"method":"capture","params":{}},"port":port}),
        ),
    ] {
        writeln!(input, "{}", json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":name,"arguments":arguments}})).unwrap();
    }
    drop(input);
    let out = child.wait_with_output().unwrap();
    server.join().unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let responses = String::from_utf8(out.stdout).unwrap();
    let responses = responses
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(responses.len(), 3);
    for response in responses {
        assert_eq!(response["result"]["isError"], false, "{response}");
        let blocks = response["result"]["content"].as_array().unwrap();
        let images = blocks
            .iter()
            .filter(|b| b["type"] == "image")
            .collect::<Vec<_>>();
        assert_eq!(images.len(), 1, "{response}");
        assert_eq!(images[0]["mimeType"], "image/png");
        assert!(images[0]["data"].as_str().unwrap().starts_with("iVBOR"));
    }
    assert!(dir.join("same.png").is_file());
    assert!(dir.join("sprite.png").is_file());
    assert!(!game.join("sprite.png").exists());
}
