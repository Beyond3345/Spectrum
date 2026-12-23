//! The Win32 calls `spectrum-core` makes, behind a safe API: DPAPI for the keys file (in place of 2.8's
//! PowerShell), the system's random source, and a job that ends a program with this one.
#![allow(unsafe_code)]

use std::io;
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::ptr;

use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{
    BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom, CRYPT_INTEGER_BLOB,
    CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};

/// A program in here, and what it starts, ends when this is dropped, and when this process ends in any way (a
/// crash, Task Manager): Windows then closes the job's last handle.
pub struct EndingJob(#[expect(dead_code, reason = "held for its handle")] OwnedHandle);

impl EndingJob {
    /// `child` is a program this process started and still holds.
    pub fn holding(child: &tokio::process::Child) -> io::Result<Self> {
        let process = child
            .raw_handle()
            .ok_or_else(|| io::Error::other("the program has ended already"))?;
        // SAFETY: default security, no name
        let raw = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: a handle CreateJobObjectW has just returned, owned by nothing else
        let job = unsafe { OwnedHandle::from_raw_handle(raw) };
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let size = u32::try_from(size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>())
            .map_err(io::Error::other)?;
        // SAFETY: the structure this information class takes, with its size
        let set = unsafe {
            SetInformationJobObject(
                job.as_raw_handle(),
                JobObjectExtendedLimitInformation,
                (&raw const info).cast(),
                size,
            )
        };
        // SAFETY: two open handles: the job, and the process, which `child` holds
        if set == 0 || unsafe { AssignProcessToJobObject(job.as_raw_handle(), process) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(job))
    }
}

fn blob(data: &[u8]) -> io::Result<CRYPT_INTEGER_BLOB> {
    Ok(CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(data.len())
            .map_err(|_| io::Error::other("data too large for DPAPI"))?,
        // DPAPI only reads the input blob
        pbData: data.as_ptr().cast_mut(),
    })
}

/// Copies DPAPI's output out and frees it with `LocalFree`, as the API requires.
fn take(out: &CRYPT_INTEGER_BLOB) -> Vec<u8> {
    if out.pbData.is_null() {
        return Vec::new();
    }
    // SAFETY: on success DPAPI hands back cbData readable bytes at pbData, allocated with LocalAlloc.
    let bytes = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize) }.to_vec();
    // SAFETY: pbData came from DPAPI's LocalAlloc and is freed once, here.
    unsafe { LocalFree(out.pbData.cast()) };
    bytes
}

/// `ProtectedData.Protect(data, null, CurrentUser)`: only this Windows account can decrypt the result.
pub(crate) fn protect(data: &[u8]) -> io::Result<Vec<u8>> {
    let input = blob(data)?;
    let mut out = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };
    // SAFETY: input points at data for the call's length; the optional pointers are null; out is a valid
    // place for DPAPI to write its blob.
    let ok = unsafe {
        CryptProtectData(
            &raw const input,
            ptr::null(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &raw mut out,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(take(&out))
}

/// `ProtectedData.Unprotect(data, null, CurrentUser)`.
pub(crate) fn unprotect(data: &[u8]) -> io::Result<Vec<u8>> {
    let input = blob(data)?;
    let mut out = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };
    // SAFETY: as in protect; the description out-pointer is null, so none is allocated.
    let ok = unsafe {
        CryptUnprotectData(
            &raw const input,
            ptr::null_mut(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &raw mut out,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(take(&out))
}

pub(crate) fn random(buf: &mut [u8]) -> io::Result<()> {
    let len = u32::try_from(buf.len()).map_err(|_| io::Error::other("buffer too large"))?;
    // SAFETY: buf is writable for len bytes; a null algorithm handle with the system-preferred flag is
    // the documented way to use the default RNG.
    let status = unsafe {
        BCryptGenRandom(
            ptr::null_mut(),
            buf.as_mut_ptr(),
            len,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status == 0 {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "BCryptGenRandom failed: {status:#x}"
        )))
    }
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn a_program_in_the_job_ends_with_it() {
        let mut child = tokio::process::Command::new("ping")
            .args(["-n", "60", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let job = super::EndingJob::holding(&child).unwrap();
        assert!(child.try_wait().unwrap().is_none());
        let started = std::time::Instant::now();
        drop(job);
        child.wait().await.unwrap();
        assert!(started.elapsed().as_secs() < 10);
    }

    #[test]
    fn dpapi_round_trips() {
        let sealed = super::protect(b"spectrum").unwrap();
        assert_ne!(sealed, b"spectrum");
        assert_eq!(super::unprotect(&sealed).unwrap(), b"spectrum");
    }
}
