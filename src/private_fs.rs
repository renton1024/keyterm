//! 明文凭据与单实例令牌的文件权限收紧。
//!
//! Unix 下统一将含敏感信息的文件设为 0600、所属目录设为 0700；
//! Windows 下用户配置目录由系统 ACL 保护，此处无需额外处理。

use std::path::Path;

/// 将单个敏感文件权限收紧为仅当前用户可读写。
pub(crate) fn private_file(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// 将敏感目录权限收紧为仅当前用户可访问。
pub(crate) fn private_dir(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700));
    }
    #[cfg(not(unix))]
    let _ = path;
}

#[cfg(test)]
mod tests {
    #[test]
    #[cfg(unix)]
    fn restricts_file_and_dir_mode() {
        use super::*;
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("keyterm-perm-{}", crate::model::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("secret.json");
        std::fs::write(&file, b"secret").unwrap();
        private_dir(&dir);
        private_file(&file);
        assert_eq!(
            std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert_eq!(
            std::fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
