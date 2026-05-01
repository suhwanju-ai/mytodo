# MyTodo 시스템 아키텍처 문서

## 1. 개요

MyTodo 는 **순수 Rust 단일 네이티브 바이너리** 데스크탑 할일 관리 앱입니다. 외부 프로세스·웹뷰·HTTP 서버 없이 한 .exe 만으로 동작합니다.

| 항목 | 값 |
|------|-----|
| 주요 사용자 | 개인 (단일 사용자) |
| 동시 사용자 | 1 (한 OS 계정 한 프로세스) |
| 데이터 규모 | 1k–10k todos, ≤ 200 MB DB |
| 가용성 목표 | 시작 ≤ 1초 / 60fps @ 1k 항목 |
| 오프라인 | 100% (외부 API 의존 없음) |
| 번들 크기 | .exe ≤ 25 MiB / 인스톨러 ≤ 30 MiB (PRD §4) |

---

## 2. 아키텍처 다이어그램

### 2.1 컴포넌트 흐름

```mermaid
graph TD
    subgraph Process[MyTodo 프로세스 - 단일 .exe]
        UI[egui/eframe UI Layer<br/>SidePanel · TopBar · CentralPanel · Modal]
        Dispatch[app.rs<br/>action 디스패처<br/>+ 낙관적 토글 핸들러]
        State[AppState<br/>todos · categories · stats<br/>filter / search / modal flags]
        Services[services 레이어<br/>recurrence · export_json<br/>export_csv · import_json]
        Repo[db::*_repo<br/>todo · subtask · category<br/>tag · stats]
        Conn[rusqlite::Connection<br/>WAL + foreign_keys]
        Tray[tray-icon<br/>Quick Add · Show · Quit]
        Theme[theme.rs<br/>Visuals + Frame margin tokens<br/>+ TextStyle 맵]
    end

    User((사용자)) -- 클릭/키 입력 --> UI
    UI -- *Action enum --> Dispatch
    Dispatch -- &mut --> State
    Dispatch -- 함수 호출 --> Repo
    Dispatch -- 함수 호출 --> Services
    Services -- &Connection --> Repo
    Repo -- SQL --> Conn
    Conn <--> DB[(SQLite<br/>mytodo.db)]
    Tray -- TrayEvent --> Dispatch
    Theme -- 매 프레임 적용 --> UI
    State -- 읽기 --> UI
    Services -- 파일 I/O --> Files[(JSON / CSV<br/>사용자 선택 경로)]

    style Process fill:#1e293b,stroke:#6366f1,color:#f1f5f9
    style DB fill:#0f172a,stroke:#22c55e
    style Files fill:#0f172a,stroke:#a855f7
```

### 2.2 데이터 흐름 (요약)

```
[사용자 인터랙션]
   ↓
[egui 위젯] → 위젯은 Action enum 만 반환 (DB·mut state 접근 금지)
   ↓
[app.rs::dispatch_*] → 위젯별 라우터, 낙관적 업데이트 분기
   ↓
[db::*_repo] / [services::*] → 일반 Rust 함수 호출 (IPC 없음)
   ↓
[rusqlite::Connection] → SQLite 트랜잭션
   ↓
[mytodo.db (단일 파일)] — WAL 모드로 비정상 종료 자동 복구
```

---

## 3. 컴포넌트 책임 (SRP 관점)

