#!/usr/bin/env bash
# ============================================================
# 프로젝트명: MyTodo
# 스크립트:  Release 빌드 (단일 바이너리)
# 작성:      deploy-scripts-builder (자동 생성)
# ============================================================
set -e
trap 'echo -e "${RED}❌ 오류 발생! 라인 $LINENO${NC}"; exit 1' ERR

RED='\033[0;31m'; GREEN='\033[0;32m'; YELLOW='\033[1;33m'
BLUE='\033[0;34m'; CYAN='\033[0;36m'; NC='\033[0m'

cd "$(dirname "$0")/../.."
START_TIME=$(date +%s)

echo -e "${BLUE}🔨 MyTodo Release 빌드 시작...${NC}"

# ── [1/4] 환경 확인 ──────────────────────────────────────────
echo -e "${CYAN}[1/4] 환경 확인...${NC}"
if ! command -v cargo >/dev/null 2>&1; then
    echo -e "${RED}  ❌ Rust toolchain 이 없습니다.${NC}"; exit 1
fi
RUSTC_VER=$(rustc --version | awk '{print $2}')
echo -e "${GREEN}  ✅ rustc ${RUSTC_VER}${NC}"

# ── [2/4] 사전 검증 ──────────────────────────────────────────
echo -e "${CYAN}[2/4] 사전 검증 (clippy + test)...${NC}"
cargo clippy --all-targets -- -D warnings 2>&1 | tail -3
cargo test --all-targets --quiet 2>&1 | grep -E "test result" | tail -10

# ── [3/4] release 빌드 ──────────────────────────────────────
echo -e "${CYAN}[3/4] cargo build --release (LTO + strip 적용, 1~2분 소요)...${NC}"
cargo build --release 2>&1 | tail -3

# ── [4/4] 결과 리포트 ────────────────────────────────────────
echo -e "${CYAN}[4/4] 결과 리포트${NC}"
case "$(uname -s)" in
    MINGW*|MSYS*|CYGWIN*) BIN="target/release/mytodo.exe" ;;
    *)                    BIN="target/release/mytodo" ;;
esac

if [ ! -f "$BIN" ]; then
    echo -e "${RED}  ❌ 산출물이 없습니다: $BIN${NC}"; exit 1
fi

SIZE_BYTES=$(stat -c%s "$BIN" 2>/dev/null || stat -f%z "$BIN")
SIZE_MB=$(awk "BEGIN { printf \"%.2f\", $SIZE_BYTES / 1048576 }")
END_TIME=$(date +%s)
ELAPSED=$((END_TIME - START_TIME))

echo -e "${GREEN}  ✅ 빌드 성공${NC}"
echo -e "${GREEN}  📦 파일: $BIN${NC}"
echo -e "${GREEN}  📏 크기: ${SIZE_MB} MB (${SIZE_BYTES} bytes)${NC}"
echo -e "${GREEN}  ⏱  소요: ${ELAPSED}초${NC}"

# PRD §4 사이즈 한도 체크 (25 MiB)
LIMIT=$((25 * 1024 * 1024))
if [ "$SIZE_BYTES" -gt "$LIMIT" ]; then
    echo -e "${YELLOW}  ⚠️  사이즈 한도 초과! (PRD 25 MiB 기준)${NC}"
else
    BUDGET_PCT=$(awk "BEGIN { printf \"%.0f\", $SIZE_BYTES * 100 / $LIMIT }")
    echo -e "${GREEN}  ✅ 사이즈 예산: ${BUDGET_PCT}% / 25 MiB${NC}"
fi
