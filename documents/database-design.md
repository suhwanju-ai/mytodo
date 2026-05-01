# MyTodo DB 설계 문서

## 1. 개요

| 항목 | 값 |
|------|-----|
| DBMS | SQLite (rusqlite `bundled` feature 로 정적 링크) |
| 버전 | SQLite 3.46+ (rusqlite 0.32 동봉) |
| 파일 위치 | `directories::ProjectDirs::data_dir().join("mytodo.db")` |
| 인코딩 | UTF-8 (SQLite 기본) |
| 동시 접근 | 단일 사용자 / 단일 `Connection`. WAL 모드로 비정상 종료 시 자동 복구 |
| 마이그레이션 도구 | `rusqlite_migration` v1.2 (single SQL 파일 임베드) |

OS 별 DB 경로:
| OS | 경로 |
|----|------|
| Windows | `%APPDATA%\mytodo\MyTodo\data\mytodo.db` |
| macOS | `~/Library/Application Support/dev.mytodo.MyTodo/mytodo.db` |
| Linux | `~/.local/share/mytodo/mytodo.db` |

### 1.1 PRAGMA (앱 시작 시 적용)
```sql
PRAGMA journal_mode = WAL;        -- 비정상 종료 자동 복구, 동시 read/write
PRAGMA foreign_keys = ON;         -- FK CASCADE / SET NULL 활성화
```
`db::connection::open(&path)` 가 connection 직후 적용. 마이그레이션 SQL 에는 들어가지 않습니다 (PRAGMA 는 connection 단위라 매 연결마다 재설정 필요).

---

## 2. 테이블 목록

| 테이블 | 한글 설명 | 예상 레코드 수 (1년 사용) |
|--------|-----------|------|
| `categories` | 카테고리 (업무·개인·학습 등) | 5–20 |
| `todos` | 할일 본체 | 500–2,000 |
| `subtasks` | 할일 하위 체크리스트 | 0–4,000 (todo 당 평균 0–2) |
| `tags` | 태그 사전 (이름 unique) | 20–200 |
| `todo_tags` | todos × tags 다대다 매핑 | 0–10,000 |

PRD §4 의 비기능 요구사항: 1,000 todos 까지 60fps 유지. 위 추정치는 그 한도 안.

---

## 3. 테이블 상세

### 3.1 `categories`
사용자 정의 카테고리. 색상은 사이드바 dot, 카드 메타 색상에 사용.

| 컬럼 | 타입 | NULL | 기본값 | 제약 | 설명 |
|------|------|------|--------|------|------|
| `id` | TEXT | NO | — | PRIMARY KEY | UUID v4 |
| `name` | TEXT | NO | — | — | 카테고리 이름 (예: "업무") |
| `color` | TEXT | NO | `'#6366f1'` | — | `#RRGGBB` 6자리 헥사 |
| `sort_order` | INTEGER | NO | 0 | — | 사이드바 정렬 (현재 사용 안 함, 예약) |
| `created_at` | TEXT | NO | — | — | ISO 8601 UTC |

### 3.2 `todos`
할일 본체. 모든 필터링/정렬의 1차 키.

| 컬럼 | 타입 | NULL | 기본값 | 제약 | 설명 |
|------|------|------|--------|------|------|
| `id` | TEXT | NO | — | PK | UUID v4 |
| `title` | TEXT | NO | — | — | 할일 제목 |
| `note` | TEXT | NO | `''` | — | 메모 (멀티라인 가능) |
| `category_id` | TEXT | YES | NULL | FK→categories(id) `ON DELETE SET NULL` | 카테고리 삭제 시 NULL 처리 (todos 보존) |
| `priority` | TEXT | NO | `'none'` | CHECK IN(`'high'`,`'medium'`,`'low'`,`'none'`) | 우선순위 |
| `status` | TEXT | NO | `'pending'` | CHECK IN(`'pending'`,`'done'`) | 진행 상태 |
| `due_date` | TEXT | YES | NULL | — | YYYY-MM-DD (로컬 캘린더 의도) |
| `recurrence` | TEXT | NO | `'none'` | CHECK IN(`'none'`,`'daily'`,`'weekly'`,`'monthly'`) | 반복 주기 |
| `sort_order` | INTEGER | NO | 0 | — | 드래그앤드롭으로 갱신 |
| `created_at` | TEXT | NO | — | — | ISO 8601 UTC |
| `updated_at` | TEXT | NO | — | — | ISO 8601 UTC, repo 가 자동 갱신 |
| `done_at` | TEXT | YES | NULL | — | 완료 시각, 미완료면 NULL |

### 3.3 `subtasks`
할일 하위 체크리스트. 카드 펼침 시 표시.

| 컬럼 | 타입 | NULL | 기본값 | 제약 | 설명 |
|------|------|------|--------|------|------|
| `id` | TEXT | NO | — | PK | UUID v4 |
| `todo_id` | TEXT | NO | — | FK→todos(id) `ON DELETE CASCADE` | 부모 todo 삭제 시 함께 삭제 |
| `title` | TEXT | NO | — | — | 서브태스크 텍스트 |
| `done` | INTEGER | NO | 0 | — | 0=미완료, 1=완료 (bool 대용) |
| `sort_order` | INTEGER | NO | 0 | — | 펼침 영역 표시 순서 |

