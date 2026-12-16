"""Read the package version, verify a release tag, or prepare the next version."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess


def current():
    data = subprocess.check_output(
        ["cargo", "metadata", "--no-deps", "--format-version", "1", "--locked"]
    )
    version = json.loads(data)["packages"][0]["version"]
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise SystemExit("Expected a stable MAJOR.MINOR.PATCH version")
    return version


def bump(version, part):
    numbers = [int(n) for n in version.split(".")]
    index = ("major", "minor", "patch").index(part)
    numbers[index] += 1
    numbers[index + 1:] = [0] * (2 - index)
    new = ".".join(map(str, numbers))
    manifest, lock = Path("Cargo.toml"), Path("Cargo.lock")
    original, old_lock = manifest.read_text(), lock.read_bytes()
    changed, count = re.subn(
        rf'(?m)^version = "{re.escape(version)}"$', f'version = "{new}"', original
    )
    if count != 1:
        raise SystemExit("Cannot identify the package version in Cargo.toml")
    try:
        manifest.write_text(changed)
        subprocess.run(["cargo", "update", "--offline", "-p", "ieorok"], check=True)
        if current() != new:
            raise SystemExit("Version update failed")
    except BaseException:
        manifest.write_text(original)
        lock.write_bytes(old_lock)
        raise
    return new


def main():
    os.chdir(Path(__file__).resolve().parents[1])
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bump", nargs="?", choices=("major", "minor", "patch"))
    parser.add_argument("--check", metavar="TAG")
    args = parser.parse_args()
    version = current()
    if args.check is not None:
        if args.bump:
            parser.error("Cannot bump and check at the same time")
        if args.check != "v" + version:
            parser.error(f"Expected v{version}, got {args.check!r}")
    print(bump(version, args.bump) if args.bump else version)


if __name__ == "__main__":
    main()
