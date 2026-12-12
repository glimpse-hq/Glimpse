use std::ffi::CString;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

fn attributes(path: &Path, common: u32, directory: u32, buffer: &mut [u8]) -> io::Result<()> {
    let path = CString::new(path.as_os_str().as_bytes())?;
    let mut attrs = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: common,
        volattr: 0,
        dirattr: directory,
        fileattr: 0,
        forkattr: 0,
    };
    // The path and attribute list live through the call, and the kernel gets the exact buffer size.
    let result = unsafe {
        libc::getattrlist(
            path.as_ptr(),
            std::ptr::from_mut(&mut attrs).cast(),
            buffer.as_mut_ptr().cast(),
            buffer.len(),
            libc::FSOPT_NOFOLLOW,
        )
    };
    if result != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn entry_count(dir: &Path) -> Option<usize> {
    let mut buf = [0; 8];
    attributes(dir, 0, libc::ATTR_DIR_ENTRYCOUNT, &mut buf).ok()?;
    Some(u32::from_ne_bytes(buf[4..].try_into().ok()?) as usize)
}

pub fn prefer_direct_lookup(dir: &Path, page_size: usize) -> bool {
    // Tiny folders are faster to list. Keep the same directory read permission requirement.
    entry_count(dir).is_some_and(|count| count > 5 * page_size) && std::fs::read_dir(dir).is_ok()
}

pub fn has_exact_name(path: &Path) -> Option<bool> {
    let mut buf = [0; 1024];
    match attributes(path, libc::ATTR_CMN_NAME, 0, &mut buf) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Some(false),
        Err(_) => return None,
        Ok(()) => {}
    }
    // The name reference starts after the four-byte length and is relative to itself.
    let offset = u32::from_ne_bytes(buf[4..8].try_into().ok()?) as usize;
    let len = u32::from_ne_bytes(buf[8..12].try_into().ok()?) as usize;
    let name = buf.get(4 + offset..4 + offset + len)?.strip_suffix(&[0])?;
    Some(name == path.file_name()?.as_bytes())
}
