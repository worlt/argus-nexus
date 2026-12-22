//! What the pointer rests on in the desktop monitor. Its groups of readings
//! lie where the interface last drew them (`set_spots`); once the pointer
//! has rested on one for the system's hover time, the card of that group's
//! device is asked for (`DesktopMonitorEvent::Rest`), and after that,
//! moving on to another group asks for that one's at once, until the
//! pointer leaves the window or a button goes down on it. The card stays
//! while the pointer goes over to it, and watches the pointer itself
//! (`Desktop::watch_monitor_card`).
use crate::native_runtime::DesktopMonitorEvent;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::UI::Controls::HOVER_DEFAULT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TME_HOVER, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows::Win32::UI::Input::Pointer::{
    GetPointerInfo, GetPointerType, POINTER_FLAG_INCONTACT, POINTER_FLAG_INRANGE, POINTER_INFO,
};
use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, IsWindowVisible};

/// A group of readings in the monitor's window: its first reading's key,
/// as saved, and where it lies in the client area, physical pixels (left,
/// top, right, bottom).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Spot {
    pub reading: String,
    pub rect: [i32; 4],
}

/// A group on screen: its first reading's key, and where the group and the
/// monitor's client area are, physical pixels.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Placed {
    pub reading: String,
    pub part: [i32; 4],
    pub window: [i32; 4],
}

struct Pointer {
    /// The system tells the window when the pointer rests or leaves.
    tracking: bool,
    /// The pointer has rested on a group since it came over the window.
    resting: bool,
    /// The group whose card was last asked for, by its first reading.
    asked: Option<String>,
}

const AWAY: Pointer = Pointer {
    tracking: false,
    resting: false,
    asked: None,
};

static POINTER: Mutex<Pointer> = Mutex::new(AWAY);
/// Where the groups lie, as last drawn.
static SPOTS: Mutex<Vec<Spot>> = Mutex::new(Vec::new());
/// What the pointer rests on, while it stays on the window.
static HOVERED: Mutex<Option<Placed>> = Mutex::new(None);
/// The monitor's window while it exists, `HWND` as a number (0 for none).
static WINDOW: AtomicIsize = AtomicIsize::new(0);
/// A card was asked for since the last press, which sends it away.
static CARD: AtomicBool = AtomicBool::new(false);
/// The single genuine touch-hover pointer being followed. A touch press clears
/// this state and goes through the ordinary click path.
static TOUCH: Mutex<TouchHover> = Mutex::new(TouchHover::AWAY);

#[derive(Clone, Copy, Debug, Default)]
struct TouchHover {
    pointer: u32,
    active: bool,
    card: bool,
}

impl TouchHover {
    const AWAY: Self = Self {
        pointer: 0,
        active: false,
        card: false,
    };
}

/// The monitor's window was made.
pub(super) fn installed(hwnd: HWND) {
    WINDOW.store(hwnd.0 as isize, Ordering::Relaxed);
}

