use std::collections::HashSet;

/// Requests made while the rendered main window is absent. Repeated requests
/// collapse into one action; a show request takes precedence over toggles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainWindowRequest {
    Show,
    Toggle,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MainWindowController {
    show: bool,
    toggle: bool,
    next_receipt: u64,
    pending_receipts: HashSet<u64>,
    failed_receipts: u64,
}

impl MainWindowController {
    pub fn request(&mut self, request: MainWindowRequest) {
        match request {
            MainWindowRequest::Show => {
                self.show = true;
                self.toggle = false;
            }
            MainWindowRequest::Toggle if !self.show => self.toggle = true,
            MainWindowRequest::Toggle => {}
        }
    }

    pub fn take_request(&mut self) -> Option<MainWindowRequest> {
        if std::mem::take(&mut self.show) {
            self.toggle = false;
            Some(MainWindowRequest::Show)
        } else if std::mem::take(&mut self.toggle) {
            Some(MainWindowRequest::Toggle)
        } else {
            None
        }
    }

    pub fn begin_save(&mut self) -> u64 {
        self.next_receipt = self.next_receipt.wrapping_add(1).max(1);
        let receipt = self.next_receipt;
        self.pending_receipts.insert(receipt);
        receipt
    }

    pub fn finish_save(&mut self, receipt: u64, saved: bool) -> bool {
        if !self.pending_receipts.remove(&receipt) {
            return false;
        }
        if !saved {
            self.failed_receipts = self.failed_receipts.saturating_add(1);
        }
        true
    }

    pub fn saves_settled(&self) -> bool {
        self.pending_receipts.is_empty()
    }

    pub fn settled_revision(&self) -> Option<u64> {
        self.saves_settled().then_some(self.next_receipt)
    }

    pub fn failed_receipts(&self) -> u64 {
        self.failed_receipts
    }
}

/// Short lived interactive state retained across a main-window rebuild.
/// The schema is versioned before it is connected to any window destruction.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractionSnapshot {
    pub version: u16,
    pub page: String,
    pub search_query: String,
    pub selected_process: Option<String>,
    pub process_view: String,
    pub navigation_expanded: bool,
}

impl InteractionSnapshot {
    pub const CURRENT_VERSION: u16 = 1;
    const MAX_TEXT: usize = 512;

    pub fn validate(self) -> Option<Self> {
        (self.version == Self::CURRENT_VERSION
            && self.page.len() <= Self::MAX_TEXT
            && self.search_query.len() <= Self::MAX_TEXT
            && self.process_view.len() <= Self::MAX_TEXT
            && self
                .selected_process
                .as_ref()
                .is_none_or(|value| value.len() <= Self::MAX_TEXT))
        .then_some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::{InteractionSnapshot, MainWindowController, MainWindowRequest};

    #[test]
    fn pending_window_requests_coalesce_and_show_wins() {
        let mut controller = MainWindowController::default();
        controller.request(MainWindowRequest::Toggle);
        controller.request(MainWindowRequest::Toggle);
        assert_eq!(controller.take_request(), Some(MainWindowRequest::Toggle));
        controller.request(MainWindowRequest::Show);
        assert_eq!(controller.take_request(), Some(MainWindowRequest::Show));
        assert_eq!(controller.take_request(), None);
    }

    #[test]
    fn save_receipts_settle_once_and_remember_failures() {
        let mut controller = MainWindowController::default();
        let saved = controller.begin_save();
        let failed = controller.begin_save();
        assert!(!controller.saves_settled());
        assert!(controller.finish_save(saved, true));
        assert!(!controller.saves_settled());
        assert!(controller.finish_save(failed, false));
        assert!(controller.saves_settled());
        assert_eq!(controller.failed_receipts(), 1);
        assert!(!controller.finish_save(failed, false));
    }

    #[test]
    fn interaction_snapshot_requires_supported_version_and_bounded_text() {
        let valid = InteractionSnapshot {
            version: InteractionSnapshot::CURRENT_VERSION,
            page: "processes".into(),
            search_query: "worker".into(),
            selected_process: Some("worker.exe".into()),
            process_view: "all".into(),
            navigation_expanded: true,
        };
        let encoded = serde_json::to_vec(&valid).unwrap();
        assert_eq!(
            serde_json::from_slice::<InteractionSnapshot>(&encoded)
                .unwrap()
                .validate(),
            Some(valid)
        );
        let unknown = InteractionSnapshot {
            version: 99,
            ..InteractionSnapshot::default()
        };
        assert_eq!(unknown.validate(), None);
        let oversized = InteractionSnapshot {
            version: InteractionSnapshot::CURRENT_VERSION,
            search_query: "x".repeat(513),
            ..InteractionSnapshot::default()
        };
        assert_eq!(oversized.validate(), None);
    }
}
