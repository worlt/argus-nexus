//! Process-wide observations at DirectX boundaries. No sampling between frames.
use super::*;
use std::time::Instant;
use windows::Win32::System::{
    Memory::{GetProcessHeap, HEAP_SUMMARY, HeapSummary},
    ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX},
    Threading::GetCurrentProcess,
};

pub(crate) struct Trace {
    before: Usage,
    start: Instant,
}

impl Trace {
    pub(crate) fn begin(adapter: Option<&IDXGIAdapter1>) -> Option<Self> {
        chart_composition::diagnostics().then(|| Self {
            before: Usage::read(adapter),
            start: Instant::now(),
        })
    }

    pub(crate) fn finish(self, stage: &str, hwnd: usize, adapter: Option<&IDXGIAdapter1>) {
        let micros = self.start.elapsed().as_micros();
        let after = Usage::read(adapter);
        println!(
            "{{\"event\":\"gpu-memory\",\"stage\":\"{stage}\",\"hwnd\":{hwnd},\"us\":{micros},\"before\":{},\"after\":{after}}}",
            self.before
        );
    }
}

struct Usage {
    private: Option<usize>,
    heap: Option<usize>,
    local: Option<u64>,
    non_local: Option<u64>,
}

impl Usage {
    fn read(adapter: Option<&IDXGIAdapter1>) -> Self {
        let adapter = adapter.and_then(|a| a.cast::<IDXGIAdapter3>().ok());
        let video = |group| {
            let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
            unsafe { adapter.as_ref()?.QueryVideoMemoryInfo(0, group, &mut info) }.ok()?;
            Some(info.CurrentUsage)
        };
        let mut memory = PROCESS_MEMORY_COUNTERS_EX::default();
        let private = unsafe {
            GetProcessMemoryInfo(
                GetCurrentProcess(),
                (&mut memory as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
                size_of_val(&memory) as u32,
            )
        }
        .ok()
        .map(|()| memory.PrivateUsage);
        let mut summary = HEAP_SUMMARY {
            cb: size_of::<HEAP_SUMMARY>() as u32,
            ..Default::default()
        };
        let heap = unsafe { GetProcessHeap() }.ok().and_then(|handle| {
            unsafe { HeapSummary(handle, 0, &mut summary) }
                .as_bool()
                .then_some(summary.cbCommitted)
        });
        Self {
            private,
            heap,
            local: video(DXGI_MEMORY_SEGMENT_GROUP_LOCAL),
            non_local: video(DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL),
        }
    }
}

impl std::fmt::Display for Usage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fn value(n: Option<impl ToString>) -> String {
            n.map_or_else(|| "null".into(), |n| n.to_string())
        }
        write!(
            f,
            "{{\"private\":{},\"heap\":{},\"local\":{},\"nonLocal\":{}}}",
            value(self.private),
            value(self.heap),
            value(self.local),
            value(self.non_local)
        )
    }
}
