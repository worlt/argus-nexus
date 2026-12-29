//! Hand-built, entirely in-memory NTFS records. No fixture accepts a path.
use super::{
    Geometry,
    record::{BITMAP, DATA, LIST, NAME},
};

pub const R: usize = 1024;
pub const GEO: Geometry = Geometry {
    serial: 912,
    sector: 512,
    cluster: 512,
    clusters: 224,
    start: 100,
    valid: 21 * 1024,
    record: 1024,
};
pub fn id(n: u64) -> u64 {
    n | ((n + 1) << 48)
}
pub fn put(b: &mut [u8], at: usize, value: impl AsRef<[u8]>) {
    let bytes = value.as_ref();
    b[at..at + bytes.len()].copy_from_slice(bytes);
}
fn short(b: &mut [u8], at: usize, n: usize) {
    put(b, at, (n as u16).to_le_bytes());
}
fn word(b: &mut [u8], at: usize, n: usize) {
    put(b, at, (n as u32).to_le_bytes());
}
fn long(b: &mut [u8], at: usize, n: u64) {
    put(b, at, n.to_le_bytes());
}
fn utf(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn resident(kind: u32, name: &str, value: &[u8]) -> Vec<u8> {
    let name = utf(name);
    let off = (24 + name.len()).next_multiple_of(8);
    let len = (off + value.len()).next_multiple_of(8);
    let mut b = vec![0; len];
    word(&mut b, 0, kind as usize);
    word(&mut b, 4, len);
    b[9] = (name.len() / 2) as u8;
    short(&mut b, 10, 24);
    word(&mut b, 16, value.len());
    short(&mut b, 20, off);
    put(&mut b, 24, name);
    put(&mut b, off, value);
    b
}
fn standard() -> Vec<u8> {
    resident(16, "", &[0; 72])
}

// 4 KiB clusters, four full scan windows and a one-record tail.
// Maps many payload names without allocating any user data clusters.
#[cfg(test)]
pub fn wide() -> (Geometry, Vec<u8>) {
    let n = 8193usize;
    let geo = Geometry {
        cluster: 4096,
        start: 8,
        clusters: 2100,
        valid: (n * R) as u64,
        ..GEO
    };
    let mut disk = vec![0; (geo.cluster * geo.clusters) as usize];
    let mut bitmap = vec![0; n.div_ceil(8)];
    for i in 0..n {
        if i != 0 && i != 5 && i < 16 {
            continue;
        }
        bitmap[i / 8] |= 1 << (i % 8);
    }
    put(&mut disk, 2080 * 4096, &bitmap);
    for i in 0..n {
        let attrs = match i {
            0 => {
                let mut data = map(DATA, 0, 2049, geo.valid, None, &[0x12, 1, 8, 8, 0]);
                let mut bits = map(
                    BITMAP,
                    0,
                    1,
                    bitmap.len() as u64,
                    None,
                    &[0x21, 1, 32, 8, 0],
                );
                long(&mut data, 40, 2049 * 4096);
                long(&mut bits, 40, 4096);
                vec![standard(), name("$MFT", 5, 3), data, bits]
            }
            5 => vec![standard(), name(".", 5, 3)],
            1..16 => continue,
            _ => vec![
                standard(),
                name(&format!("item-{i}"), 5, 1),
                resident(DATA, "", &[0; 13]),
            ],
        };
        let b = record(i as u64, if i == 5 { 3 } else { 1 }, 1, 0, attrs);
        put(&mut disk, 8 * 4096 + i * R, b);
    }
    (geo, disk)
}
fn name(s: &str, parent: u64, ns: u8) -> Vec<u8> {
    let mut b = vec![0; 66];
    long(&mut b, 0, id(parent));
    b[64] = s.encode_utf16().count() as u8;
    b[65] = ns;
    b.extend(utf(s));
    resident(NAME, "", &b)
}
fn map(kind: u32, first: u64, end: u64, total: u64, physical: Option<u64>, runs: &[u8]) -> Vec<u8> {
    let off = if physical.is_some() { 72 } else { 64 };
    let len = (off + runs.len()).next_multiple_of(8);
    let mut b = vec![0; len];
    word(&mut b, 0, kind as usize);
    word(&mut b, 4, len);
    b[8] = 1;
    long(&mut b, 16, first);
    long(&mut b, 24, end - 1);
    short(&mut b, 32, off);
    long(&mut b, 40, total.next_multiple_of(512));
    long(&mut b, 48, total);
    long(&mut b, 56, total);
    if let Some(n) = physical {
        short(&mut b, 12, 0x8000);
        long(&mut b, 64, n);
    }
    put(&mut b, off, runs);
    b
}
fn list(attrs: &[(u32, u64, u64, usize)]) -> Vec<u8> {
    let mut out = vec![];
    for &(kind, first, n, instance) in attrs {
        let mut b = [0; 32];
        word(&mut b, 0, kind as usize);
        short(&mut b, 4, 32);
        long(&mut b, 8, first);
        long(&mut b, 16, id(n));
        short(&mut b, 24, instance);
        out.extend(b);
    }
    out
}
fn record(n: u64, flags: usize, links: usize, base: u64, attrs: Vec<Vec<u8>>) -> Vec<u8> {
    let mut b = vec![0; R];
    put(&mut b, 0, b"FILE");
    for (at, num) in [
        (4, 48),
        (6, 3),
        (16, n as usize + 1),
        (18, links),
        (20, 56),
        (22, flags),
    ] {
        short(&mut b, at, num);
    }
    word(&mut b, 28, R);
    long(&mut b, 32, base);
    word(&mut b, 44, n as usize);
    let mut pos = 56;
    for (i, mut a) in attrs.into_iter().enumerate() {
        short(&mut a, 14, i);
        put(&mut b, pos, &a);
        pos += a.len();
    }
    word(&mut b, pos, u32::MAX as usize);
    word(&mut b, 24, pos + 8);
    short(&mut b, 48, 0xbada);
    for i in 1..3 {
        b.copy_within(i * 512 - 2..i * 512, 48 + i * 2);
        short(&mut b, i * 512 - 2, 0xbada);
    }
    b
}

pub fn at(n: usize, offset: usize) -> usize {
    let p = n * R + offset;
    if p < 7 * 512 {
        100 * 512 + p
    } else {
        50 * 512 + p - 7 * 512
    }
}

pub fn image() -> Vec<u8> {
    let mut disk = vec![0; GEO.clusters as usize * 512];
    let entries = list(&[
        (16, 0, 0, 0),
        (NAME, 0, 0, 2),
        (DATA, 0, 0, 3),
        (DATA, 7, 1, 0),
        (BITMAP, 0, 0, 4),
    ]);
    let extra = list(&[(16, 0, 19, 0), (NAME, 0, 19, 2), (DATA, 0, 17, 0)]);
    put(&mut disk, 195 * 512, &extra);
    let records = [
        (
            0,
            record(
                0,
                1,
                1,
                0,
                vec![
                    standard(),
                    resident(LIST, "", &entries),
                    name("$MFT", 5, 3),
                    map(DATA, 0, 7, GEO.valid, None, &[0x11, 7, 100, 0]),
                    map(BITMAP, 0, 1, 8, None, &[0x21, 1, 190, 0, 0]),
                ],
            ),
        ),
        (
            1,
            record(
                1,
                1,
                0,
                id(0),
                vec![map(DATA, 7, 42, 0, None, &[0x11, 35, 50, 0])],
            ),
        ),
        (
            3,
            record(
                3,
                1,
                2,
                0,
                vec![
                    standard(),
                    name("alpha📚.bin", 18, 1),
                    name("ALPHA~1.BIN", 18, 2),
                    name("link", 18, 0),
                    resident(DATA, "", &[1; 9]),
                    resident(DATA, "meta", &[2; 3]),
                ],
            ),
        ),
        (
            4,
            record(
                4,
                1,
                1,
                0,
                vec![
                    standard(),
                    name("sparse", 5, 1),
                    map(
                        DATA,
                        0,
                        5,
                        2500,
                        Some(1024),
                        &[0x11, 1, 45, 1, 3, 0x11, 1, 254, 0],
                    ),
                ],
            ),
        ),
        (5, record(5, 3, 1, 0, vec![standard(), name(".", 5, 3)])),
        (6, record(6, 0, 0, 0, vec![])),
        (12, record(12, 1, 0, 0, vec![])),
        (
            17,
            record(17, 1, 0, id(19), vec![resident(DATA, "", &[0; 12])]),
        ),
        (
            18,
            record(18, 3, 1, 0, vec![standard(), name("late", 5, 1)]),
        ),
        (
            19,
            record(
                19,
                1,
                1,
                0,
                vec![
                    standard(),
                    map(LIST, 0, 1, extra.len() as u64, None, &[0x21, 1, 195, 0, 0]),
                    name("extended", 5, 1),
                ],
            ),
        ),
        (
            20,
            record(
                20,
                1,
                1,
                0,
                vec![
                    standard(),
                    name("tail", 5, 1),
                    map(DATA, 0, 4, 1950, Some(0), &[1, 4, 0]),
                ],
            ),
        ),
    ];
    for (n, b) in records {
        if n != 6 {
            disk[190 * 512 + n / 8] |= 1 << (n % 8);
        }
        for (offset, &v) in b.iter().enumerate() {
            disk[at(n, offset)] = v;
        }
    }
    disk
}
