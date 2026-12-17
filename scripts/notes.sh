#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
version=$(python3 scripts/version.py)
notes=$(awk -v header="## $version" '
    /^## / { selected = ($0 == header); next }
    selected { print }
' CHANGELOG.md)
if ! printf '%s\n' "$notes" | grep -q '[^[:space:]]'; then
    echo "Add release notes under ## $version in CHANGELOG.md" >&2
    exit 1
fi
printf '%s\n\n' "$notes"
cat <<'EOF'
### 설치 방법

Windows x64에서는 Windows-x64-Setup.exe 파일을 실행하세요. 업데이트 전에 이어록과 연결된 MCP 세션을 닫으세요. Windows 개발자 서명이 없는 빌드입니다.

Apple Silicon Mac에서 아래의 DMG 파일을 열고 **이어록 설치.command**를 실행하거나 **이어록**을 **Applications** 폴더로 드래그하세요.
이 빌드에는 로컬 서명만 적용했으며 Apple 공증을 받지 않았습니다.
실행이 차단되면 출처를 확인한 뒤 [Apple 안내](https://support.apple.com/ko-kr/102445)를 참고하세요.
EOF
