//! The existing editor coordinates the swap. Windows lets a mapped image be
//! renamed, so no script, external updater, or permanently installed service is needed.
use super::{Verified, http};
use crate::{
    model::{Desk, Result},
    win,
};
use std::{
    env,
    fs::{self, File},
    io::Write,
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt},
    path::{Path, PathBuf},
    process::{self, Command},
    ptr::{null, null_mut},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*, System::Threading::*};

const PARENT: &str = "D4HELPER_UPDATE_PARENT";
const NO_WRITE: &str = "无法写入程序目录。请将助手和 desk.json 移至可写的文件夹后重试。";
fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}
fn event_name(pid: u32) -> Vec<u16> {
    wide(Path::new(&format!("Local\\D4Helper-Ready-{pid}")))
}
fn backup(exe: &Path, pid: u32) -> PathBuf {
    exe.with_extension(format!("{pid}.previous.exe"))
}
struct Event(HANDLE);
impl Drop for Event {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

// Called once, after the replacement resident has loaded the existing config,
// created its tray icon, launched the editor and rendered the first frame.
pub fn after_restart() {
    let Ok(value) = env::var(PARENT) else { return };
    let Some((pid, digest)) = value.split_once(':') else {
        return;
    };
    let Ok(pid) = pid.parse::<u32>() else { return };
    let Ok(exe) = env::current_exe() else { return };
    let old = backup(&exe, pid);
    let digest = digest.to_string();
    unsafe {
        let event = Event(OpenEventW(EVENT_MODIFY_STATE, 0, event_name(pid).as_ptr()));
        if event.0.is_null() || SetEvent(event.0) == 0 {
            return;
        }
    }
    // The running old image cannot be deleted until its last process exits.
    let _ = thread::Builder::new()
        .name("update-cleanup".into())
        .spawn(move || clean_backup(&old, &digest));
}
fn clean_backup(old: &Path, digest: &str) {
    let regular_file = matches!(fs::symlink_metadata(old), Ok(m) if m.is_file() && m.len() <= super::MAX_EXE as u64);
    if digest.len() != 64 || !regular_file {
        return;
    }
    for _ in 0..50 {
        thread::sleep(Duration::from_millis(200));
        if fs::read(old)
            .ok()
            .and_then(|b| http::sha256(&b).ok())
            .as_deref()
            != Some(digest)
        {
            return;
        }
        if fs::remove_file(old).is_ok() {
            break;
        }
    }
}
fn embedded_version(path: &Path) -> Option<String> {
    let name = wide(path);
    unsafe {
        let size = GetFileVersionInfoSizeW(name.as_ptr(), null_mut());
        if size == 0 || size > 1024 * 1024 {
            return None;
        }
        let mut buffer = vec![0u8; size as usize];
        let mut ptr = null_mut();
        let mut len = 0;
        if GetFileVersionInfoW(name.as_ptr(), 0, size, buffer.as_mut_ptr().cast()) == 0
            || VerQueryValueW(
                buffer.as_ptr().cast(),
                wide(Path::new("\\")).as_ptr(),
                &mut ptr,
                &mut len,
            ) == 0
            || ptr.is_null()
            || (len as usize) < size_of::<VS_FIXEDFILEINFO>()
        {
            return None;
        }
        let info = ptr.cast::<VS_FIXEDFILEINFO>().read_unaligned();
        let (a, b) = (info.dwProductVersionMS, info.dwProductVersionLS);
        (info.dwSignature == 0xfeef04bd && b & 65535 == 0)
            .then(|| format!("{}.{}.{}", a >> 16, a & 65535, b >> 16))
    }
}
fn move_new(from: &Path, to: &Path) -> bool {
    unsafe {
        MoveFileExW(
            wide(from).as_ptr(),
            wide(to).as_ptr(),
            MOVEFILE_WRITE_THROUGH,
        ) != 0
    }
}
struct Staged(PathBuf);
impl Drop for Staged {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn stage(exe: &Path, package: &Verified) -> Result<Staged> {
    let path = exe.with_extension(format!("{}.incoming", process::id()));
    let mut file = File::create_new(&path).map_err(|_| NO_WRITE)?;
    let stage = Staged(path);
    let result = file.write_all(&package.bytes).and_then(|_| file.sync_all());
    drop(file);
    result.map_err(|_| NO_WRITE)?;
    if embedded_version(&stage.0).as_deref() != Some(&package.version) {
        return Err("程序版本与发布版本不符，已取消更新。".into());
    }
    Ok(stage)
}
// Never overwrite an existing recovery file. Rename the two files on the same
// volume and restore the original on *any* failure before startup is acknowledged.
fn swap(
    exe: &Path,
    stage: &Staged,
    old: &Path,
    hash: &str,
    launch: impl FnOnce() -> Result<()>,
) -> Result<()> {
    if !move_new(exe, old) {
        return Err("程序文件被占用或无法移动，已取消更新。".into());
    }
    let moved = move_new(&stage.0, exe);
    let attempt = || {
        if !moved {
            return Err(NO_WRITE.to_string());
        }
        // Keep write and delete sharing disabled from final verification through startup.
        let mut file = File::options()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(exe)
            .map_err(|_| NO_WRITE)?;
        use std::io::Read;
        let mut bytes = Vec::new();
        (&mut file)
            .take(super::MAX_EXE as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| NO_WRITE)?;
        if http::sha256(&bytes)? != hash {
            return Err("写入后的程序校验失败。".into());
        }
        launch()
    };
    if let Err(err) = attempt() {
        if (moved && !move_new(exe, &stage.0)) || !move_new(old, exe) {
            return Err(format!(
                "{err} 无法自动恢复。请退出助手后将 {} 改回原程序名。",
                old.display()
            ));
        }
        return Err(format!("{err} 已恢复原版本。"));
    }
    Ok(())
}
fn launch(exe: &Path, config: &Path, original_hash: &str, ready: &Event) -> Result<()> {
    let mut child = Command::new(exe)
        .arg("--config")
        .arg(config)
        .env(PARENT, format!("{}:{original_hash}", process::id()))
        .spawn()
        .map_err(|_| "无法启动新版助手。")?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(25) {
        if child.try_wait().ok().flatten().is_some() {
            return Err("新版助手启动失败。".into());
        }
        if unsafe { WaitForSingleObject(ready.0, 100) } == WAIT_OBJECT_0 {
            return Ok(());
        }
    }
    win::stop_replacement(child.id());
    if matches!(child.try_wait(), Ok(None)) {
        let _ = child.kill();
        let _ = child.wait();
    }
    Err("新版助手启动超时。".into())
}
pub fn apply(package: Verified, config: &Path, resident: usize) -> Result<()> {
    let exe = env::current_exe().map_err(|_| "找不到当前程序")?;
    let old = backup(&exe, process::id());
    if old.exists()
        || exe
            .extension()
            .is_none_or(|x| !x.eq_ignore_ascii_case("exe"))
    {
        return Err("请检查程序名和目录中残留的备份文件。".into());
    }
    Desk::read(config).map_err(|_| "配置无法读取，已取消更新。")?;
    let stage = stage(&exe, &package)?;
    let original_hash = http::sha256(&fs::read(&exe).map_err(|_| NO_WRITE)?)?;
    let ready = Event(unsafe { CreateEventW(null(), 1, 0, event_name(process::id()).as_ptr()) });
    if ready.0.is_null() || unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return Err("无法确认启动状态，已取消更新。".into());
    }
    win::stop_for_install(resident)?;
    let result = swap(&exe, &stage, &old, &package.hash, || {
        launch(&exe, config, &original_hash, &ready)
    });
    if result.is_err()
        && !old.exists()
        && fs::read(&exe).ok().and_then(|b| http::sha256(&b).ok()) == Some(original_hash)
    {
        let _ = Command::new(&exe)
            .arg("--config")
            .arg(config)
            .env_remove(PARENT)
            .spawn();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_swap_restores_original_and_never_writes_config() {
        let root = Path::new("target/verification/swap").join(process::id().to_string());
        fs::create_dir_all(&root).unwrap();
        let exe = root.join("D4Helper.exe");
        let old = backup(&exe, process::id());
        let config = root.join("desk.json");
        fs::write(&config, b"custom").unwrap();
        let staged = Staged(root.join("test.incoming"));
        let good = http::sha256(b"new").unwrap();
        fs::write(&exe, b"original").unwrap();
        assert!(swap(&exe, &staged, &old, &good, || panic!()).is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"original");
        fs::write(&staged.0, b"new").unwrap();
        assert!(swap(&exe, &staged, &old, "wrong", || panic!()).is_err());
        assert!(swap(&exe, &staged, &old, &good, || Err("startup failed".into())).is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"original");
        assert!(!old.exists());
        fs::write(&old, b"earlier backup").unwrap();
        assert!(swap(&exe, &staged, &old, &good, || panic!()).is_err());
        assert_eq!(fs::read(&old).unwrap(), b"earlier backup");
        fs::remove_file(&old).unwrap();
        swap(&exe, &staged, &old, &good, || Ok(())).unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"new");
        assert_eq!(fs::read(&old).unwrap(), b"original");
        assert_eq!(fs::read(&config).unwrap(), b"custom");
        fs::remove_file(&old).unwrap();
    }
    #[test]
    fn validates_product_version_before_shutdown() {
        let bytes = fs::read(env::current_exe().unwrap()).unwrap();
        let package = Verified {
            hash: http::sha256(&bytes).unwrap(),
            bytes,
            version: super::super::CURRENT.into(),
        };
        let root = Path::new("target/verification/staged").join(process::id().to_string());
        fs::create_dir_all(&root).unwrap();
        let exe = root.join("D4Helper.exe");
        drop(stage(&exe, &package).unwrap());
        assert!(
            stage(
                &exe,
                &Verified {
                    version: "9.9.9".into(),
                    ..package
                }
            )
            .is_err()
        );
        assert_eq!(fs::read_dir(root).unwrap().count(), 0);
    }
}
