//! `directories::ProjectDirs` 로 OS별 데이터 경로 산출.

use directories::ProjectDirs;
use std::path::PathBuf;

/// 앱 데이터 디렉토리. 존재하지 않으면 생성한다.
pub fn data_dir() -> PathBuf {
    if let Some(proj) = ProjectDirs::from("dev", "mytodo", "MyTodo") {
        let dir = proj.data_dir().to_path_buf();
        if !dir.exists() {
            let _ = std::fs::create_dir_all(&dir);
        }
        dir
    } else {
        // ProjectDirs 산출 실패 시 cwd 로 폴백
        PathBuf::from(".")
    }
}

/// SQLite DB 파일 경로.
pub fn db_path() -> PathBuf {
    data_dir().join("mytodo.db")
}
