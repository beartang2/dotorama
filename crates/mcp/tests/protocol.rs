//! 실제 실행 파일을 띄워 MCP 규약으로 대화해 봅니다. Claude가 하는 것과 같은 방식입니다.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

struct Client {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    id: u64,
}

impl Client {
    fn start() -> Self {
        let demo = concat!(env!("CARGO_MANIFEST_DIR"), "/../../games/lantern/assets");
        let mut child = Command::new(env!("CARGO_BIN_EXE_dotorama-mcp"))
            .args(["serve", demo])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let (input, output) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
        let mut client = Self { child, input, output: BufReader::new(output), id: 0 };
        let hello = client.request(
            "initialize",
            json!({
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": {"name": "test", "version": "0"}
            }),
        );
        assert_eq!(hello["serverInfo"]["name"], "dotorama");
        client.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        client
    }

    fn send(&mut self, message: Value) {
        writeln!(self.input, "{message}").unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        let id = self.id;
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        loop {
            let mut line = String::new();
            assert!(self.output.read_line(&mut line).unwrap() > 0, "서버가 먼저 끊었습니다");
            let message: Value = serde_json::from_str(&line).unwrap();
            if message["id"] == id {
                assert!(message.get("error").is_none(), "{message}");
                return message["result"].clone();
            }
        }
    }

    fn call(&mut self, tool: &str, arguments: Value) -> Value {
        self.request("tools/call", json!({"name": tool, "arguments": arguments}))
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn claude_can_list_and_call_tools() {
    let mut client = Client::start();
    let tools = client.request("tools/list", json!({}));
    let names: Vec<_> =
        tools["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    for expected in [
        "overview",
        "scene_read",
        "scene_edit",
        "scene_create",
        "scene_schema",
        "screenshot",
        "play",
        "sprite_read",
        "sprite_write",
    ] {
        assert!(names.contains(&expected), "{expected} 없음: {names:?}");
    }

    let overview = client.call("overview", json!({}));
    assert!(overview["content"][0]["text"].as_str().unwrap().contains("village"));

    let played = client.call(
        "play",
        json!({"scene": "village", "inputs": [{"direction": "right", "seconds": 0.5}]}),
    );
    assert!(played["content"][0]["text"].as_str().unwrap().contains("player_path"));
}

#[test]
fn mistakes_come_back_as_readable_text() {
    let mut client = Client::start();
    let result = client.call(
        "scene_edit",
        json!({"scene": "village", "edits": [{"op": "remove", "id": "없는것"}]}),
    );
    assert_eq!(result["isError"], true);
    assert!(result["content"][0]["text"].as_str().unwrap().contains("있는 id"));
}