/// The monitor's window went: nothing of it is left. A window made before
/// it was gone (the monitor turned off and on at once) keeps its own.
pub(super) fn destroyed(hwnd: HWND) {
    let own = hwnd.0 as isize;
    if WINDOW
        .compare_exchange(own, 0, Ordering::Relaxed, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    SPOTS.lock().unwrap().clear();
    *POINTER.lock().unwrap() = AWAY;
    *HOVERED.lock().unwrap() = None;
    CARD.store(false, Ordering::Relaxed);
    *TOUCH.lock().unwrap() = TouchHover::AWAY;
}

/// A genuine hovering touch pointer moved over the monitor. Contact events
/// never enter this path. Touch proximity opens the card immediately.
pub(super) fn touch_moved(hwnd: HWND, pointer_id: u32, screen: [i32; 2]) {
    let mut state = TOUCH.lock().unwrap();
    if state.pointer != 0 && state.pointer != pointer_id && state.active {
        return;
    }
    if state.pointer != pointer_id {
        state.card = false;
    }
    state.pointer = pointer_id;
    state.active = true;
    drop(state);

    let Some(at) = client_point(hwnd, screen) else {
        return;
    };
    let Some(spot) = spot_at(at) else {
        return;
    };
    let mut pointer = POINTER.lock().unwrap();
    if pointer.resting && pointer.asked.as_ref() == Some(&spot.reading) {
        return;
    }
    pointer.resting = true;
    pointer.asked = Some(spot.reading.clone());
    pointer.tracking = false;
    drop(pointer);
    TOUCH.lock().unwrap().card = true;
    ask(hwnd, &spot);
}

/// Where the interface drew the groups.
pub(crate) fn set_spots(spots: Vec<Spot>) {
    let mut kept = SPOTS.lock().unwrap();
    if *kept == spots {
        return;
    }
    *kept = spots;
    drop(kept);

    // The pointer can enter before the canvas has reported its bounds. Retry
    // once the layout is known so a stationary touch still opens its card.
    let Some(hwnd) = window() else { return };
    let Some((pointer, screen)) = touch_pointer_position() else {
        return;
    };
    touch_moved(hwnd, pointer, screen);
}

/// How many groups the pointer can rest on.
pub(crate) fn spot_count() -> usize {
    SPOTS.lock().unwrap().len()
}

/// The pointer moved over the window, to `l` in its client area. The
/// system is asked to tell when it rests or leaves; once it has rested,
/// coming to another group asks for that one's card.
pub(super) fn moved(hwnd: HWND, l: LPARAM) {
    let under = spot_at(point(l));
    let mut pointer = POINTER.lock().unwrap();
    if !pointer.tracking {
        let mut track = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE | TME_HOVER,
            hwndTrack: hwnd,
            dwHoverTime: HOVER_DEFAULT,
        };
        pointer.tracking = unsafe { TrackMouseEvent(&mut track) }.is_ok();
    }
    let Some(spot) = under else {
        return;
    };
    if pointer.resting && pointer.asked.as_ref() != Some(&spot.reading) {
        pointer.asked = Some(spot.reading.clone());
        drop(pointer);
        ask(hwnd, &spot);
    }
}

/// The pointer rested at `l` for the system's hover time: on a group, its
/// card is asked for; elsewhere (between groups) the system is asked to
/// tell again when the pointer next rests.
pub(super) fn rested(hwnd: HWND, l: LPARAM) {
    let under = spot_at(point(l));
    let mut pointer = POINTER.lock().unwrap();
    let Some(spot) = under else {
        pointer.tracking = false;
        return;
    };
    pointer.resting = true;
    pointer.asked = Some(spot.reading.clone());
    drop(pointer);
    ask(hwnd, &spot);
}

/// The pointer left the window. A card it opened stays while the pointer
/// goes over to it.
pub(super) fn left() {
    *POINTER.lock().unwrap() = AWAY;
    *HOVERED.lock().unwrap() = None;
}

/// A touch pointer left the monitor. Touch hover has no desktop cursor to
/// follow into the card, so dismiss it as soon as proximity ends.
pub(super) fn touch_left(pointer_id: u32) {
    let mut state = TOUCH.lock().unwrap();
    if state.pointer != pointer_id {
        return;
    }
    state.active = false;
}

/// The same touch-hover pointer moved over the detail flyout. The desktop
/// window receives a leave when the flyout becomes the hit-test target, so
/// keep the touch lifetime alive while the pointer is over that card.
pub(super) fn touch_flyout_moved(pointer_id: u32) {
    let mut state = TOUCH.lock().unwrap();
    if state.card && state.pointer == pointer_id {
        state.active = true;
    }
}

/// The touch-hover pointer left the flyout as well.
pub(super) fn touch_flyout_left(pointer_id: u32) {
    let mut state = TOUCH.lock().unwrap();
    if state.pointer == pointer_id {
        state.active = false;
    }
}

/// A button went down on the window: the card goes, and the pointer has to
/// rest again for another.
pub(super) fn pressed() {
    *TOUCH.lock().unwrap() = TouchHover::AWAY;
    *POINTER.lock().unwrap() = AWAY;
    *HOVERED.lock().unwrap() = None;
    if CARD.swap(false, Ordering::Relaxed) {
        super::emit(DesktopMonitorEvent::Press);
    }
}

/// Whether the currently shown card was opened by touch hover.
pub(crate) fn touch_card() -> bool {
    TOUCH.lock().unwrap().card
}

/// Completes the touch-card lifetime after the flyout watcher has hidden it.
pub(crate) fn touch_card_closed() {
    *TOUCH.lock().unwrap() = TouchHover::AWAY;
}

