# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Repository state

This repo is **spec + prototype only** — there is no scaffolded Rust project yet. It currently contains four files:

- `PRD.md` (v2.0) — product requirements (features F-01…F-26, 3 phases)
- `TRD.md` (v2.0) — technical design (eframe/egui architecture, repo functions, SQLite schema, AppState struct, build with cargo+winres+cargo-wix)
- `Tasks.md` (v2.0) — 56 implementation tasks across Phase 1 MVP (TASK-001…045), Phase 2 (TASK-046…052), Phase 3 (TASK-053…056)
- `MyTodo.jsx` — **legacy** single-file React UI prototype, kept *only* as a visual reference for layout, color palette, and copy. It does not represent the target stack. Do not refactor it into the real app — port its visual decisions into native egui widgets instead.

When asked to "implement" or "build", read `Tasks.md` and work through tasks in order, ticking `[ ]` → `[x]` as each one finishes. PRD/TRD are the source of truth — do not invent features outside them.

## Target stack (per TRD v2.0)

**Pure Rust desktop app — no web technologies, no frontend/backend split, single native binary.**

- **Language**: Rust (stable, edition 2021)
- **GUI**: `eframe` + `egui` (immediate-mode, native, GPU-accelerated)
- **DB**: SQLite via `rusqlite` (`bundled` feature) + `rusqlite_migration`
- **Date picker / charts**: `egui_extras`, `egui_plot`
- **File dialogs**: `rfd` (native OS dialogs)
- **App data path**: `directories::ProjectDirs`
- **System dark mode**: `dark-light`
- **System tray (Phase 2)**: `tray-icon`
- **Windows icon embed**: `build.rs` + `winres`
- **Installers**: `cargo-wix` (.msi), `cargo-bundle` (.app/.deb), AppImage scripts
- Package manager: `cargo` only — no npm/pnpm, no node, no Vite, no Tailwind, no TypeScript.

## Bootstrap (only run once, when starting Phase 1)

```bash
cargo new mytodo --bin           # TASK-001
cargo add eframe@0.28 --no-default-features --features "default_fonts glow persistence"
cargo add egui@0.28 egui_extras@0.28 -F egui_extras/datepicker
cargo add rusqlite@0.32 -F bundled,chrono rusqlite_migration
cargo add serde -F derive serde_json csv uuid -F v4 chrono -F serde
cargo add rfd directories dark-light anyhow thiserror
cargo add tracing tracing-subscriber -F tracing-subscriber/env-filter
```

After scaffolding, the layout in TRD §2 is the target structure (`src/{app,state,theme}.rs`, `src/{db,models,ui,services,util}/`, `migrations/`, `assets/{fonts,icons}/`).

## Common commands (post-scaffold)

```bash
cargo run                             # native dev run (no hot reload)
cargo build --release                 # single binary → target/release/mytodo(.exe)
cargo test                            # rusqlite in-memory repo tests
cargo clippy -- -D warnings           # lint gate
RUST_LOG=mytodo=debug cargo run       # verbose tracing

# Installers (Phase 3)
cargo wix                             # Windows .msi
cargo bundle --release                # macOS .app / Linux .deb
```

There is no separate test framework — `cargo test` runs `tests/repo_smoke.rs` against an in-memory SQLite. UI is verified manually (egui has no mature snapshot testing).

## Architecture invariants

- **No IPC, no async runtime.** UI, state, and DB all live in the same thread and call each other as plain functions. Don't introduce `tokio`/`async-std` — `eframe::App::update` is sync, and SQLite local writes are sub-millisecond. Only spawn `std::thread` for genuinely heavy work (export/import of large datasets), and communicate via `std::sync::mpsc`.
- **Repository pattern, no command/IPC layer.** `db::repo::*` functions take `&Connection` and return `Result<T, DbError>`. Call them directly from UI handlers. Do not reintroduce a Tauri-style "command" indirection.
- **AppState is the single state holder** (TRD §6). No Zustand, no observer pattern. UI widgets read from `&AppState` and return `*Action` enums; the call site mutates state and hits the repo. This keeps widgets pure and testable.
- **DB integrity is enforced in SQL, not Rust glue code.** FK `ON DELETE CASCADE` (subtasks, todo_tags) and `ON DELETE SET NULL` (todos.category_id) are part of the schema (TRD §5) — repo functions rely on this. Don't replicate cascade logic in Rust.
- **Categories deleted ≠ todos deleted.** `delete_category` leaves todo rows but nulls their `category_id` via FK SET NULL (TASK-018).
- **Recurrence is materialized, not virtual.** When a recurring todo is toggled to `done`, `toggle_todo` creates a *new* todo row inside the same transaction with the next `due_date` (TASK-047, `services::recurrence`). The original stays as the completed instance.
- **Optimistic toggle only** (TRD §8). For `toggle_todo`, mutate `state.todos` in-memory first, then call the repo, and roll back on `Err`. Add/edit/delete go through the repo first, then update memory from the result.
- **Theme = `egui::Visuals`, not CSS.** Brand colors and dark/light variants are applied via `theme::apply(ctx, dark)` each frame (TRD §10). No CSS, no Tailwind. The prototype's `tk()` helper does *not* port over.
- **Korean rendering uses an embedded font.** egui's default fonts don't cover Hangul. `assets/fonts/Pretendard-Regular.otf` (OFL-1.1, ~1.5 MB) is `include_bytes!`-embedded by `main.rs::install_korean_font` and registered as the primary `Proportional` family. The font is bundled into the .exe at compile time, so installed copies render Hangul correctly without external file dependencies. If the font file is missing, `cargo build` fails fast at the `include_bytes!` macro — that's intentional. To swap to NotoSansKR or another OFL/Apache-licensed Korean font, replace the asset and update the `KOREAN_FONT` constant + log string.
- **Bundle size discipline.** `[profile.release]` uses `opt-level = "z"`, `lto = true`, `strip = true`, `panic = "abort"`. Don't pull in heavy crates casually — the 25MB binary / 30MB installer ceiling is a hard PRD requirement (PRD §4, §8).
- **Top-level lists exclude subtasks.** Subtasks live in their own `subtasks` table, joined into `Todo.subtasks: Vec<Subtask>` by `list_todos`. The UI never queries subtasks directly — it iterates `state.todos` and renders each todo's nested vec.

## Phasing rule

Tasks.md phases are sequenced for a reason — Phase 2 features (tags, stats, tray, recurrence) assume the Phase 1 repo/state shape exists. Don't pull Phase 2/3 work forward into Phase 1 unless the user explicitly asks; flag the dependency if they do.

## Prototype → production mapping

`MyTodo.jsx` is a single ~850-line React file with sample data hardcoded at the top. **It will not be refactored** — the target stack has no React. Use it only as:

- **Layout reference**: sidebar widths, toolbar arrangement, card density, modal shape — port these into `egui::SidePanel` / `TopBottomPanel` / `Window` (TRD §7).
- **Color palette source**: `PRIORITY` / `RECURRENCE_LABEL` constants and the `tk()` color values get translated into `theme::apply()` and `ui::widgets::badge`.
- **Copy/UX source**: button labels, empty-state text, D-day formatting rules — copy verbatim into Rust string literals.

Anything dynamic in the prototype (sample todos, in-memory `useState`, JSX rendering) is discarded — the real app reads from SQLite into `AppState` and renders via egui.
