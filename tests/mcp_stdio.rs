#[cfg(unix)]
use std::os::unix::net::UnixListener;
#[cfg(windows)]
#[path = "../src/mcp/local.rs"]
mod local;
#[cfg(windows)]
mod script {
    pub fn write_atomic(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
        std::fs::write(path, data)
    }
}

use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
    sync::mpsc,
    time::Duration,
};

#[test]
fn stdio_discovers_tools_and_exchanges_a_scene_only_while_sharing() {
    #[cfg(windows)]
    let home = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    let home = tempfile::tempdir_in("/tmp").unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ieorok"))
        .arg("--mcp")
        .env("HOME", home.path())
        .env("LOCALAPPDATA", home.path())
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
    assert_eq!(tools.len(), 12);
    for name in [
        "get_video_info",
        "search_notes",
        "get_note",
        "create_note",
        "update_note",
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
            !name.starts_with("submit")
                && !matches!(name, "seek_video" | "create_note" | "update_note")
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
    // Exercise both directions using the shipped executable and a fixture editor.
    #[cfg(windows)]
    let dir = home.path().join("Ieorok/IPC");
    #[cfg(unix)]
    let dir = home.path().join(".ieorok");
    std::fs::create_dir_all(&dir).unwrap();
    #[cfg(windows)]
    let (listener, key) = local::listen(&dir).unwrap();
    #[cfg(unix)]
    let listener = UnixListener::bind(dir.join("editor.sock")).unwrap();
    let editor = std::thread::spawn(move || {
        for (expected, content) in [
            (
                json!({"Context":{"video_id":"movie","ms":9123}}),
                json!([
                    {"type":"text","text":json!({"scene_id":"shot","ms":9123}).to_string()},
                    {"type":"image","mimeType":"image/png","data":"iVBORw0KGgo="}
                ]),
            ),
            (
                json!({"Suggest":{"scene_id":"shot","lines":["여기서 시작해요."]}}),
                json!([{"type":"text","text":"검토 대기"}]),
            ),
        ] {
            #[cfg(unix)]
            let (mut socket, _) = listener.accept().unwrap();
            #[cfg(windows)]
            let mut socket = futures_lite::future::block_on(async {
                let (mut client, _) = listener.accept().await.unwrap();
                local::authenticate(&mut client, &key).await.unwrap();
                let socket = client.into_inner().unwrap();
                socket.set_nonblocking(false).unwrap();
                socket
            });
            let input: Value = serde_json::from_reader(&socket).unwrap();
            assert_eq!(input, expected);
            serde_json::to_writer(&mut socket, &json!({"content":content,"isError":false}))
                .unwrap();
        }
    });
    let result = rpc(
        4,
        "tools/call",
        json!({"name":"get_scene_context","arguments":{"video_id":"movie","ms":9123}}),
    );
    assert_eq!(result["content"][1]["data"], "iVBORw0KGgo=");
    let scene: Value =
        serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();
    let receipt = rpc(
        5,
        "tools/call",
        json!({"name":"submit_suggestions","arguments":{"scene_id":scene["scene_id"],"lines":["여기서 시작해요."]}}),
    );
    assert_eq!(receipt["content"][0]["text"], "검토 대기");
    editor.join().unwrap();
    let closed = rpc(
        6,
        "tools/call",
        json!({"name":"get_video_info","arguments":{}}),
    );
    assert_eq!(closed["isError"], true);
    drop(stdin);
    assert!(child.wait().unwrap().success());
}
