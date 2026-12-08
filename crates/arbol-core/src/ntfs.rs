//! Fast scan of an NTFS volume by reading its Master File Table ($MFT)
//! directly. Instead of listing every folder, we read the MFT sequentially
//! in large chunks and rebuild the folder tree from each record's parent
//! reference.
//!
//! The parser works on any `Read + Seek` source, so it is tested on Linux
//! against an NTFS image. On Windows the source is the raw volume
//! (`\\.\C:`), which needs administrator rights.

use std::collections::HashMap;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::node::{FileEntry, Metric, Node};
use crate::scan::Progress;

/// MFT record number of the root folder.
const ROOT_RECORD: u64 = 5;
/// Bytes read from the volume per request.
const CHUNK: usize = 4 * 1024 * 1024;

const ATTR_ATTRIBUTE_LIST: u32 = 0x20;
const ATTR_FILE_NAME: u32 = 0x30;
const ATTR_DATA: u32 = 0x80;
const ATTR_END: u32 = 0xFFFF_FFFF;

const RECORD_IN_USE: u16 = 0x01;
const RECORD_IS_DIR: u16 = 0x02;

const NAMESPACE_DOS: u8 = 2;

fn invalid(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.into())
}

fn u16_at(b: &[u8], off: usize) -> io::Result<u16> {
    b.get(off..off + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .ok_or_else(|| invalid("record truncated"))
}

fn u32_at(b: &[u8], off: usize) -> io::Result<u32> {
    b.get(off..off + 4)
        .map(|s| u32::from_le_bytes(s.try_into().unwrap()))
        .ok_or_else(|| invalid("record truncated"))
}

fn u64_at(b: &[u8], off: usize) -> io::Result<u64> {
    b.get(off..off + 8)
        .map(|s| u64::from_le_bytes(s.try_into().unwrap()))
        .ok_or_else(|| invalid("record truncated"))
}

/// Layout read from the volume's boot sector.
#[derive(Debug, Clone, Copy)]
struct Geometry {
    bytes_per_sector: u64,
    cluster_size: u64,
    record_size: usize,
    mft_offset: u64,
}

fn read_geometry(boot: &[u8]) -> io::Result<Geometry> {
    if boot.get(3..11) != Some(b"NTFS    ") {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "not an NTFS volume",
        ));
    }
    let bytes_per_sector = u16_at(boot, 0x0B)? as u64;
    let spc = boot[0x0D];
    let sectors_per_cluster = if spc > 0x80 {
        1u64 << (256 - spc as u32)
    } else {
        spc as u64
    };
    let cluster_size = bytes_per_sector * sectors_per_cluster;
    let mft_lcn = u64_at(boot, 0x30)?;
    let cpr = boot[0x40] as i8;
    let record_size = if cpr < 0 {
        1usize << (-(cpr as i32))
    } else {
        cpr as usize * cluster_size as usize
    };
    if bytes_per_sector < 256
        || !bytes_per_sector.is_power_of_two()
        || cluster_size == 0
        || !(256..=65536).contains(&record_size)
    {
        return Err(invalid("implausible NTFS boot sector"));
    }
    Ok(Geometry {
        bytes_per_sector,
        cluster_size,
        record_size,
        mft_offset: mft_lcn * cluster_size,
    })
}

/// Apply the update sequence ("fixup") to one record in place.
/// Returns false if the record is not a valid, consistent FILE record.
fn apply_fixups(rec: &mut [u8], sector: usize) -> bool {
    if rec.len() < 48 || &rec[0..4] != b"FILE" {
        return false;
    }
    let usa_off = u16::from_le_bytes([rec[4], rec[5]]) as usize;
    let usa_count = u16::from_le_bytes([rec[6], rec[7]]) as usize;
    if usa_count == 0 || usa_off + usa_count * 2 > rec.len() {
        return false;
    }
    let sectors = (usa_count - 1).min(rec.len() / sector);
    let check = [rec[usa_off], rec[usa_off + 1]];
    for i in 0..sectors {
        let end = (i + 1) * sector - 2;
        if rec[end..end + 2] != check {
            return false; // torn write
        }
        let fix = usa_off + 2 + i * 2;
        rec[end] = rec[fix];
        rec[end + 1] = rec[fix + 1];
    }
    true
}

/// A data run: `lcn` is `None` for a sparse run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Run {
    lcn: Option<u64>,
    clusters: u64,
}

