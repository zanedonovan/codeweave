//! Local watcher startup policy, before claiming the writer lease or opening a socket.
use std::path::{Component, Path};

/// Returns the first reason not to install a filesystem watcher. The caller supplies
/// host facts so the path classification does not depend on the machine running it.
pub fn disabled_reason(
    path: &Path,
    disabled: bool,
    force: bool,
    wsl: bool,
) -> Option<&'static str> {
    if disabled {
        return Some("SPANNERCG_NO_WATCH=1 is set");
    }
    if force || !wsl {
        return None;
    }
    let mut parts = path.components();
    let drive_mount = parts.next() == Some(Component::RootDir)
        && parts.next() == Some(Component::Normal("mnt".as_ref()))
        && matches!(parts.next(), Some(Component::Normal(p)) if p.to_str().is_some_and(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_alphabetic()));
    drive_mount
        .then_some("project is on a WSL /mnt/ Windows drive; set SPANNERCG_FORCE_WATCH=1 to opt in")
}

fn wsl() -> bool {
    cfg!(target_os = "linux")
        && (["WSL_DISTRO_NAME", "WSL_INTEROP"]
            .iter()
            .any(|k| std::env::var_os(k).is_some_and(|s| !s.is_empty()))
            || std::fs::read_to_string("/proc/version").is_ok_and(|s| {
                let v = s.to_ascii_lowercase();
                v.contains("microsoft") || v.contains("wsl")
            }))
}

pub(crate) fn for_current_host(path: &Path) -> Option<&'static str> {
    let enabled = |k| std::env::var_os(k).as_deref() == Some("1".as_ref());
    let disable = enabled("SPANNERCG_NO_WATCH");
    let force = enabled("SPANNERCG_FORCE_WATCH");
    disabled_reason(path, disable, force, !disable && !force && wsl())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_disable_precedes_force_and_force_only_overrides_mount_detection() {
        let path = Path::new("/mnt/c/project");
        assert_eq!(
            disabled_reason(path, true, true, true),
            Some("SPANNERCG_NO_WATCH=1 is set")
        );
        assert_eq!(disabled_reason(path, false, true, true), None);
        assert_eq!(disabled_reason(path, false, false, false), None);
    }
    #[test]
    fn restricts_only_single_ascii_drive_components_on_wsl() {
        for p in ["/mnt/C", "/mnt/z/src"] {
            assert!(disabled_reason(Path::new(p), false, false, true).is_some());
        }
        for p in [
            "/mnt",
            "/mnt/1/prj",
            "/mnt/wsl/code",
            "mnt/c",
            "/mnt/ё/src",
            "/mnt2/c",
        ] {
            assert_eq!(disabled_reason(Path::new(p), false, false, true), None);
        }
    }
}
