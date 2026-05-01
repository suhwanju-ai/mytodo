# MyTodo

오프라인 단일 사용자용 데스크탑 할일 관리 앱. **순수 Rust 단일 네이티브 바이너리** — 외부 프로세스, 웹뷰, HTTP 서버 없이 한 `.exe` (Windows) / `.app` (macOS) / `AppImage` (Linux) 만으로 동작합니다.

| 항목 | 값 |
|------|-----|
| 시작 시간 | ≤ 1초 (실측 ~150 ms) |
| 60 fps 유지 | 1k todos |
| 바이너리 크기 | 6.48 MiB (PRD 한도 25 MiB 의 26%) |
| 인스톨러 | 3.91 MiB (PRD 한도 30 MiB 의 13%) |
| 외부 통신 | 0 건 (완전 오프라인) |

---

## 주요 기능

- **할일 CRUD** — 제목, 메모, 우선순위(높음/중간/낮음/없음), 카테고리, 마감일, 반복 주기
- **카테고리** — 색상 dot 으로 구분, 카테고리 삭제 시 todo 의 `category_id` 만 NULL (todos 자체는 보존)
- **태그** — 다중 태그, 자동완성, todo_tags 다대다 관계
- **서브태스크** — 체크리스트 + 진행률 progress bar. 반복 일정을 설정하면 발생 일자별로 자동 시드
- **반복 일정** — Daily/Weekly/Monthly. Pending → Done 전이 시 다음 인스턴스 자동 생성
- **필터** — 카테고리, 검색어, 마감일 (오늘/이번 주/지난/마감 없음/미래), 완료 여부
- **정렬 + DnD** — 생성순 / 마감일 / 우선순위 / 제목. 생성순일 때만 드래그앤드롭 활성
- **통계** — 완료율, 최근 7일 그래프, 카테고리별 분포, streak 계산
- **JSON / CSV** — 내보내기 + JSON 가져오기 (덮어쓰기·머지)
- **시스템 트레이** — Quick Add, Show, Quit
- **다크/라이트** — OS 설정 자동 감지 + 수동 토글
- **한글 완전 지원** — Pretendard-Regular.otf 컴파일 타임 임베드

---

## 기술 스택

| 영역 | 사용 기술 |
|------|-----------|
| 언어 | Rust stable, edition 2021 |
| GUI | `eframe` 0.28 + `egui` 0.28 (immediate-mode, GPU 가속) |
| DB | `rusqlite` 0.32 (`bundled`) + `rusqlite_migration` 1.2 |
| 차트·달력 | `egui_plot` 0.28, `egui_extras` (datepicker) |
| 직렬화 | `serde` + `serde_json` + `csv` |
| 시각·식별자 | `chrono` 0.4, `uuid` v4 |
| 파일 다이얼로그 | `rfd` 0.15 (네이티브 OS) |
| 데이터 경로 | `directories` 5 (XDG / AppData / Application Support) |
| 시스템 트레이 | `tray-icon` 0.19 |
| 윈도우 아이콘 임베드 | `winres` 0.1 + `build.rs` |
| 인스톨러 | `cargo-wix` (.msi) / `cargo-bundle` (.app/.deb) / linuxdeploy (AppImage) |

런타임 외부 의존 0 — 모든 라이브러리가 바이너리에 정적 링크됩니다.

---

## 빠른 시작

### 사전 요구

- Rust stable (`rustup` 권장)
- Windows: WiX Toolset v3.x (인스톨러 생성 시에만)
- Linux AppImage 빌드 시: `linuxdeploy` + `appimagetool`

### 빌드 & 실행

```powershell
cd mytodo
cargo run                       # 디버그 실행 (~400ms 시작)
cargo build --release           # → target/release/mytodo.exe
cargo test                      # 통합·유닛 테스트 48개
cargo clippy --all-targets -- -D warnings
```

자세한 설치·실행 가이드는 [`mytodo/INSTALL.md`](mytodo/INSTALL.md) 참고.

### 인스톨러 만들기

```powershell
# Windows .msi
cd mytodo
.\scripts\installer\build-installer.bat

# macOS .app / Linux .deb
./scripts/installer/build-installer.sh
```

스크립트는 cargo-wix 자동 설치 + `--culture ko-kr` 로 한국어 메시지 빌드까지 처리합니다.

---

## 프로젝트 구조

