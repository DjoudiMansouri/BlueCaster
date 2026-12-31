//! What the core takes from the system (os-api), handed in from os-host

use std::sync::Arc;

/// The first step of every mode of this program (and of its tests that use
/// the core), before anything uses the core or the crates below it
pub(crate) fn install() {
    bluecaster_core::os_hooks::install(Arc::new(host()));
    // The service and the processes it starts for a second adapter
    #[cfg(windows)]
    if win_sys::pipe::current_user_sid().is_ok_and(|s| s == win_sys::acl::SYSTEM_SID) {
        use_signed_firmware();
    }
}

/// The service takes a driver's firmware by its content only: what a signed
/// driver package installed, or a file BlueCaster itself downloads
#[cfg(windows)]
pub(crate) fn use_signed_firmware() {
    bt_chips::driver_files::use_only(signed_firmware);
}

#[cfg(windows)]
fn signed_firmware(path: &std::path::Path) -> std::io::Result<Option<Vec<u8>>> {
    // One read, up to a limit, also for the second question
    let Some(data) = win_sys::catalog::read(path)? else { return Ok(None) };
    match win_sys::catalog::signed(&data) {
        Ok(Some(data)) => Ok(Some(data)),
        // Known without Windows
        _ if bluecaster_core::firmware::is_download(&data) => Ok(Some(data)),
        Ok(None) => Ok(None),
        Err(_) => WAIT.answer(|| win_sys::catalog::signed(&data)),
    }
}

/// While Windows starts, the service can be up before Cryptographic
/// Services, which are asked about the signed packages
#[cfg(windows)]
static WAIT: Wait = Wait::new(std::time::Duration::from_secs(20));

/// Time to wait for an answer: once for all questions, and again after there
/// was one. So what never answers does not hold up every file.
#[cfg(windows)]
struct Wait {
    whole: std::time::Duration,
    /// None: all of it
    left: std::sync::Mutex<Option<std::time::Duration>>,
}

#[cfg(windows)]
impl Wait {
    const AGAIN: std::time::Duration = std::time::Duration::from_millis(250);

    const fn new(whole: std::time::Duration) -> Wait {
        Wait { whole, left: std::sync::Mutex::new(None) }
    }

    /// Asks until there is an answer or the time is used up
    fn answer<T>(&self, mut ask: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
        // One waits for all: the others then find the answer, or no time
        let mut left = self.left.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            let answer = ask();
            let time = left.unwrap_or(self.whole);
            if answer.is_ok() {
                *left = None;
            }
            if answer.is_ok() || time.is_zero() {
                return answer;
            }
            let step = time.min(Wait::AGAIN);
            std::thread::sleep(step);
            *left = Some(time - step);
        }
    }
}

/// The system this program runs on
#[cfg(any(windows, not(test)))]
pub(crate) fn host() -> os_host::HostOs {
    os_host::HostOs {}
}

/// Off Windows the unit tests run on the stand-in. Pairing files written on
/// the real system would leave a key in the user's keystore under the app's
/// own name. macOS ties the key to the program that made it, so the app would
/// then have to ask the user for access to it.
#[cfg(all(test, not(windows)))]
pub(crate) fn host() -> os_api::fake::FakeOs {
    os_api::fake::FakeOs::default()
}

#[cfg(all(test, not(windows)))]
mod stand_in_tests {
    #[test]
    fn the_tests_leave_the_users_keystore_alone() {
        super::install();
        let dir = std::env::temp_dir().join(format!("bluecaster-os-test-{}", std::process::id()));
        let file = dir.join("keys");
        bt_store::link_keys::store(&file, &[1, 2, 3, 4, 5, 6], &[7; 16], 4);
        // The stand-in's mark. The real system writes KEYSTORE_MAGIC, or plain
        // text without a keystore.
        assert!(std::fs::read(&file).unwrap().starts_with(os_api::secrets::MAGIC.as_slice()));
        assert!(crate::system::dpapi::read_secret(&file).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(all(test, windows))]
mod tests {
    /// Both cores of classic surround compare these times
    #[test]
    fn the_clicks_run_on_the_clock_every_process_shares() {
        super::install();
        for _ in 0..100 {
            let before = win_sys::perf::steady_us();
            let now = pipeline::clicks::now_us();
            let after = win_sys::perf::steady_us();
            // The two reads the clocks were tied by are a moment apart
            assert!(before <= now + 50 && now <= after + 50, "{before} {now} {after}");
        }
    }
}

#[cfg(all(test, windows))]
mod firmware_tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn an_answer_is_waited_for_once() {
        let wait = Wait::new(Duration::from_millis(600));
        let no = || Err::<u8, _>(std::io::Error::from_raw_os_error(1062));
        // It comes while waiting
        let mut asked = 0;
        let answer = wait.answer(|| {
            asked += 1;
            if asked < 3 { no() } else { Ok(7) }
        });
        assert_eq!((answer.unwrap(), asked), (7, 3));
        // It never comes: the time is used up once, for all files
        let started = Instant::now();
        assert!(wait.answer(no).is_err());
        assert!(started.elapsed() >= Duration::from_millis(600));
        let mut asked = 0;
        for _ in 0..100 {
            let answer = wait.answer(|| {
                asked += 1;
                no()
            });
            assert_eq!(answer.unwrap_err().raw_os_error(), Some(1062));
        }
        assert_eq!(asked, 100);
        // After an answer there is time again
        assert_eq!(wait.answer(|| Ok(1)).unwrap(), 1);
        assert_eq!(*wait.left.lock().unwrap(), None);
    }

    /// A file larger than any driver's is a no, and is not read for the
    /// question whether it is a download either
    #[test]
    fn a_file_that_is_too_large_is_not_used() {
        let path = std::env::temp_dir().join(format!("bc-large-firmware-{}.bin", std::process::id()));
        std::fs::File::create(&path).unwrap().set_len((64 << 20) + 1).unwrap();
        assert!(matches!(signed_firmware(&path), Ok(None)));
        std::fs::remove_file(&path).unwrap();
    }

    /// The Bluetooth firmware that Windows' own drivers and this PC's
    /// packages hold is accepted, the same with a byte more is not
    #[test]
    fn firmware_of_an_installed_driver_is_accepted_and_a_changed_one_is_not() {
        let store = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap())
            .join(r"System32\DriverStore\FileRepository");
        let copy = std::env::temp_dir().join(format!("bc-signed-firmware-{}.bin", std::process::id()));
        let mut found = 0;
        for package in std::fs::read_dir(store).unwrap().flatten() {
            let name = package.file_name().to_string_lossy().to_lowercase();
            // Vendors' Bluetooth drivers, and one that every Windows has
            if !["ibtusb", "mtkbt", "rtkfilter", "rtkbt", "qcbt", "bth.inf"].iter().any(|p| name.starts_with(p)) {
                continue;
            }
            for file in std::fs::read_dir(package.path()).into_iter().flatten().flatten().map(|e| e.path()) {
                let kind = file.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                if !["sys", "dat", "bin", "hcd"].contains(&kind.as_str()) {
                    continue;
                }
                assert!(signed_firmware(&file).unwrap().is_some(), "{}", file.display());
                let mut data = std::fs::read(&file).unwrap();
                data.push(1);
                std::fs::write(&copy, &data).unwrap();
                assert!(signed_firmware(&copy).unwrap().is_none(), "{}", file.display());
                found += 1;
            }
        }
        println!("{found} files");
        assert!(found > 0);
        let _ = std::fs::remove_file(&copy);
    }
}
