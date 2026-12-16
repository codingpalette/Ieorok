# 구현 및 검증 계획

## 1. 닷이 커스텀 도구를 호출하는지 확인한다

1. 테스트할 ChatGPT 계정과 워크스페이스를 정한다. ChatGPT 웹의 **Plugins → + → Add custom MCP server**가 표시되고 저장 도구를 등록할 권한이 있는지 확인한다. OpenAI는 Business와 Enterprise/Edu에 이 직접 등록 경로를 안내한다. 개인 Plus가 대상이면 공개 플러그인 배포 경로와 닷에서의 사용 가능 여부를 검증한다. [커스텀 MCP 등록](https://help.openai.com/en/articles/12584461-connecting-custom-mcp-servers-in-chatgpt) · [플러그인 배포](https://developers.openai.com/plugins/deploy/submission)
2. 테스트용 `create_note` 도구 하나를 HTTPS `/mcp`에 올린다. 인증을 적용하고 예시 제목과 본문으로만 시험한다. 브라우저의 일반 ChatGPT 대화에서 호출을 확인한 뒤 같은 계정의 **닷 대화**에서 다시 확인한다. 서버 로그의 도구 호출과 닷이 보여 준 결과를 함께 확인한다. [OpenAI 플러그인 테스트](https://developers.openai.com/plugins/deploy/connect-chatgpt) · [닷의 플러그인 연결](https://learn.chatgpt.com/docs/dots/computers-and-apps)
3. 닷에서 호출 가능 여부, 앱 이름을 언급해야 하는지, 저장 전에 확인이 뜨는지를 기록한다. 대상 계정에서 플러그인을 쓸 수 없다면 확인 가능한 워크스페이스로 시험 범위를 정하고, 개인 계정 지원은 별도 검증 항목으로 남긴다.

## 2. 저장과 검색을 연결한다

1. [기술 설계](ARCHITECTURE.md)의 노트 테이블과 로그인 경로를 만든다. 닷과 그록봇에 각각 생성과 읽기 권한을 부여한다.
2. `create_note`, `search_notes`, `get_note`를 구현한다. 노트 상세 화면에서 같은 레코드를 읽는다. HTTPS 배포 후 각 도구 입력과 응답을 MCP Inspector에서 확인한다. [MCP 서버 확인 방법](https://developers.openai.com/plugins/deploy/connect-chatgpt)
3. 닷에서 정식 저장 도구를 연결한다. 그록봇 데스크톱에서 **Connect apps → Add a custom connector → Remote HTTPS**를 열고 같은 `/mcp` 주소를 넣는다. 두 연결 모두 같은 노트 계정으로 로그인한다. [그록봇 커스텀 연결](https://docs.grok.com/grok-bot/computer-and-apps)

## 3. 실제 채팅에서 검증한다

1. 닷에 테스트 문장 `검색 검증 문구는 귤색 책갈피야.`를 보내고 다음 메시지에 “이거 `연동 검증 메모`라는 제목으로 노트에 저장해 줘”라고 말한다. 필요한 경우 저장을 승인한다. 반환된 링크와 DB의 노트 한 건을 확인한다.
2. 그록봇의 새 채팅에서 “내 노트에서 `귤색 책갈피`를 찾아 본문과 원본 링크를 보여줘”라고 한다. 제목 검색도 별도로 시험한다. 닷이 돌려준 링크와 두 검색 결과의 링크가 모두 같은 노트를 가리키는지 확인한다.
3. 로그인한 브라우저에서 링크를 열고 본문이 저장된 문장과 같은지 확인한다. 앱을 지정해서 호출한 시험과 “이거 노트에 저장해 줘”만 보낸 시험은 결과를 따로 기록한다.

| 추가 확인 | 기대 결과 |
| --- | --- |
| 미승인 상태 또는 저장 실패 | 저장 성공 응답이 없고 미승인 요청은 DB에 레코드를 만들지 않는다. |
| 없는 키워드로 검색 | 결과가 없다고 답한다. |
| 다른 계정에서 검색하거나 링크 열기 | 제목, 본문, 검색 결과가 노출되지 않는다. |
| 그록봇 연결로 저장 호출 | 쓰기 권한이 없어 요청이 거부된다. |
| 연결 해제 후 기존 비서에서 재시도 | 다시 인증하기 전까지 요청이 거부된다. |

기록에 실행 날짜, 계정 유형, 입력 문장, 도구 호출 결과, 승인 여부, 노트 ID를 적는다. **완료는 실제 닷과 그록봇에서 같은 노트의 링크와 본문을 확인한 시점이다.**

[프로젝트 문서](README.md) · [제품 요구사항](PRODUCT.md) · [기술 설계](ARCHITECTURE.md)
