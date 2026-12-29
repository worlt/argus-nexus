use crate::{Failure, identity::Binding};

const CHUNK: u64 = 4 << 20;
// Bound the size of the offline plan even for malformed synthetic maps.
const MAX_BLOCKS: usize = 65_536;

#[derive(Clone, Copy)]
pub struct Run {
    pub vcn: u64,
    pub lcn: u64,
    pub clusters: u64,
}

#[derive(Clone, Copy)]
pub struct Layout {
    pub binding: Binding,
    pub cluster: u64,
    pub record: usize,
    pub valid: u64,
    pub volume_len: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Block {
    pub logical: u64,
    pub physical: u64,
    pub len: usize,
}

pub struct Plan {
    pub blocks: Vec<Block>,
    pub layout: Layout,
}

impl Plan {
    pub fn new(layout: Layout, runs: &[Run]) -> Result<Self, Failure> {
        let Layout {
            cluster,
            record,
            valid,
            volume_len,
            ..
        } = layout;
        let record = record as u64;
        if cluster < 512
            || !cluster.is_power_of_two()
            || !(512..=CHUNK).contains(&record)
            || !record.is_power_of_two()
            || valid == 0
            || !valid.is_multiple_of(record)
            || runs.len() > MAX_BLOCKS
        {
            return Err(Failure::InvalidPlan);
        }

        let invalid = Failure::InvalidPlan;
        let mut ranges = Vec::with_capacity(runs.len());
        let mut blocks = Vec::new();
        let mut mapped = 0;
        for run in runs {
            if run.clusters == 0 || run.vcn.checked_mul(cluster) != Some(mapped) {
                return Err(invalid);
            }
            let length = run.clusters.checked_mul(cluster).ok_or(invalid)?;
            let mut physical = run.lcn.checked_mul(cluster).ok_or(invalid)?;
            let limit = physical.checked_add(length).ok_or(invalid)?;
            if limit > volume_len {
                return Err(invalid);
            }
            ranges.push((physical, limit));

            let mut logical = mapped;
            mapped = mapped.checked_add(length).ok_or(invalid)?;
            let end = mapped.min(valid);
            // Never count signatures from two halves of a split record.
            if !end.is_multiple_of(record) {
                return Err(invalid);
            }
            while logical < end {
                if blocks.len() == MAX_BLOCKS {
                    return Err(invalid);
                }
                let len = CHUNK.min(end - logical);
                blocks.push(Block {
                    logical,
                    physical,
                    len: len as usize,
                });
                logical += len;
                physical += len;
            }
        }
        ranges.sort_unstable();
        if mapped < valid || ranges.windows(2).any(|pair| pair[0].1 > pair[1].0) {
            return Err(invalid);
        }
        Ok(Self { blocks, layout })
    }
}

#[cfg(test)]
mod tests;
