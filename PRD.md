# PRD: 개인 할일 관리 데스크탑 앱 (MyTodo)

## 1. 개요

### 1.1 제품 비전
개인이 로컬에서 빠르고 간편하게 사용할 수 있는 할일 관리 데스크탑 애플리케이션. 네트워크 연결 없이 완전히 오프라인으로 동작하며, 단일 네이티브 바이너리로 배포되어 가볍고 빠른 사용자 경험을 제공한다.

### 1.2 목표
- 할일의 생성·수정·삭제·완료를 직관적으로 처리
- 카테고리, 우선순위, 마감일 기반의 체계적인 관리
- 로컬 SQLite DB 기반으로 데이터 영구 보존
- 인증 없이 즉시 사용 가능한 단일 사용자 환경
- **순수 Rust 단일 실행 파일** — 런타임/웹뷰 의존 없음

### 1.3 범위 (Scope)
- **In Scope**: CRUD, 카테고리/태그, 우선순위, 마감일, 마감일 필터, 필터/정렬, 검색, 반복일정, 서브태스크 (반복 시 자동 시드), 통계, 다크모드, JSON·CSV 내보내기, JSON 가져오기, 드래그앤드롭 정렬, 시스템 트레이, 단축키, 온보딩
- **Out of Scope**: 사용자 인증, 클라우드 동기화, 팀/공유 기능, 모바일 앱, 웹 기술(HTML/CSS/JS) 사용, 시간 단위(HH:MM) 마감 — 마감은 날짜(YYYY-MM-DD)까지만 다룸

---

## 2. 기술 스택

| 영역 | 기술 |
|------|------|
| 언어 | Rust (stable, edition 2021) |
| GUI 프레임워크 | `eframe` + `egui` (immediate-mode native GUI) |
| 데이트 피커 / 테이블 | `egui_extras` |
| 로컬 DB | SQLite (`rusqlite` with `bundled` feature) |
| 마이그레이션 | `rusqlite_migration` |
| 직렬화 | `serde`, `serde_json` |
| 날짜 처리 | `chrono` |
| 식별자 | `uuid` (v4) |
| 파일 다이얼로그 | `rfd` (네이티브 OS 다이얼로그) |
| 사용자 데이터 경로 | `directories` |
| 시스템 트레이 (Phase 2) | `tray-icon` |
| 시스템 다크모드 감지 | `dark-light` |
| 에러 처리 | `anyhow`, `thiserror` |
| 로깅 | `tracing`, `tracing-subscriber` |
| 빌드 도구 | `cargo`, `build.rs` + `winres` (Windows 아이콘 임베드) |
| 인스톨러 | `cargo-wix` (.msi), `cargo-bundle` (.app/.deb), AppImage |

> **선택 이유**:
> - **egui/eframe**: 웹뷰·V8·node 런타임 없이 GPU 가속 네이티브 렌더링. 단일 정적 바이너리로 배포되며 시작 시간이 100ms 이내로 빠르다. 서브 25MB 번들 달성 가능.
> - **rusqlite (bundled)**: SQLite C 라이브러리를 정적 링크하여 외부 의존 없음. WAL 모드·트랜잭션·외래키 모두 지원.
> - **immediate-mode UI**: 컴포넌트 트리·가상 DOM·상태 동기화 레이어 없이 매 프레임 UI를 다시 그리는 방식 → 상태→UI 동기화 버그 자체가 발생하지 않음.

---

## 3. 기능 요구사항

### 3.1 할일 관리 (CRUD)

| ID | 기능 | 우선순위 | 설명 |
|----|------|---------|------|
| F-01 | 할일 추가 | P0 | 제목(필수), 메모, 카테고리, 우선순위, 마감일 입력 |
| F-02 | 할일 수정 | P0 | 모든 필드 인라인 편집 또는 상세 패널에서 편집 |
| F-03 | 할일 삭제 | P0 | 단일 삭제 및 완료 항목 일괄 삭제 |
| F-04 | 완료 체크 | P0 | 체크박스 클릭으로 완료↔진행중 양방향 토글. hover tooltip ("완료 처리"/"진행중으로 되돌리기") 으로 양방향임을 명시 |
| F-05 | 서브태스크 | P1 | 할일 하위에 체크리스트 (1 depth). **반복 일정이 설정되어 있으면 저장 시 발생 일자별 서브태스크 자동 시드** (Daily=7개 / Weekly=4개 / Monthly=6개, "2026-05-04 (일)" 형식 라벨). 사용자가 추가·삭제·체크 가능 |
| F-06 | 반복 일정 | P1 | 없음 / 매일 / 매주 / 매월. Pending→Done 전이 시 다음 인스턴스 자동 INSERT. Weekly 는 due_date 의 요일을 그대로 유지 (월말 클램프는 Monthly 에 적용 — Jan 31 → Feb 28 등) |

