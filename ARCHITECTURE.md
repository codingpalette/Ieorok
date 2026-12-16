# 기술 설계

## 서버 구성

웹 화면과 MCP 서버를 같은 서비스로 배포한다. `GET /notes/{id}`는 로그인한 사용자에게 노트를 보여준다. 두 비서는 HTTPS `/mcp`의 Streamable HTTP 연결을 사용한다. 두 경로는 같은 데이터베이스와 소유권 검사 로직을 사용한다. [OpenAI MCP 연결](https://developers.openai.com/plugins/deploy/connect-chatgpt) · [그록봇 MCP 지원](https://docs.grok.com/grok-bot/mcp)

초기 기술 구성으로 Node.js와 TypeScript, MCP SDK, PostgreSQL을 제안한다. 로그인과 MCP 권한 위임에는 두 클라이언트에서 동작하는 OAuth 제공자를 사용한다. 호스팅과 인증 제공자는 연결 시험 후 정한다.

## 노트 데이터

| 필드 | 형식 | 의미 |
| --- | --- | --- |
| `id` | UUID | 노트의 고유 ID와 상세 링크의 경로 값 |
| `owner_id` | UUID | 서버가 로그인 정보에서 확인한 노트 계정 ID |
| `title` | text | 제목 |
| `body_markdown` | text | 저장 요청에서 받은 마크다운 본문 |
| `created_at` | timestamptz | 서버가 기록한 생성 시각 |

같은 계정에 제목이 같은 노트도 저장할 수 있다. UUID를 기준으로 노트를 다시 연다. 제목과 본문은 원문 그대로 저장하고 검색 비교용 값에 유니코드 NFC 정규화를 적용한다. 첫 버전은 부분 일치로 검색한다. 제목 일치 결과를 먼저 두고, 같은 조건에서는 최신순으로 보여준다. 검색 결과는 최대 10건을 기본값으로 제안한다.

## MCP 도구 계약

| 도구 | 입력 | 성공 응답 | 서버 권한 |
| --- | --- | --- | --- |
| `create_note` | `title`, `body_markdown` | `id`, `title`, `url`, `created_at` | `notes:create` |
| `search_notes` | `query` | `results[]`의 `id`, `title`, `snippet`, `url` | `notes:read` |
| `get_note` | `id` | `id`, `title`, `body_markdown`, `url`, `created_at` | `notes:read` |

- `create_note`는 데이터베이스에 기록된 뒤에 응답한다. 제목과 본문 각각에 내용이 있는지 검증한다. 저장 중 응답이 끊기면 호출을 반복하기 전에 기록 여부를 확인한다. 재호출 시 새 노트가 생길 수 있으므로 `idempotentHint`는 `false`로 둔다.
- `search_notes`는 빈 검색어를 검증 오류로 반환한다. 검색 결과가 없으면 `results`는 빈 배열이다. 조회 도구에는 MCP의 읽기 전용 표식을 추가한다.
- `get_note`는 노트를 찾을 수 없거나 다른 계정 소유일 때 같은 미발견 결과를 반환한다. 링크에도 동일한 소유권 검사를 적용한다.

## 인증과 권한

닷과 그록봇은 같은 노트 계정으로 로그인하되 각각 별도 권한을 받는다. 기본 권한은 닷의 `notes:create`와 그록봇의 `notes:read`다. 서버는 인증된 연결에 부여한 권한과 계정 ID를 매 요청 검증한다. 비서가 도구 입력으로 보낸 사용자 ID나 비서 이름은 권한 판단에 사용하지 않는다.

공개 HTTPS 연결에는 OAuth와 PKCE를 적용한다. 연결 해제 시 해당 비서의 권한을 철회하고, 기존 토큰으로 새 요청이 거부되는지 확인한다. 로그에는 도구 이름, 결과, 요청 ID를 남긴다. 본문과 인증 토큰은 로그에서 제외한다. [OpenAI 플러그인 인증](https://developers.openai.com/plugins/build/auth) · [그록봇 MCP 인증](https://docs.grok.com/grok-bot/mcp#authentication)

[프로젝트 문서](README.md) · [제품 요구사항](PRODUCT.md) · [구현 및 검증 계획](IMPLEMENTATION.md)
