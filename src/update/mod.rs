//! Only version text is cached. Installing always requires a fresh response from
//! GitHub and a matching version, exact byte count and SHA-256 before handoff.
mod http;
mod install;
use crate::model::Result;
use eframe::egui::Context;
use http::Endpoint;
pub use install::{after_restart, apply};
use semver::Version;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{SystemTime, UNIX_EPOCH},
};

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
pub const RELEASES: &str = "https://github.com/indiefun/d4-helper/releases/latest";
const DAY: u64 = 86400;
const MAX_EXE: usize = 64 * 1024 * 1024;
const INVALID: &str = "未找到可校验的正式版程序，请稍后重试。";
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    id: u64,
    name: String,
    state: String,
    size: usize,
    digest: Option<String>,
}
struct Package {
    version: String,
    id: u64,
    size: usize,
    hash: String,
}
fn stable(tag: &str) -> Option<Version> {
    let v = Version::parse(tag).ok()?;
    (tag.len() <= 24 && v.pre.is_empty() && v.build.is_empty()).then_some(v)
}
fn newer(v: &str, current: &str) -> bool {
    stable(v)
        .zip(Version::parse(current).ok())
        .is_some_and(|(a, b)| a > b)
}
fn parse(bytes: &[u8]) -> Result<Package> {
    let r: Release = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
    let version = r.tag_name.strip_prefix('v').ok_or(INVALID)?;
    if r.draft || r.prerelease || stable(version).is_none() {
        return Err(INVALID.into());
    }
    let mut assets = r.assets.into_iter().filter(|a| a.name == "D4Helper.exe");
    let a = assets.next().ok_or(INVALID)?;
    let hash = a
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .ok_or(INVALID)?;
    if assets.next().is_some()
        || a.id == 0
        || a.state != "uploaded"
        || !(1..=MAX_EXE).contains(&a.size)
        || hash.len() != 64
        || !hash.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(INVALID.into());
    }
    Ok(Package {
        version: version.into(),
        id: a.id,
        size: a.size,
        hash: hash.to_ascii_lowercase(),
    })
}
fn latest() -> Result<Package> {
    parse(&http::fetch(Endpoint::Latest, 512 * 1024, |_| true)?)
}

#[derive(Default, Serialize, Deserialize)]
struct Cache {
    checked: u64,
    latest: Option<String>,
    success: bool,
}
impl Cache {
    fn fresh(&self, now: u64) -> bool {
        self.checked != 0 && now.checked_sub(self.checked).is_some_and(|age| age < DAY)
    }
    fn save(&self, path: &Path) -> Result<()> {
        crate::model::write(path, &serde_json::to_vec(self).unwrap())
    }
}
fn check_at(
    dir: &Path,
    manual: bool,
    now: u64,
    fetch: impl FnOnce() -> Result<String>,
) -> Result<Cache> {
    let _ = fs::create_dir_all(dir);
    // Serialize the brief overlap between tray-only startup and opening the editor.
    let lock = fs::File::options()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(dir.join("check.lock"))
        .ok();
    if let Some(f) = &lock {
        f.lock().map_err(|_| "无法读取上次检查记录")?;
    } else if !manual {
        return Err("无法保存检查记录，请手动检查更新。".into());
    }
    let path = dir.join("updates.json");
    let mut cache: Cache = fs::read(&path)
        .ok()
        .and_then(|data| serde_json::from_slice(&data).ok())
        .unwrap_or_default();
    if !manual && cache.fresh(now) {
        return Ok(cache);
    }
    cache.checked = now;
    cache.success = false;
    if cache.save(&path).is_err() && !manual {
        return Err("无法保存检查记录，请手动检查更新。".into());
    }
    cache.latest = Some(fetch()?);
    cache.success = true;
    let _ = cache.save(&path);
    Ok(cache)
}
fn check(manual: bool) -> Result<Cache> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let dir = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or("无法访问本地应用数据目录")?
        .join("D4Helper");
    check_at(&dir, manual, now, || latest().map(|p| p.version))
}
pub fn tray_check() {
    let _ = std::thread::Builder::new()
        .name("updates".into())
        .spawn(|| {
            let _ = check(false);
        });
}