fn decode_runs(mut b: &[u8]) -> io::Result<Vec<Run>> {
    let mut runs = Vec::new();
    let mut lcn: i64 = 0;
    while let Some(&header) = b.first() {
        if header == 0 {
            break;
        }
        let len_size = (header & 0x0F) as usize;
        let off_size = (header >> 4) as usize;
        if len_size == 0 || len_size > 8 || off_size > 8 || b.len() < 1 + len_size + off_size {
            return Err(invalid("bad data run"));
        }
        let mut clusters = 0u64;
        for (i, byte) in b[1..1 + len_size].iter().enumerate() {
            clusters |= (*byte as u64) << (8 * i);
        }
        let run_lcn = if off_size == 0 {
            None
        } else {
            let raw = &b[1 + len_size..1 + len_size + off_size];
            let mut delta = 0i64;
            for (i, byte) in raw.iter().enumerate() {
                delta |= (*byte as i64) << (8 * i);
            }
            // Sign-extend.
            let shift = 64 - 8 * off_size as u32;
            delta = (delta << shift) >> shift;
            lcn += delta;
            if lcn < 0 {
                return Err(invalid("negative LCN in data run"));
            }
            Some(lcn as u64)
        };
        runs.push(Run {
            lcn: run_lcn,
            clusters,
        });
        b = &b[1 + len_size + off_size..];
    }
    Ok(runs)
}

/// What one MFT record contributes.
#[derive(Debug, Default)]
struct Parsed {
    in_use: bool,
    is_dir: bool,
    /// Record number of the base record (0 = this is a base record).
    base: u64,
    /// Best name and its parent: (namespace rank, parent record, parent seq, name)
    name: Option<(u8, u64, u16, String)>,
    /// Unnamed $DATA stream: (size, allocated), only from its first extent.
    data: Option<(u64, u64)>,
    /// Data runs of the unnamed $DATA stream (only needed for $MFT itself).
    runs: Vec<Run>,
    has_attribute_list: bool,
}

/// Lower is better: prefer Win32 / Win32+DOS / POSIX names over 8.3 names.
fn namespace_rank(ns: u8) -> u8 {
    if ns == NAMESPACE_DOS {
        1
    } else {
        0
    }
}

fn parse_record(rec: &[u8], want_runs: bool) -> io::Result<Parsed> {
    let flags = u16_at(rec, 0x16)?;
    let mut p = Parsed {
        in_use: flags & RECORD_IN_USE != 0,
        is_dir: flags & RECORD_IS_DIR != 0,
        base: u64_at(rec, 0x20)? & 0x0000_FFFF_FFFF_FFFF,
        ..Parsed::default()
    };
    if !p.in_use {
        return Ok(p);
    }
    let mut off = u16_at(rec, 0x14)? as usize;
    while off + 16 <= rec.len() {
        let kind = u32_at(rec, off)?;
        if kind == ATTR_END {
            break;
        }
        let len = u32_at(rec, off + 4)? as usize;
        if len < 16 || off + len > rec.len() {
            break; // corrupt; keep what we have
        }
        let attr = &rec[off..off + len];
        let non_resident = attr[8] != 0;
        let name_len = attr[9];
        match kind {
            ATTR_ATTRIBUTE_LIST => p.has_attribute_list = true,
            ATTR_FILE_NAME if !non_resident => {
                let voff = u16_at(attr, 0x14)? as usize;
                let v = attr.get(voff..).ok_or_else(|| invalid("bad $FILE_NAME"))?;
                let parent = u64_at(v, 0)?;
                let chars = *v.get(0x40).ok_or_else(|| invalid("bad $FILE_NAME"))? as usize;
                let ns = v[0x41];
                let raw = v
                    .get(0x42..0x42 + chars * 2)
                    .ok_or_else(|| invalid("bad $FILE_NAME"))?;
                let rank = namespace_rank(ns);
                if p.name.as_ref().is_none_or(|(r, ..)| rank < *r) {
                    let units: Vec<u16> = raw
                        .chunks_exact(2)
                        .map(|c| u16::from_le_bytes([c[0], c[1]]))
                        .collect();
                    p.name = Some((
                        rank,
                        parent & 0x0000_FFFF_FFFF_FFFF,
                        (parent >> 48) as u16,
                        String::from_utf16_lossy(&units),
                    ));
                }
            }
            ATTR_DATA if name_len == 0 => {
                if non_resident {
                    let lowest_vcn = u64_at(attr, 0x10)?;
                    if lowest_vcn == 0 {
                        let attr_flags = u16_at(attr, 0x0C)?;
                        let allocated = u64_at(attr, 0x28)?;
                        let size = u64_at(attr, 0x30)?;
                        // Compressed or sparse: the real space used.
                        let on_disk = if attr_flags & 0x8001 != 0 {
                            u64_at(attr, 0x40)?
                        } else {
                            allocated
                        };
                        p.data = Some((size, on_disk));
                    }
                    if want_runs {
                        let runs_off = u16_at(attr, 0x20)? as usize;
                        p.runs
                            .extend(decode_runs(attr.get(runs_off..).unwrap_or(&[]))?);
                    }
                } else {
                    let size = u32_at(attr, 0x10)? as u64;
                    // Resident data lives inside the MFT record itself.
                    p.data = Some((size, 0));
                }
            }
            _ => {}
        }
        off += len;
    }
    Ok(p)
}