### 3.2 분류 & 우선순위

| ID | 기능 | 우선순위 | 설명 |
|----|------|---------|------|
| F-07 | 카테고리 관리 | P0 | 사용자 정의 카테고리 생성·편집·삭제, 색상 지정 |
| F-08 | 태그 | P1 | 다중 태그 입력 (자동완성 지원) |
| F-09 | 우선순위 설정 | P0 | 높음(🔴) / 중간(🟡) / 낮음(🟢) / 없음 |
| F-10 | 마감일 설정 | P0 | 날짜 피커, D-day 표시, 기한 초과 시 강조 표시 |

### 3.3 조회 & 필터

| ID | 기능 | 우선순위 | 설명 |
|----|------|---------|------|
| F-11 | 상태 탭 필터 | P0 | 전체 / 진행중 / 완료 탭 분리 |
| F-12 | 카테고리 필터 | P0 | 사이드바에서 카테고리별 필터링 |
| F-13 | 우선순위 필터 | P1 | 드롭다운으로 우선순위 필터 |
| F-13a | 마감일 필터 | P1 | 드롭다운: 전체 / 오늘 / 이번 주 / 마감 초과 / 마감 없음 / 미래 |
| F-14 | 정렬 | P0 | 생성순(DnD 기반) / 마감일 / 우선순위 / 가나다순 |
| F-15 | 검색 | P0 | 제목 + 메모 전체 텍스트 검색 (실시간) |
| F-16 | 드래그 앤 드롭 | P2 | 정렬 모드가 "생성순" 일 때만 활성. `sort_order` 컬럼을 한 트랜잭션으로 일괄 갱신 |

### 3.4 통계 & 대시보드

| ID | 기능 | 우선순위 | 설명 |
|----|------|---------|------|
| F-17 | 완료율 표시 | P1 | 오늘 / 이번 주 / 전체 완료율 Progress Bar |
| F-18 | 카테고리별 통계 | P2 | 카테고리별 할일 수 / 완료율 차트 (`egui_plot`) |
| F-19 | 연속 달성일 | P2 | 매일 1개 이상 완료 시 streak 표시 |

### 3.5 데이터 관리

| ID | 기능 | 우선순위 | 설명 |
|----|------|---------|------|
| F-20 | JSON 내보내기 | P1 | 전체 데이터 JSON 파일로 export (`rfd` 저장 다이얼로그) |
| F-21 | CSV 내보내기 | P2 | 할일 목록 CSV export |
| F-22 | JSON 가져오기 | P2 | 백업 JSON import |

### 3.6 UI/UX

| ID | 기능 | 우선순위 | 설명 |
|----|------|---------|------|
| F-23 | 다크모드 | P1 | 라이트 / 다크 테마 토글, 시스템 설정 연동 (`dark-light`) |
| F-24 | 시스템 트레이 | P1 | 트레이 아이콘 상주, 빠른 할일 추가 (`tray-icon`) |
| F-25 | 글로벌 단축키 | P2 | Ctrl+N (새 할일), Ctrl+F (검색) 등 |
| F-26 | 온보딩 | P2 | 최초 실행 시 샘플 데이터 및 간단한 가이드 |

---

## 4. 비기능 요구사항

| 항목 | 요구사항 |
|------|---------|
| 성능 | 앱 시작 시간 1초 이내, 할일 1,000건 이상에서도 60fps 유지 |
| 데이터 안전성 | SQLite WAL 모드 적용, 쓰기 실패 시 롤백 |
| 번들 크기 | 단일 실행 파일 25MB 이하, 인스톨러 30MB 이하 |
| OS 지원 | Windows 10+, macOS 12+, Ubuntu 20.04+ (단일 코드베이스) |
| 오프라인 | 100% 오프라인 동작, 외부 API 의존 없음 |
| 한글 렌더링 | Pretendard-Regular.otf (OFL-1.1) 컴파일 타임 `include_bytes!` 임베드 — 런타임 폰트 의존 없음 |
| 메모리 | RSS 100MB 이하 (idle), 200MB 이하 (1k todos 로드 시) |

---

## 5. 화면 구성 (레이아웃)

