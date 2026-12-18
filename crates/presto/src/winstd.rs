//! Windows: a child process gets every inheritable handle of this process, not only the ones it
//! was given, so a child that outlives us (adb's server daemon, the profile sweeper, a session
//! server) would hold this process's own stdin, stdout and stderr, and whoever reads our output
//! to its end would wait for it. One place makes those handles private.

use windows_sys::Win32::Foundation::{GetHandleInformation, SetHandleInformation, HANDLE, HANDLE_FLAG_INHERIT};
use windows_sys::Win32::System::Console::{GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE};

/// Handles made not inheritable; dropping this makes them inheritable again, as they were.
pub struct Private(Vec<HANDLE>);

/// This process's standard handles, not inheritable until the guard drops (or `keep` is called).
pub fn private_std_handles() -> Private {
    private([STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE].map(|which| {
        // SAFETY: a plain query of this process's own standard handle.
        unsafe { GetStdHandle(which) }
    }))
}

/// `handles` not inheritable, those that were (an invalid or null one is left alone).
fn private(handles: impl IntoIterator<Item = HANDLE>) -> Private {
    let mut was_inheritable = Vec::new();
    for h in handles {
        // SAFETY: plain queries and a flag change on a handle (an invalid one fails).
        unsafe {
            let mut flags = 0;
            if !h.is_null() && GetHandleInformation(h, &mut flags) != 0 && flags & HANDLE_FLAG_INHERIT != 0 && SetHandleInformation(h, HANDLE_FLAG_INHERIT, 0) != 0 {
                was_inheritable.push(h);
            }
        }
    }
    Private(was_inheritable)
}

impl Private {
    /// For the rest of this process: the handles stay private.
    pub fn keep(mut self) {
        self.0.clear();
    }
}

impl Drop for Private {
    fn drop(&mut self) {
        for h in &self.0 {
            // SAFETY: a handle this process owns, made inheritable again as it was.
            unsafe { SetHandleInformation(*h, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
    use windows_sys::Win32::System::Threading::CreateEventW;

    fn event(inheritable: bool) -> HANDLE {
        let sa = SECURITY_ATTRIBUTES { nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: std::ptr::null_mut(), bInheritHandle: inheritable as i32 };
        // SAFETY: a new event handle, closed by the test.
        let h = unsafe { CreateEventW(&sa, 0, 0, std::ptr::null()) };
        assert!(!h.is_null());
        h
    }

    fn inheritable(h: HANDLE) -> bool {
        let mut flags = 0;
        // SAFETY: a query of a handle the test owns.
        assert_ne!(unsafe { GetHandleInformation(h, &mut flags) }, 0);
        flags & HANDLE_FLAG_INHERIT != 0
    }

    #[test]
    fn handles_are_private_until_the_guard_drops_then_as_they_were() {
        let (a, b) = (event(true), event(false));
        let guard = private([a, b, std::ptr::null_mut()]);
        assert!(!inheritable(a) && !inheritable(b));
        drop(guard);
        assert!(inheritable(a), "one that was inheritable is again");
        assert!(!inheritable(b), "one that was not stays so");
        unsafe {
            CloseHandle(a);
            CloseHandle(b);
        }
    }

    #[test]
    fn keep_leaves_them_private() {
        let a = event(true);
        private([a]).keep();
        assert!(!inheritable(a));
        unsafe { CloseHandle(a) };
    }

    #[test]
    fn std_handles_can_be_made_private_and_restored() {
        drop(private_std_handles());
    }
}
