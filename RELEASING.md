# 버전 관리와 Windows·macOS 배포

기준 버전은 `Cargo.toml`의 `package.version`이다. 창 제목, 앱 정보, DMG 이름과 릴리스 태그에 이 버전을 쓴다. `main`에 일반 커밋을 올리면 배포되지 않는다.

## 다음 버전 준비

변경 사항을 main에 커밋하고 현재 버전을 `python3 scripts/version.py`로 확인한다. 아래 명령 중 하나를 선택한다. 예시는 0.1.0에서 시작한다.

| 변경 | 명령 | 다음 버전 |
| --- | --- | --- |
| 오류 수정 | `python3 scripts/version.py patch` | 0.1.1 |
| 기능 추가 | `python3 scripts/version.py minor` | 0.2.0 |
| 호환성이 깨지는 변경 | `python3 scripts/version.py major` | 1.0.0 |

명령은 Cargo.toml과 Cargo.lock을 갱신한다. 로컬 의존성 캐시가 비어 있으면 먼저 `cargo fetch --locked`를 실행한다.
CHANGELOG.md 상단에 새 버전의 제목(예: `## 0.1.1`)과 사용자에게 알릴 변경 사항을 쓴다.

## 확인과 공개

Apple Silicon Mac에서 Rust, rustfmt, Python 3, Xcode 명령줄 도구로 실행한다.

```sh
sh scripts/notes.sh
sh scripts/dmg.sh
git add Cargo.toml Cargo.lock CHANGELOG.md
git commit -m "Release v$(python3 scripts/version.py)"
sh scripts/release.sh
```

로컬 DMG는 `target/dist/`에 생성된다. 마지막 명령은 작업 폴더, 릴리스 노트, 포맷과 테스트를 확인하고 main과 새 태그를 함께 푸시한다. 이 시점부터 **공개 배포**가 진행된다.

[GitHub Actions](https://github.com/codingpalette/Ieorok/actions/workflows/release.yml)는 `v숫자.숫자.숫자` 태그가 올라오면 버전과 변경 이력을 확인하고 Apple Silicon 환경에서 테스트와 빌드를 실행한다. DMG를 열어 서명, 아키텍처, 앱 버전과 Applications 링크를 확인한 뒤 [GitHub Releases](https://github.com/codingpalette/Ieorok/releases)에 DMG, SHA-256 검증 파일과 서명된 appcast.xml을 함께 게시한다.

두 파일을 같은 폴더에 받은 뒤 아래처럼 검증할 수 있다. 파일명은 받은 버전에 맞춘다.

```sh
shasum -a 256 -c Ieorok-0.1.0-macOS-arm64.dmg.sha256
```

네트워크 오류로 푸시가 실패해 로컬에만 태그가 남았다면 커밋을 확인하고 `git push --atomic origin main refs/tags/v0.1.1`처럼 해당 태그를 다시 푸시한다. GitHub 실행 중 일시적인 오류는 Actions에서 재시도한다.

재실행할 때는 해당 릴리스의 Actions 기록에서 다시 실행한다. 수동 실행은 브랜치 대신 해당 태그를 ref로 지정하고 입력 tag도 같은 값으로 설정한다. 이미 공개된 릴리스의 변경은 새 버전으로 배포한다.

## Windows 빌드와 업데이트 검증

- Windows 워크플로는 x64 MSVC로 빌드하고 합성 MP4 재생과 캡처, 한글 노트, 로컬 MCP 통신을 테스트한다. Inno Setup 6으로 만든 설치 프로그램을 격리된 CI 환경에서 설치하고 실행한다. 재설치와 제거 후 보관함의 해시가 같아야 한다.
- 릴리스 작업은 Windows 설치 파일의 체크섬을 확인한 다음 Mac DMG와 함께 업데이트 정보를 서명한다. `windows-update.json`의 Ed25519 서명은 플랫폼 식별자, 버전, 설치 파일의 SHA-256을 포함한다. 공개 후 `swift scripts/verify-windows.swift scripts/sparkle.pub windows-update.json Ieorok-1.12.0-Windows-x64-Setup.exe`로 검증한다.
- 정식 릴리스에는 DMG와 Setup.exe, 각 SHA-256 파일, appcast.xml, windows-update.json 총 여섯 파일을 포함한다. Windows 게시자 서명과 Apple 공증은 별도다.

## Sparkle 서명과 테스트

- `sh bundle.sh`와 `sh scripts/dmg.sh`는 [Sparkle 2.11.0](https://github.com/sparkle-project/Sparkle/releases/tag/2.11.0)을 내려받고 고정된 SHA-256으로 검증한다. 번들에 프레임워크와 라이선스를 포함한다. 일반 `cargo run`과 MCP 서버에는 업데이트 프로세스가 없다.
- [Sparkle 배포 가이드](https://sparkle-project.org/documentation/publishing/)에 따라 서명된 피드에 변경 사항을 포함한다. 피드는 최신 정식 릴리스의 `appcast.xml`이고 DMG는 태그별 고정 주소를 쓴다. 이후 정식 릴리스에도 세 파일을 모두 첨부해야 한다.
- `scripts/sparkle.pub`는 앱에 포함되는 공개 키다. GitHub Actions의 `ieorok-releases` 환경은 버전 태그에서만 사용할 수 있다. `SPARKLE_PRIVATE_KEY`는 서명 단계의 표준 입력으로만 전달한다. 릴리스 태그와 워크플로 변경은 신뢰하는 관리자만 다룬다.
- 로컬 배포용 키체인 계정은 `app.ieorok.script.release`다. [키 관리 안내](https://sparkle-project.org/documentation/)를 참고해 키를 안전한 별도 위치에도 백업한다. 키를 잃으면 기존 설치본이 새 서명을 인식하지 못한다. 비밀 키는 저장소나 로그에 남기지 않는다.
- DMG 생성 후 `python3 -B tests/sparkle.py`로 임시 키를 사용한 서명 및 변조 거부 검사를 한다. 로컬 서명은 키가 있는 Mac에서 `python3 -B scripts/appcast.py`로 처리한다. 키체인에서 접근 승인이 필요할 수 있다. 서명 후 DMG와 피드는 수정하지 않는다.
- 공개 후 DMG와 피드를 다시 내려받아 `swift scripts/verify-feed.swift scripts/sparkle.pub appcast.xml Ieorok-1.7.0-macOS-arm64.dmg`처럼 한 번 더 확인한다. Sparkle 서명과 Apple Developer ID 서명 및 공증은 별개다.

## v1.0 설치 검증

`sh scripts/dmg.sh`는 읽기 전용으로 마운트한 DMG의 설치 도구를 임시 홈에서 실행합니다. 신규 설치, 이전 앱 보관, 알 수 없는 앱과 심볼릭 링크의 보존을 검사합니다. Codex CLI가 있는 Mac에서는 `sh bundle.sh && sh tests/codex-setup.sh "$PWD/이어록.app"`으로 임시 CODEX_HOME에서 등록, 중복 실행, 충돌, 경로 갱신을 확인할 수 있습니다. 모델 요청은 보내지 않습니다.

태그 푸시로 연속된 마이너 버전을 빌드할 때 직전 마이너 버전의 첫 태그가 있으면 해당 DMG가 공개된 뒤 게시합니다. 30분이 지나면 게시를 중지합니다. 실패한 버전의 문제를 해결한 뒤 해당 릴리스 작업을 다시 실행하세요.
