//! Read the Dolby Vision configuration of the HEVC entry selected by the MP4 source.
//! The pinned `craft-media` demuxer does not yet expose this box. A craft-libs issue should
//! expose `dvcC`/`dvvC` on `Track` so this duplicate movie-box walk can be removed.

use std::ops::Range;

use filmcraft_isobmff::boxes::BoxHeader;
use filmcraft_isobmff::{ByteSource, FourCc};
use filmcraft_media::DolbyVisionInfo;

/// This optional probe reads only box headers and a few fixed-size fields. Bound the number of
/// reads even if a malformed file fills the movie header with tiny boxes.
const BOX_BUDGET: usize = 4096;
const BOX_HEADER_LEN: usize = 8;

/// ISO/IEC 14496-12 VisualSampleEntry fields before the first child box.
const VISUAL_ENTRY_HEADER: u64 = 78;

/// Dolby Vision Streams Within the ISO Base Media File Format v2.0, §3.2.
fn parse_record(record: &[u8]) -> Option<DolbyVisionInfo> {
    // The decoder configuration record is exactly 24 bytes. A five-byte prefix carries the
    // fields we use, but accepting that prefix alone would label a truncated box as valid.
    if record.len() != 24 {
        return None;
    }
    // Minor revisions preserve the layout of these fields; only an unknown major version
    // makes this fixed-offset interpretation unsafe.
    let &[1, _, profile_level, level_flags, compatibility, ..] = record else { return None };
    Some(DolbyVisionInfo {
        profile: profile_level >> 1,
        level: ((profile_level & 1) << 5) | (level_flags >> 3),
        base_layer_compatibility_id: compatibility >> 4,
        rpu_present: level_flags & 4 != 0,
        enhancement_layer_present: level_flags & 2 != 0,
        base_layer_present: level_flags & 1 != 0,
    })
}

struct BoxProbe<'a> {
    source: &'a dyn ByteSource,
    remaining: usize,
}

impl BoxProbe<'_> {
    fn prefix<const N: usize>(&self, bytes: &Range<u64>) -> Option<[u8; N]> {
        let end = bytes.start.checked_add(N as u64)?;
        if end > bytes.end {
            return None;
        }
        let mut data = [0; N];
        self.source.read_at(bytes.start, &mut data).ok()?;
        Some(data)
    }

    fn next(&mut self, bytes: &mut Range<u64>) -> Option<(FourCc, Range<u64>)> {
        self.remaining = self.remaining.checked_sub(1)?;
        let available = bytes.end.checked_sub(bytes.start)?;
        let len = usize::try_from(available.min(BoxHeader::MAX_LEN as u64)).ok()?;
        let mut header = [0; BoxHeader::MAX_LEN];
        let data = header.get_mut(..len)?;
        self.source.read_at(bytes.start, data).ok()?;
        let header = BoxHeader::parse(data).ok()?;
        let end = bytes.start.checked_add(header.size.unwrap_or(available))?;
        let start = bytes.start.checked_add(header.header_len)?;
        if start > end || end > bytes.end {
            return None;
        }
        bytes.start = end;
        Some((header.kind, start..end))
    }

    fn find(&mut self, mut bytes: Range<u64>, expected: [u8; 4]) -> Option<Range<u64>> {
        while !bytes.is_empty() {
            let (kind, payload) = self.next(&mut bytes)?;
            if kind.0 == expected {
                return Some(payload);
            }
        }
        None
    }

    fn track_id(&mut self, track: Range<u64>) -> Option<u32> {
        let header = self.find(track, *b"tkhd")?;
        let [version] = self.prefix::<1>(&header)?;
        let id_offset = match version {
            0 => 12,
            1 => 20,
            _ => return None,
        };
        let field = header.start.checked_add(id_offset)?..header.end;
        Some(u32::from_be_bytes(self.prefix::<4>(&field)?))
    }

    fn sample_description(&mut self, track: Range<u64>, format: FourCc) -> Option<Range<u64>> {
        let media = self.find(track, *b"mdia")?;
        let info = self.find(media, *b"minf")?;
        let table = self.find(info, *b"stbl")?;
        let stsd = self.find(table, *b"stsd")?;
        let header = self.prefix::<8>(&stsd)?;
        if header.get(4..8)? == [0; 4] {
            return None;
        }
        // Mp4Source uses the track's first sample description. Read that same entry.
        let mut descriptions = stsd.start.checked_add(8)?..stsd.end;
        let (kind, entry) = self.next(&mut descriptions)?;
        (kind == format).then_some(entry)
    }

    fn config_in(&mut self, entry: Range<u64>) -> Option<DolbyVisionInfo> {
        let mut children = entry.start.checked_add(VISUAL_ENTRY_HEADER)?..entry.end;
        let mut config = None;
        while !children.is_empty() {
            let remaining = children.end.checked_sub(children.start)?;
            if remaining < BOX_HEADER_LEN as u64 {
                // iPhone MOV sample entries can finish with four zero padding bytes after amve.
                // Accept only a short zero tail; nonzero junk still invalidates the probe.
                let mut tail = [0; BOX_HEADER_LEN - 1];
                let bytes = tail.get_mut(..usize::try_from(remaining).ok()?)?;
                self.source.read_at(children.start, bytes).ok()?;
                return bytes.iter().all(|byte| *byte == 0).then_some(config).flatten();
            }
            let (kind, payload) = self.next(&mut children)?;
            if matches!(&kind.0, b"dvcC" | b"dvvC") {
                let len = usize::try_from(payload.end.checked_sub(payload.start)?).ok()?;
                if config.is_some() || len != 24 {
                    return None;
                }
                let mut record = [0; 24];
                let data = record.get_mut(..len)?;
                self.source.read_at(payload.start, data).ok()?;
                config = Some(parse_record(data)?);
            }
        }
        config
    }
}