```
MyToDo/
├── PRD.md                  # 제품 요구사항 v2.0 (F-01~F-26)
├── TRD.md                  # 기술 설계 v2.0 (eframe/egui, schema, AppState)
├── Tasks.md                # 56 태스크 (Phase 1~3) — 진행 상태
├── CLAUDE.md               # Claude Code 작업 지침 + 아키텍처 invariant
├── MyTodo.jsx              # (legacy) 시각 레퍼런스용 React 프로토타입
├── documents/              # 시스템 아키텍처, ER, 시퀀스, API, 사용자 가이드
└── mytodo/                 # 실제 카고 프로젝트
    ├── src/
    │   ├── main.rs · app.rs · state.rs · theme.rs · shortcuts.rs
    │   ├── db/             # connection · migrations · *_repo
    │   ├── models/         # Todo · Category · Stats · enums
    │   ├── services/       # recurrence · export_csv · export_json · import_json
    │   ├── ui/             # sidebar · toolbar · todo_card · todo_modal · stats_panel · widgets/
    │   └── util/           # paths · date · id
    ├── migrations/         # 001_init.sql 등
    ├── assets/             # fonts/Pretendard-Regular.otf · icons/{ico,icns,png}
    ├── tests/              # repo_smoke · recurrence_smoke · stats_smoke · ...
    ├── wix/main.wxs        # MSI 정의
    ├── scripts/            # dev/ · build/ · installer/ (.bat + .sh 페어)
    └── examples/           # seed_1k 등 60fps 검증용
```

---

## 아키텍처 핵심 원칙

CLAUDE.md 의 "Architecture invariants" 를 발췌:

- **No IPC, no async runtime.** 단일 스레드. UI / state / DB 가 같은 프로세스에서 일반 함수 호출. `tokio` 없음.
- **Repository pattern.** `db::*_repo` 함수가 `&Connection` 받고 `Result<T, DbError>` 반환. UI 핸들러가 직접 호출.
- **AppState 단일 진실 소스.** 위젯은 `Action` enum 만 반환하고, 호출 측에서 state 변이 + repo 호출.
- **DB 무결성은 SQL.** `ON DELETE CASCADE` (subtasks/todo_tags), `ON DELETE SET NULL` (todos.category_id) 가 schema 에 박혀 있고 Rust 에선 중복 구현 안 함.
- **Optimistic toggle.** `toggle_todo` 만 메모리 먼저 변경 → repo → 실패 시 롤백.
- **Theme = `egui::Visuals`.** CSS / Tailwind 없음. 매 프레임 `theme::apply` 호출.
- **Korean font 임베드.** `assets/fonts/Pretendard-Regular.otf` 가 `include_bytes!` 로 .exe 내부에.
- **Bundle size discipline.** `opt-level="z"` + `lto=true` + `strip=true` + `panic="abort"`.

---

## 개발 명령어

```powershell
cd mytodo

# 실행
cargo run
RUST_LOG=mytodo=debug cargo run    # 트레이싱 자세히

# 검증
cargo test                          # rusqlite in-memory repo 테스트
cargo clippy -- -D warnings         # 린트 게이트
cargo build --release               # 사이즈 + LTO 최적화

# 인스톨러
cargo wix                           # Windows .msi
cargo bundle --release              # macOS .app / Linux .deb

# 60fps 검증용 시드
cargo run --example seed_1k --release
```

---

## 문서

| 문서 | 내용 |
|------|------|
| [PRD.md](PRD.md) | 제품 요구사항 (v2.0) — F-01~F-26 기능 명세, 3 phase |
| [TRD.md](TRD.md) | 기술 설계 (v2.0) — egui 아키텍처, schema, AppState |
| [Tasks.md](Tasks.md) | 56 태스크 진행 체크리스트 |
| [CLAUDE.md](CLAUDE.md) | Claude Code 작업 지침 + invariant |
| [documents/system-architecture.md](documents/system-architecture.md) | 시스템 아키텍처 다이어그램 |
| [documents/database-design.md](documents/database-design.md) | DB 스키마 + 인덱스 |
| [documents/er-diagram.md](documents/er-diagram.md) | ER 다이어그램 (Mermaid) |
| [documents/sequence-diagrams.md](documents/sequence-diagrams.md) | UML 시퀀스 다이어그램 |
| [documents/class-diagram.md](documents/class-diagram.md) | UML 클래스 다이어그램 |
| [documents/api-design.md](documents/api-design.md) | repo 함수 시그니처 |
| [documents/api-user-guide.md](documents/api-user-guide.md) | repo 함수 사용 예 |
| [documents/user-guide.md](documents/user-guide.md) | 사용자 가이드 |
| [mytodo/INSTALL.md](mytodo/INSTALL.md) | 설치·실행 상세 |
| [mytodo/scripts/installer/installer-config.md](mytodo/scripts/installer/installer-config.md) | 인스톨러 설정 |

---

## 라이선스

MIT — `mytodo/Cargo.toml` 참조.

번들된 폰트 `Pretendard-Regular.otf` 는 [SIL Open Font License 1.1](https://github.com/orioncactus/pretendard/blob/main/packages/pretendard/LICENSE).
