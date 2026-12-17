"""Exercise both Sparkle signatures with an ephemeral test key, never the release key."""
import base64
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
from appcast import feed, windows


def keypair():
    return subprocess.check_output(["swift", "-e", """
import Foundation
import CryptoKit
let key = Curve25519.Signing.PrivateKey()
print(key.rawRepresentation.base64EncodedString())
print(key.publicKey.rawRepresentation.base64EncodedString())
"""]).splitlines()


def sign(key, path):
    tool = ROOT / "target/sparkle/bin/sign_update"
    return subprocess.check_output([tool, "-f", "-", "-p", path], input=key).decode().strip()


def test(root):
    key, public = keypair()
    pub = root / "test.pub"
    pub.write_bytes(public)
    dmg = root / "Ieorok-1.7.0-macOS-arm64.dmg"
    dmg.write_bytes(b"test archive")
    sig = sign(key, dmg)
    assert len(base64.b64decode(sig, validate=True)) == 64
    file = root / "appcast.xml"
    file.write_bytes(feed("1.7.0", dmg, sig, "업데이트 <테스트> & 노트"))
    sign(key, file)
    verify = ["swift", ROOT / "scripts/verify-feed.swift", pub, file, dmg]
    subprocess.run(verify, check=True)
    dmg.write_bytes(b"fake archive")
    assert subprocess.run(verify).returncode != 0
    dmg.write_bytes(b"test archive")
    file.write_bytes(file.read_bytes().replace("노트".encode(), "변경".encode()))
    assert subprocess.run(verify).returncode != 0
    print("Rejected changed DMG and changed appcast")
    installer = root / "Ieorok-1.12.0-Windows-x64-Setup.exe"
    installer.write_bytes(b"fixture installer")
    windows("1.12.0", installer, [ROOT / "target/sparkle/bin/sign_update", "-f", "-"], key, pub)
    manifest = root / "windows-update.json"
    verify = ["swift", ROOT / "scripts/verify-windows.swift", pub, manifest, installer]
    installer.write_bytes(b"changed installer")
    assert subprocess.run(verify).returncode != 0
    installer.write_bytes(b"fixture installer")
    manifest.write_bytes(manifest.read_bytes().replace(b"1.12.0", b"1.12.1"))
    assert subprocess.run(verify).returncode != 0
    print("Rejected changed Windows installer and changed version")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        test(Path(directory))