### 3.4 `tags`
태그 사전 — 이름 정규화(소문자 + trim)된 unique 집합.

| 컬럼 | 타입 | NULL | 제약 | 설명 |
|------|------|------|------|------|
| `id` | TEXT | NO | PK | UUID v4 |
| `name` | TEXT | NO | UNIQUE | 정규화된 태그명 |

### 3.5 `todo_tags`
todos × tags 다대다 매핑.

| 컬럼 | 타입 | NULL | 제약 | 설명 |
|------|------|------|------|------|
| `todo_id` | TEXT | NO | FK→todos(id) `ON DELETE CASCADE`, PK 일부 | |
| `tag_id` | TEXT | NO | FK→tags(id) `ON DELETE CASCADE`, PK 일부 | |
| | | | PRIMARY KEY (todo_id, tag_id) | 동일 쌍 중복 방지 |

---

## 4. 인덱스 전략

| 인덱스 | 대상 컬럼 | 사용 이유 |
|--------|-----------|-----------|
| `idx_todos_status` | `todos(status)` | 탭 필터 (Pending/Done) 매 프레임 호출 |
| `idx_todos_category_id` | `todos(category_id)` | 사이드바 카테고리 클릭 → 필터 |
| `idx_todos_due_date` | `todos(due_date)` | 마감일 필터 (오늘/이번 주/지남), 통계 today_total |
| `idx_subtasks_todo_id` | `subtasks(todo_id)` | `list_todos` JOIN 의 lookup 가속 |

> `tags.name` 의 UNIQUE 제약은 SQLite 가 자동으로 인덱스를 만들기 때문에 별도 선언 불필요.

`sort_order` 는 별도 인덱스 없이 ORDER BY 시 in-memory 정렬 — 1k 행 미만에서 비용 무시할 수준.

---

## 5. 외래키 관계 요약

```
categories.id  ─┐
                ├─◀ todos.category_id      (SET NULL — 카테고리 삭제해도 todo 보존)
                │
todos.id       ─┼─◀ subtasks.todo_id       (CASCADE — todo 삭제 시 subtasks 자동 정리)
                └─◀ todo_tags.todo_id      (CASCADE)

tags.id        ─── todo_tags.tag_id        (CASCADE — 태그 사전 행 삭제 시 매핑 정리)
```

자세한 ER 다이어그램: [`er-diagram.md`](er-diagram.md).

---

## 6. 마이그레이션 전략

### 6.1 도구
`rusqlite_migration::Migrations` — SQL 파일을 `include_str!` 로 임베드해 .exe 안에 박는다. 외부 마이그레이션 파일 의존 없음.

### 6.2 현재 마이그레이션
| Version | 파일 | 내용 |
|---------|------|------|
| 1 | `migrations/001_init.sql` | 5개 테이블 + 4개 인덱스 |

### 6.3 신규 마이그레이션 추가 절차
1. `migrations/00N_<feature>.sql` 작성 (`up` 만, `down` 은 권장 안 함 — 단방향)
2. `src/db/migrations.rs` 의 `Migrations::new(...)` 벡터에 `M::up(include_str!("../migrations/00N_<feature>.sql"))` 추가
3. `cargo test` 로 in-memory 마이그레이션 통과 확인
4. 사용자 PC 의 기존 DB 는 다음 앱 시작 시 자동으로 `to_latest()` 호출되어 적용

### 6.4 깨진 마이그레이션 복구
`mytodo.db` 파일을 백업해두고 삭제 → 앱 재시작 시 새 DB 로 처음부터 마이그레이션 실행. JSON export 백업이 있으면 import 로 복원.

---

## 7. 데이터 안전성

| 항목 | 구현 |
|------|------|
| WAL 모드 | 앱 시작 시 PRAGMA. 비정상 종료 시 다음 시작에서 `wal` / `shm` 파일을 자동 통합 |
| 트랜잭션 | 다중 INSERT/UPDATE 는 `conn.transaction()` + `tx.commit()`. 실패 시 자동 rollback (Drop) |
| 외래키 | `ON DELETE CASCADE / SET NULL` 로 정합성 자동 유지 |
| 백업 | JSON export 권장. 또는 `mytodo.db` 파일 자체 복사 (앱 종료 후) |
| 검증 | repo 단위 테스트 11개 + recurrence 14 + stats 6 + integration 1 (총 38 tests) |

---

## 8. 향후 확장 검토 (현재 미구현)

- **`reminders` 테이블**: 알림 시각 별도 관리 — 현재는 `due_date` 만으로 충분
- **`activity_log` 테이블**: 변경 이력 — 단일 사용자라 우선순위 낮음
- **암호화**: SQLCipher — 단일 PC 의 OS 사용자 권한이 1차 방어선
- **외부 동기화**: 클라우드 동기화 — PRD §1.3 Out of Scope

---

*마지막 갱신: 2026-05-01 / `dev-docs-builder` 자동 생성*
