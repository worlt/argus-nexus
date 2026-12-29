// Compiled only into the hosted test tool, inside the shared volume adapter.
use super::{
    MASK,
    device::Reader,
    record::{self, Value},
};
use crate::lab::Lease;

impl Session for Lease<'_> {
    fn attest(&self) -> Result<Target> {
        self.check()?;
        Ok(Target {
            volume: self.binding.volume.clone(),
            disk: self.binding.disk,
            partition: self.binding.partition,
            letter: self.binding.letter,
        })
    }

    fn stop(&self, code: u32) {
        self.failure(code).report();
    }
}

// Force short logical completions on a second independent file object.
// Both readers are restricted to record zero, including the sector padding.
struct Short<'a>(VolumeReader<'a>, &'a Lease<'a>);
impl Device for Short<'_> {
    fn geometry(&mut self) -> Result<Geometry> {
        self.0.geometry()
    }
    fn read_at(&mut self, pos: u64, out: &mut [u8]) -> Result<usize> {
        let len = out.len().min(333);
        let n = self.0.read_at(pos, &mut out[..len])?;
        self.1.after_short(n)?;
        Ok(n)
    }
}

pub(crate) fn sample(lease: &Lease) -> Result<()> {
    guarded(lease, |target, control| {
        let mut io = VolumeReader::open(target)?;
        let geo = io.geometry()?;
        require(
            geo.sector == 512
                && geo.cluster == 4096
                && geo.record == 1024
                && geo.clusters * geo.cluster <= 256 << 20,
        )?;
        let pos = geo.start * geo.cluster;
        let mut first = Reader { io, geo, control };
        let mut data = [0; 1024];
        first.exact(pos, &mut data)?;
        let mut fixed = data;
        let base = record::parse(&mut fixed, 0, geo)?.ok_or(BAD)?;
        require(base.base == 0 && !base.dir && base.attrs.iter().any(|attr|
            matches!(&attr.value, Value::Link(link) if link.name == "$MFT" && link.parent & MASK == 5)
        ) && base.attrs.iter().any(|attr|
            attr.key.kind == record::DATA && attr.key.name.is_empty()
            && matches!(&attr.value, Value::Nonresident(ext)
                if ext.valid == geo.valid && ext.runs.first().and_then(|r| r.lcn) == Some(geo.start))
        ))?;
        lease.checkpoint()?;
        control.check()?;
        let mut second = Reader {
            io: Short(VolumeReader::open(target)?, lease),
            geo,
            control,
        };
        let mut repeated = [0; 1024];
        second.exact(pos, &mut repeated)?;
        require(repeated == data)?;
        first.verify()?;
        second.verify()
    })
}