pub struct Verified {
    bytes: Vec<u8>,
    hash: String,
    version: String,
}
impl Package {
    fn verify(self, bytes: Vec<u8>) -> Result<Verified> {
        if bytes.len() != self.size
            || !bytes.starts_with(b"MZ")
            || http::sha256(&bytes)? != self.hash
        {
            return Err("下载文件校验失败，已保留原程序。请重新下载。".into());
        }
        Ok(Verified {
            bytes,
            hash: self.hash,
            version: self.version,
        })
    }
}
fn download(version: &str, mirror: bool, mut progress: impl FnMut(u8) -> bool) -> Result<Verified> {
    let p = latest()?;
    if p.version != version || !newer(version, CURRENT) {
        return Err("发布版本已有变化，请重新检查更新。".into());
    }
    let endpoint = if mirror {
        Endpoint::Mirror(&p.version)
    } else {
        Endpoint::Asset(p.id)
    };
    let bytes = http::fetch(endpoint, p.size, |n| progress((n * 100 / p.size) as u8))?;
    p.verify(bytes)
}

enum Message {
    Checked(Result<Cache>),
    Progress(u8),
    Downloaded(Result<Verified>),
}
#[derive(Default)]
pub struct Updates {
    pub mirror: bool,
    pub available: Option<String>,
    pub status: String,
    pub error: bool,
    pub ready: Option<Verified>,
    pub progress: Option<u8>,
    inbox: Option<Receiver<Message>>,
}
impl Updates {
    pub fn busy(&self) -> bool {
        self.inbox.is_some()
    }
    pub fn cancel_download(&mut self) {
        if self.progress.take().is_some() {
            self.inbox = None;
            self.status = "已取消下载，可以更换下载方式。".into();
        }
    }
    pub fn start(&mut self, ctx: &Context, manual: bool, install: bool) {
        if self.busy() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let context = ctx.clone();
        let version = self.available.clone();
        let mirror = self.mirror;
        self.inbox = Some(rx);
        self.error = false;
        self.progress = install.then_some(0);
        self.status = if install {
            "正在核对发布信息…"
        } else {
            "正在检查更新…"
        }
        .into();
        let _ = std::thread::Builder::new()
            .name("updates".into())
            .spawn(move || {
                let send = |message| {
                    let ok = tx.send(message).is_ok();
                    if ok {
                        context.request_repaint();
                    }
                    ok
                };
                if install {
                    let mut last = None;
                    send(Message::Downloaded(download(
                        version.as_deref().unwrap_or_default(),
                        mirror,
                        |n| {
                            if last == Some(n) {
                                return true;
                            }
                            last = Some(n);
                            send(Message::Progress(n))
                        },
                    )));
                } else {
                    send(Message::Checked(check(manual)));
                }
            });
    }
    pub fn poll(&mut self) {
        while let Some(rx) = &self.inbox {
            let result = match rx.try_recv() {
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => Err("检查中断，请重试。".to_string()),
                Ok(Message::Progress(n)) => {
                    self.progress = Some(n);
                    self.status = format!("正在下载  {n}%");
                    continue;
                }
                Ok(Message::Checked(result)) => result.map(|c| {
                    self.available = c.latest.filter(|v| newer(v, CURRENT));
                    self.error = !c.success;
                    self.status = if !c.success {
                        "上次检查未完成，可手动重试。"
                    } else if self.available.is_none() {
                        "当前已是最新版本"
                    } else {
                        ""
                    }
                    .into();
                }),
                Ok(Message::Downloaded(result)) => result.map(|package| {
                    self.ready = Some(package);
                    self.status = "校验通过，点击「现在重启」完成更新。".into();
                }),
            };
            self.inbox = None;
            self.progress = None;
            if let Err(err) = result {
                self.error = true;
                self.status = err;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_newer_stable_versions_are_offered() {
        assert!(newer("2.0.10", "2.0.9"));
        for v in [
            "2.0.2",
            "1.9.99",
            "3.0.0-beta.1",
            "3.0.0+build",
            "v3.0",
            "3.01.0",
        ] {
            assert!(!newer(v, "2.0.2"))
        }
    }
    #[test]
    fn only_exact_release_asset_and_verified_bytes_are_accepted() {
        assert_eq!(
            http::sha256(b"abc").unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let doc = serde_json::json!({"tag_name":"v2.0.3","draft":false,"prerelease":false,
            "assets":[{"name":"D4Helper.exe","id":42,"size":4,"state":"uploaded","digest":format!("sha256:{}",http::sha256(b"MZ12").unwrap())}]});
        let make = || parse(doc.to_string().as_bytes()).unwrap();
        assert!(make().verify(b"MZ12".to_vec()).is_ok());
        assert!(make().verify(b"MZ13".to_vec()).is_err());
        assert!(make().verify(b"MZ".to_vec()).is_err());
        for (key, value) in [
            ("/draft", true.into()),
            ("/prerelease", true.into()),
            ("/tag_name", "v3.0.0-rc.1".into()),
            ("/assets/0/digest", serde_json::Value::Null),
            ("/assets/0/size", (MAX_EXE + 1).into()),
            ("/assets/0/name", "other.exe".into()),
            ("/assets/0/state", "pending".into()),
        ] {
            let mut bad = doc.clone();
            *bad.pointer_mut(key).unwrap() = value;
            assert!(parse(bad.to_string().as_bytes()).is_err());
        }
    }
    #[test]
    fn automatic_requests_are_limited_even_offline_and_manual_checks_bypass_cache() {
        let dir = Path::new("target/verification/checks").join(std::process::id().to_string());
        let start = 1000;
        check_at(&dir, true, start, || Ok("2.0.5".into())).unwrap();
        assert_eq!(
            check_at(&dir, false, start + DAY - 1, || panic!())
                .unwrap()
                .latest
                .as_deref(),
            Some("2.0.5")
        );
        assert!(check_at(&dir, false, start + DAY, || Err("offline".into())).is_err());
        let c = check_at(&dir, false, start + DAY + 1, || panic!()).unwrap();
        assert!(!c.success);
        assert_eq!(c.latest.as_deref(), Some("2.0.5"));
        assert!(
            check_at(&dir, true, start + DAY + 2, || Ok("2.1.0".into()))
                .unwrap()
                .success
        );
    }
    #[test]
    fn cancelling_discards_even_a_queued_verified_download() {
        let (tx, rx) = mpsc::channel();
        let mut state = Updates {
            inbox: Some(rx),
            progress: Some(99),
            available: Some("2.5.0".into()),
            ..Default::default()
        };
        tx.send(Message::Downloaded(Ok(Verified {
            version: "2.5.0".into(),
            hash: String::new(),
            bytes: vec![],
        })))
        .unwrap();
        state.cancel_download();
        state.poll();
        assert!(!state.busy() && state.ready.is_none());
        assert!(tx.send(Message::Progress(100)).is_err());
        assert_eq!(state.available.as_deref(), Some("2.5.0"));
    }
    #[test]
    #[ignore = "downloads but never runs the public release"]
    fn live_github_release() {
        let p = latest().unwrap();
        println!("GitHub v{} ({} bytes)", p.version, p.size);
        let endpoint = if std::env::var_os("TEST_MIRROR").is_some() {
            Endpoint::Mirror(&p.version)
        } else {
            Endpoint::Asset(p.id)
        };
        let mut last = 0;
        let bytes = http::fetch(endpoint, p.size, |n| {
            let step = n * 10 / p.size;
            if step > last {
                last = step;
                println!("{}%", step * 10);
            }
            true
        })
        .unwrap();
        p.verify(bytes).unwrap();
    }
}
