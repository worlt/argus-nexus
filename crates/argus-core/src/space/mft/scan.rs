use super::{
    super::{Counts, Item},
    Geometry, Result,
    device::{Control, Device, Reader},
    index::{Audit, Page},
    require,
    table::Table,
};
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::mpsc::{RecvTimeoutError, sync_channel},
    thread,
    time::Duration,
};

const WINDOW: u64 = 2 << 20;
const READERS: usize = 8;

struct Plan<'a> {
    table: &'a Table,
    geo: Geometry,
    width: usize,
    windows: u64,
    window: u64,
    control: &'a Control<'a>,
}

impl Plan<'_> {
    fn lane<D: Device>(
        &self,
        index: usize,
        reader: &mut Reader<D>,
        send: impl Fn(Page) -> Result<()>,
    ) -> Result<()> {
        reader.verify()?;
        let mut buffer = vec![0; self.window as usize];
        for i in (index as u64..self.windows).step_by(self.width) {
            self.control.check()?;
            let start = i * self.window;
            let len = (self.geo.valid - start).min(self.window) as usize;
            let bytes = &mut buffer[..len];
            reader.mapped(&self.table.runs, start, bytes)?;
            let page = Page::parse(reader, self.table, start / self.geo.record, bytes)?;
            self.control.check()?;
            send(page)?;
        }
        Ok(())
    }

    fn execute<D: Device>(
        &self,
        open: impl Fn() -> Result<D> + Sync,
        mut deliver: impl FnMut(Vec<Item>) -> Result<()>,
    ) -> Result<Counts> {
        let control = self.control;
        thread::scope(|scope| {
            let mut receivers = Vec::new();
            let mut handles = Vec::new();
            // One rendezvous per lane keeps at most one waiting page per
            // reader even when a paused client stops acknowledging frames.
            for index in 0..self.width {
                control.check()?;
                let (tx, rx) = sync_channel(0);
                let open = &open;
                let handle = thread::Builder::new()
                    .name("ntfs-record-reader".into())
                    .spawn_scoped(scope, move || {
                        // Publish an error before even a slow device close.
                        let mut reader = None;
                        let result = catch_unwind(AssertUnwindSafe(|| {
                            control.check()?;
                            let reader = reader.insert(Reader {
                                io: open()?,
                                geo: self.geo,
                                control,
                            });
                            self.lane(index, reader, |page| tx.send(page).map_err(|_| 995u32))
                        }))
                        .unwrap_or(Err(31));
                        if let Err(e) = result {
                            control.stop(e);
                        }
                        if catch_unwind(AssertUnwindSafe(|| drop(reader))).is_err() {
                            control.stop(31);
                        }
                    })
                    .map_err(|_| control.stop(8))?;
                handles.push(handle);
                receivers.push(rx);
            }
            let drain = || {
                let mut audit = Audit::default();
                for i in 0..self.windows {
                    let rx = &receivers[(i % self.width as u64) as usize];
                    let page = loop {
                        control.check()?;
                        match rx.recv_timeout(Duration::from_millis(25)) {
                            Ok(page) => break page,
                            Err(RecvTimeoutError::Timeout) => continue,
                            Err(RecvTimeoutError::Disconnected) => return Err(31),
                        }
                    };
                    control.check()?;
                    audit.accept(&page)?;
                    let mut items = page.items.into_iter();
                    while !items.as_slice().is_empty() {
                        control.check()?;
                        deliver(items.by_ref().take(512).collect())?;
                    }
                }
                audit.finish(self.geo.valid / self.geo.record, || control.check())
            };
            let outcome = catch_unwind(AssertUnwindSafe(drain))
                .unwrap_or(Err(31))
                .map_err(|e| control.stop(e));
            drop(receivers);
            for handle in handles {
                if handle.join().is_err() {
                    control.stop(31);
                }
            }
            control.check()?;
            outcome
        })
    }
}

pub(super) fn scan<D: Device>(
    control: &Control,
    open: impl Fn() -> Result<D> + Sync,
    width: usize,
    window: u64,
    deliver: impl FnMut(Vec<Item>) -> Result<()>,
) -> Result<(Counts, usize)> {
    let run = || {
        control.check()?;
        let mut io = open()?;
        let geo = io.geometry()?.validate()?;
        require(width > 0 && window > 0 && window <= WINDOW && window.is_multiple_of(geo.record))?;
        let mut reader = Reader { io, geo, control };
        let table = reader.table()?;
        let windows = geo.valid.div_ceil(window);
        let width = width.min(READERS).min(windows as usize);
        let plan = Plan {
            table: &table,
            geo,
            width,
            window,
            windows,
            control,
        };
        let counts = plan.execute(open, deliver)?;
        // A successful pipe End is legal only after this fence. Batches
        // already observed by the preview remain provisional until then.
        require(reader.table()? == table)?;
        reader.verify()?;
        Ok((counts, width))
    };
    catch_unwind(AssertUnwindSafe(run))
        .unwrap_or(Err(31))
        .map_err(|e| control.stop(e))
}