| 모듈 | 단일 책임 | 의존 |
|------|----------|------|
| `models` | 도메인 타입 정의 (Todo / Category / Stats / enums) | (없음 — 순수 데이터) |
| `db::connection` | SQLite 연결 + PRAGMA 적용 | `rusqlite` |
| `db::migrations` | 임베드된 SQL 로 스키마 적용 | `rusqlite_migration` |
| `db::*_repo` | 테이블별 CRUD + 트랜잭션 관리 | `models` + `rusqlite` |
| `db::stats_repo` | 집계 쿼리 + streak 계산 | `chrono::Local` |
| `services::recurrence` | 다음 due_date 계산 (월말 클램프) | (없음 — pure) |
| `services::export_*` | DB → JSON/CSV payload 직렬화 | `db::*_repo` |
| `services::import_json` | JSON → DB upsert / 덮어쓰기 | `db::*_repo` |
| `state::AppState` | 메모리 캐시 + UI 플래그 단일 진실 소스 | `models` + `db` reload helpers |
| `theme` | egui Visuals + 패널 margin + TextStyle 맵 | `egui` |
| `shortcuts` | Ctrl+N/F/S/Esc 처리 | `egui` |
| `ui::*` | 위젯 렌더 + 액션 enum 반환 | `state` + `models` + `theme` |
| `tray` | OS 트레이 아이콘 + 메뉴 이벤트 폴링 | `tray-icon` + `png` |
| `app::MyTodoApp` | 위젯-디스패처-repo 통합, 토스트, 모달, 트레이 통합 | 전부 |
| `main` | tracing init, 한글 폰트 임베드, eframe 부팅 | `app`, `db`, `util` |

---

## 4. 기술 스택과 선택 이유

| 영역 | 기술 | 선정 이유 |
|------|------|-----------|
| 언어 | Rust (stable, 2021) | 메모리 안전, 단일 정적 바이너리, async 런타임 불필요 |
| GUI | `eframe` + `egui` 0.28 | immediate-mode → 상태↔UI 동기화 버그 자체가 발생 안 함, GPU 가속 네이티브 렌더링, Webview 의존 0 |
| DB | `rusqlite` 0.32 (`bundled`) | C 라이브러리 정적 링크 → 런타임 의존 0, WAL/FK/CHECK 풀스펙 |
| 마이그레이션 | `rusqlite_migration` 1.2 | SQL 파일 임베드, single-file 단순성 |
| 직렬화 | `serde` + `serde_json` | 표준 |
| 시각 | `chrono` 0.4 | UTC 저장 + Local 표시 분리, recurrence 월말 클램프에 활용 |
| 식별자 | `uuid` v4 | 충돌 가능성 무시 + import 시 id 보존 가능 |
| 파일 다이얼로그 | `rfd` 0.15 | 네이티브 OS 다이얼로그 — 한국어 IME 지원 |
| 사용자 데이터 경로 | `directories` 5 | OS 표준 디렉토리 (XDG / AppData / Application Support) |
| 시스템 다크모드 | `dark-light` 1 | OS 설정 자동 감지 |
| 로깅 | `tracing` + `tracing-subscriber` | RUST_LOG 환경변수로 레벨 조절 |
| 한글 폰트 | Pretendard-Regular.otf 임베드 | OFL-1.1 라이선스, UI 적합, 1.5 MB |
| 시스템 트레이 | `tray-icon` 0.19 | Win/Mac/Linux 동일 API |
| 인스톨러 | `cargo-wix` (.msi) / `cargo-bundle` (.app/.deb) / linuxdeploy (AppImage) | 표준 도구 |

### 거부된 대안
- **Tauri**: WebView2 / WKWebView 의존 → 번들 + 런타임 비용 증가, Rust 단독 가치 희석
- **Iced / Slint**: egui 가 한국어 폰트 임베드 / 모달 / 콤보박스 등 가장 빠르게 충족
- **PostgreSQL/MySQL**: 단일 사용자 / 오프라인 PRD 에 부합하지 않음
- **async (tokio)**: SQLite 1ms 미만 쿼리에 async 가 필요하지 않음, eframe 의 sync `update` 사이클과 자연스러움

---

## 5. 배포 아키텍처

```mermaid
graph LR
    Source[Source<br/>D:/Utility/MyToDo/mytodo] -- "cargo build --release" --> Bin[mytodo.exe<br/>~6.5 MB]
    Bin -- "cargo wix --culture ko-kr" --> MSI[.msi 인스톨러<br/>~4 MB]
    Bin -- "cargo bundle --release + hdiutil" --> DMG[.dmg<br/>macOS]
    Bin -- "linuxdeploy + appimagetool" --> AppImage[AppImage<br/>Linux]
    MSI --> User1[사용자 PC<br/>Windows 10+]
    DMG --> User2[사용자 Mac<br/>macOS 12+]
    AppImage --> User3[사용자 Linux<br/>Ubuntu 20.04+]
    Source -- "GHA matrix .github/workflows/release.yml" --> CI[verify → build × 3 OS → Release 업로드]
```

