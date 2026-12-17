"""Publish a signed single-release Sparkle feed alongside the exact tested DMG."""
import base64
import hashlib
import json
import tempfile
from email.utils import formatdate
import os
from pathlib import Path
import subprocess
import xml.etree.ElementTree as ET

from version import current

ROOT = Path(__file__).resolve().parents[1]
RELEASES = "https://github.com/codingpalette/Ieorok/releases"
SPARKLE = "http://www.andymatuschak.org/xml-namespaces/sparkle"
S = "{" + SPARKLE + "}"
ET.register_namespace("sparkle", SPARKLE)


def feed(version, dmg, signature, changes):
    rss = ET.Element("rss", version="2.0")
    channel = ET.SubElement(rss, "channel")
    ET.SubElement(channel, "title").text = "이어록"
    ET.SubElement(channel, "language").text = "ko"
    ET.SubElement(channel, S+"bundleIdentifier").text = "app.ieorok.script"
    item = ET.SubElement(channel, "item")
    ET.SubElement(item, "title").text = f"이어록 {version}"
    ET.SubElement(item, "pubDate").text = formatdate(usegmt=True)
    ET.SubElement(item, S+"version").text = version
    ET.SubElement(item, S+"shortVersionString").text = version
    ET.SubElement(item, S+"minimumSystemVersion").text = "12.0"
    ET.SubElement(item, S+"hardwareRequirements").text = "arm64"
    ET.SubElement(item, "description", {S+"descriptionFormat": "plain-text"}).text = changes
    ET.SubElement(item, "enclosure", {
        "url": f"{RELEASES}/download/v{version}/{dmg.name}",
        "type": "application/octet-stream",
        "length": str(dmg.stat().st_size),
        S+"edSignature": signature,
    })
    return ET.tostring(rss, encoding="utf-8", xml_declaration=True)


def windows(version, installer, cmd, secret, public_key="scripts/sparkle.pub"):
    digest = hashlib.sha256(installer.read_bytes()).hexdigest()
    with tempfile.TemporaryDirectory() as temp:
        msg = Path(temp) / "windows.bin"
        msg.write_bytes(f"ieorok-windows-x64-v1\n{version}\n{digest}\n".encode("ascii"))
        sig = subprocess.check_output([*cmd, "-p", msg], input=secret).decode("ascii").strip()
    output = installer.with_name("windows-update.json")
    output.write_text(json.dumps(dict(version=version, sha256=digest, signature=sig)) + "\n")
    subprocess.run(["swift", "scripts/verify-windows.swift", public_key,
                    output, installer], check=True)


def main():
    os.chdir(ROOT)
    key = os.environ.pop("SPARKLE_PRIVATE_KEY", "").strip()
    if os.environ.get("CI") and not key:
        raise SystemExit("Missing signing key in the release environment")
    version = current()
    dmg = ROOT / "target/dist" / f"Ieorok-{version}-macOS-arm64.dmg"
    output = dmg.with_name("appcast.xml")
    notes = subprocess.check_output(["sh", "scripts/notes.sh"], text=True)
    changes = notes.partition("### 설치 방법")[0].strip()
    cmd = ["target/sparkle/bin/sign_update"]
    cmd += ["-f", "-"] if key else ["--account", "app.ieorok.script.release"]
    secret = key.encode() if key else None
    installer = dmg.with_name(f"Ieorok-{version}-Windows-x64-Setup.exe")
    if installer.exists() or os.environ.get("CI"):
        windows(version, installer, cmd, secret)
    sig = subprocess.check_output([*cmd, "-p", dmg], input=secret).strip()
    if len(base64.b64decode(sig, validate=True)) != 64:
        raise SystemExit("Invalid DMG signature")
    output.write_bytes(feed(version, dmg, sig.decode(), changes))
    subprocess.run([*cmd, output], input=secret, check=True)
    subprocess.run(["swift", "scripts/verify-feed.swift", "scripts/sparkle.pub", output, dmg], check=True)


if __name__ == "__main__":
    main()