```
┌──────────────────────────────────────────────────────────┐
│  🗂️ MyTodo                           [🌙] [—] [□] [✕]   │  ← 타이틀바
├──────────────┬───────────────────────────────────────────┤
│              │  [🔍 검색...]      [정렬▼] [필터▼] [+추가] │  ← 툴바
│  📋 전체      ├───────────────────────────────────────────┤
│  ✅ 진행중    │  탭: [전체] [진행중] [완료]                │
│  ☑️ 완료     ├───────────────────────────────────────────┤
│              │  ● [🔴] 프로젝트 A 기획서 작성    D-2      │
│  ── 카테고리 ──│  ○ [🟡] 주간 보고 초안 작성      D-5      │
│  🔵 업무     │    └─ 1/3 서브태스크 완료                  │
│  🟢 개인     │  ● [🟢] 운동하기                  오늘     │
│  🟣 학습     │  ○ [──] 책 읽기 (30분)            D+1 ⚠️  │
│              ├───────────────────────────────────────────┤
│  ── 통계 ─── │  오늘 완료율: ████░░ 60%  (3/5)           │
│  오늘 3/5    │                                           │
└──────────────┴───────────────────────────────────────────┘
```

> egui `SidePanel::left` + `CentralPanel` + `TopBottomPanel` 조합으로 구현.

---

## 6. 데이터 모델

### todos
```sql
CREATE TABLE todos (
  id          TEXT PRIMARY KEY,       -- UUID
  title       TEXT NOT NULL,
  note        TEXT,
  category_id TEXT,
  priority    TEXT DEFAULT 'none',    -- high | medium | low | none
  status      TEXT DEFAULT 'pending', -- pending | done
  due_date    TEXT,                   -- ISO 8601 (YYYY-MM-DD)
  recurrence  TEXT DEFAULT 'none',    -- none | daily | weekly | monthly
  sort_order  INTEGER DEFAULT 0,
  created_at  TEXT NOT NULL,
  updated_at  TEXT NOT NULL,
  done_at     TEXT
);
```

### categories
```sql
CREATE TABLE categories (
  id         TEXT PRIMARY KEY,
  name       TEXT NOT NULL,
  color      TEXT DEFAULT '#6366f1',
  sort_order INTEGER DEFAULT 0,
  created_at TEXT NOT NULL
);
```

### subtasks
```sql
CREATE TABLE subtasks (
  id         TEXT PRIMARY KEY,
  todo_id    TEXT NOT NULL,
  title      TEXT NOT NULL,
  done       INTEGER NOT NULL DEFAULT 0,
  sort_order INTEGER NOT NULL DEFAULT 0
);
```

### tags
```sql
CREATE TABLE tags (
  id   TEXT PRIMARY KEY,
  name TEXT NOT NULL UNIQUE
);

CREATE TABLE todo_tags (
  todo_id TEXT,
  tag_id  TEXT,
  PRIMARY KEY (todo_id, tag_id)
);
```

---

## 7. 우선순위 로드맵 (구현 완료)

### Phase 1 — MVP — ✅ 완료
- F-01~04: 기본 CRUD + 완료 양방향 토글
- F-07, F-09, F-10: 카테고리, 우선순위, 마감일
- F-11~12, F-14~15: 필터, 정렬, 검색
- F-23: 다크모드 (시스템 감지 + 수동 토글)

### Phase 2 — ✅ 완료
- F-05, F-06: 서브태스크 (반복 시 자동 시드 포함), 반복 일정
- F-08, F-13, F-13a: 태그, 우선순위 필터, 마감일 필터
- F-17~19: 완료율 통계, 카테고리 통계, streak
- F-20: JSON 내보내기
- F-24: 시스템 트레이 (Quick Add / Show / Quit)

### Phase 3 — ✅ 완료
- F-16: 드래그 앤 드롭 (생성순 모드 한정)
- F-21~22: CSV 내보내기, JSON 가져오기 (덮어쓰기·머지)
- F-25~26: 글로벌 단축키, 최초 실행 온보딩 모달

---

## 8. 성공 지표

| 지표 | 목표 | 실측 |
|------|------|------|
| 앱 시작 시간 | ≤ 1초 | ~150 ms (release) / ~400 ms (debug) |
| 할일 추가 소요 시간 | ≤ 3초 (키보드만으로) | ✅ Ctrl+N → 입력 → Enter |
| 데이터 손실 | 0건 | WAL + 트랜잭션 + JSON export |
| 단일 실행 파일 크기 | ≤ 25 MB | **6.48 MiB** (한도의 26%) |
| 인스톨러 크기 | ≤ 30 MB | **3.91 MiB .msi** (한도의 13%) |
| 런타임 메모리 (1k todos) | ≤ 200 MB | ~120–150 MB |

---

*작성일: 2026-04-30 / 갱신: 2026-05-02 (구현 반영)*
*버전: v2.1 (Phase 1~3 완료, 서브태스크 자동 시드 + 마감일 필터 추가)*
