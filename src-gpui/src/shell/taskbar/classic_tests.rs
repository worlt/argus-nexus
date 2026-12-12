use super::*;
use argus_core::monitors::TaskbarStyle;
use argus_view_logic::taskbar_layout::Cell;

thread_local! {
    static RESIZES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

unsafe extern "system" fn button_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_WINDOWPOSCHANGING {
        let position = unsafe { &mut *(l.0 as *mut WINDOWPOS) };
        if !position.flags.contains(SWP_NOSIZE) {
            RESIZES.set(RESIZES.get() + 1);
            let minimum = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as i32;
            position.cx = position.cx.max(minimum);
        }
    }
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

fn window(class: PCWSTR, parent: Option<HWND>, [x, y, width, height]: [i32; 4]) -> HWND {
    unsafe {
        CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            class,
            PCWSTR::null(),
            if parent.is_some() { WS_CHILD } else { WS_POPUP },
            x,
            y,
            width,
            height,
            parent,
            None,
            Some(instance()),
            None,
        )
    }
    .unwrap()
}

/// A hidden secondary taskbar owned by this test's thread. Refresh the worker
/// directly on it so no test window can attach to Explorer.
struct Fixture {
    _classes: std::sync::MutexGuard<'static, ()>,
    host: HWND,
    buttons: HWND,
    worker: Worker,
    axis: usize,
    scale: f32,
}

impl Fixture {
    fn px(&self, dip: i32) -> i32 {
        (dip as f32 * self.scale).round() as i32
    }

    fn new(vertical: bool) -> Self {
        let classes = identity::TEST_CLASSES.lock().unwrap();
        let root = w!("ArgusTestClassicTaskbar");
        let strip = w!("WorkerW");
        let buttons = w!("MSTaskListWClass");
        for class in [root, strip] {
            register(class, Some(stand_in_procedure), None);
        }
        register(buttons, Some(button_proc), None);
        register(identity::active().monitor, Some(window_procedure), None);
        let host = window(root, None, [0, 0, 48, 48]);
        let scale = unsafe { GetDpiForWindow(host) }.max(96) as f32 / 96.;
        let px = |dip: i32| (dip as f32 * scale).round() as i32;
        let thickness = px(48);
        let along = |start, length| {
            if vertical {
                [0, start, thickness, length]
            } else {
                [start, 0, length, thickness]
            }
        };
        let length = px(if vertical { 700 } else { 980 });
        let [_, _, w, h] = along(0, length);
        unsafe {
            SetWindowPos(
                host,
                None,
                0,
                0,
                w,
                h,
                SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .unwrap();
        }
        let clock = if vertical { 72 } else { 160 };
        let end = length - px(clock);
        let strip = window(strip, Some(host), along(0, end));
        let buttons_len = px(196);
        let buttons = window(buttons, Some(strip), along(end - buttons_len, buttons_len));
        let groups = (0..6)
            .map(|i| Group {
                cells: vec![Cell {
                    label: format!("CPU{i}"),
                    key: format!("core{i}"),
                    value: "60%".into(),
                    widest: "100%".into(),
                    ..Default::default()
                }],
                ..Default::default()
            })
            .collect();
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                place: TaskbarPlace::Tray,
                look: Look {
                    style: TaskbarStyle::Curves,
                    ..Default::default()
                },
                display: String::new(),
                font: String::new(),
                groups,
                format: Default::default(),
                revision: 1,
                closed: false,
                seek: false,
            }),
            control: AtomicIsize::new(0),
            done: (Mutex::new(false), Condvar::new()),
            test_hover: Mutex::new(None),
        });
        let mut worker = Worker::new(shared, host, true);
        worker.host = Some(Host {
            window: host,
            stand_in: false,
            wanted: String::new(),
            fallback: false,
            primary: false,
            changes: 0,
        });
        Self {
            _classes: classes,
            host,
            buttons,
            worker,
            axis: usize::from(vertical),
            scale,
        }
    }

    fn refresh(&mut self) {
        let state = self.worker.shared.state.lock().unwrap().clone();
        self.worker.refresh_on(
            self.host,
            &state,
            Instant::now(),
            argus_core::i18n::locale().tag(),
        );
    }

    fn button_length(&self) -> i32 {
        let r = rect_of(self.buttons).unwrap();
        r[self.axis + 2] - r[self.axis]
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.worker.detach();
        unsafe {
            let _ = DestroyWindow(self.host);
            let _ = UnregisterClassW(identity::active().monitor, Some(instance()));
        }
    }
}

