//! Where an open file or folder is, whatever has its name by now

use std::fs::File;
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::io::AsRawHandle;
use std::path::PathBuf;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{FILE_NAME_NORMALIZED, GetFinalPathNameByHandleW};

/// The path of what `file` has open, with every link in it followed
/// (`\\?\C:\...`)
pub fn final_path(file: &File) -> io::Result<PathBuf> {
    let mut buf = vec![0u16; 512];
    loop {
        // SAFETY: an open handle and a buffer passed with its length
        let n = unsafe { GetFinalPathNameByHandleW(HANDLE(file.as_raw_handle()), &mut buf, FILE_NAME_NORMALIZED) };
        match n as usize {
            0 => return Err(io::Error::last_os_error()),
            n if n < buf.len() => return Ok(std::ffi::OsString::from_wide(&buf[..n]).into()),
            // The length it needs, with the NUL
            n => buf.resize(n + 1, 0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_is_of_the_open_file() {
        let dir = std::env::temp_dir().join(format!("bc-handle-path-{}", std::process::id()));
        // Longer than the first buffer
        let deep = (0..12).fold(dir.clone(), |d, _| d.join("a-folder-with-a-rather-long-name-of-fifty-characters"));
        let deep = std::path::Path::new(r"\\?\").join(deep);
        for folder in [&dir, &deep] {
            std::fs::create_dir_all(folder).unwrap();
            let path = folder.join("file");
            let file = File::create(&path).unwrap();
            assert_eq!(final_path(&file).unwrap(), std::fs::canonicalize(&path).unwrap());
        }
        std::fs::remove_dir_all(std::path::Path::new(r"\\?\").join(&dir)).unwrap();
    }

    /// Makes the open folder a link to `to` in its place
    fn make_link(folder: &File, to: &std::path::Path) -> bool {
        use windows::Win32::System::IO::DeviceIoControl;
        const FSCTL_SET_REPARSE_POINT: u32 = 0x0009_00A4;
        const IO_REPARSE_TAG_MOUNT_POINT: u32 = 0xA000_0003;
        let target: Vec<u16> = format!(r"\??\{}", to.display()).encode_utf16().collect();
        let len = (target.len() * 2) as u16;
        let mut data = IO_REPARSE_TAG_MOUNT_POINT.to_le_bytes().to_vec();
        for v in [8 + len + 4, 0, 0, len, len + 2, 0].into_iter().chain(target).chain([0, 0]) {
            data.extend(v.to_le_bytes());
        }
        // SAFETY: an open handle; the input with its length, no output
        unsafe {
            DeviceIoControl(
                HANDLE(folder.as_raw_handle()),
                FSCTL_SET_REPARSE_POINT,
                Some(data.as_ptr().cast()),
                data.len() as u32,
                None,
                0,
                None,
                None,
            )
        }
        .is_ok()
    }

    /// What the service set-up relies on when it empties a folder: an open
    /// handle does not stop an empty folder from becoming a link, something
    /// in the folder does
    #[test]
    fn a_folder_with_something_in_it_does_not_become_a_link() {
        use std::os::windows::fs::OpenOptionsExt;
        let open = |p: &std::path::Path, share: u32, write: bool| {
            const FLAGS: u32 = 0x0220_0000; // backup semantics, open the link itself
            std::fs::OpenOptions::new().read(true).write(write).share_mode(share).custom_flags(FLAGS).open(p).unwrap()
        };
        let dir = std::env::temp_dir().join(format!("bc-becomes-link-{}", std::process::id()));
        let (folder, child, elsewhere) = (dir.join("folder"), dir.join("folder").join("child"), dir.join("elsewhere"));
        std::fs::create_dir_all(&child).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        // Shared for reading and writing, not for deleting
        let (_held, held_child) = (open(&folder, 3, false), open(&child, 3, false));
        let theirs = open(&folder, 7, true);
        assert!(!make_link(&theirs, &elsewhere));
        assert!(std::fs::remove_dir(&child).is_err());
        assert!(std::fs::rename(&child, dir.join("moved")).is_err());
        drop(held_child);
        std::fs::remove_dir(&child).unwrap();
        assert!(make_link(&theirs, &elsewhere));
        drop((_held, theirs));
        std::fs::remove_dir(&folder).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
