use super::{BAD, Geometry, Result, require};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Run {
    pub vcn: u64,
    pub lcn: Option<u64>,
    pub len: u64,
}

fn number(src: &mut &[u8], width: usize, signed: bool) -> Result<u64> {
    require((1..=8).contains(&width))?;
    let bytes = src.split_off(..width).ok_or(BAD)?;
    let pad = if signed && bytes[width - 1] & 128 != 0 {
        255
    } else {
        0
    };
    let mut buf = [pad; 8];
    buf[..width].copy_from_slice(bytes);
    Ok(u64::from_le_bytes(buf))
}

// Mapping-pair offsets are signed deltas within ONE attribute extent.
// A sparse run advances the logical position without changing the last LCN.
pub(super) fn decode(mut src: &[u8], mut vcn: u64, end: u64, clusters: u64) -> Result<Vec<Run>> {
    let mut runs = Vec::new();
    let mut last = 0u64;
    loop {
        let header = src.split_off(..1).ok_or(BAD)?[0];
        if header == 0 {
            require(vcn == end)?;
            return Ok(runs);
        }
        let len = number(&mut src, (header & 15) as usize, false)?;
        let next = vcn.checked_add(len).ok_or(BAD)?;
        require(len != 0 && next <= end)?;
        let width = (header >> 4) as usize;
        let lcn = if width == 0 {
            None
        } else {
            last = last
                .checked_add_signed(number(&mut src, width, true)? as i64)
                .ok_or(BAD)?;
            require(last.checked_add(len).is_some_and(|n| n <= clusters))?;
            Some(last)
        };
        runs.push(Run { vcn, lcn, len });
        vcn = next;
    }
}

// Check physical overlap as well as logical coverage, including extents
// stored in distinct FILE records. Return the physically allocated bytes.
pub(super) fn validate(runs: &[Run], geo: Geometry, sparse: bool) -> Result<u64> {
    let mut next = 0;
    let mut allocated = 0u64;
    let mut intervals = Vec::new();
    for r in runs {
        require(r.vcn == next && r.len != 0)?;
        next = next.checked_add(r.len).ok_or(BAD)?;
        if let Some(start) = r.lcn {
            let end = start.checked_add(r.len).ok_or(BAD)?;
            require(end <= geo.clusters)?;
            intervals.push((start, end));
            allocated = allocated.checked_add(r.len).ok_or(BAD)?;
        } else {
            require(sparse)?;
        }
    }
    intervals.sort_unstable();
    require(intervals.windows(2).all(|w| w[0].1 <= w[1].0))?;
    allocated.checked_mul(geo.cluster).ok_or(BAD)
}

#[test]
fn signed_deltas_sparse_and_invalid_maps() {
    let g = Geometry {
        serial: 4,
        sector: 512,
        cluster: 4096,
        clusters: 200,
        start: 50,
        valid: 6144,
        record: 1024,
    }
    .validate()
    .unwrap();
    let map = decode(&[0x11, 2, 50, 1, 3, 0x11, 1, 255, 0], 0, 6, 200).unwrap();
    assert_eq!(
        map[2],
        Run {
            vcn: 5,
            lcn: Some(49),
            len: 1
        }
    );
    assert_eq!(validate(&map, g, true), Ok(12288));
    assert_eq!(validate(&map, g, false), Err(BAD));
    for bytes in [
        &[0x11, 1, 200, 0][..],
        &[0x11, 1, 255, 0],
        &[0x11, 1, 12],
        &[0x11, 0, 12, 0],
        &[0x11, 2, 12, 0],
        &[0x91, 1, 0],
        &[0x10, 0],
        &[0],
    ] {
        assert_eq!(decode(bytes, 0, 1, 200), Err(BAD));
    }
    let overlap = decode(&[0x11, 2, 10, 0x11, 2, 1, 0], 0, 4, 200).unwrap();
    assert_eq!(validate(&overlap, g, false), Err(BAD));
    for start in [1, 3] {
        let mut gap = overlap.clone();
        gap[1].vcn = start;
        gap[1].lcn = Some(51);
        assert_eq!(validate(&gap, g, false), Err(BAD));
    }
    assert!(Geometry { valid: 6145, ..g }.validate().is_err());
    assert!(
        Geometry {
            clusters: u64::MAX,
            ..g
        }
        .validate()
        .is_err()
    );
}
