#!/usr/bin/env bash
# ============================================================
# 프로젝트명: MyTodo
# 스크립트:  개발 서버 시작 (cargo run)
# 작성:      deploy-scripts-builder (자동 생성)
# ============================================================
set -e
trap 'echo -e "${RED}❌ 오류 발생! 라인 $LINENO${NC}"; exit 1' ERR

RED='\033[0;31m'; GREEN='\033[0;32m'; YELLOW='\033[1;33m'
BLUE='\033[0;34m'; CYAN='\033[0;36m'; NC='\033[0m'

cd "$(dirname "$0")/../.."

echo -e "${BLUE}🚀 MyTodo 개발 서버 시작...${NC}"

# ── [1/3] 환경 확인 ──────────────────────────────────────────
echo -e "${CYAN}[1/3] 환경 확인...${NC}"
if ! command -v cargo >/dev/null 2>&1; then
    echo -e "${RED}  ❌ Rust toolchain 이 없습니다. https://rustup.rs 에서 설치하세요.${NC}"
    exit 1
fi
RUSTC_VER=$(rustc --version | awk '{print $2}')
echo -e "${GREEN}  ✅ rustc ${RUSTC_VER} 확인됨${NC}"

# ── [2/3] 사전 검사 (cargo check) ───────────────────────────
echo -e "${CYAN}[2/3] cargo check (빠른 컴파일 확인)...${NC}"
cargo check --message-format=short 2>&1 | tail -5

# ── [3/3] cargo run ─────────────────────────────────────────
echo -e "${CYAN}[3/3] cargo run 실행 (RUST_LOG=mytodo=debug)...${NC}"
echo -e "${YELLOW}  ℹ️  종료: Ctrl+C 또는 윈도우 닫기${NC}"
echo

# 데이터 경로 안내 (사용자가 어디에 mytodo.db 가 생기는지 알 수 있게)
case "$(uname -s)" in
    Darwin*) DATA_DIR="$HOME/Library/Application Support/dev.mytodo.MyTodo" ;;
    Linux*)  DATA_DIR="$HOME/.local/share/mytodo" ;;
    *)       DATA_DIR="(플랫폼별 ProjectDirs::data_dir 경로)" ;;
esac
echo -e "${CYAN}  📁 DB 경로: ${DATA_DIR}/mytodo.db${NC}"
echo

RUST_LOG="${RUST_LOG:-mytodo=debug}" cargo run
