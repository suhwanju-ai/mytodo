# MyTodo ER 다이어그램

SQLite 5개 테이블의 관계를 표현. PK / FK / UK 모두 명시.

```mermaid
erDiagram
    CATEGORIES {
        TEXT id PK
        TEXT name
        TEXT color "#RRGGBB"
        INTEGER sort_order
        TEXT created_at "ISO 8601 UTC"
    }

    TODOS {
        TEXT id PK
        TEXT title
        TEXT note
        TEXT category_id FK "ON DELETE SET NULL"
        TEXT priority "high|medium|low|none"
        TEXT status "pending|done"
        TEXT due_date "YYYY-MM-DD"
        TEXT recurrence "none|daily|weekly|monthly"
        INTEGER sort_order
        TEXT created_at "ISO 8601 UTC"
        TEXT updated_at "ISO 8601 UTC"
        TEXT done_at "nullable"
    }

    SUBTASKS {
        TEXT id PK
        TEXT todo_id FK "ON DELETE CASCADE"
        TEXT title
        INTEGER done "0|1"
        INTEGER sort_order
    }

    TAGS {
        TEXT id PK
        TEXT name UK "정규화된 lowercase"
    }

    TODO_TAGS {
        TEXT todo_id PK,FK "ON DELETE CASCADE"
        TEXT tag_id PK,FK "ON DELETE CASCADE"
    }

    CATEGORIES ||--o{ TODOS         : "분류"
    TODOS      ||--o{ SUBTASKS      : "포함"
    TODOS      ||--o{ TODO_TAGS     : "태그링크"
    TAGS       ||--o{ TODO_TAGS     : "태그링크"
```

---

## 카디널리티 요약

| 관계 | 표기 | 의미 |
|------|------|------|
| `CATEGORIES → TODOS` | 1:N (선택적) | 한 카테고리는 여러 todo 분류, todo 는 카테고리 0개 또는 1개 (NULL 허용) |
| `TODOS → SUBTASKS` | 1:N | 한 todo 가 여러 서브태스크 보유. 부모 삭제 시 자식 자동 삭제 |
| `TODOS ↔ TAGS` | N:M (`TODO_TAGS` junction) | 한 todo 가 여러 태그, 한 태그가 여러 todo 에 부여 가능 |

---

## 무결성 규칙

| 규칙 | 구현 |
|------|------|
| 카테고리 삭제 시 todos 보존, FK 만 NULL | `ON DELETE SET NULL` (todos.category_id) |
| todo 삭제 시 서브태스크/태그 매핑 자동 정리 | `ON DELETE CASCADE` (subtasks.todo_id, todo_tags.todo_id) |
| 태그 자체 삭제 시 매핑만 정리, todo 는 보존 | `ON DELETE CASCADE` (todo_tags.tag_id) — todos 행은 영향 없음 |
| 동일 todo–tag 쌍 중복 방지 | `PRIMARY KEY(todo_id, tag_id)` 복합키 |
| 우선순위/상태/반복 enum 무결성 | SQLite `CHECK(... IN(...))` 제약 |

---

## 활성화 PRAGMA
```sql
PRAGMA foreign_keys = ON;   -- 위 ON DELETE 규칙들이 동작하려면 필수
PRAGMA journal_mode = WAL;  -- 비정상 종료 자동 복구
```
`mytodo::db::connection::open()` 가 매 연결마다 자동 적용.

---

*마지막 갱신: 2026-05-01 / `dev-docs-builder` 자동 생성*