pub(super) fn configuration(source: &dyn ByteSource, moov_offset: u64, track_id: u32, format: FourCc) -> Option<DolbyVisionInfo> {
    let mut probe = BoxProbe { source, remaining: BOX_BUDGET };
    let (kind, mut movie) = probe.next(&mut (moov_offset..source.len()))?;
    if kind.0 != *b"moov" {
        return None;
    }
    while !movie.is_empty() {
        let (kind, track) = probe.next(&mut movie)?;
        if kind.0 == *b"trak" && probe.track_id(track.clone()) == Some(track_id) {
            let entry = probe.sample_description(track, format)?;
            return probe.config_in(entry);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use filmcraft_isobmff::{Brand, ColorInfo, HevcConfig, Mp4Writer, SampleEntry, TrackConfig, WriteSample, WriterOptions};
    use filmcraft_media::MediaSource;

    const HEVC: FourCc = FourCc(*b"hvc1");
    // Profile 8, level 33, HLG compatibility ID 4, and RPU plus base layer flags. Level 33
    // exercises the cross-byte level field and distinguishes it from the compatibility ID.
    const RECORD: [u8; 24] = {
        let mut record = [0; 24];
        record[0] = 1;
        record[2] = 0x11;
        record[3] = 0x0d;
        record[4] = 0x40;
        record
    };

    #[test]
    fn accepts_new_minor_versions_but_rejects_unknown_major() {
        let mut record = RECORD;
        record[1] = u8::MAX;
        assert_eq!(parse_record(&record).map(|info| info.profile), Some(8));
        record[0] = 2;
        assert!(parse_record(&record).is_none());
    }

    fn atom(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut out = ((payload.len() + 8) as u32).to_be_bytes().to_vec();
        out.extend_from_slice(kind);
        out.extend_from_slice(payload);
        out
    }

    fn track(id: u32, children: &[u8]) -> Vec<u8> {
        let mut tkhd = vec![0; 12];
        tkhd.extend_from_slice(&id.to_be_bytes());
        let mut payload = atom(b"tkhd", &tkhd);
        let mut visual = vec![0; VISUAL_ENTRY_HEADER as usize];
        visual.extend_from_slice(children);
        let mut stsd = vec![0, 0, 0, 0, 0, 0, 0, 1];
        stsd.extend_from_slice(&atom(b"hvc1", &visual));
        payload.extend_from_slice(&atom(b"mdia", &atom(b"minf", &atom(b"stbl", &atom(b"stsd", &stsd)))));
        atom(b"trak", &payload)
    }

    #[test]
    fn profile_8_4_uses_the_compatibility_id_and_selected_track() {
        for kind in [b"dvcC", b"dvvC"] {
            let mut other_record = RECORD;
            other_record[4] = 0x10;
            let mut movie = track(3, &atom(kind, &other_record));
            movie.extend_from_slice(&track(7, &atom(kind, &RECORD)));
            let data = atom(b"moov", &movie);
            assert_eq!(configuration(&data, 0, 3, HEVC).unwrap().base_layer_compatibility_id, 1);
            let info = configuration(&data, 0, 7, HEVC).unwrap();
            assert_eq!((info.profile, info.level, info.base_layer_compatibility_id), (8, 33, 4));
            assert!(info.rpu_present && info.is_profile_8_4());
            assert!(configuration(&data, 0, 2, HEVC).is_none());
            assert!(configuration(&data, 0, 7, FourCc(*b"avc1")).is_none());
        }
    }

    #[test]
    fn optional_metadata_rejects_ambiguous_or_corrupt_configuration() {
        let valid_child = atom(b"dvvC", &RECORD);
        let duplicate = [valid_child.as_slice(), &atom(b"dvcC", &RECORD)].concat();
        let nested = atom(b"free", &valid_child);
        for bad in [duplicate, nested, atom(b"dvvC", &RECORD[..4]), atom(b"dvvC", &RECORD[..23]), atom(b"dvvC", &[0; 25])] {
            assert!(configuration(&atom(b"moov", &track(7, &bad)), 0, 7, HEVC).is_none());
        }
    }

    #[test]
    fn accepts_short_zero_padding_after_config_but_rejects_nonzero_tail() {
        let mut children = atom(b"dvvC", &RECORD);
        children.extend_from_slice(&[0; 4]);
        let padded = atom(b"moov", &track(7, &children));
        assert!(configuration(&padded, 0, 7, HEVC).is_some());
        let last = children.len() - 1;
        children[last] = 1;
        let damaged = atom(b"moov", &track(7, &children));
        assert!(configuration(&damaged, 0, 7, HEVC).is_none());
    }

    #[test]
    fn configuration_probe_withstands_truncation_bit_flips_and_hostile_offsets() {
        let seed = atom(b"moov", &track(7, &atom(b"dvvC", &RECORD)));
        let probe = |data: Vec<u8>, offset| std::panic::catch_unwind(|| configuration(&data, offset, 7, HEVC)).expect("configuration probe must not panic");
        for len in 0..seed.len() {
            assert!(probe(seed[..len].to_vec(), 0).is_none());
        }
        let mut mutated = seed.clone();
        for i in 0..mutated.len() {
            for bit in 0..8 {
                mutated[i] ^= 1 << bit;
                probe(mutated.clone(), 0);
                mutated[i] ^= 1 << bit;
            }
        }
        for offset in [1, seed.len() as u64, u64::MAX] {
            assert!(probe(seed.clone(), offset).is_none());
        }
    }

    #[test]
    fn mp4_source_reports_dolby_vision_on_the_hlg_video_entry() {
        let mut mux = Mp4Writer::new(std::io::Cursor::new(Vec::new()), WriterOptions::new(Brand::Mov)).unwrap();
        let mut entry = SampleEntry::hevc(HevcConfig { length_size: 4, bit_depth_luma: 10, bit_depth_chroma: 10, ..Default::default() }, 64, 32);
        entry.video.as_mut().unwrap().color = Some(ColorInfo::Nclx { primaries: 9, transfer: 18, matrix: 9, full_range: false });
        let video = mux.add_track(TrackConfig::new(entry, 25)).unwrap();
        // Only headers are needed to probe; no coded picture is decoded by this test.
        mux.write_sample(video, WriteSample { data: &[0], duration: 1, composition_offset: 0, is_sync: true }).unwrap();
        let mut bytes = mux.finish().unwrap().into_inner();
        let plain = super::super::Mp4Source::open("hlg.mov", bytes.clone().into()).unwrap();
        assert!(plain.info().video.as_ref().unwrap().dolby_vision.is_none());

        // The writer puts `moov` after essence. Append the extra child to the visual entry and
        // grow its containing boxes without moving any samples.
        let mut record = RECORD;
        record[2] = 0x10;
        record[3] = 0x2d;
        let child = atom(b"dvvC", &record);
        let mut after_entry = 0;
        for kind in [b"hvc1", b"stsd", b"stbl", b"minf", b"mdia", b"trak", b"moov"] {
            let pos = bytes.windows(4).rposition(|window| window == kind).unwrap() - 4;
            let size = u32::from_be_bytes(bytes[pos..pos + 4].try_into().unwrap());
            if kind == b"hvc1" {
                after_entry = pos + size as usize;
            }
            bytes[pos..pos + 4].copy_from_slice(&(size + child.len() as u32).to_be_bytes());
        }
        bytes.splice(after_entry..after_entry, child);
        let source = super::super::Mp4Source::open("hlg-dolby-vision.mov", bytes.into()).unwrap();
        let stream = source.info().video.as_ref().unwrap();
        assert_eq!(stream.color.transfer, filmcraft_color::Transfer::Hlg);
        assert!(stream.dolby_vision.unwrap().is_profile_8_4());
    }
}
