# 스크립트 사용 가이드

`deploy-scripts-builder` 스킬로 자동 생성. **순수 Rust eframe** 데스크탑 앱용 (Tauri 아님 — `cargo` 단일 도구로 빌드).

## 빠른 시작

| 목적 | Linux/macOS | Windows |
|------|-------------|---------|
| 개발 서버 시작 | `./scripts/dev/start-dev.sh` | `scripts\dev\start-dev.bat` |
| Release 빌드 (단일 바이너리) | `./scripts/build/build.sh` | `scripts\build\build.bat` |
| 인스톨러 빌드 | `./scripts/installer/build-installer.sh` | `scripts\installer\build-installer.bat` |

> Linux/macOS 첫 실행 전: `chmod +x scripts/**/*.sh`

### 언어 컨벤션
- `.sh` / `README.md` / `installer-config.md` — **한국어**
- `.bat` — **ASCII 영문**

Windows `cmd.exe` 가 UTF-8 BOM 없는 `.bat` 의 한국어 바이트를 cp949 로 잘못 읽어 멀티라인 `if (...)` 블록을 깨뜨리는 고전 함정을 우회합니다 (`'??Rust'은 ... 명령이 아닙니다` 류 에러). Git Bash 에서 `.sh` 를 직접 돌리면 한국어 메시지를 그대로 볼 수 있습니다.

## 스크립트별 동작

### `dev/start-dev`
- `cargo` 존재 확인
- `cargo check` 빠른 컴파일 검증
- `RUST_LOG=mytodo=debug cargo run` 으로 디버그 로그 활성화 후 실행
- DB 파일 경로 안내

### `build/build`
- `clippy --all-targets -- -D warnings` 통과 검증
- `cargo test --all-targets` 통과 검증
- `cargo build --release` (LTO + strip + opt-level=z 적용, 1~2분)
- 산출물 사이즈 리포트 + PRD §4 한도 (25 MiB) 자동 검증

### `installer/build-installer`

플랫폼별로 다른 도구를 쓰므로 OS 자동 감지:

| OS | 도구 | 산출물 |
|----|------|--------|
| Windows | `cargo wix` | `target/wix/mytodo-*.msi` |
| macOS | `cargo bundle --release` + `hdiutil` | `target/release/bundle/osx/MyTodo.{app,dmg}` |
| Linux | `linuxdeploy` + `appimagetool` | `target/release/bundle/linux/MyTodo-*.AppImage` |

상세 설정·GUID 안정성·코드 서명·CI 가이드는 [`installer/installer-config.md`](installer/installer-config.md) 참고.

## 사전 도구 (한 번만)

```bash
# 모든 플랫폼 공통
rustup default stable

# Windows 인스톨러
cargo install cargo-wix
# + WiX Toolset v3.x (https://wixtoolset.org/)

# macOS 인스톨러
cargo install cargo-bundle

# Linux 인스톨러 (Ubuntu/Debian)
sudo apt-get install libgtk-3-dev libxdo-dev libssl-dev pkg-config
# + linuxdeploy + appimagetool — installer-config.md 참고
```

## CI 자동화

`.github/workflows/release.yml` 가 verify → matrix build → release 3단계로 돌아갑니다. `v*` 태그 푸시 시 인스톨러가 GitHub Release 에 자동 업로드됩니다.

```bash
git tag v0.1.0
git push --tags
```

## 환경변수

`RUST_LOG` 만 사용합니다 (선택):
- `RUST_LOG=mytodo=debug` — 앱 로직 상세 로그
- `RUST_LOG=mytodo=trace,rusqlite=debug` — DB 쿼리 트레이스
- `RUST_LOG=warn` — 경고 이상만

`.env` 는 사용하지 않습니다 — 100% 오프라인 데스크탑 앱이라 서버 연결 정보가 없습니다 (PRD §1.1).

## 데이터 경로

앱 시작 시 `directories::ProjectDirs` 가 OS 표준 경로에 `mytodo.db` 를 생성합니다:

| OS | 경로 |
|----|------|
| Windows | `%APPDATA%\mytodo\MyTodo\data\mytodo.db` |
| macOS | `~/Library/Application Support/dev.mytodo.MyTodo/mytodo.db` |
| Linux | `~/.local/share/mytodo/mytodo.db` |

백업: 앱 안에서 **JSON 내보내기** (Ctrl+S) 또는 위 파일 직접 복사. 둘 다 동작하며 JSON 쪽이 버전 이식성이 더 좋습니다.
