#!/usr/bin/env bash
# ============================================================
# 프로젝트명: MyTodo
# 스크립트:  플랫폼별 인스톨러 빌드 (macOS .dmg / Linux AppImage)
# 작성:      deploy-scripts-builder (자동 생성)
# ------------------------------------------------------------
# 자동 감지:
#   macOS  → cargo-bundle + hdiutil (.app + .dmg)
#   Linux  → linuxdeploy + appimagetool (AppImage)
# Windows 인스톨러 → scripts/installer/build-installer.bat
# ============================================================
set -e
trap 'echo -e "${RED}❌ 오류 발생! 라인 $LINENO${NC}"; exit 1' ERR

RED='\033[0;31m'; GREEN='\033[0;32m'; YELLOW='\033[1;33m'
BLUE='\033[0;34m'; CYAN='\033[0;36m'; NC='\033[0m'

cd "$(dirname "$0")/../.."

OS="$(uname -s)"
echo -e "${BLUE}📦 MyTodo 인스톨러 빌드 (${OS})${NC}"

# ── [공통 1] release 빌드 ───────────────────────────────────
echo -e "${CYAN}[1/3] cargo build --release...${NC}"
cargo build --release 2>&1 | tail -3

case "$OS" in
    Darwin*)
        # ── macOS .app + .dmg ──────────────────────────────
        if ! command -v cargo-bundle >/dev/null 2>&1; then
            echo -e "${RED}  ❌ cargo-bundle 없음. 'cargo install cargo-bundle' 먼저 실행.${NC}"
            exit 1
        fi

        echo -e "${CYAN}[2/3] cargo bundle --release...${NC}"
        cargo bundle --release

        APP="target/release/bundle/osx/MyTodo.app"
        DMG="target/release/bundle/osx/MyTodo.dmg"
        [ -d "$APP" ] || { echo -e "${RED}  ❌ Bundle 산출물 없음: $APP${NC}"; exit 1; }

        echo -e "${CYAN}[3/3] hdiutil create $DMG...${NC}"
        rm -f "$DMG"
        hdiutil create -volname "MyTodo" -srcfolder "$APP" -ov -format UDZO "$DMG" >/dev/null

        echo
        echo -e "${GREEN}  ✅ 산출물:${NC}"
        echo -e "${GREEN}     - $APP${NC}"
        echo -e "${GREEN}     - $DMG ($(stat -f%z "$DMG") bytes)${NC}"
        ;;

    Linux*)
        # ── Linux AppImage ─────────────────────────────────
        for tool in linuxdeploy appimagetool; do
            if ! command -v "$tool" >/dev/null 2>&1; then
                echo -e "${RED}  ❌ $tool 없음. 아래 가이드 참고:${NC}"
                echo -e "${YELLOW}     curl -L -o /usr/local/bin/$tool \\${NC}"
                echo -e "${YELLOW}       https://github.com/.../$tool-x86_64.AppImage${NC}"
                echo -e "${YELLOW}     chmod +x /usr/local/bin/$tool${NC}"
                exit 1
            fi
        done

        APPDIR="target/release/AppDir"
        echo -e "${CYAN}[2/3] AppDir 구성: $APPDIR...${NC}"
        rm -rf "$APPDIR"
        mkdir -p "$APPDIR/usr/bin" \
                 "$APPDIR/usr/share/applications" \
                 "$APPDIR/usr/share/icons/hicolor/512x512/apps"
        cp target/release/mytodo "$APPDIR/usr/bin/"
        cp assets/icons/icon-512.png "$APPDIR/usr/share/icons/hicolor/512x512/apps/mytodo.png"
        cat > "$APPDIR/usr/share/applications/mytodo.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=MyTodo
Comment=오프라인 단일 바이너리 할일 관리
Exec=mytodo
Icon=mytodo
Categories=Office;Utility;
Terminal=false
EOF

        echo -e "${CYAN}[3/3] linuxdeploy --output appimage...${NC}"
        linuxdeploy --appdir "$APPDIR" --output appimage \
            --desktop-file "$APPDIR/usr/share/applications/mytodo.desktop" \
            --icon-file    "$APPDIR/usr/share/icons/hicolor/512x512/apps/mytodo.png"

        APPIMAGE=$(ls -t MyTodo-*.AppImage 2>/dev/null | head -n1 || true)
        mkdir -p target/release/bundle/linux
        if [ -n "${APPIMAGE:-}" ]; then
            mv "$APPIMAGE" "target/release/bundle/linux/$APPIMAGE"
            echo
            echo -e "${GREEN}  ✅ 산출물: target/release/bundle/linux/$APPIMAGE${NC}"
            ls -la "target/release/bundle/linux/$APPIMAGE"
        else
            echo -e "${RED}  ❌ AppImage 산출물을 찾지 못했습니다.${NC}"; exit 1
        fi
        ;;

    *)
        echo -e "${RED}  ❌ 지원하지 않는 OS: $OS${NC}"
        echo -e "${YELLOW}     Windows 인스톨러는 scripts/installer/build-installer.bat 사용.${NC}"
        exit 1
        ;;
esac
