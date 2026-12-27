// Pure-Rust ISO/IEC 18004 QR Code Byte-mode encoder (Versions 1-10, EC levels L and M).
// SPDX-License-Identifier: GPL-3.0-only

use crate::error::BiliError;

const RS_POLY: u16 = 0x11D;
const FORMAT_BCH_POLY: u32 = 0x537;
const FORMAT_MASK: u32 = 0x5412;
const VERSION_BCH_POLY: u32 = 0x1F25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QrEcLevel {
    L,
    M,
}

impl QrEcLevel {
    fn format_bits(self) -> u32 {
        match self {
            Self::L => 0b01,
            Self::M => 0b00,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct VersionSpec {
    version: usize,
    total_data_cw: usize,
    ec_cw_per_block: usize,
    group1_blocks: usize,
    group1_data_cw: usize,
    group2_blocks: usize,
    group2_data_cw: usize,
}

const EC_TABLE_L: [VersionSpec; 10] = [
    VersionSpec { version: 1, total_data_cw: 19, ec_cw_per_block: 7, group1_blocks: 1, group1_data_cw: 19, group2_blocks: 0, group2_data_cw: 0 },
    VersionSpec { version: 2, total_data_cw: 34, ec_cw_per_block: 10, group1_blocks: 1, group1_data_cw: 34, group2_blocks: 0, group2_data_cw: 0 },
    VersionSpec { version: 3, total_data_cw: 55, ec_cw_per_block: 15, group1_blocks: 1, group1_data_cw: 55, group2_blocks: 0, group2_data_cw: 0 },
    VersionSpec { version: 4, total_data_cw: 80, ec_cw_per_block: 20, group1_blocks: 1, group1_data_cw: 80, group2_blocks: 0, group2_data_cw: 0 },
    VersionSpec { version: 5, total_data_cw: 108, ec_cw_per_block: 26, group1_blocks: 1, group1_data_cw: 108, group2_blocks: 0, group2_data_cw: 0 },
    VersionSpec { version: 6, total_data_cw: 136, ec_cw_per_block: 18, group1_blocks: 2, group1_data_cw: 68, group2_blocks: 0, group2_data_cw: 0 },
    VersionSpec { version: 7, total_data_cw: 156, ec_cw_per_block: 20, group1_blocks: 2, group1_data_cw: 78, group2_blocks: 0, group2_data_cw: 0 },
    VersionSpec { version: 8, total_data_cw: 194, ec_cw_per_block: 24, group1_blocks: 2, group1_data_cw: 97, group2_blocks: 0, group2_data_cw: 0 },
    VersionSpec { version: 9, total_data_cw: 232, ec_cw_per_block: 30, group1_blocks: 2, group1_data_cw: 116, group2_blocks: 0, group2_data_cw: 0 },
    VersionSpec { version: 10, total_data_cw: 274, ec_cw_per_block: 18, group1_blocks: 2, group1_data_cw: 68, group2_blocks: 2, group2_data_cw: 69 },
];

const EC_TABLE_M: [VersionSpec; 10] = [
    VersionSpec { version: 1, total_data_cw: 16, ec_cw_per_block: 10, group1_blocks: 1, group1_data_cw: 16, group2_blocks: 0, group2_data_cw: 0 },
    VersionSpec { version: 2, total_data_cw: 28, ec_cw_per_block: 16, group1_blocks: 1, group1_data_cw: 28, group2_blocks: 0, group2_data_cw: 0 },
    VersionSpec { version: 3, total_data_cw: 44, ec_cw_per_block: 26, group1_blocks: 1, group1_data_cw: 44, group2_blocks: 0, group2_data_cw: 0 },
    VersionSpec { version: 4, total_data_cw: 64, ec_cw_per_block: 18, group1_blocks: 2, group1_data_cw: 32, group2_blocks: 0, group2_data_cw: 0 },
    VersionSpec { version: 5, total_data_cw: 86, ec_cw_per_block: 24, group1_blocks: 2, group1_data_cw: 43, group2_blocks: 0, group2_data_cw: 0 },
    VersionSpec { version: 6, total_data_cw: 108, ec_cw_per_block: 16, group1_blocks: 4, group1_data_cw: 27, group2_blocks: 0, group2_data_cw: 0 },
    VersionSpec { version: 7, total_data_cw: 124, ec_cw_per_block: 18, group1_blocks: 4, group1_data_cw: 31, group2_blocks: 0, group2_data_cw: 0 },
    VersionSpec { version: 8, total_data_cw: 154, ec_cw_per_block: 22, group1_blocks: 2, group1_data_cw: 38, group2_blocks: 2, group2_data_cw: 39 },
    VersionSpec { version: 9, total_data_cw: 182, ec_cw_per_block: 22, group1_blocks: 3, group1_data_cw: 36, group2_blocks: 2, group2_data_cw: 37 },
    VersionSpec { version: 10, total_data_cw: 216, ec_cw_per_block: 26, group1_blocks: 4, group1_data_cw: 43, group2_blocks: 1, group2_data_cw: 44 },
];

const ALIGNMENT_CENTERS: [&[usize]; 10] = [
    &[],
    &[6, 18],
    &[6, 22],
    &[6, 26],
    &[6, 30],
    &[6, 34],
    &[6, 22, 38],
    &[6, 24, 42],
    &[6, 26, 46],
    &[6, 28, 50],
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QrMatrix {
    pub size: usize,
    pub modules: Vec<bool>,
}

impl QrMatrix {
    pub fn encode_url(url: &str) -> Result<Self, BiliError> {
        let bytes = url.as_bytes();
        if bytes.is_empty() {
            return Err(BiliError::QrEncode("cannot encode empty URL".to_string()));
        }
        // Prefer EC level M for stronger scan resilience; fall back to L for longer URLs up to V10-L (271 bytes).
        if let Ok(matrix) = Self::encode_with_ec(bytes, QrEcLevel::M) {
            return Ok(matrix);
        }
        Self::encode_with_ec(bytes, QrEcLevel::L)
    }

    pub fn encode_with_ec(data: &[u8], ec: QrEcLevel) -> Result<Self, BiliError> {
        if data.is_empty() {
            return Err(BiliError::QrEncode("cannot encode empty payload".to_string()));
        }
        let spec = select_version(data.len(), ec).ok_or_else(|| {
            BiliError::QrEncode(format!(
                "payload of {} bytes exceeds QR version 10 capacity",
                data.len()
            ))
        })?;

        let data_codewords = encode_byte_mode_codewords(data, spec);
        let interleaved = build_interleaved_codewords(&data_codewords, spec);

        let size = 17 + 4 * spec.version;
        let mut base = vec![false; size * size];
        let mut reserved = vec![false; size * size];

        place_finder_and_separator(&mut base, &mut reserved, size, 0, 0);
        place_finder_and_separator(&mut base, &mut reserved, size, 0, size - 7);
        place_finder_and_separator(&mut base, &mut reserved, size, size - 7, 0);
        place_timing_patterns(&mut base, &mut reserved, size);
        place_alignment_patterns(&mut base, &mut reserved, size, spec.version);
        place_dark_module(&mut base, &mut reserved, size);
        reserve_format_info(&mut reserved, size);
        if spec.version >= 7 {
            place_version_info(&mut base, &mut reserved, size, spec.version);
        }

        place_data_bits(&mut base, &reserved, size, &interleaved);

        let mut best_penalty = u32::MAX;
        let mut best_modules = Vec::new();
        for mask_id in 0..8u8 {
            let mut candidate = base.clone();
            apply_mask(&mut candidate, &reserved, size, mask_id);
            place_format_info(&mut candidate, size, ec, mask_id);
            let penalty = evaluate_penalty(&candidate, size);
            if penalty < best_penalty {
                best_penalty = penalty;
                best_modules = candidate;
            }
        }

        Ok(Self {
            size,
            modules: best_modules,
        })
    }

    pub fn is_dark(&self, row: usize, col: usize) -> bool {
        if row >= self.size || col >= self.size {
            return false;
        }
        self.modules[row * self.size + col]
    }

    pub fn version(&self) -> usize {
        self.size.saturating_sub(17) / 4
    }
}

fn select_version(byte_len: usize, ec: QrEcLevel) -> Option<VersionSpec> {
    let table = match ec {
        QrEcLevel::L => &EC_TABLE_L,
        QrEcLevel::M => &EC_TABLE_M,
    };
    for &spec in table {
        let count_bits = if spec.version <= 9 { 8 } else { 16 };
        let needed_bits = 4usize
            .saturating_add(count_bits)
            .saturating_add(byte_len.saturating_mul(8));
        if needed_bits <= spec.total_data_cw * 8 {
            return Some(spec);
        }
    }
    None
}

struct BitWriter {
    bytes: Vec<u8>,
    bit_len: usize,
}

impl BitWriter {
    fn new() -> Self {
        Self {
            bytes: Vec::new(),
            bit_len: 0,
        }
    }

    fn push_bits(&mut self, value: u32, count: usize) {
        for shift in (0..count).rev() {
            let bit = ((value >> shift) & 1) as u8;
            let byte_idx = self.bit_len / 8;
            if byte_idx == self.bytes.len() {
                self.bytes.push(0);
            }
            if bit != 0 {
                self.bytes[byte_idx] |= 1 << (7 - (self.bit_len % 8));
            }
            self.bit_len += 1;
        }
    }
}

fn encode_byte_mode_codewords(data: &[u8], spec: VersionSpec) -> Vec<u8> {
    let mut writer = BitWriter::new();
    // Byte mode indicator: 0100.
    writer.push_bits(0b0100, 4);
    let count_bits = if spec.version <= 9 { 8 } else { 16 };
    writer.push_bits(data.len() as u32, count_bits);
    for &byte in data {
        writer.push_bits(u32::from(byte), 8);
    }

    let capacity_bits = spec.total_data_cw * 8;
    let terminator = (capacity_bits.saturating_sub(writer.bit_len)).min(4);
    writer.push_bits(0, terminator);

    let rem = writer.bit_len % 8;
    if rem != 0 {
        writer.push_bits(0, 8 - rem);
    }

    const PAD_BYTES: [u8; 2] = [0xEC, 0x11];
    let mut pad_idx = 0usize;
    while writer.bytes.len() < spec.total_data_cw {
        writer.bytes.push(PAD_BYTES[pad_idx % 2]);
        pad_idx += 1;
    }
    writer.bytes
}

fn build_gf256_tables() -> ([u8; 512], [u8; 256]) {
    let mut exp = [0u8; 512];
    let mut log = [0u8; 256];
    let mut x: u16 = 1;
    for (i, slot) in exp.iter_mut().enumerate().take(255) {
        *slot = x as u8;
        log[x as usize] = i as u8;
        x <<= 1;
        if x >= 256 {
            x ^= RS_POLY;
        }
    }
    for i in 255..512usize {
        exp[i] = exp[i - 255];
    }
    (exp, log)
}

fn gf_mul(a: u8, b: u8, exp: &[u8; 512], log: &[u8; 256]) -> u8 {
    if a == 0 || b == 0 {
        0
    } else {
        exp[usize::from(log[usize::from(a)]) + usize::from(log[usize::from(b)])]
    }
}

fn rs_generator_poly(degree: usize, exp: &[u8; 512], log: &[u8; 256]) -> Vec<u8> {
    let mut poly = vec![1u8];
    for i in 0..degree {
        let root = exp[i];
        let mut next = vec![0u8; poly.len() + 1];
        for (j, &coeff) in poly.iter().enumerate() {
            next[j] ^= coeff;
            next[j + 1] ^= gf_mul(coeff, root, exp, log);
        }
        poly = next;
    }
    poly
}

fn rs_compute_ec(data: &[u8], ec_len: usize, exp: &[u8; 512], log: &[u8; 256]) -> Vec<u8> {
    let gen = rs_generator_poly(ec_len, exp, log);
    let mut rem = vec![0u8; ec_len];
    for &byte in data {
        let factor = byte ^ rem[0];
        rem.rotate_left(1);
        rem[ec_len - 1] = 0;
        if factor != 0 {
            for (slot, &coeff) in rem.iter_mut().zip(&gen[1..]) {
                *slot ^= gf_mul(coeff, factor, exp, log);
            }
        }
    }
    rem
}

fn build_interleaved_codewords(data: &[u8], spec: VersionSpec) -> Vec<u8> {
    let (exp, log) = build_gf256_tables();
    let total_blocks = spec.group1_blocks + spec.group2_blocks;
    let mut data_blocks: Vec<&[u8]> = Vec::with_capacity(total_blocks);
    let mut ec_blocks: Vec<Vec<u8>> = Vec::with_capacity(total_blocks);

    let mut offset = 0usize;
    for _ in 0..spec.group1_blocks {
        let slice = &data[offset..offset + spec.group1_data_cw];
        offset += spec.group1_data_cw;
        ec_blocks.push(rs_compute_ec(slice, spec.ec_cw_per_block, &exp, &log));
        data_blocks.push(slice);
    }
    for _ in 0..spec.group2_blocks {
        let slice = &data[offset..offset + spec.group2_data_cw];
        offset += spec.group2_data_cw;
        ec_blocks.push(rs_compute_ec(slice, spec.ec_cw_per_block, &exp, &log));
        data_blocks.push(slice);
    }

    let max_data_len = data_blocks.iter().map(|b| b.len()).max().unwrap_or(0);
    let mut out = Vec::with_capacity(spec.total_data_cw + total_blocks * spec.ec_cw_per_block);

    for i in 0..max_data_len {
        for block in &data_blocks {
            if let Some(&byte) = block.get(i) {
                out.push(byte);
            }
        }
    }
    for i in 0..spec.ec_cw_per_block {
        for block in &ec_blocks {
            if let Some(&byte) = block.get(i) {
                out.push(byte);
            }
        }
    }
    out
}

fn set_module(modules: &mut [bool], reserved: &mut [bool], size: usize, row: usize, col: usize, dark: bool) {
    let idx = row * size + col;
    modules[idx] = dark;
    reserved[idx] = true;
}

fn place_finder_and_separator(
    modules: &mut [bool],
    reserved: &mut [bool],
    size: usize,
    top: usize,
    left: usize,
) {
    for dr in -1isize..=7 {
        for dc in -1isize..=7 {
            let r = top as isize + dr;
            let c = left as isize + dc;
            if r < 0 || c < 0 || r >= size as isize || c >= size as isize {
                continue;
            }
            let dark = if (0..=6).contains(&dr) && (0..=6).contains(&dc) {
                dr == 0
                    || dr == 6
                    || dc == 0
                    || dc == 6
                    || ((2..=4).contains(&dr) && (2..=4).contains(&dc))
            } else {
                false
            };
            set_module(modules, reserved, size, r as usize, c as usize, dark);
        }
    }
}

fn place_timing_patterns(modules: &mut [bool], reserved: &mut [bool], size: usize) {
    for i in 8..(size - 8) {
        let dark = i.is_multiple_of(2);
        if !reserved[6 * size + i] {
            set_module(modules, reserved, size, 6, i, dark);
        }
        if !reserved[i * size + 6] {
            set_module(modules, reserved, size, i, 6, dark);
        }
    }
}

fn place_alignment_patterns(
    modules: &mut [bool],
    reserved: &mut [bool],
    size: usize,
    version: usize,
) {
    let centers = ALIGNMENT_CENTERS[version - 1];
    for &cr in centers {
        for &cc in centers {
            let overlaps_finder = (cr <= 8 && cc <= 8)
                || (cr <= 8 && cc >= size - 8)
                || (cr >= size - 8 && cc <= 8);
            if overlaps_finder {
                continue;
            }
            for dr in -2isize..=2 {
                for dc in -2isize..=2 {
                    let r = (cr as isize + dr) as usize;
                    let c = (cc as isize + dc) as usize;
                    let dist = dr.unsigned_abs().max(dc.unsigned_abs());
                    let dark = dist != 1;
                    set_module(modules, reserved, size, r, c, dark);
                }
            }
        }
    }
}

fn place_dark_module(modules: &mut [bool], reserved: &mut [bool], size: usize) {
    set_module(modules, reserved, size, size - 8, 8, true);
}

fn reserve_format_info(reserved: &mut [bool], size: usize) {
    for i in 0..9usize {
        if i != 6 {
            reserved[8 * size + i] = true;
            reserved[i * size + 8] = true;
        }
    }
    for i in 0..8usize {
        reserved[8 * size + (size - 1 - i)] = true;
    }
    for i in 0..7usize {
        reserved[(size - 1 - i) * size + 8] = true;
    }
}

fn compute_version_bits(version: usize) -> u32 {
    let mut d = (version as u32) << 12;
    for i in (12..18).rev() {
        if (d & (1 << i)) != 0 {
            d ^= VERSION_BCH_POLY << (i - 12);
        }
    }
    ((version as u32) << 12) | d
}

fn place_version_info(modules: &mut [bool], reserved: &mut [bool], size: usize, version: usize) {
    let bits = compute_version_bits(version);
    for i in 0..18usize {
        let dark = ((bits >> i) & 1) != 0;
        let a = size - 11 + (i % 3);
        let b = i / 3;
        set_module(modules, reserved, size, a, b, dark);
        set_module(modules, reserved, size, b, a, dark);
    }
}

fn compute_format_bits(ec: QrEcLevel, mask_id: u8) -> u32 {
    let data = (ec.format_bits() << 3) | u32::from(mask_id & 0x07);
    let mut d = data << 10;
    for i in (10..15).rev() {
        if (d & (1 << i)) != 0 {
            d ^= FORMAT_BCH_POLY << (i - 10);
        }
    }
    ((data << 10) | d) ^ FORMAT_MASK
}

fn place_format_info(modules: &mut [bool], size: usize, ec: QrEcLevel, mask_id: u8) {
    let bits = compute_format_bits(ec, mask_id);
    for i in 0..15usize {
        let dark = ((bits >> i) & 1) != 0;
        // Copy 1: around top-left finder.
        let (r1, c1) = match i {
            0..=5 => (i, 8),
            6 => (7, 8),
            7 => (8, 8),
            8 => (8, 7),
            _ => (8, 14 - i),
        };
        modules[r1 * size + c1] = dark;

        // Copy 2: top-right horizontal and bottom-left vertical.
        let (r2, c2) = if i < 8 {
            (8, size - 1 - i)
        } else {
            (size - 15 + i, 8)
        };
        modules[r2 * size + c2] = dark;
    }
}

fn place_data_bits(modules: &mut [bool], reserved: &[bool], size: usize, codewords: &[u8]) {
    let total_bits = codewords.len() * 8;
    let mut bit_idx = 0usize;
    let mut col = size as isize - 1;
    let mut upward = true;

    while col > 0 {
        if col == 6 {
            col -= 1;
        }
        for step in 0..size {
            let row = if upward { size - 1 - step } else { step };
            for offset in 0..2isize {
                let c = (col - offset) as usize;
                let idx = row * size + c;
                if reserved[idx] {
                    continue;
                }
                let dark = if bit_idx < total_bits {
                    let byte = codewords[bit_idx / 8];
                    ((byte >> (7 - (bit_idx % 8))) & 1) != 0
                } else {
                    false
                };
                modules[idx] = dark;
                bit_idx += 1;
            }
        }
        upward = !upward;
        col -= 2;
    }
}

fn mask_bit(mask_id: u8, row: usize, col: usize) -> bool {
    match mask_id {
        0 => (row + col).is_multiple_of(2),
        1 => row.is_multiple_of(2),
        2 => col.is_multiple_of(3),
        3 => (row + col).is_multiple_of(3),
        4 => ((row / 2) + (col / 3)).is_multiple_of(2),
        5 => ((row * col) % 2) + ((row * col) % 3) == 0,
        6 => (((row * col) % 2) + ((row * col) % 3)).is_multiple_of(2),
        _ => (((row + col) % 2) + ((row * col) % 3)).is_multiple_of(2),
    }
}

fn apply_mask(modules: &mut [bool], reserved: &[bool], size: usize, mask_id: u8) {
    for row in 0..size {
        for col in 0..size {
            let idx = row * size + col;
            if !reserved[idx] && mask_bit(mask_id, row, col) {
                modules[idx] = !modules[idx];
            }
        }
    }
}

fn evaluate_penalty(modules: &[bool], size: usize) -> u32 {
    let mut penalty = 0u32;

    // Rule 1: runs of 5+ consecutive same-color modules in rows and columns.
    for row in 0..size {
        let mut run_color = modules[row * size];
        let mut run_len = 1u32;
        for col in 1..size {
            let cur = modules[row * size + col];
            if cur == run_color {
                run_len += 1;
            } else {
                if run_len >= 5 {
                    penalty += 3 + (run_len - 5);
                }
                run_color = cur;
                run_len = 1;
            }
        }
        if run_len >= 5 {
            penalty += 3 + (run_len - 5);
        }
    }
    for col in 0..size {
        let mut run_color = modules[col];
        let mut run_len = 1u32;
        for row in 1..size {
            let cur = modules[row * size + col];
            if cur == run_color {
                run_len += 1;
            } else {
                if run_len >= 5 {
                    penalty += 3 + (run_len - 5);
                }
                run_color = cur;
                run_len = 1;
            }
        }
        if run_len >= 5 {
            penalty += 3 + (run_len - 5);
        }
    }

    // Rule 2: 2x2 blocks of the same color.
    for row in 0..(size - 1) {
        for col in 0..(size - 1) {
            let a = modules[row * size + col];
            if a == modules[row * size + col + 1]
                && a == modules[(row + 1) * size + col]
                && a == modules[(row + 1) * size + col + 1]
            {
                penalty += 3;
            }
        }
    }

    // Rule 3: finder-like 1:1:3:1:1 patterns bordered by 4 light modules.
    const P1: [bool; 11] = [true, false, true, true, true, false, true, false, false, false, false];
    const P2: [bool; 11] = [false, false, false, false, true, false, true, true, true, false, true];
    if size >= 11 {
        for row in 0..size {
            for col in 0..=(size - 11) {
                let mut m1 = true;
                let mut m2 = true;
                for k in 0..11usize {
                    let v = modules[row * size + col + k];
                    m1 &= v == P1[k];
                    m2 &= v == P2[k];
                }
                if m1 || m2 {
                    penalty += 40;
                }
            }
        }
        for col in 0..size {
            for row in 0..=(size - 11) {
                let mut m1 = true;
                let mut m2 = true;
                for k in 0..11usize {
                    let v = modules[(row + k) * size + col];
                    m1 &= v == P1[k];
                    m2 &= v == P2[k];
                }
                if m1 || m2 {
                    penalty += 40;
                }
            }
        }
    }

    // Rule 4: balance of dark vs light modules.
    let dark_count = modules.iter().filter(|&&m| m).count() as f64;
    let total = (size * size) as f64;
    let percent = dark_count * 100.0 / total;
    let k = ((percent - 50.0).abs() / 5.0).floor() as u32;
    penalty += k * 10;

    penalty
}