/// Per-record facts kept while reading the MFT.
#[derive(Debug, Default, Clone)]
struct Entry {
    used: bool,
    is_dir: bool,
    seq: u16,
    parent: u64,
    parent_seq: u16,
    name: Option<(u8, String)>,
    size: u64,
    allocated: u64,
}

/// Read the whole MFT of the NTFS volume in `volume` and return the tree of
/// its folders (sizes and counts include everything below), children sorted
/// largest first. `root_name` becomes the name of the root node.
pub fn scan_volume<R: Read + Seek>(
    volume: &mut R,
    root_name: &str,
    keep_files: bool,
    progress: &Progress,
    cancel: &AtomicBool,
) -> io::Result<Node> {
    let mut boot = [0u8; 512];
    volume.seek(SeekFrom::Start(0))?;
    volume.read_exact(&mut boot)?;
    let geo = read_geometry(&boot)?;
    let sector = geo.bytes_per_sector as usize;

    // Record 0 is $MFT itself; its data runs tell us where the rest is.
    let mut rec0 = vec![0u8; geo.record_size];
    volume.seek(SeekFrom::Start(geo.mft_offset))?;
    volume.read_exact(&mut rec0)?;
    if !apply_fixups(&mut rec0, sector) {
        return Err(invalid("$MFT record is damaged"));
    }
    let mft = parse_record(&rec0, true)?;
    if mft.has_attribute_list {
        // $MFT is so fragmented its runs spill into other records. Rare;
        // the caller falls back to a normal scan.
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "$MFT is too fragmented for the fast scan",
        ));
    }
    let mft_size = mft.data.map(|d| d.0).unwrap_or(0);
    let total_records = (mft_size / geo.record_size as u64) as usize;
    if total_records <= ROOT_RECORD as usize {
        return Err(invalid("$MFT is empty"));
    }

    let mut entries: Vec<Entry> = vec![Entry::default(); total_records];
    let mut index = 0usize;
    let mut buf = vec![0u8; CHUNK];
    let records_per_chunk = CHUNK / geo.record_size;

    'runs: for run in &mft.runs {
        let Some(lcn) = run.lcn else {
            // Sparse part of the MFT: those records are all unused.
            index += (run.clusters * geo.cluster_size) as usize / geo.record_size;
            continue;
        };
        let mut pos = lcn * geo.cluster_size;
        let mut left = run.clusters * geo.cluster_size;
        while left > 0 {
            if index >= total_records {
                break 'runs;
            }
            if cancel.load(Ordering::Relaxed) {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
            }
            let want_records = (total_records - index).min(records_per_chunk);
            let want = (want_records * geo.record_size).min(left as usize);
            let chunk = &mut buf[..want];
            volume.seek(SeekFrom::Start(pos))?;
            volume.read_exact(chunk)?;
            for rec in chunk.chunks_exact_mut(geo.record_size) {
                let i = index;
                index += 1;
                if !apply_fixups(rec, sector) {
                    continue;
                }
                let Ok(p) = parse_record(rec, false) else {
                    progress.add_error();
                    continue;
                };
                if !p.in_use {
                    continue;
                }
                let seq = u16::from_le_bytes([rec[0x10], rec[0x11]]);
                // Extension records add their attributes to the base record.
                let owner = if p.base != 0 { p.base as usize } else { i };
                if owner >= entries.len() {
                    continue;
                }
                let e = &mut entries[owner];
                if p.base == 0 {
                    e.used = true;
                    e.is_dir = p.is_dir;
                    e.seq = seq;
                }
                if let Some((rank, parent, parent_seq, name)) = p.name {
                    if e.name.as_ref().is_none_or(|(r, _)| rank < *r) {
                        e.parent = parent;
                        e.parent_seq = parent_seq;
                        e.name = Some((rank, name));
                    }
                }
                if let Some((size, allocated)) = p.data {
                    e.size = size;
                    e.allocated = allocated;
                }
            }
            pos += want as u64;
            left -= want as u64;
        }
    }

    Ok(build_tree(entries, root_name, keep_files, progress))
}

