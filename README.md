# 이어록 (Ieorok)

영상을 보며 장면별 대사를 쓰는 **Apple Silicon Mac용 편집기**입니다. 왼쪽에서 영상을 재생하다가 `⌘ Enter`를 누르면 영상이 멈추고 오른쪽에 현재 시간이 찍힌 입력칸이 열립니다. 대사를 쓴 뒤 같은 키를 누르면 그 장면부터 재생이 이어집니다.

**[최신 버전 다운로드](https://github.com/codingpalette/Ieorok/releases/latest)** · [사용 설명서](DESKTOP.md) · [변경 이력](CHANGELOG.md) · [버전 관리와 배포](RELEASING.md)

## 설치

1. [최신 릴리스](https://github.com/codingpalette/Ieorok/releases/latest)의 **Assets**에서 파일명이 `-macOS-arm64.dmg`로 끝나는 파일을 받으세요.
2. DMG를 열고 **이어록** 아이콘을 **Applications(응용 프로그램)** 폴더로 드래그하세요.
3. 응용 프로그램 폴더에서 이어록을 실행하세요.

현재 배포본은 M1 이상 Mac용입니다. 로컬 서명만 적용했으며 Apple 공증은 받지 않았습니다. 실행이 차단되면 다운로드 출처를 확인하고 [Apple의 앱 열기 안내](https://support.apple.com/ko-kr/102445)를 참고하세요.

## 첫 대사 작성하기

1. 영상 파일을 창에 끌어 놓거나 `⌘ O`로 열고 `⌘ K`로 재생하세요.
2. 원하는 장면에서 `⌘ Enter`를 누르고 대사를 입력하세요. 다시 `⌘ Enter`를 누르면 다음 장면을 보며 작업할 수 있습니다.
3. 오른쪽 목록에서 **시간**을 클릭하면 해당 장면으로 이동하고, **문장**을 클릭하면 대사를 수정할 수 있습니다. 시간을 조정하려면 편집 중 재생 막대를 옮긴 뒤 **현재 시각으로**를 누르세요.
4. `⌘ E`로 대사를 Markdown(`.md`)으로 내보내세요. 일반 텍스트가 필요하면 저장할 때 확장자를 `.txt`로 바꾸세요.

내보낸 파일은 아래처럼 표시됩니다. 한 시간이 넘으면 앞에 시 단위가 붙습니다.

```text
00:14 - 오늘은 처음으로 이 던전에 도전해 볼게요.
00:19 - 잠깐, 화면 왼쪽에 보이는 게 비밀 통로인가요?
01:02:30 - 드디어 마지막 보스까지 왔어요.
```

기존 노트도 위 형식으로 작성했다면 영상을 먼저 열고 **대사 불러오기**로 Markdown 또는 TXT 파일을 선택하세요. 읽어 온 대사는 기존 목록에 시간순으로 합쳐집니다.

## 재생과 편집 단축키

| 단축키 | 동작 |
| --- | --- |
| `⌘ O` | 영상 열기 |
| `⌘ K` | 재생 또는 일시 정지 |
| `⌘ ⌥ ←` / `⌘ ⌥ →` | 3초 뒤로 또는 앞으로 이동 |
| `⌘ Enter` | 현재 시간에 대사 추가 또는 입력 완료 후 재생 |
| `Enter` | 대사 안에서 줄바꿈 |
| `Esc` | 입력한 내용을 유지하고 편집 종료 |
| `⌘ Z` | 편집창 밖에서 마지막으로 삭제한 대사 복구 |
| `⌘ E` | 대사 내보내기 |

편집 중이 아닐 때는 스페이스로 재생을 제어하고 좌우 화살표로 3초씩 이동할 수 있습니다. 영상 아래의 배속 버튼으로 0.5배부터 2배까지 재생 속도를 조절하세요.

## 다른 Mac에서 이어서 작업하기

대사는 영상 파일의 경로를 기준으로 현재 Mac의 `~/Library/Application Support/Ieorok/`에 자동 저장됩니다. 다른 Mac과 자동으로 동기화되지 않습니다.

**영상의 이름이나 위치를 바꾸기 전에도 대사를 먼저 내보내세요.** 다른 Mac에서는 원본 영상과 내보낸 대사 파일을 함께 옮긴 뒤 영상을 열고 **대사 불러오기**를 누르세요. 자동 저장은 밀리초 단위이며, Markdown과 TXT의 시간 표시는 초 단위입니다.

## 소스에서 빌드하기

화면은 Rust와 GPUI로 구현했고 영상 재생에는 AVFoundation을 사용합니다. Apple Silicon Mac에 Rust, Python 3, Xcode 명령줄 도구를 준비한 뒤 저장소 루트에서 실행하세요.

```sh
cargo test --release --locked
sh bundle.sh
open 이어록.app
```

로컬에서 DMG를 만들려면 `sh scripts/dmg.sh`를 실행하세요. 결과물은 `target/dist/`에 저장됩니다.

## 버전 관리와 배포

앱 버전은 [Cargo.toml](Cargo.toml)의 `package.version`을 따릅니다. `v0.1.0` 같은 버전 태그를 푸시하면 [GitHub Actions](https://github.com/codingpalette/Ieorok/actions/workflows/release.yml)가 버전과 변경 이력을 확인하고 테스트와 빌드를 실행하도록 설정돼 있습니다. 검증이 끝나면 DMG와 SHA-256 체크섬 파일을 [GitHub Releases](https://github.com/codingpalette/Ieorok/releases)에 게시합니다.

버전을 올리는 명령, 릴리스 노트 작성법, 수동 재실행 절차는 [배포 안내서](RELEASING.md)에 정리했습니다.

<details>
<summary>초기 기획 문서</summary>

AI 비서 연동 노트 앱을 구상할 때 작성한 초안입니다. 현재 배포한 대사 편집기의 기능은 [사용 설명서](DESKTOP.md)에서 확인하세요.

[제품 요구사항](PRODUCT.md) · [기술 설계](ARCHITECTURE.md) · [구현 계획](IMPLEMENTATION.md)

</details>
