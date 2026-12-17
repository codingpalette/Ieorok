//! Optional test URL. The gateway retains its own authentication and loopback binding.
use std::{
    io::{BufRead, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

pub struct Tunnel {
    child: Child,
    updates: mpsc::Receiver<String>,
    pub address: Option<String>,
    start: Instant,
}

fn address(line: &str) -> Option<String> {
    line.split_whitespace().find_map(|word| {
        let label = word
            .strip_prefix("https://")?
            .trim_end_matches('/')
            .strip_suffix(".trycloudflare.com")?;
        if label.is_empty()
            || label.len() > 63
            || !label
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return None;
        }
        Some(format!("https://{label}.trycloudflare.com/mcp"))
    })
}

impl Tunnel {
    pub fn start(port: u16) -> Result<Self, &'static str> {
        #[cfg(windows)]
        let bin = crate::platform::executable("cloudflared.exe")
            .ok_or("cloudflared.exe를 PATH에 추가하세요.")?;
        #[cfg(unix)]
        let bin = [
            "/opt/homebrew/bin/cloudflared",
            "/usr/local/bin/cloudflared",
        ]
        .into_iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .ok_or("cloudflared 설치가 필요해요. 터미널에서 brew install cloudflared를 실행하세요.")?;
        Self::launch(&bin, port)
    }
    fn launch(bin: &Path, port: u16) -> Result<Self, &'static str> {
        let host = format!("127.0.0.1:{port}");
        // The shell waits for EOF from this app, even after a crash. Arguments
        // are positional parameters and are never evaluated as shell source.
        #[cfg(unix)]
        let guard = r#"
            "$@" </dev/null &
            child=$!
            exec 2>/dev/null
            read -r unused
            kill -KILL "$child" 2>/dev/null
            wait "$child" 2>/dev/null
        "#;
        #[cfg(windows)]
        let mut command = crate::platform::command(bin);
        #[cfg(unix)]
        let mut command = Command::new("/bin/sh");
        #[cfg(unix)]
        command
            .args(["-c", guard, "ieorok-tunnel"])
            .arg(bin)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", "/var/empty")
            .current_dir("/");
        let mut child = command
            .args([
                "tunnel",
                "--no-autoupdate",
                "--url",
                &format!("http://{host}"),
                "--http-host-header",
                &host,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|_| "임시 HTTPS를 실행할 수 없어요.")?;
        let log = child.stderr.take().unwrap();
        let (tx, updates) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            for line in BufReader::new(log).lines().map_while(Result::ok) {
                if let Some(url) = address(&line) {
                    let _ = tx.try_send(url);
                }
            }
        });
        Ok(Self {
            child,
            updates,
            address: None,
            start: Instant::now(),
        })
    }
    pub fn poll(&mut self) -> Result<bool, &'static str> {
        match self.updates.try_recv() {
            Ok(url) => {
                self.address = Some(url);
                Ok(true)
            }
            Err(mpsc::TryRecvError::Empty)
                if self.address.is_some() || self.start.elapsed() < Duration::from_secs(45) =>
            {
                Ok(false)
            }
            _ => Err("임시 HTTPS 연결이 종료됐어요. 네트워크와 cloudflared를 확인하세요."),
        }
    }
}
impl Drop for Tunnel {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        #[cfg(windows)]
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    #[test]
    fn reject_misleading_hosts() {
        for bad in [
            "http://a.trycloudflare.com",
            "https://a.trycloudflare.com.example.com",
            "https://a.b.trycloudflare.com",
            "https://x@a.trycloudflare.com",
            "https://a.trycloudflare.com/path",
        ] {
            assert!(address(bad).is_none());
        }
    }
    #[test]
    fn mock_tunnel_waits_for_close_and_only_uses_loopback() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("mock cloudflared");
        std::fs::write(&bin,r#"#!/bin/sh
test "$*" = "tunnel --no-autoupdate --url http://127.0.0.1:3333 --http-host-header 127.0.0.1:3333" || exit 1
echo "| https://test-9.trycloudflare.com |" >&2
exec sleep 30
"#).unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o700)).unwrap();
        let mut tunnel = Tunnel::launch(&bin, 3333).unwrap();
        let start = Instant::now();
        while !tunnel.poll().unwrap() {
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(
            tunnel.address.as_deref(),
            Some("https://test-9.trycloudflare.com/mcp")
        );
        drop(tunnel);
        assert!(start.elapsed() < Duration::from_secs(6));
    }
}