/// The current screen position of the genuine touch-hover pointer, if it is
/// still in proximity and not in contact with the screen.
pub(crate) fn touch_pointer_position() -> Option<(u32, [i32; 2])> {
    let pointer = TOUCH.lock().unwrap().pointer;
    let (pointer, screen) = read_touch_pointer(pointer)?;
    let mut state = TOUCH.lock().unwrap();
    if state.pointer == pointer {
        state.active = true;
    }
    Some((pointer, screen))
}

fn read_touch_pointer(pointer: u32) -> Option<(u32, [i32; 2])> {
    if pointer == 0 {
        return None;
    }
    let mut kind = windows::Win32::UI::WindowsAndMessaging::POINTER_INPUT_TYPE::default();
    let mut info = POINTER_INFO::default();
    if unsafe { GetPointerType(pointer, &mut kind) }.is_err()
        || kind != windows::Win32::UI::WindowsAndMessaging::PT_TOUCH
        || unsafe { GetPointerInfo(pointer, &mut info) }.is_err()
        || info.pointerFlags.0 & POINTER_FLAG_INRANGE.0 == 0
        || info.pointerFlags.0 & POINTER_FLAG_INCONTACT.0 != 0
    {
        return None;
    }
    Some((pointer, [info.ptPixelLocation.x, info.ptPixelLocation.y]))
}

/// What the pointer rests on, while it stays there.
pub(crate) fn hovered() -> Option<Placed> {
    HOVERED.lock().unwrap().clone()
}

/// Where the group whose first reading is `reading` is on screen, while the
/// monitor shows it: what a test's card opens beside, as the pointer
/// resting there would open it.
pub(crate) fn spot(reading: &str) -> Option<Placed> {
    let hwnd = window()?;
    let spot = SPOTS
        .lock()
        .unwrap()
        .iter()
        .find(|spot| spot.reading == reading)
        .cloned()?;
    Some(placed(hwnd, &spot))
}

/// The monitor's client area on screen, physical pixels, while it shows.
pub(crate) fn shown_rect() -> Option<[i32; 4]> {
    let hwnd = window()?;
    unsafe { IsWindowVisible(hwnd) }
        .as_bool()
        .then(|| client_rect(hwnd))
}

fn window() -> Option<HWND> {
    let value = WINDOW.load(Ordering::Relaxed);
    (value != 0).then_some(HWND(value as *mut _))
}

fn client_point(hwnd: HWND, screen: [i32; 2]) -> Option<[i32; 2]> {
    let mut point = windows::Win32::Foundation::POINT {
        x: screen[0],
        y: screen[1],
    };
    unsafe { windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut point) }
        .as_bool()
        .then_some([point.x, point.y])
}

/// Notes what the pointer rests on and asks for its card.
fn ask(hwnd: HWND, spot: &Spot) {
    *HOVERED.lock().unwrap() = Some(placed(hwnd, spot));
    CARD.store(true, Ordering::Relaxed);
    super::emit(DesktopMonitorEvent::Rest);
}

fn spot_at([x, y]: [i32; 2]) -> Option<Spot> {
    SPOTS
        .lock()
        .unwrap()
        .iter()
        .find(|spot| {
            let [left, top, right, bottom] = spot.rect;
            (left..right).contains(&x) && (top..bottom).contains(&y)
        })
        .cloned()
}

fn placed(hwnd: HWND, spot: &Spot) -> Placed {
    let window = client_rect(hwnd);
    let [left, top, right, bottom] = spot.rect;
    Placed {
        reading: spot.reading.clone(),
        part: [
            window[0] + left,
            window[1] + top,
            window[0] + right,
            window[1] + bottom,
        ],
        window,
    }
}

/// The client area on screen, physical pixels.
fn client_rect(hwnd: HWND) -> [i32; 4] {
    let origin = super::client_origin(hwnd);
    let mut client = RECT::default();
    let _ = unsafe { GetClientRect(hwnd, &mut client) };
    [
        origin.x,
        origin.y,
        origin.x + client.right,
        origin.y + client.bottom,
    ]
}

/// A point of the client area from a pointer message's `LPARAM`.
fn point(l: LPARAM) -> [i32; 2] {
    [
        i32::from((l.0 & 0xffff) as u16 as i16),
        i32::from(((l.0 >> 16) & 0xffff) as u16 as i16),
    ]
}
