# 버전 관리와 macOS 배포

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

[GitHub Actions](https://github.com/codingpalette/Ieorok/actions/workflows/release.yml)는 `v숫자.숫자.숫자` 태그가 올라오면 버전과 변경 이력을 확인하고 Apple Silicon 환경에서 테스트와 빌드를 실행한다. DMG를 열어 서명, 아키텍처, 앱 버전과 Applications 링크를 확인한 뒤 [GitHub Releases](https://github.com/codingpalette/Ieorok/releases)에 DMG와 SHA-256 검증 파일을 게시한다.

두 파일을 같은 폴더에 받은 뒤 아래처럼 검증할 수 있다. 파일명은 받은 버전에 맞춘다.

```sh
shasum -a 256 -c Ieorok-0.1.0-macOS-arm64.dmg.sha256
```

네트워크 오류로 푸시가 실패해 로컬에만 태그가 남았다면 커밋을 확인하고 `git push --atomic origin main refs/tags/v0.1.1`처럼 해당 태그를 다시 푸시한다. GitHub 실행 중 일시적인 오류는 Actions에서 재시도한다.

기존 태그의 실행 기록이 없거나 DMG 패키징을 수정한 경우 Actions → macOS DMG release → Run workflow에서 main을 선택하고 해당 태그를 입력한다. 수동 실행은 앱 소스와 변경 이력을 태그에서 가져오고 DMG 생성 스크립트만 선택한 브랜치에서 가져온다. 이미 공개된 버전을 수정할 때는 새 버전으로 배포한다.

## v1.0 설치 검증

`sh scripts/dmg.sh`는 읽기 전용으로 마운트한 DMG의 설치 도구를 임시 홈에서 실행합니다. 신규 설치, 이전 앱 보관, 알 수 없는 앱과 심볼릭 링크의 보존을 검사합니다. Codex CLI가 있는 Mac에서는 `sh bundle.sh && sh tests/codex-setup.sh "$PWD/이어록.app"`으로 임시 CODEX_HOME에서 등록, 중복 실행, 충돌, 경로 갱신을 확인할 수 있습니다. 모델 요청은 보내지 않습니다.

태그 푸시로 연속된 마이너 버전을 빌드할 때 직전 마이너 버전의 첫 태그가 있으면 해당 DMG가 공개된 뒤 게시합니다. 30분이 지나면 게시를 중지합니다. 실패한 버전의 문제를 해결한 뒤 해당 릴리스 작업을 다시 실행하세요.
