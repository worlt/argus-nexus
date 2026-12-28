//! Keep the memory reminder separate from authorization to read a volume.
use super::{Action, Context, Desktop, Mode, Request, State, Window, sample, word};
use crate::frontend::prefs::Prefs;

pub(super) const SKIP_REMINDER: &str = "spaceSkipMemoryReminder";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Scan {
    Ordinary,
    Granted,
    NeedsGrant,
}

impl Scan {
    pub(super) fn quick(state: &State) -> Self {
        if state.granted() {
            Self::Granted
        } else {
            Self::NeedsGrant
        }
    }
}

pub(super) struct Prompt {
    pub scan: Scan,
    pub remind: bool,
    pub skip: bool,
    pub limited: bool,
}

impl Desktop {
    pub(in crate::frontend) fn space_prompt_title(&self) -> Option<String> {
        let prompt = self.perf.space.as_ref()?.prompt.as_ref()?;
        Some(word(if prompt.scan == Scan::Ordinary {
            "normal"
        } else {
            "quick"
        }))
    }

    pub(in crate::frontend) fn space_prompt_closed(&mut self) {
        if let Some(s) = &mut self.perf.space {
            s.prompt = None;
        }
    }

    pub(super) fn show_space_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.perf.space.as_ref().is_some_and(|s| s.prompt.is_some()) {
            // A permission check can finish after the user opened another dialog.
            if self.overlay.modal.is_some() {
                self.space_prompt_closed();
                return;
            }
            self.open_dialog("spaceScan", serde_json::Value::Null, window, cx);
        }
    }
}

impl State {
    pub(super) fn request_scan(&mut self, scan: Scan, prefs: &Prefs, demo: bool) {
        if !self.visible || self.root().is_none() || self.job.is_some() || self.picking_folder {
            return;
        }
        let remind = !prefs.get(SKIP_REMINDER, false);
        if remind || scan == Scan::NeedsGrant {
            self.prompt = Some(Prompt {
                scan,
                remind,
                skip: false,
                limited: false,
            });
        } else {
            self.begin_scan(scan, None, true, demo);
        }
    }

    pub(super) fn answer_prompt(&mut self, action: Action, prefs: &mut Prefs, demo: bool) {
        let Some(prompt) = &mut self.prompt else {
            return;
        };
        let consent = match action {
            Action::Cancel => {
                self.prompt = None;
                return;
            }
            Action::ToggleReminder if prompt.remind && !prompt.limited => {
                prompt.skip = !prompt.skip;
                return;
            }
            Action::ToggleLimit if prompt.remind => {
                prompt.limited = !prompt.limited;
                prompt.skip = false;
                return;
            }
            Action::Begin if prompt.scan != Scan::NeedsGrant => None,
            Action::Authorize(mode) if prompt.scan == Scan::NeedsGrant => Some(mode),
            _ => return,
        };
        let (scan, complete, skip) = (prompt.scan, !prompt.limited, prompt.skip);
        if self.begin_scan(scan, consent, complete, demo) && skip {
            prefs.set(SKIP_REMINDER, true);
        }
    }

    fn scan_request(&self, scan: Scan, consent: Option<Mode>, complete: bool) -> Option<Request> {
        let mode = match (scan, consent) {
            (Scan::Ordinary, None) => return Some(Request::Ordinary(self.root()?, complete)),
            (Scan::Granted, None) if self.granted() => Mode::Granted,
            (Scan::NeedsGrant, Some(Mode::Once)) => Mode::Once,
            (Scan::NeedsGrant, Some(Mode::Remember)) if self.service => Mode::Remember,
            _ => return None,
        };
        if self.folder.is_some() {
            return None;
        }
        Some(Request::Fast(self.target()?, mode, complete))
    }

    fn begin_scan(
        &mut self,
        scan: Scan,
        consent: Option<Mode>,
        complete: bool,
        demo: bool,
    ) -> bool {
        let Some(request) = self.scan_request(scan, consent, complete) else {
            return false;
        };
        self.reset();
        if demo {
            self.receive(Ok(sample::report(self.root().unwrap())));
            return true;
        }
        if consent == Some(Mode::Remember) {
            self.grants = None;
        }
        self.start(request);
        self.job.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, Mode, Prefs, Request, SKIP_REMINDER, Scan, State, sample};
    use crate::frontend::prefs::PrefsFileExt as _;
    use std::time::Duration;

