//! Blocking WinHTTP requests run only on short-lived worker threads. The asset ID
//! and digest always come directly from GitHub, including for opt-in mirror downloads.
use crate::model::Result;
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Networking::WinHttp::*,
    Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash},
};

struct Handle(*mut c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
const NETWORK: &str = "连接失败或超时，请检查网络后重试。";
fn handle(ptr: *mut c_void) -> Result<Handle> {
    if ptr.is_null() {
        Err(NETWORK.into())
    } else {
        Ok(Handle(ptr))
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub(super) enum Endpoint<'a> {
    Latest,
    Asset(u64),
    Mirror(&'a str),
}

pub(super) fn fetch(
    endpoint: Endpoint<'_>,
    limit: usize,
    mut progress: impl FnMut(usize) -> bool,
) -> Result<Vec<u8>> {
    let (host, path, accept) = match endpoint {
        Endpoint::Latest => (
            "api.github.com",
            "/repos/indiefun/d4-helper/releases/latest".into(),
            "application/vnd.github+json",
        ),
        Endpoint::Asset(id) => (
            "api.github.com",
            format!("/repos/indiefun/d4-helper/releases/assets/{id}"),
            "application/octet-stream",
        ),
        Endpoint::Mirror(version) => (
            "gh-proxy.com",
            format!(
                "/https://github.com/indiefun/d4-helper/releases/download/v{version}/D4Helper.exe"
            ),
            "application/octet-stream",
        ),
    };
    let path = wide(&path);
    let headers = wide(&format!("Accept: {accept}\r\n"));
    let start = Instant::now();
    let timeout = Duration::from_secs(if matches!(endpoint, Endpoint::Latest) {
        30
    } else {
        600
    });
    // WinHTTP validates the certificate and by default refuses HTTPS -> HTTP.
    // Every handle stays live until its dependent handles have been dropped.
    unsafe {
        let session = handle(WinHttpOpen(
            wide(concat!("D4Helper/", env!("CARGO_PKG_VERSION"))).as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        if WinHttpSetTimeouts(session.0, 5000, 7000, 10000, 20000) == 0 {
            return Err(NETWORK.into());
        }
        let conn = handle(WinHttpConnect(session.0, wide(host).as_ptr(), 443, 0))?;
        let req = handle(WinHttpOpenRequest(
            conn.0,
            null(),
            path.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        if WinHttpSendRequest(req.0, headers.as_ptr(), u32::MAX, null(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            return Err(NETWORK.into());
        }
        let mut code = 0u32;
        let mut len = size_of::<u32>() as u32;
        if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&raw mut code).cast(),
            &mut len,
            null_mut(),
        ) == 0
        {
            return Err(NETWORK.into());
        }
        match code {
            200 => (),
            403 | 429 => return Err("服务器暂时限制了请求次数，请稍后再试。".into()),
            _ => return Err(format!("服务器返回 {code}，请稍后重试。")),
        }
        let mut out = Vec::with_capacity(limit);
        let mut buf = [0u8; 32 * 1024];
        loop {
            let mut n = 0;
            if start.elapsed() > timeout
                || WinHttpReadData(req.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n) == 0
            {
                return Err(NETWORK.into());
            }
            if n == 0 {
                return Ok(out);
            }
            if out.len() + n as usize > limit {
                return Err("下载内容超出预期大小，已取消更新。".into());
            }
            out.extend_from_slice(&buf[..n as usize]);
            if !progress(out.len()) {
                return Err("下载已取消".into());
            }
        }
    }
}

pub(super) fn sha256(bytes: &[u8]) -> Result<String> {
    let mut hash = [0u8; 32];
    let len = bytes.len().try_into().map_err(|_| "文件过大")?;
    if unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            null(),
            0,
            bytes.as_ptr(),
            len,
            hash.as_mut_ptr(),
            32,
        )
    } != 0
    {
        return Err("无法校验文件，请稍后再试。".into());
    }
    use std::fmt::Write;
    let mut hex = String::with_capacity(64);
    for byte in hash {
        write!(hex, "{byte:02x}").unwrap()
    }
    Ok(hex)
}