#[test]
fn classic_bar_fits_whole_readings_and_restores_after_translation_on_either_axis() {
    for vertical in [false, true] {
        let mut bar = Fixture::new(vertical);
        bar.refresh();
        let monitor = rect_of(bar.worker.window.unwrap()).unwrap();
        let buttons = rect_of(bar.buttons).unwrap();
        assert!(buttons[bar.axis + 2] < monitor[bar.axis]);
        assert!((1..6).contains(&bar.worker.layout.tiles.len()));
        let initial = bar.px(196);
        let narrowed = bar.button_length();
        assert!((1..initial).contains(&narrowed));

        unsafe {
            SetWindowPos(
                bar.host,
                None,
                30,
                30,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .unwrap();
        }
        bar.refresh();
        assert_eq!(bar.button_length(), narrowed);
        bar.worker.detach();
        assert_eq!(bar.button_length(), initial);
    }
}

#[test]
fn classic_bar_remembers_the_minimum_and_refits_when_the_shell_changes_the_band() {
    let mut bar = Fixture::new(false);
    let initial = bar.px(196);
    let minimum = bar.px(160);
    let expanded = bar.px(420);
    let resized = bar.px(300);
    let thickness = bar.px(48);
    unsafe { SetWindowLongPtrW(bar.buttons, GWLP_USERDATA, minimum as isize) };
    bar.refresh();
    assert!(bar.worker.window.is_none());
    assert_eq!(bar.button_length(), initial);
    let attempts = RESIZES.get();
    for _ in 0..3 {
        bar.refresh();
    }
    assert_eq!(RESIZES.get(), attempts);

    let band = unsafe { GetParent(bar.buttons) }.unwrap();
    let end = rect_of(band).unwrap()[2] - rect_of(band).unwrap()[0];
    unsafe {
        SetWindowPos(
            bar.buttons,
            None,
            end - expanded,
            0,
            expanded,
            thickness,
            SWP_NOACTIVATE | SWP_NOZORDER,
        )
        .unwrap();
    }
    bar.refresh();
    assert!(bar.worker.window.is_some());
    assert!((minimum..expanded).contains(&bar.button_length()));
    let attempts = RESIZES.get();
    bar.refresh();
    assert_eq!(RESIZES.get(), attempts);
    bar.worker.detach();
    assert_eq!(bar.button_length(), expanded);

    bar.refresh();
    unsafe {
        SetWindowPos(
            bar.buttons,
            None,
            0,
            0,
            resized,
            thickness,
            SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER,
        )
        .unwrap();
    }
    bar.worker.detach();
    assert_eq!(bar.button_length(), resized);
}

#[test]
fn classic_bar_follows_the_tray_and_restores_within_the_strip() {
    let mut bar = Fixture::new(false);
    let strip = unsafe { GetParent(bar.buttons) }.unwrap();
    let end = rect_of(strip).unwrap()[2] - rect_of(bar.host).unwrap()[0];
    let thickness = bar.px(48);
    let tray_inset = bar.px(36);
    let tray_moved = bar.px(12);
    register(TRAY_CLASS, Some(stand_in_procedure), None);
    let tray = window(
        TRAY_CLASS,
        Some(bar.host),
        [end - tray_inset, 0, bar.px(84), thickness],
    );
    bar.refresh();
    let right = rect_of(bar.worker.window.unwrap()).unwrap()[2];
    assert!(right < rect_of(tray).unwrap()[0]);

    unsafe {
        SetWindowPos(
            tray,
            None,
            end - tray_moved,
            0,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
        )
        .unwrap();
    }
    bar.refresh();
    assert_eq!(
        rect_of(bar.worker.window.unwrap()).unwrap()[2],
        right + (tray_inset - tray_moved)
    );

    // Explorer gives the buttons a new width that extends past their strip.
    unsafe {
        SetWindowPos(
            bar.buttons,
            None,
            0,
            0,
            bar.px(220),
            thickness,
            SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER,
        )
        .unwrap();
    }
    bar.refresh();
    bar.worker.detach();
    assert_eq!(rect_of(bar.buttons).unwrap()[2], rect_of(strip).unwrap()[2]);
}