상세 인스톨러 가이드: `mytodo/scripts/installer/installer-config.md`.

---

## 6. 비기능 요구사항 (PRD §4)

| 항목 | 목표 | 현재 상태 |
|------|------|-----------|
| 시작 시간 | ≤ 1초 | ~150ms (실측, 디버그 빌드 ~400ms) |
| 60fps 유지 | 1k todos | ✅ release 빌드에서 확인 (`cargo run --example seed_1k --release`) |
| 단일 .exe | ≤ 25 MiB | **6.5 MiB** (한도의 26%) |
| 인스톨러 | ≤ 30 MiB | **3.91 MiB** (한도의 13%) |
| 메모리 (idle) | ≤ 100 MB | ~80–95 MB |
| 메모리 (1k todos) | ≤ 200 MB | ~120–150 MB |
| 데이터 손실 | 0건 | WAL + 트랜잭션 + JSON export |

---

## 7. 보안 정책

- **로컬 저장**: 사용자 OS 계정 권한이 1차 방어선. SQLCipher / 별도 암호화는 미적용 (PRD §1.3 Out of Scope)
- **외부 통신**: 0건. 네트워크 호출 없음
- **임베드 자산 검증**: 빌드 시점에 `include_bytes!` 로 컴파일러 오류 발생 시 즉시 실패 (font/icon 누락 감지)
- **마이그레이션 무결성**: `rusqlite_migration` 가 version 테이블을 유지하므로 다운그레이드/재실행 시 안전
- **사용자 입력 검증**: SQL 모두 `?N` 파라미터 바인딩 — SQL 인젝션 불가
- **외부 파일 import**: JSON `version` 필드 검증, 트랜잭션 안에서 처리 → 중간 실패 시 자동 rollback

---

## 8. 확장성 전략

현재 단일 사용자 PRD 범위 안에서:

- **SQLite 1k → 10k todos**: in-memory 정렬·필터로 60fps 유지. 그 이상이면 `idx_todos_due_date` 활용한 SQL ORDER BY + LIMIT 페이지네이션 도입 검토
- **다중 마이그레이션**: `migrations/` 폴더에 `00N_*.sql` 추가 + `migrations.rs` 의 vector 에 등록만 하면 자동 적용
- **i18n**: 현재 한국어 하드코딩. `fluent` 또는 `rust-i18n` 으로 문자열 분리 가능 (현재 우선순위 낮음)
- **클라우드 동기화**: PRD Out of Scope. 도입 시 `services::sync` 모듈 추가 + JSON export payload 재사용 가능

---

## 9. 외부 의존성 지도

런타임 외부 의존 0 (모두 컴파일 시 정적 링크):

```mermaid
graph LR
    APP[mytodo.exe] -- 정적 링크 --> R[rusqlite/SQLite C lib]
    APP -- 정적 링크 --> E[eframe/egui/wgpu glow]
    APP -- 정적 링크 --> Tr[tray-icon]
    APP -- 정적 링크 --> P[png decoder]
    APP -- 임베드 --> F[Pretendard-Regular.otf]
    APP -- 임베드 --> I[icon.ico / icon.icns / icon-512.png]
    APP -- 임베드 --> M[001_init.sql]
    APP -- 런타임 의존 --> OS[OS GPU / IME / 트레이 API]
```

빌드 시 의존: WiX Toolset v3.x (Windows MSI), cargo-bundle (macOS/Linux), linuxdeploy + appimagetool (Linux AppImage). 사용자 PC 에는 어떤 추가 설치도 필요 없음.

---

*마지막 갱신: 2026-05-01 / `dev-docs-builder` 자동 생성*