fn build_tree(entries: Vec<Entry>, root_name: &str, keep_files: bool, progress: &Progress) -> Node {
    let root = ROOT_RECORD as usize;
    // children[i] = folder records whose parent is i.
    let mut child_dirs: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut nodes: Vec<Option<Node>> = vec![None; entries.len()];

    let valid_parent = |e: &Entry| -> Option<usize> {
        let p = e.parent as usize;
        let parent = entries.get(p)?;
        (parent.used && parent.is_dir && (e.parent_seq == 0 || parent.seq == e.parent_seq))
            .then_some(p)
    };

    for (i, e) in entries.iter().enumerate() {
        if e.used && e.is_dir {
            nodes[i] = Some(Node {
                name: e.name.as_ref().map(|(_, n)| n.clone()).unwrap_or_default(),
                ..Node::default()
            });
        }
    }
    let mut files = 0u64;
    let mut bytes = 0u64;
    for (i, e) in entries.iter().enumerate() {
        if !e.used || e.name.is_none() {
            continue;
        }
        let Some(p) = valid_parent(e) else { continue };
        if e.is_dir {
            if i != root {
                child_dirs.entry(p).or_default().push(i);
            }
        } else if let Some(Some(parent)) = nodes.get_mut(p) {
            if keep_files {
                parent.file_list.push(FileEntry {
                    name: e.name.as_ref().map(|(_, n)| n.clone()).unwrap_or_default(),
                    size: e.size,
                    allocated: e.allocated,
                });
            }
            parent.files += 1;
            parent.size += e.size;
            parent.allocated += e.allocated;
            files += 1;
            bytes += e.size;
        }
    }
    progress.add(
        files,
        bytes,
        entries.iter().filter(|e| e.used && e.is_dir).count() as u64,
    );

    // Assemble bottom-up without recursion (paths can be very deep).
    let mut order = Vec::new();
    let mut stack = vec![root];
    while let Some(i) = stack.pop() {
        order.push(i);
        if let Some(kids) = child_dirs.get(&i) {
            stack.extend(kids.iter().copied());
        }
    }
    for &i in order.iter().rev() {
        let Some(mut node) = nodes[i].take() else {
            continue;
        };
        if let Some(kids) = child_dirs.get(&i) {
            for &k in kids {
                if let Some(child) = nodes[k].take() {
                    node.files += child.files;
                    node.dirs += child.dirs + 1;
                    node.size += child.size;
                    node.allocated += child.allocated;
                    node.children.push(child);
                }
            }
        }
        nodes[i] = Some(node);
    }
    let mut tree = nodes[root].take().unwrap_or_default();
    tree.name = root_name.to_string();
    tree.sort_by(Metric::Size);
    tree
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_runs() {
        // 0x21: 1-byte length, 2-byte offset. Then a sparse run, then a
        // negative relative offset.
        let b = [
            0x21, 0x10, 0x00, 0x01, // 16 clusters at LCN 256
            0x01, 0x08, // 8 sparse clusters
            0x11, 0x04, 0xF0, // 4 clusters at 256 - 16 = 240
            0x00,
        ];
        let runs = decode_runs(&b).unwrap();
        assert_eq!(
            runs,
            [
                Run {
                    lcn: Some(256),
                    clusters: 16
                },
                Run {
                    lcn: None,
                    clusters: 8
                },
                Run {
                    lcn: Some(240),
                    clusters: 4
                },
            ]
        );
    }

    #[test]
    fn rejects_non_ntfs() {
        let boot = [0u8; 512];
        assert_eq!(
            read_geometry(&boot).unwrap_err().kind(),
            io::ErrorKind::Unsupported
        );
    }

    #[test]
    fn fixups_detect_torn_records() {
        let mut rec = vec![0u8; 1024];
        rec[0..4].copy_from_slice(b"FILE");
        rec[4] = 0x30; // usa offset
        rec[6] = 3; // usa count: check value + 2 sectors
        rec[0x30] = 0xAB;
        rec[0x31] = 0xCD;
        rec[0x32] = 0x11;
        rec[0x33] = 0x22;
        rec[0x34] = 0x33;
        rec[0x35] = 0x44;
        rec[510] = 0xAB;
        rec[511] = 0xCD;
        rec[1022] = 0xAB;
        rec[1023] = 0xCD;
        let mut good = rec.clone();
        assert!(apply_fixups(&mut good, 512));
        assert_eq!(&good[510..512], &[0x11, 0x22]);
        assert_eq!(&good[1022..1024], &[0x33, 0x44]);
        rec[1023] = 0;
        assert!(!apply_fixups(&mut rec, 512));
    }
}
