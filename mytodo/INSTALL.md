# MyTodo — Build & Install

오프라인 단일 바이너리 데스크탑 할일 앱. 본 문서는 빌드·패키징·배포만 다룹니다.
사용법은 앱 안의 온보딩 모달과 `D:\Utility\MyToDo\PRD.md` 를 참조하세요.

## 로컬 빌드

```bash
# 개발
cargo run                                  # 디버그 빌드 + 실행

# 릴리즈 단일 실행 파일
cargo build --release
# Windows: target/release/mytodo.exe
# macOS / Linux: target/release/mytodo
```

`scripts/build.bat` (Windows) / `scripts/build.sh` (macOS·Linux) 가 동일 작업을 한 줄로 감쌉니다.

## 인스톨러 빌드

플랫폼별 인스톨러 스크립트는 `scripts/installer-*.{bat,sh}` 에 있습니다. 모두 `cargo build --release` 를 먼저 호출합니다.

| 대상 | 스크립트 | 사전 도구 | 산출물 |
|------|----------|-----------|--------|
| Windows `.msi` | `scripts/installer-windows.bat` | `cargo install cargo-wix` | `target/wix/mytodo-*.msi` |
| macOS `.app` + `.dmg` | `scripts/installer-macos.sh` | `cargo install cargo-bundle` | `target/release/bundle/osx/MyTodo.{app,dmg}` |
| Linux `AppImage` | `scripts/installer-linux.sh` | `linuxdeploy` + `appimagetool` PATH | `target/release/bundle/linux/MyTodo-*.AppImage` |

## CI / GitHub Actions

`.github/workflows/release.yml` 가 다음 매트릭스를 돌립니다.

1. **verify** (ubuntu): `cargo check + test + clippy -D warnings`
2. **build** (windows / macos / ubuntu): 위 스크립트와 동일한 인스톨러 빌드 + **단일 바이너리 25 MiB 한도 검증**
3. **release** (`v*` 태그 푸시 시): 모든 인스톨러를 GitHub Release 에 업로드

수동 트리거는 Actions 탭의 `workflow_dispatch`. 태그 릴리즈는:

```bash
git tag v0.1.0 && git push --tags
```

## 사이즈 예산 (PRD §4)

- **단일 바이너리**: ≤ 25 MiB (현재 ~5 MB — 한도 대비 5배 여유)
- **인스톨러**: ≤ 30 MiB

CI 가 단계 2 에서 hard-fail 합니다. 사이즈 회귀는 `cargo bloat --release --crates` 로 추적하세요.

## GUID 안정성

`Cargo.toml` 의 `[package.metadata.wix]` 안 `upgrade-guid`/`path-guid` 를 절대 변경하지 마세요. WiX 가 새 GUID 를 보면 "다른 제품"으로 간주해 사용자가 두 버전을 동시 설치하게 됩니다.
