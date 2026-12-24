//! Substituto mínimo do crate xattr 0.2.3, só com o que o
//! zed-async-tar do GPUI usa. O original referencia libc::ENOATTR,
//! removido do libc atual, e quebra a compilação no Linux. Aqui as
//! chamadas são diretas à libc do sistema, sem dependência.

use std::ffi::{CString, OsStr};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

extern "C" {
    fn lsetxattr(
        path: *const i8,
        name: *const i8,
        value: *const std::ffi::c_void,
        size: usize,
        flags: i32,
    ) -> i32;
    fn lgetxattr(
        path: *const i8,
        name: *const i8,
        value: *mut std::ffi::c_void,
        size: usize,
    ) -> isize;
    fn lremovexattr(path: *const i8, name: *const i8) -> i32;
    fn llistxattr(path: *const i8, list: *mut i8, size: usize) -> isize;
}

fn c_path(path: &Path) -> io::Result<CString> {
    CString::new(path.as_os_str().as_bytes())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "caminho com NUL"))
}
fn c_name(name: &OsStr) -> io::Result<CString> {
    CString::new(name.as_bytes())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "nome com NUL"))
}

pub fn set<P: AsRef<Path>, N: AsRef<OsStr>>(path: P, name: N, value: &[u8]) -> io::Result<()> {
    let path = c_path(path.as_ref())?;
    let name = c_name(name.as_ref())?;
    let rc = unsafe {
        lsetxattr(
            path.as_ptr(),
            name.as_ptr(),
            value.as_ptr() as *const std::ffi::c_void,
            value.len(),
            0,
        )
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

pub fn get<P: AsRef<Path>, N: AsRef<OsStr>>(
    path: P,
    name: N,
) -> io::Result<Option<Vec<u8>>> {
    let path = c_path(path.as_ref())?;
    let name = c_name(name.as_ref())?;
    let size = unsafe { lgetxattr(path.as_ptr(), name.as_ptr(), std::ptr::null_mut(), 0) };
    if size < 0 {
        let err = io::Error::last_os_error();
        // ENODATA: atributo ausente.
        if err.raw_os_error() == Some(61) {
            return Ok(None);
        }
        return Err(err);
    }
    let mut buf = vec![0u8; size as usize];
    let got = unsafe {
        lgetxattr(
            path.as_ptr(),
            name.as_ptr(),
            buf.as_mut_ptr() as *mut std::ffi::c_void,
            buf.len(),
        )
    };
    if got < 0 {
        return Err(io::Error::last_os_error());
    }
    buf.truncate(got as usize);
    Ok(Some(buf))
}

pub fn remove<P: AsRef<Path>, N: AsRef<OsStr>>(path: P, name: N) -> io::Result<()> {
    let path = c_path(path.as_ref())?;
    let name = c_name(name.as_ref())?;
    let rc = unsafe { lremovexattr(path.as_ptr(), name.as_ptr()) };
    if rc == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

pub fn list<P: AsRef<Path>>(path: P) -> io::Result<Vec<std::ffi::OsString>> {
    let path = c_path(path.as_ref())?;
    let size = unsafe { llistxattr(path.as_ptr(), std::ptr::null_mut(), 0) };
    if size < 0 {
        return Err(io::Error::last_os_error());
    }
    let mut buf = vec![0i8; size as usize];
    let got = unsafe { llistxattr(path.as_ptr(), buf.as_mut_ptr(), buf.len()) };
    if got < 0 {
        return Err(io::Error::last_os_error());
    }
    buf.truncate(got as usize);
    let bytes: Vec<u8> = buf.iter().map(|b| *b as u8).collect();
    Ok(bytes
        .split(|b| *b == 0)
        .filter(|part| !part.is_empty())
        .map(|part| std::os::unix::ffi::OsStringExt::from_vec(part.to_vec()))
        .collect())
}
