#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn pp_download(url: *const std::ffi::c_char, buf: *mut u8, len: usize) -> usize;
}
#[cfg(target_os = "macos")]
pub fn get(host: &str, path: &str, limit: usize) -> Option<Vec<u8>> {
    let url = std::ffi::CString::new(format!("https://{host}{path}")).ok()?;
    let mut bytes = vec![0; limit];
    let len = unsafe { pp_download(url.as_ptr(), bytes.as_mut_ptr(), limit) };
    bytes.truncate(len);
    (len > 0).then_some(bytes)
}

#[cfg(windows)]
pub fn get(host: &str, path: &str, limit: usize) -> Option<Vec<u8>> {
    use std::{
        ffi::c_void,
        ptr::{null, null_mut},
    };
    use windows_sys::{Win32::Networking::WinHttp::*, w};
    struct Handle(*mut c_void);
    impl Handle {
        fn new(raw: *mut c_void) -> Option<Self> {
            if raw.is_null() { None } else { Some(Self(raw)) }
        }
    }
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
    let host: Vec<_> = host.encode_utf16().chain([0]).collect();
    let path: Vec<_> = path.encode_utf16().chain([0]).collect();
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("Pinpoint/1.4"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 6000, 6000, 10000, 15000);
        let conn = Handle::new(WinHttpConnect(session.0, host.as_ptr(), 443, 0))?;
        let req = Handle::new(WinHttpOpenRequest(
            conn.0,
            w!("GET"),
            path.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        if WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            return None;
        }
        let mut bytes = Vec::new();
        let mut buf = [0u8; 16384];
        loop {
            let mut n = 0;
            if WinHttpReadData(req.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n) == 0
                || bytes.len() + n as usize > limit
            {
                return None;
            }
            if n == 0 {
                break;
            }
            bytes.extend_from_slice(&buf[..n as usize]);
        }
        Some(bytes)
    }
}
