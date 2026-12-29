use super::*;

const MIB: u64 = 1 << 20;
const LAYOUT: Layout = Layout {
    binding: crate::SAMPLE,
    cluster: 4096,
    record: 1024,
    valid: 8 * MIB,
    volume_len: 64 * MIB,
};

#[test]
fn boundary_inside_a_claim_preserves_the_next_run() {
    let runs = [
        Run {
            vcn: 0,
            lcn: 2048,
            clusters: 256,
        },
        Run {
            vcn: 256,
            lcn: 0,
            clusters: 1792,
        },
    ];
    let plan = Plan::new(LAYOUT, &runs).unwrap();
    assert_eq!(
        plan.blocks,
        [
            Block {
                logical: 0,
                physical: 8 * MIB,
                len: MIB as usize
            },
            Block {
                logical: MIB,
                physical: 0,
                len: 4 * MIB as usize
            },
            Block {
                logical: 5 * MIB,
                physical: 4 * MIB,
                len: 3 * MIB as usize
            },
        ]
    );
}

#[test]
fn fragmented_maps_cover_each_logical_byte_once_at_the_correct_offset() {
    let sizes = [1, 1023, 1024, 1025, 2049];
    for a in sizes {
        for b in sizes {
            for c in sizes {
                let runs = [
                    Run {
                        vcn: 0,
                        lcn: 8192,
                        clusters: a,
                    },
                    Run {
                        vcn: a,
                        lcn: 0,
                        clusters: b,
                    },
                    Run {
                        vcn: a + b,
                        lcn: 4096,
                        clusters: c,
                    },
                ];
                let cluster = LAYOUT.cluster;
                for trim in [0, 1024, cluster] {
                    let valid = (a + b + c) * cluster - trim;
                    let plan = Plan::new(Layout { valid, ..LAYOUT }, &runs).unwrap();
                    let mut cursor = 0;
                    for block in plan.blocks {
                        assert_eq!(block.logical, cursor);
                        let run = runs
                            .iter()
                            .rev()
                            .find(|r| r.vcn * cluster <= cursor)
                            .unwrap();
                        assert_eq!(
                            block.physical,
                            run.lcn * cluster + (cursor - run.vcn * cluster)
                        );
                        assert!((1..=CHUNK as usize).contains(&block.len));
                        assert!(block.len.is_multiple_of(LAYOUT.record));
                        cursor += block.len as u64;
                        assert!(cursor <= (run.vcn + run.clusters) * cluster);
                    }
                    assert_eq!(cursor, valid);
                }
            }
        }
    }
}

#[test]
fn large_fragmented_plan_keeps_full_width_offsets_without_allocating_data() {
    // 32 reversed runs with unaligned run ends and a partially valid final cluster.
    let clusters = 48 * 1024 + 1;
    let size = clusters * LAYOUT.cluster;
    let valid = 32 * size - 1024;
    let runs: Vec<_> = (0..32)
        .map(|i| Run {
            vcn: i * clusters,
            lcn: (63 - i) * clusters,
            clusters,
        })
        .collect();
    let plan = Plan::new(
        Layout {
            valid,
            volume_len: 64 * size,
            ..LAYOUT
        },
        &runs,
    )
    .unwrap();
    let mut cursor = 0;
    for block in plan.blocks {
        assert_eq!(block.logical, cursor);
        assert_eq!(block.physical, (63 - cursor / size) * size + cursor % size);
        let len = block.len as u64;
        assert!(len <= CHUNK && len <= size - cursor % size);
        cursor += len;
    }
    assert_eq!(cursor, valid);
    assert!(cursor > u32::MAX as u64);
}

#[test]
fn invalid_or_incomplete_maps_are_rejected_before_reading() {
    let run = Run {
        vcn: 0,
        lcn: 0,
        clusters: 2048,
    };
    let next = Run {
        vcn: 2048,
        lcn: 4096,
        clusters: 1,
    };
    let bad = |layout, runs: &[Run]| {
        assert!(matches!(Plan::new(layout, runs), Err(Failure::InvalidPlan)))
    };
    bad(LAYOUT, &[]);
    bad(
        LAYOUT,
        &[Run {
            clusters: 2047,
            ..run
        }],
    );
    bad(LAYOUT, &[Run { vcn: 1, ..run }]);
    bad(
        LAYOUT,
        &[
            run,
            Run {
                clusters: 0,
                ..next
            },
        ],
    );
    bad(LAYOUT, &[run, Run { vcn: 2049, ..next }]);
    bad(LAYOUT, &[run, Run { vcn: 2047, ..next }]);
    bad(LAYOUT, &[run, Run { lcn: 1, ..next }]);
    bad(LAYOUT, &[Run { lcn: 16384, ..run }]);
    bad(
        LAYOUT,
        &[Run {
            lcn: u64::MAX,
            ..run
        }],
    );
    bad(
        LAYOUT,
        &[Run {
            clusters: u64::MAX,
            ..run
        }],
    );
    bad(Layout { valid: 0, ..LAYOUT }, &[run]);
    bad(
        Layout {
            valid: 1025,
            ..LAYOUT
        },
        &[run],
    );
    bad(
        Layout {
            record: 0,
            ..LAYOUT
        },
        &[run],
    );
    bad(
        Layout {
            cluster: 0,
            ..LAYOUT
        },
        &[run],
    );
    let huge = (MAX_BLOCKS as u64 + 1) * CHUNK;
    bad(
        Layout {
            valid: huge,
            volume_len: huge,
            ..LAYOUT
        },
        &[Run {
            clusters: huge / LAYOUT.cluster,
            ..run
        }],
    );
    bad(
        Layout {
            record: 8192,
            ..LAYOUT
        },
        &[
            Run { clusters: 1, ..run },
            Run {
                vcn: 1,
                lcn: 2,
                clusters: 2047,
            },
        ],
    );
}
