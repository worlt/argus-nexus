// Both the core tests and the independent offline supervisor use this
// exact implementation. Do not include the volume backend here.
mod device;
mod fixture;
mod index;
mod record;
mod runs;
mod scan;
mod stream;
mod table;
use super::Result;

const BAD: u32 = 13;
const MASK: u64 = (1 << 48) - 1;

fn require(ok: bool) -> Result<()> {
    if ok { Ok(()) } else { Err(BAD) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Geometry {
    serial: i64,
    sector: u64,
    cluster: u64,
    clusters: u64,
    start: u64,
    valid: u64,
    record: u64,
}

impl Geometry {
    fn validate(self) -> Result<Self> {
        require(
            self.sector.is_power_of_two()
                && (512..=4096).contains(&self.sector)
                && self.cluster.is_power_of_two()
                && (self.sector..=2 << 20).contains(&self.cluster)
                && self.record.is_power_of_two()
                && (512..=65536).contains(&self.record)
                && self.clusters <= i64::MAX as u64 / self.cluster
                && (1..self.clusters).contains(&self.start)
                && self.valid.is_multiple_of(self.record)
                && (6..=MASK).contains(&(self.valid / self.record))
                && self.valid <= self.clusters * self.cluster,
        )?;
        Ok(self)
    }
}
