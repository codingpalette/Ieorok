//! Signed Windows update metadata. Only a numeric version is accepted from
//! the manifest. The download host, target and installer name are compiled in.
use super::{Context, PathBuf, PromptLevel, Studio, Window, folder, fs, platform, write_atomic};
use base64::{Engine, engine::general_purpose::STANDARD};
use ring::signature::{ED25519, UnparsedPublicKey};
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};

const RELEASES: &str = "https://github.com/codingpalette/Ieorok/releases";
const KEY: &str = include_str!("../../scripts/sparkle.pub");
type Result<T> = std::result::Result<T, &'static str>;
const INVALID: &str = "업데이트 서명 또는 파일이 올바르지 않아 설치를 중단했어요.";
const NETWORK: &str = "GitHub에서 업데이트를 받지 못했어요. 네트워크를 확인하세요.";

#[derive(serde::Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Release {
    version: String,
    sha256: String,
    signature: String,
}
fn version(s: &str) -> Result<[u32; 3]> {
    let mut parts = s.split('.');
    let mut out = [0; 3];
    for num in &mut out {
        let part = parts.next().ok_or(INVALID)?;
        *num = part.parse::<u32>().map_err(|_| INVALID)?;
        if num.to_string() != part {
            return Err(INVALID);
        }
    }
    if parts.next().is_some() {
        return Err(INVALID);
    }
    Ok(out)
}
impl Release {
    fn verify(&self, key: &[u8], installed: &str) -> Result<bool> {
        let next = version(&self.version)?;
        if self.sha256.len() != 64 || !self.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(INVALID);
        }
        let bytes = format!("ieorok-windows-x64-v1\n{}\n{}\n", self.version, self.sha256);
        let sig = STANDARD.decode(&self.signature).map_err(|_| INVALID)?;
        UnparsedPublicKey::new(&ED25519, key)
            .verify(bytes.as_bytes(), &sig)
            .map_err(|_| INVALID)?;
        Ok(next > version(installed)?)
    }
    fn matches(&self, data: &[u8]) -> bool {
        format!("{:x}", Sha256::digest(data)) == self.sha256
    }
    fn download(&self) -> Result<PathBuf> {
        let name = format!("Ieorok-{}-Windows-x64-Setup.exe", self.version);
        let bytes = fetch(
            &format!("{RELEASES}/download/v{}/{name}", self.version),
            96 * 1024 * 1024,
        )?;
        if !self.matches(&bytes) {
            return Err(INVALID);
        }
        let path = folder().join("Updates").join(name);
        write_atomic(&path, &bytes).map_err(|_| "설치 파일을 저장하지 못했어요.")?;
        Ok(path)
    }
}
fn fetch(url: &str, limit: usize) -> Result<Vec<u8>> {
    use std::{io::Read, process::Stdio};
    let mut child = platform::curl()
        .args([
            "-q",
            "-fsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-time",
            "120",
            "--connect-timeout",
            "10",
            "--url",
            url,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| NETWORK)?;
    let mut data = Vec::new();
    let read = child
        .stdout
        .take()
        .unwrap()
        .take(limit as u64 + 1)
        .read_to_end(&mut data);
    if read.is_err() || data.len() > limit {
        let _ = child.kill();
    }
    if !child.wait().is_ok_and(|s| s.success()) || read.is_err() || data.len() > limit {
        return Err(NETWORK);
    }
    Ok(data)
}
fn check() -> Result<Option<Release>> {
    let bytes = fetch(
        &format!("{RELEASES}/latest/download/windows-update.json"),
        8192,
    )?;
    let item: Release = serde_json::from_slice(&bytes).map_err(|_| INVALID)?;
    let key = STANDARD.decode(KEY.trim()).map_err(|_| INVALID)?;
    Ok(item
        .verify(&key, env!("CARGO_PKG_VERSION"))?
        .then_some(item))
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

impl Studio {
    pub fn check_windows(&mut self, manual: bool, w: &mut Window, cx: &mut Context<Self>) {
        if !manual && !self.prefs.check_updates {
            return;
        }
        let marker = folder().join("last-update-check");
        let last = fs::read_to_string(&marker)
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        if self.checking || (!manual && last <= now() && now() - last < 86400) {
            return;
        }
        self.checking = true;
        cx.notify();
        cx.spawn_in(w,async move |this,cx|{
            let result=cx.background_executor().spawn(async{check()}).await;
            let Ok(Some((choice,release)))=this.update_in(cx,|s,w,cx| {
                if result.is_ok(){let _=write_atomic(&marker,now().to_string().as_bytes());}
                if let Ok(Some(release))=result{
                    let choice=w.prompt(PromptLevel::Info,&format!("이어록 v{} 업데이트",release.version),
                        Some("설치 파일을 내려받고 검증한 뒤 이어록을 종료하고 설치 마법사를 엽니다. 반영하지 않은 AI 결과는 먼저 저장하세요."),
                        &["업데이트","나중에"],cx);
                    return Some((choice,release))
                }
                s.checking=false;cx.notify();
                if manual {
                    let msg=result.err().unwrap_or("최신 버전을 사용하고 있어요.");
                    _=w.prompt(PromptLevel::Info,msg,None,&["확인"],cx);
                }
                None
            }) else {return};
            let install=if matches!(choice.await,Ok(0)) {
                Some(cx.background_executor().spawn(async move {release.download()}).await)
            } else {None};
            _=this.update_in(cx,|s,w,cx|{
                s.checking=false;cx.notify();
                let Some(install)=install else {return};
                s.sync_input(cx);
                let error=match install{
                    Err(msg)=>msg,
                    Ok(_) if s.update_busy() || s.sharing.is_some() || s.gateway.is_some() =>
                        "저장 상태를 확인하고 AI 작업과 MCP 공유를 종료한 뒤 다시 시도하세요.",
                    Ok(path)=>{
                        if std::process::Command::new(&path).spawn().is_ok(){cx.quit();return}
                        "설치 마법사를 열지 못했어요."
                    }
                };
                _=w.prompt(PromptLevel::Warning,error,None,&["확인"],cx);
            });
        }).detach()
    }
}

#[test]
fn signed_version_and_hash_are_required() {
    use ring::{
        rand::SystemRandom,
        signature::{Ed25519KeyPair, KeyPair},
    };
    let keys = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
    let signer = Ed25519KeyPair::from_pkcs8(keys.as_ref()).unwrap();
    let key = signer.public_key().as_ref();
    let hash = format!("{:x}", Sha256::digest(b"fixture"));
    let signature = signer.sign(format!("ieorok-windows-x64-v1\n1.12.0\n{hash}\n").as_bytes());
    let mut item = Release {
        version: "1.12.0".into(),
        sha256: hash,
        signature: STANDARD.encode(signature.as_ref()),
    };
    assert!(item.verify(key, "1.9.0").unwrap());
    assert!(!item.verify(key, "1.12.0").unwrap());
    assert!(!item.verify(key, "2.0.0").unwrap());
    assert!(item.matches(b"fixture") && !item.matches(b"changed"));
    item.version = "1.13.0".into();
    assert!(item.verify(key, "1.12.0").is_err());
    assert!(version("1.2.3/../").is_err());
}

#[test]
fn verify_published_installer_when_supplied() {
    let Some(dir) = std::env::var_os("IEOROK_VERIFY_WINDOWS_RELEASE") else {
        return;
    };
    let root = PathBuf::from(dir);
    let bytes = fs::read(root.join("windows-update.json")).unwrap();
    let item: Release = serde_json::from_slice(&bytes).unwrap();
    let key = STANDARD.decode(KEY.trim()).unwrap();
    assert!(!item.verify(&key, env!("CARGO_PKG_VERSION")).unwrap());
    assert_eq!(item.version, env!("CARGO_PKG_VERSION"));
    let exe = root.join(format!("Ieorok-{}-Windows-x64-Setup.exe", item.version));
    assert!(item.matches(&fs::read(exe).unwrap()));
}
