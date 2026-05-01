# 인스톨러 설정 가이드

순수 Rust eframe 앱 — Tauri 가 아니므로 `tauri.conf.json` 은 없습니다. 모든 설정이 `Cargo.toml` 메타데이터 + `wix/main.wxs` 에 모여 있습니다.

## 1. Cargo.toml 메타데이터

```toml
[package.metadata.bundle]    # ← cargo-bundle (.app/.dmg, .deb)
name              = "MyTodo"
identifier        = "dev.mytodo.MyTodo"   # macOS bundle ID — 변경 금지 (Gatekeeper 키)
icon              = ["assets/icons/icon-512.png", "assets/icons/icon-1024.png"]
category          = "Productivity"

[package.metadata.wix]       # ← cargo-wix (Windows .msi)
upgrade-guid = "5F7E3A4B-9C2D-4E11-9B3F-8A1C6D2E0F47"   # 절대 변경 금지
path-guid    = "B8A3D6F2-1E94-4C7A-8D5B-2F3E0A9C1B68"   # 절대 변경 금지
license      = false
eula         = false
```

> ⚠️ **GUID 안정성**: `upgrade-guid` / `path-guid` 를 한 번이라도 변경하면 WiX 가 사용자 PC 에 같은 이름의 두 버전을 동시 설치합니다. 신규 메이저 출시에도 그대로 두세요. 진짜로 별도 제품을 만들 때만 새 GUID 를 사용합니다.

## 2. 플랫폼별 인스톨러 명세

| 대상 | 도구 | 산출물 | 사이즈 한도 (PRD §4) |
|------|------|--------|---------------------|
| Windows | `cargo wix` | `target/wix/mytodo-*.msi` | ≤ 30 MiB |
| macOS | `cargo bundle --release` + `hdiutil` | `target/release/bundle/osx/MyTodo.{app,dmg}` | ≤ 30 MiB |
| Linux | `linuxdeploy` + `appimagetool` | `target/release/bundle/linux/MyTodo-*.AppImage` | ≤ 30 MiB |

## 3. 한 번만 설치하면 되는 도구

```bash
# Windows
cargo install cargo-wix
# + WiX Toolset v3.x (https://wixtoolset.org/) 시스템 설치

# macOS
cargo install cargo-bundle
# hdiutil 은 macOS 기본 포함

# Linux (Ubuntu/Debian 기준)
sudo apt-get install libgtk-3-dev libxdo-dev libssl-dev pkg-config
curl -L -o /usr/local/bin/linuxdeploy \
  https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage
curl -L -o /usr/local/bin/appimagetool \
  https://github.com/AppImage/AppImageKit/releases/download/continuous/appimagetool-x86_64.AppImage
chmod +x /usr/local/bin/{linuxdeploy,appimagetool}
```

## 4. 코드 서명 (선택)

배포 시 OS 별 서명 가이드:

- **Windows**: `signtool sign /a /tr http://timestamp.digicert.com /td sha256 /fd sha256 target/wix/*.msi`
- **macOS**: `codesign --deep --sign "Developer ID Application: ..." target/release/bundle/osx/MyTodo.app` → `xcrun notarytool submit MyTodo.dmg ...`
- **Linux**: AppImage 는 GPG 서명 (`appimagetool --sign`)

미서명 인스톨러도 동작하지만 macOS Gatekeeper / Windows SmartScreen 이 사용자에게 경고를 띄웁니다.

## 5. 아이콘 변경 시

`assets/icons/` 의 5개 파일이 단일 진실 소스:
- `icon.svg` — 마스터 벡터
- `icon.ico` — Windows (build.rs winres + WiX 가 사용)
- `icon.icns` — macOS (cargo-bundle)
- `icon-512.png`, `icon-1024.png` — Linux/AppImage + cargo-bundle 보조

마스터 SVG 만 수정한 뒤 ImageMagick 으로 일괄 재생성하거나, 프로젝트 루트의 `app-icon-builder` 스킬을 다시 호출하세요. **파일명은 절대 변경하지 마세요** — `Cargo.toml`, `build.rs`, `wix/main.wxs` 가 정확한 경로에 의존합니다.

## 6. CI 자동화

`.github/workflows/release.yml` 가 위 명령들을 매트릭스로 돌립니다:

1. `verify` job — clippy + test
2. `build` job — windows/macos/ubuntu 병렬 인스톨러 빌드 + 25 MiB 사이즈 게이트
3. `release` job — `v*` 태그 푸시 시 GitHub Release 자동 업로드

태그 릴리즈:
```bash
git tag v0.1.0
git push --tags
```

## 7. 자주 만나는 함정

| 증상 | 원인 / 해결 |
|------|------------|
| `cargo wix` 가 즉시 종료 | WiX Toolset v3.x 미설치 — `wix.toolset.org` 에서 설치 후 PATH 등록 |
| MSI 가 시작 메뉴에 단축키 안 만듦 | `wix/main.wxs` 의 `ApplicationProgramsFolder` 컴포넌트 확인 |
| macOS .dmg 가 "손상된 파일" | 미서명 + Gatekeeper 차단. `xattr -cr MyTodo.app` 또는 코드 서명 |
| AppImage 실행 시 GLIBC 오류 | 빌드 머신의 GLIBC 가 사용자 OS 보다 신규 — 더 오래된 ubuntu 컨테이너에서 빌드 |
| `mytodo.db` 가 인스톨러에 포함됨 | `.gitignore` 만으로는 부족. WiX 의 `<File Source>` 패턴이 `*.db` 를 잡지 않는지 확인 |
| `CNDL0349 The code page '65001' is invalid for summary information` | `<Package SummaryCodepage>` 는 ANSI 만 허용 — 한국어는 `949`, 영어/서유럽은 `1252` |
| `LGHT0311 characters not available in code page '1252'` | `cargo wix --culture ko-kr` 로 한국어 로컬라이제이션 사용 + `<Product Codepage='949'>` 설정 |
| `error CNDL0104 ... '--' 기호를 사용할 수 없으며` | XML 주석 안에 `--` (이중 대시) 금지. `cargo wix --no-build` 같은 cmd 예시는 주석 본문에서 `(no-build)` 처럼 단일 대시 또는 다른 표기로 우회 |
| `ICE18: KeyPath for Component ... must be listed in the CreateFolders table` | Environment-only Component 는 KeyPath 가 디렉토리로 추론됨. `<CreateFolder/>` 추가 또는 해당 Component 자체 제거 (PATH 추가는 GUI 앱에 불필요) |
