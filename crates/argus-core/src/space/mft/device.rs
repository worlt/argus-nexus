use super::{BAD, Geometry, Result, require, runs::Run};
use std::sync::atomic::{AtomicU32, Ordering};

pub(super) trait Device {
    fn geometry(&mut self) -> Result<Geometry>;
    fn read_at(&mut self, offset: u64, bytes: &mut [u8]) -> Result<usize>;
}

// Control is out of band: a later lane must be able to request an emergency
// stop even while the coordinator is blocked in an earlier lane or pipe.
pub(super) struct Control<'a> {
    pub error: AtomicU32,
    pub guard: &'a (dyn Fn() -> Result<()> + Sync),
    pub notify: &'a (dyn Fn(u32) + Sync),
}
impl Control<'_> {
    pub fn stop(&self, code: u32) -> u32 {
        let code = if code == 0 { 31 } else { code };
        match self
            .error
            .compare_exchange(0, code, Ordering::AcqRel, Ordering::Acquire)
        {
            Ok(_) => {
                (self.notify)(code);
                code
            }
            Err(first) => first,
        }
    }
    pub fn check(&self) -> Result<()> {
        match self.error.load(Ordering::Acquire) {
            0 => (self.guard)().map_err(|e| self.stop(e)),
            code => Err(code),
        }
    }
}

pub(super) struct Reader<'a, D> {
    pub io: D,
    pub geo: Geometry,
    pub control: &'a Control<'a>,
}
impl<D: Device> Reader<'_, D> {
    pub fn verify(&mut self) -> Result<()> {
        self.control.check()?;
        if self.io.geometry()? != self.geo {
            return Err(1167);
        }
        self.control.check()
    }
    pub fn exact(&mut self, mut pos: u64, mut dst: &mut [u8]) -> Result<()> {
        require(
            pos.checked_add(dst.len() as u64)
                .is_some_and(|end| end <= self.geo.cluster * self.geo.clusters),
        )?;
        while !dst.is_empty() {
            self.verify()?;
            let got = self.io.read_at(pos, dst)?;
            if got == 0 {
                return Err(38);
            }
            require(got <= dst.len())?;
            self.verify()?;
            dst = &mut dst[got..];
            pos += got as u64;
        }
        Ok(())
    }

    // Assemble a *logical* slice. A request can straddle any number of
    // fragments, even when the boundary falls inside one FILE record.
    pub fn mapped(&mut self, map: &[Run], mut pos: u64, mut dst: &mut [u8]) -> Result<()> {
        let size = self.geo.cluster;
        let mut i = map
            .partition_point(|r| r.vcn <= pos / size)
            .saturating_sub(1);
        while !dst.is_empty() {
            let run = map.get(i).ok_or(BAD)?;
            let skip = pos
                .checked_sub(run.vcn.checked_mul(size).ok_or(BAD)?)
                .ok_or(BAD)?;
            let left = run
                .len
                .checked_mul(size)
                .and_then(|n| n.checked_sub(skip))
                .ok_or(BAD)?;
            require(left != 0)?;
            let n = left.min(dst.len() as u64) as usize;
            let at = run
                .lcn
                .ok_or(BAD)?
                .checked_mul(size)
                .and_then(|n| n.checked_add(skip))
                .ok_or(BAD)?;
            self.exact(at, &mut dst[..n])?;
            pos = pos.checked_add(n as u64).ok_or(BAD)?;
            dst = &mut dst[n..];
            i += 1;
        }
        Ok(())
    }
}
