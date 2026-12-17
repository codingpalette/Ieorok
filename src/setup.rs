//! Register only our stdio server. Never print CLI output (it can include environment values).
use crate::codex;
use serde_json::Value;
use std::{
    ffi::OsStr,
    io::{Read, Seek},
    path::Path,
    process::Stdio,
    time::{Duration, Instant},
};

const FAILED: &str = "Codex CLI를 실행할 수 없어요. 설치 상태와 설정을 확인하세요.";
const CONFLICT: &str =
    "기존 ieorok 설정을 보호하기 위해 중지했어요. 터미널에서 codex mcp get ieorok을 확인하세요.";
type Result<T> = std::result::Result<T, &'static str>;

fn cli(bin: &Path, args: &[&OsStr]) -> Result<(bool, Vec<u8>)> {
    let mut out = tempfile::tempfile().map_err(|_| FAILED)?;
    let mut child = codex::command(bin)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(out.try_clone().map_err(|_| FAILED)?)
        .spawn()
        .map_err(|_| FAILED)?;
    let start = Instant::now();
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            out.rewind().map_err(|_| FAILED)?;
            let mut data = Vec::new();
            out.take(2 * 1024 * 1024)
                .read_to_end(&mut data)
                .map_err(|_| FAILED)?;
            return Ok((status.success(), data));
        }
        if start.elapsed() > Duration::from_secs(12) {
            // This child, including any npm launcher, runs in a dedicated process group.
            #[cfg(unix)]
            unsafe {
                libc::killpg(child.id() as i32, libc::SIGKILL);
            }
            let _ = child.kill();
            let _ = child.wait();
            return Err("Codex 응답 시간이 초과됐어요. 설정을 다시 확인하세요.");
        }
        std::thread::sleep(Duration::from_millis(60));
    }
}
#[derive(Debug, PartialEq)]
enum State {
    Missing,
    Moved,
    Ready,
}
fn state(item: Option<&Value>, exe: &Path) -> Result<State> {
    let Some(item) = item else {
        return Ok(State::Missing);
    };
    let transport = &item["transport"];
    let path = Path::new(transport["command"].as_str().ok_or(CONFLICT)?);
    if item["enabled"] != true
        || transport["type"] != "stdio"
        || transport["args"] != serde_json::json!(["--mcp"])
    {
        return Err(CONFLICT);
    }
    if path == exe {
        return Ok(State::Ready);
    }
    if !path.is_absolute()
        || if cfg!(windows) {
            !path
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("Ieorok.exe"))
        } else {
            !path.ends_with("Contents/MacOS/ieorok")
        }
        || !transport["env"].is_null()
        || !transport["cwd"].is_null()
        || !(transport["env_vars"].is_null() || transport["env_vars"] == serde_json::json!([]))
        || [
            "enabled_tools",
            "disabled_tools",
            "startup_timeout_sec",
            "tool_timeout_sec",
        ]
        .iter()
        .any(|k| !item[k].is_null())
    {
        return Err(CONFLICT);
    }
    Ok(State::Moved)
}
fn read(bin: &Path, exe: &Path) -> Result<State> {
    let (ok, data) = cli(bin, &["mcp".as_ref(), "list".as_ref(), "--json".as_ref()])?;
    if !ok {
        return Err(FAILED);
    }
    let items: Vec<Value> = serde_json::from_slice(&data).map_err(|_| FAILED)?;
    let Some(_) = items.iter().find(|i| i["name"] == "ieorok") else {
        return Ok(State::Missing);
    };
    let (ok, data) = cli(
        bin,
        &[
            "mcp".as_ref(),
            "get".as_ref(),
            "ieorok".as_ref(),
            "--json".as_ref(),
        ],
    )?;
    if !ok {
        return Err(FAILED);
    }
    let item: Value = serde_json::from_slice(&data).map_err(|_| FAILED)?;
    if item["name"] != "ieorok" {
        return Err(CONFLICT);
    }
    state(Some(&item), exe)
}
pub fn connect(install: bool) -> Result<String> {
    let exe = std::env::current_exe().map_err(|_| FAILED)?;
    if exe.starts_with("/Volumes")
        || exe
            .components()
            .any(|c| c.as_os_str() == "AppTranslocation")
    {
        return Err("DMG에서 앱을 응용 프로그램 폴더에 설치한 뒤 다시 실행하세요.");
    }
    let bin = codex::binary().ok_or("Codex CLI를 설치하고 codex login을 실행하세요.")?;
    let mut current = read(&bin, &exe)?;
    if install && current != State::Ready {
        let (ok, _) = cli(
            &bin,
            &[
                "mcp".as_ref(),
                "add".as_ref(),
                "ieorok".as_ref(),
                "--".as_ref(),
                exe.as_os_str(),
                "--mcp".as_ref(),
            ],
        )?;
        if !ok || read(&bin, &exe)? != State::Ready {
            return Err("Codex 등록 확인 실패 · 설정 파일 권한을 확인하세요.");
        }
        current = State::Ready;
    }
    let status = match current {
        State::Ready => "현재 앱에 등록됨 · Codex 새 대화에서 사용하세요.",
        State::Moved => "다른 이어록 경로에 등록돼 있어요. 자동 등록으로 변경하세요.",
        State::Missing => "등록 전 · 자동 등록을 눌러 주세요.",
    };
    let auth = if cli(&bin, &["login".as_ref(), "status".as_ref()])?.0 {
        "로그인 확인"
    } else {
        "로그인 확인 필요 · codex login"
    };
    Ok(format!("Codex CLI · {auth}\n{status}"))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn only_update_our_own_enabled_stdio_server() {
        let path = Path::new("/Applications/이어록.app/Contents/MacOS/ieorok");
        assert_eq!(state(None, path), Ok(State::Missing));
        let mut item =
            json!({"enabled":true,"transport":{"type":"stdio","command":path,"args":["--mcp"]}});
        assert_eq!(state(Some(&item), path), Ok(State::Ready));
        item["transport"]["command"] = json!("/usr/bin/other");
        assert_eq!(state(Some(&item), path), Err(CONFLICT));
        item["transport"]["command"] = json!("/opt/이어록.app/Contents/MacOS/ieorok");
        assert_eq!(state(Some(&item), path), Ok(State::Moved));
        item["transport"]["env"] = json!({"KEY":"secret"});
        assert_eq!(state(Some(&item), path), Err(CONFLICT));
        item["transport"]["env"] = Value::Null;
        item["enabled"] = json!(false);
        assert_eq!(state(Some(&item), path), Err(CONFLICT));
    }
}
