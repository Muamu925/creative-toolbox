use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedFontMeta {
    pub family: String,
    pub style: String,
    pub postscript_name: String,
    pub weight: u16,
    pub glyph_count: Option<u16>,
}

const MAX_HEADER_READ: usize = 512 * 1024;

fn read_u16_be(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset + 2)?;
    Some(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_u32_be(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset + 4)?;
    Some(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn infer_weight_from_name(text: &str) -> u16 {
    let lower = text.to_ascii_lowercase();
    if lower.contains("thin") || lower.contains("hairline") {
        100
    } else if lower.contains("extralight") || lower.contains("ultralight") {
        200
    } else if lower.contains("light") {
        300
    } else if lower.contains("medium") {
        500
    } else if lower.contains("semibold") || lower.contains("demibold") {
        600
    } else if lower.contains("extrabold") || lower.contains("ultrabold") {
        800
    } else if lower.contains("black") || lower.contains("heavy") {
        900
    } else if lower.contains("bold") {
        700
    } else {
        400
    }
}

pub fn fallback_meta_from_path(path: &Path) -> ParsedFontMeta {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown")
        .trim();
    let (family, style) = if let Some((left, right)) = stem.rsplit_once('-') {
        let f = left.trim();
        let s = right.trim();
        if !f.is_empty() && !s.is_empty() {
            (f.to_string(), s.to_string())
        } else {
            (stem.to_string(), "Regular".to_string())
        }
    } else {
        (stem.to_string(), "Regular".to_string())
    };
    let weight = infer_weight_from_name(&style);
    ParsedFontMeta {
        postscript_name: stem.replace(' ', ""),
        family,
        style,
        weight,
        glyph_count: None,
    }
}

fn decode_utf16_be(raw: &[u8]) -> Option<String> {
    if raw.len() < 2 || !raw.len().is_multiple_of(2) {
        return None;
    }
    let (pairs, _) = raw.as_chunks::<2>();
    let units: Vec<u16> = pairs.iter().map(|c| u16::from_be_bytes(*c)).collect();
    let decoded = String::from_utf16(&units).ok()?;
    let trimmed = decoded.trim_matches('\0').trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn decode_mac_ascii(raw: &[u8]) -> Option<String> {
    let s: String = raw
        .iter()
        .filter(|&&b| b != 0)
        .map(|&b| if b.is_ascii() { b as char } else { '?' })
        .collect();
    let trimmed = s.trim().to_string();
    if trimmed.is_empty() || trimmed.contains('?') {
        None
    } else {
        Some(trimmed)
    }
}

fn parse_name_table(data: &[u8]) -> (Option<String>, Option<String>, Option<String>) {
    let Some(count) = read_u16_be(data, 2).map(usize::from) else {
        return (None, None, None);
    };
    let Some(string_offset) = read_u16_be(data, 4).map(usize::from) else {
        return (None, None, None);
    };

    let mut preferred_family: Option<(u8, String)> = None;
    let mut basic_family: Option<(u8, String)> = None;
    let mut preferred_style: Option<(u8, String)> = None;
    let mut basic_style: Option<(u8, String)> = None;
    let mut postscript: Option<(u8, String)> = None;

    for i in 0..count.min(512) {
        let rec = 6 + i * 12;
        let (
            Some(platform_id),
            Some(encoding_id),
            Some(lang_id),
            Some(name_id),
            Some(len),
            Some(off),
        ) = (
            read_u16_be(data, rec),
            read_u16_be(data, rec + 2),
            read_u16_be(data, rec + 4),
            read_u16_be(data, rec + 6),
            read_u16_be(data, rec + 8).map(usize::from),
            read_u16_be(data, rec + 10).map(usize::from),
        )
        else {
            break;
        };

        if !matches!(name_id, 1 | 2 | 6 | 16 | 17) || len == 0 || len > 512 {
            continue;
        }
        let start = string_offset.saturating_add(off);
        let Some(raw) = data.get(start..start.saturating_add(len)) else {
            continue;
        };

        // Priority: Simplified Chinese (0x0804) > English US (0x0409) > other Unicode > MacRoman
        let (priority, decoded) = match (platform_id, encoding_id) {
            (3, 1 | 10) => {
                let prio = if lang_id == 0x0804 {
                    4
                } else if lang_id == 0x0409 {
                    3
                } else {
                    2
                };
                (prio, decode_utf16_be(raw))
            }
            (0, _) => (2, decode_utf16_be(raw)),
            (1, 0) => (1, decode_mac_ascii(raw)),
            _ => continue,
        };

        let Some(text) = decoded else { continue };
        let update = |slot: &mut Option<(u8, String)>, prio: u8, val: String| {
            if slot.as_ref().is_none_or(|(p, _)| prio > *p) {
                *slot = Some((prio, val));
            }
        };

        match name_id {
            16 => update(&mut preferred_family, priority, text),
            1 => update(&mut basic_family, priority, text),
            17 => update(&mut preferred_style, priority, text),
            2 => update(&mut basic_style, priority, text),
            6 => update(&mut postscript, priority, text),
            _ => {}
        }
    }

    let family = preferred_family.or(basic_family).map(|(_, v)| v);
    let style = preferred_style.or(basic_style).map(|(_, v)| v);
    let ps = postscript.map(|(_, v)| v);
    (family, style, ps)
}

fn read_table_slice(file: &mut File, offset: u32, length: u32) -> Option<Vec<u8>> {
    let capped = (length as usize).min(MAX_HEADER_READ);
    if capped == 0 {
        return None;
    }
    file.seek(SeekFrom::Start(u64::from(offset))).ok()?;
    let mut buf = vec![0u8; capped];
    file.read_exact(&mut buf).ok()?;
    Some(buf)
}

/// Parses basic SFNT metadata (`.ttf`, `.otf`, `.ttc`) without allocating the full font file.
pub fn parse_font_file(path: &Path) -> ParsedFontMeta {
    let fallback = fallback_meta_from_path(path);
    let Ok(mut file) = File::open(path) else {
        return fallback;
    };

    let mut head = [0u8; 16];
    if file.read_exact(&mut head).is_err() {
        return fallback;
    }

    let sfnt_offset: u64 = if &head[0..4] == b"ttcf" {
        let Some(first_off) = read_u32_be(&head, 12) else {
            return fallback;
        };
        u64::from(first_off)
    } else {
        0
    };

    if file.seek(SeekFrom::Start(sfnt_offset)).is_err() {
        return fallback;
    }

    let mut offset_table = [0u8; 12];
    if file.read_exact(&mut offset_table).is_err() {
        return fallback;
    }

    let tag = &offset_table[0..4];
    let valid_sfnt = tag == [0x00, 0x01, 0x00, 0x00] || tag == b"OTTO" || tag == b"true";
    if !valid_sfnt {
        return fallback;
    }

    let Some(num_tables) = read_u16_be(&offset_table, 4).map(usize::from) else {
        return fallback;
    };
    if num_tables == 0 || num_tables > 256 {
        return fallback;
    }

    let mut records = vec![0u8; num_tables * 16];
    if file.read_exact(&mut records).is_err() {
        return fallback;
    }

    let mut name_loc = None;
    let mut os2_loc = None;
    let mut maxp_loc = None;

    for i in 0..num_tables {
        let base = i * 16;
        let t = &records[base..base + 4];
        let (Some(off), Some(len)) = (
            read_u32_be(&records, base + 8),
            read_u32_be(&records, base + 12),
        ) else {
            continue;
        };
        match t {
            b"name" => name_loc = Some((off, len)),
            b"OS/2" => os2_loc = Some((off, len)),
            b"maxp" => maxp_loc = Some((off, len)),
            _ => {}
        }
    }

    let (parsed_family, parsed_style, parsed_ps) = name_loc
        .and_then(|(off, len)| read_table_slice(&mut file, off, len))
        .map(|buf| parse_name_table(&buf))
        .unwrap_or((None, None, None));

    let parsed_weight = os2_loc
        .and_then(|(off, len)| {
            if len < 6 {
                return None;
            }
            read_table_slice(&mut file, off, 6)
        })
        .and_then(|buf| read_u16_be(&buf, 4))
        .filter(|&w| (100..=1000).contains(&w))
        .map(|w| w.min(900));

    let glyph_count = maxp_loc
        .and_then(|(off, len)| {
            if len < 6 {
                return None;
            }
            read_table_slice(&mut file, off, 6)
        })
        .and_then(|buf| read_u16_be(&buf, 4));

    let family = parsed_family.unwrap_or(fallback.family);
    let style = parsed_style.unwrap_or(fallback.style);
    let postscript_name = parsed_ps.unwrap_or(fallback.postscript_name);
    let weight = parsed_weight.unwrap_or_else(|| infer_weight_from_name(&style));

    ParsedFontMeta {
        family,
        style,
        postscript_name,
        weight,
        glyph_count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn parses_synthetic_sfnt_name_os2_and_maxp_tables() {
        // Minimal valid TrueType SFNT with `OS/2`, `maxp`, `name`
        let family_utf16: Vec<u8> = "Source Han Sans"
            .encode_utf16()
            .flat_map(u16::to_be_bytes)
            .collect();
        let style_utf16: Vec<u8> = "Bold".encode_utf16().flat_map(u16::to_be_bytes).collect();

        let mut name_table = Vec::new();
        name_table.extend_from_slice(&0u16.to_be_bytes()); // format
        name_table.extend_from_slice(&2u16.to_be_bytes()); // count
        name_table.extend_from_slice(&(6u16 + 2 * 12).to_be_bytes()); // stringOffset

        // Record 1: family (nameID 1, platform 3, enc 1, lang 0x0409)
        name_table.extend_from_slice(&3u16.to_be_bytes());
        name_table.extend_from_slice(&1u16.to_be_bytes());
        name_table.extend_from_slice(&0x0409u16.to_be_bytes());
        name_table.extend_from_slice(&1u16.to_be_bytes());
        name_table.extend_from_slice(&(family_utf16.len() as u16).to_be_bytes());
        name_table.extend_from_slice(&0u16.to_be_bytes());

        // Record 2: style (nameID 2)
        name_table.extend_from_slice(&3u16.to_be_bytes());
        name_table.extend_from_slice(&1u16.to_be_bytes());
        name_table.extend_from_slice(&0x0409u16.to_be_bytes());
        name_table.extend_from_slice(&2u16.to_be_bytes());
        name_table.extend_from_slice(&(style_utf16.len() as u16).to_be_bytes());
        name_table.extend_from_slice(&(family_utf16.len() as u16).to_be_bytes());

        name_table.extend_from_slice(&family_utf16);
        name_table.extend_from_slice(&style_utf16);

        let mut os2_table = vec![0u8; 8];
        os2_table[4..6].copy_from_slice(&700u16.to_be_bytes());

        let mut maxp_table = vec![0u8; 6];
        maxp_table[4..6].copy_from_slice(&6553u16.to_be_bytes());

        let header_size = 12 + 3 * 16;
        let os2_off = header_size as u32;
        let maxp_off = os2_off + os2_table.len() as u32;
        let name_off = maxp_off + maxp_table.len() as u32;

        let mut file_bytes = Vec::new();
        file_bytes.extend_from_slice(&[0x00, 0x01, 0x00, 0x00]); // TrueType
        file_bytes.extend_from_slice(&3u16.to_be_bytes());
        file_bytes.extend_from_slice(&[0u8; 6]);

        for (tag, off, len) in [
            (b"OS/2", os2_off, os2_table.len() as u32),
            (b"maxp", maxp_off, maxp_table.len() as u32),
            (b"name", name_off, name_table.len() as u32),
        ] {
            file_bytes.extend_from_slice(tag);
            file_bytes.extend_from_slice(&0u32.to_be_bytes());
            file_bytes.extend_from_slice(&off.to_be_bytes());
            file_bytes.extend_from_slice(&len.to_be_bytes());
        }
        file_bytes.extend_from_slice(&os2_table);
        file_bytes.extend_from_slice(&maxp_table);
        file_bytes.extend_from_slice(&name_table);

        let dir = tempdir().unwrap();
        let path = dir.path().join("fallback.ttf");
        fs::write(&path, &file_bytes).unwrap();

        let meta = parse_font_file(&path);
        assert_eq!(meta.family, "Source Han Sans");
        assert_eq!(meta.style, "Bold");
        assert_eq!(meta.weight, 700);
        assert_eq!(meta.glyph_count, Some(6553));
    }

    #[test]
    fn corrupt_or_truncated_font_falls_back_gracefully() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("MyStudioSans-SemiBold.otf");
        fs::write(&path, b"not a font").unwrap();
        let meta = parse_font_file(&path);
        assert_eq!(meta.family, "MyStudioSans");
        assert_eq!(meta.style, "SemiBold");
        assert_eq!(meta.weight, 600);
        assert_eq!(meta.glyph_count, None);
    }
}
