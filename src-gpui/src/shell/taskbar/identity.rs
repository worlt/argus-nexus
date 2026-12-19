//! Product-local taskbar classes. Windows and test stand-in classes stay separate.
use argus_app::nexus_identity::{ActiveIdentitySource, active_source};
use windows::core::{PCWSTR, w};

#[cfg(test)]
pub(super) static TEST_CLASSES: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(super) struct Classes {
    pub control: PCWSTR,
    pub monitor: PCWSTR,
}

pub(super) fn active() -> Classes {
    for_source(active_source())
}

fn for_source(source: ActiveIdentitySource) -> Classes {
    match source {
        ActiveIdentitySource::UpstreamManifest => Classes {
            control: w!("ArgusTaskbarMonitorControl"),
            monitor: w!("ArgusTaskbarMonitor"),
        },
        ActiveIdentitySource::Nexus => Classes {
            control: w!("ArgusNexusTaskbarMonitorControl"),
            monitor: w!("ArgusNexusTaskbarMonitor"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{active, for_source};
    use argus_app::nexus_identity::{ActiveIdentitySource, active_source};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};

    unsafe extern "system" fn procedure(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        unsafe { windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(hwnd, message, w, l) }
    }

    #[test]
    fn taskbar_classes_preserve_upstream_names_and_separate_nexus() {
        for (source, control, monitor) in [
            (
                ActiveIdentitySource::UpstreamManifest,
                "ArgusTaskbarMonitorControl",
                "ArgusTaskbarMonitor",
            ),
            (
                ActiveIdentitySource::Nexus,
                "ArgusNexusTaskbarMonitorControl",
                "ArgusNexusTaskbarMonitor",
            ),
        ] {
            let classes = for_source(source);
            assert_eq!(unsafe { classes.control.to_string() }.unwrap(), control);
            assert_eq!(unsafe { classes.monitor.to_string() }.unwrap(), monitor);
        }
    }

    #[test]
    fn taskbar_active_classes_match_nexus_identity() {
        assert_eq!(active_source(), ActiveIdentitySource::Nexus);
        let classes = active();
        let expected = for_source(active_source());
        assert_eq!(
            unsafe { classes.control.to_string() }.unwrap(),
            unsafe { expected.control.to_string() }.unwrap()
        );
        assert_eq!(
            unsafe { classes.monitor.to_string() }.unwrap(),
            unsafe { expected.monitor.to_string() }.unwrap()
        );
        assert_eq!(argus_app::config::product_name(), "Argus Nexus");
    }

    #[test]
    fn taskbar_classes_support_hidden_window_lifecycle_for_both_products() {
        use super::super::{instance, register};
        use windows::Win32::UI::WindowsAndMessaging::*;
        use windows::core::HSTRING;
        let _classes = super::TEST_CLASSES.lock().unwrap();

        // Message-only parents keep this lifecycle check off the desktop and shell.
        for source in [
            ActiveIdentitySource::UpstreamManifest,
            ActiveIdentitySource::Nexus,
        ] {
            let classes = for_source(source);
            let title = HSTRING::from(match source {
                ActiveIdentitySource::UpstreamManifest => argus_app::config::product_name(),
                ActiveIdentitySource::Nexus => argus_app::nexus_identity::product_name(),
            });
            for _ in 0..2 {
                register(classes.control, Some(procedure), None);
                register(classes.monitor, Some(procedure), None);
                unsafe {
                    let control = CreateWindowExW(
                        WS_EX_NOACTIVATE,
                        classes.control,
                        &title,
                        WS_POPUP,
                        0,
                        0,
                        0,
                        0,
                        Some(HWND_MESSAGE),
                        None,
                        Some(instance()),
                        None,
                    )
                    .unwrap();
                    let monitor = CreateWindowExW(
                        WS_EX_NOPARENTNOTIFY,
                        classes.monitor,
                        &title,
                        WS_CHILD,
                        0,
                        0,
                        0,
                        0,
                        Some(control),
                        None,
                        Some(instance()),
                        None,
                    )
                    .unwrap();
                    assert_eq!(GetParent(monitor).unwrap(), control);
                    let mut pid = 0;
                    GetWindowThreadProcessId(monitor, Some(&mut pid));
                    assert_eq!(pid, std::process::id());
                    let mut actual_title = [0u16; 64];
                    let length = GetWindowTextW(monitor, &mut actual_title) as usize;
                    assert_eq!(
                        String::from_utf16_lossy(&actual_title[..length]),
                        title.to_string_lossy()
                    );
                    assert!(!IsWindowVisible(monitor).as_bool());
                    DestroyWindow(control).unwrap();
                    assert!(!IsWindow(Some(monitor)).as_bool());
                    UnregisterClassW(classes.monitor, Some(instance())).unwrap();
                    UnregisterClassW(classes.control, Some(instance())).unwrap();
                }
            }
        }
    }
}