    fn ready() -> State {
        let mut state = State {
            visible: true,
            ..State::default()
        };
        state.receive(Ok(sample::drives(vec!['D'])));
        state
    }

    #[test]
    fn only_confirmed_full_scans_can_suppress_the_next_reminder() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("preferences.json");
        let mut prefs = Prefs::load(file.clone());
        let mut s = ready();
        s.folder = Some(r"D:\Example".into());
        s.request_scan(Scan::Ordinary, &prefs, true);
        assert!(!s.prompt.as_ref().unwrap().limited);
        assert!(s.report.is_none());
        s.answer_prompt(Action::ToggleReminder, &mut prefs, true);
        s.answer_prompt(Action::Cancel, &mut prefs, true);
        assert!(!prefs.get(SKIP_REMINDER, false));
        assert!(s.report.is_none());

        s.request_scan(Scan::Ordinary, &prefs, true);
        s.answer_prompt(Action::ToggleReminder, &mut prefs, true);
        s.answer_prompt(Action::ToggleLimit, &mut prefs, true);
        s.answer_prompt(Action::Begin, &mut prefs, true);
        assert!(!prefs.get(SKIP_REMINDER, false));
        assert_eq!(s.report.as_ref().unwrap().root, r"D:\Example");

        s.request_scan(Scan::Ordinary, &prefs, true);
        assert!(!s.prompt.as_ref().unwrap().limited);
        s.answer_prompt(Action::ToggleReminder, &mut prefs, true);
        s.answer_prompt(Action::Begin, &mut prefs, true);
        assert!(
            prefs
                .checkpoint()
                .recv_timeout(Duration::from_secs(5))
                .unwrap()
        );
        let prefs = Prefs::load(file);
        assert!(prefs.get(SKIP_REMINDER, false));
        let mut next = ready();
        next.request_scan(Scan::Ordinary, &prefs, true);
        assert!(next.prompt.is_none() && next.report.is_some());
    }

    #[test]
    fn remembered_grant_and_memory_reminder_are_independent() {
        let dir = tempfile::tempdir().unwrap();
        let mut prefs = Prefs::load(dir.path().join("preferences.json"));
        let mut s = ready();
        s.grants = Some(vec![s.target().unwrap()]);
        s.request_scan(Scan::quick(&s), &prefs, true);
        let prompt = s.prompt.as_ref().unwrap();
        assert!(prompt.remind && prompt.scan == Scan::Granted);
        assert!(matches!(
            s.scan_request(prompt.scan, None, true),
            Some(Request::Fast(_, Mode::Granted, true))
        ));
        s.answer_prompt(Action::ToggleReminder, &mut prefs, true);
        s.answer_prompt(Action::Begin, &mut prefs, true);
        s.reset();
        s.request_scan(Scan::quick(&s), &prefs, true);
        assert!(s.prompt.is_none() && s.report.is_some());

        s.reset();
        s.grants = Some(vec![]);
        s.request_scan(Scan::quick(&s), &prefs, true);
        let prompt = s.prompt.as_ref().unwrap();
        assert!(!prompt.remind && prompt.scan == Scan::NeedsGrant);
        s.answer_prompt(Action::Begin, &mut prefs, true);
        assert!(s.prompt.is_some() && s.report.is_none());
        assert!(s.scan_request(Scan::Granted, None, true).is_none());
        s.service = false;
        assert!(
            s.scan_request(Scan::NeedsGrant, Some(Mode::Remember), true)
                .is_none()
        );
        assert!(matches!(
            s.scan_request(Scan::NeedsGrant, Some(Mode::Once), false),
            Some(Request::Fast(_, Mode::Once, false))
        ));
        assert!(
            prefs
                .checkpoint()
                .recv_timeout(Duration::from_secs(5))
                .unwrap()
        );
    }
}
