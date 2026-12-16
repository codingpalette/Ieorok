use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
    sync::mpsc,
    time::Duration,
};

#[test]
fn stdio_discovers_eight_tools_without_opening_a_window_or_sharing_data() {
    let home = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ieorok"))
        .arg("--mcp")
        .env("HOME", home.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let mut rpc = |id: u32, method: &str, params: Value| {
        let mut packet = json!({"jsonrpc":"2.0","method":method,"params":params});
        if id > 0 {
            packet["id"] = json!(id);
        }
        writeln!(stdin, "{packet}").unwrap();
        if id == 0 {
            return Value::Null;
        }
        let Ok(line) = rx.recv_timeout(Duration::from_secs(10)) else {
            let _ = child.kill();
            let _ = child.wait();
            panic!("No stdio reply for {method}");
        };
        let reply: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(reply["id"], id);
        assert!(reply.get("error").is_none(), "{reply}");
        reply["result"].clone()
    };
    let init = rpc(
        1,
        "initialize",
        json!({
            "protocolVersion":"2025-06-18","capabilities":{},
            "clientInfo":{"name":"ieorok-tests","version":"1"}
        }),
    );
    assert_eq!(init["serverInfo"]["version"], env!("CARGO_PKG_VERSION"));
    rpc(0, "notifications/initialized", json!({}));
    let list = rpc(2, "tools/list", json!({}));
    let tools = list["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 8);
    for name in [
        "get_video_info",
        "get_dialogues",
        "get_references",
        "capture_scene",
        "get_scene_context",
        "submit_suggestions",
        "submit_draft",
        "seek_video",
    ] {
        let tool = tools.iter().find(|t| t["name"] == name).unwrap();
        assert_eq!(
            tool["annotations"]["readOnlyHint"],
            !name.starts_with("submit") && name != "seek_video"
        );
        assert_eq!(tool["inputSchema"]["type"], "object");
    }
    let result = rpc(
        3,
        "tools/call",
        json!({"name":"get_video_info","arguments":{}}),
    );
    assert_eq!(result["isError"], true);
    assert!(
        result["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("MCP 연결")
    );
    drop(stdin);
    assert!(child.wait().unwrap().success());
}
