// Ported from jay3-yy/BiliPai (DanmakuRepository.kt, DanmakuMaskRepository.kt)
// Licensed under GNU General Public License v3.0 (GPL-3.0).

use lan_zig_ffi::{DanmakuInput, MaskFormat};
use reqwest::header::{CONTENT_LENGTH, ORIGIN, REFERER};
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

use crate::error::CoreError;
use crate::http::{is_bilibili_domain, BiliHttpClient, RequestHeaderProfile, BILIBILI_ORIGIN, BILIBILI_REFERER};
use crate::session::AccountPurpose;

pub const MAX_DANMAKU_XML_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_MASK_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct ParsedDanmaku {
    pub id: u64,
    pub time_ms: u32,
    pub mode: u8,
    pub font_size: f32,
    pub color_rgb: u32,
    pub send_ts: i64,
    pub pool: u8,
    pub sender_hash: String,
    pub weight: u8,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DanmakuWebViewMeta {
    pub count: u64,
    pub mask_url: Option<String>,
    pub mask_format: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DanmakuMaskAsset {
    pub url: String,
    pub format: MaskFormat,
    pub bytes: Vec<u8>,
}

#[derive(Clone)]
pub struct DanmakuClient {
    http: BiliHttpClient,
}

impl DanmakuClient {
    pub fn new(http: BiliHttpClient) -> Self {
        Self { http }
    }

    pub async fn fetch_danmaku_list(&self, cid: u64) -> Result<Vec<ParsedDanmaku>, CoreError> {
        let url = format!("{}/x/v1/dm/list.so?oid={cid}", self.http.config().api_base);
        let (resp, _) = self
            .http
            .send_for_purpose(
                Method::GET,
                &url,
                AccountPurpose::Playback,
                RequestHeaderProfile::WebApi,
                None,
                false,
            )
            .await?;
        let resp = resp.error_for_status()?;
        let raw = resp.bytes().await?;
        let xml_bytes = decode_danmaku_payload(&raw)?;
        let xml = String::from_utf8(xml_bytes)
            .map_err(|err| CoreError::Danmaku(format!("invalid UTF-8 danmaku XML: {err}")))?;
        Ok(parse_danmaku_xml(&xml))
    }

    pub async fn fetch_web_view_meta(
        &self,
        aid: u64,
        cid: u64,
    ) -> Result<DanmakuWebViewMeta, CoreError> {
        let url = format!(
            "{}/x/v2/dm/web/view?type=1&oid={cid}&pid={aid}",
            self.http.config().api_base
        );
        let (resp, _) = self
            .http
            .send_for_purpose(
                Method::GET,
                &url,
                AccountPurpose::Playback,
                RequestHeaderProfile::WebApi,
                None,
                false,
            )
            .await?;
        let resp = resp.error_for_status()?;
        let bytes = resp.bytes().await?;
        Ok(parse_web_view_meta(&bytes))
    }

    pub async fn download_mask_bytes(
        &self,
        url: &str,
        format: MaskFormat,
    ) -> Result<DanmakuMaskAsset, CoreError> {
        let normalized = normalize_mask_url(url);
        let parsed = Url::parse(&normalized).map_err(|err| CoreError::InvalidUrl(err.to_string()))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(CoreError::InvalidUrl(format!(
                "unsupported mask URL scheme: {}",
                parsed.scheme()
            )));
        }

        let mut req = self.http.reqwest_client().get(parsed.as_str());
        if parsed.host_str().is_some_and(is_bilibili_domain) {
            req = req
                .header(REFERER, BILIBILI_REFERER)
                .header(ORIGIN, BILIBILI_ORIGIN);
        }

        let mut resp = req.send().await?.error_for_status()?;
        if let Some(len) = resp
            .headers()
            .get(CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<usize>().ok())
            .filter(|&len| len > MAX_MASK_BYTES)
        {
            return Err(CoreError::Danmaku(format!(
                "mask file size {len} exceeds limit of {MAX_MASK_BYTES} bytes"
            )));
        }

        let mut out = Vec::new();
        while let Some(chunk) = resp.chunk().await? {
            if out.len().saturating_add(chunk.len()) > MAX_MASK_BYTES {
                return Err(CoreError::Danmaku(format!(
                    "mask payload exceeds limit of {MAX_MASK_BYTES} bytes"
                )));
            }
            out.extend_from_slice(&chunk);
        }

        Ok(DanmakuMaskAsset {
            url: normalized,
            format,
            bytes: out,
        })
    }

    pub async fn fetch_mask_for_video(
        &self,
        aid: u64,
        cid: u64,
    ) -> Result<Option<DanmakuMaskAsset>, CoreError> {
        let meta = self.fetch_web_view_meta(aid, cid).await?;
        let Some(mask_url) = meta.mask_url else {
            return Ok(None);
        };
        let format = infer_mask_format(&mask_url, meta.mask_format.as_deref());
        let asset = self.download_mask_bytes(&mask_url, format).await?;
        Ok(Some(asset))
    }
}

pub fn decode_danmaku_payload(raw: &[u8]) -> Result<Vec<u8>, CoreError> {
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    let trimmed = raw.iter().copied().find(|b| !b.is_ascii_whitespace());
    if trimmed == Some(b'<') {
        if raw.len() > MAX_DANMAKU_XML_BYTES {
            return Err(CoreError::Danmaku("danmaku XML exceeds size limit".to_string()));
        }
        return Ok(raw.to_vec());
    }
    if raw.len() >= 10 && raw[0] == 0x1F && raw[1] == 0x8B {
        return decompress_gzip(raw, MAX_DANMAKU_XML_BYTES);
    }
    if raw.len() >= 6 && raw[0] == 0x78 && ((u16::from(raw[0]) << 8 | u16::from(raw[1])).is_multiple_of(31)) {
        return decompress_zlib(raw, MAX_DANMAKU_XML_BYTES);
    }
    inflate_raw_deflate(raw, MAX_DANMAKU_XML_BYTES)
}

pub fn parse_danmaku_xml(xml: &str) -> Vec<ParsedDanmaku> {
    let mut items = Vec::new();
    let mut cursor = xml;
    let mut fallback_id = 1u64;

    while let Some(start_idx) = cursor.find("<d ") {
        let after_tag = &cursor[start_idx + 3..];
        let Some(tag_end) = after_tag.find('>') else {
            break;
        };
        let attrs = &after_tag[..tag_end];
        let content_start = &after_tag[tag_end + 1..];
        let Some(close_idx) = content_start.find("</d>") else {
            break;
        };
        let raw_text = &content_start[..close_idx];
        cursor = &content_start[close_idx + 4..];

        let Some(p_attr) = extract_attr_value(attrs, "p") else {
            continue;
        };
        let fields: Vec<&str> = p_attr.split(',').collect();
        if fields.len() < 4 {
            continue;
        }

        let time_secs = fields[0].trim().parse::<f64>().unwrap_or(0.0);
        if !time_secs.is_finite() || time_secs < 0.0 {
            continue;
        }
        let time_ms = (time_secs * 1000.0).round().min(f64::from(u32::MAX)) as u32;
        let mode = fields[1].trim().parse::<u8>().unwrap_or(1);
        let font_size = fields[2].trim().parse::<f32>().unwrap_or(25.0).max(8.0);
        let color_rgb = fields[3].trim().parse::<u32>().unwrap_or(0xFF_FF_FF) & 0x00FF_FFFF;
        let send_ts = fields
            .get(4)
            .and_then(|s| s.trim().parse::<i64>().ok())
            .unwrap_or(0);
        let pool = fields
            .get(5)
            .and_then(|s| s.trim().parse::<u8>().ok())
            .unwrap_or(0);
        let sender_hash = fields.get(6).map_or("", |s| s.trim()).to_string();
        let id = fields
            .get(7)
            .and_then(|s| s.trim().parse::<u64>().ok())
            .filter(|&v| v > 0)
            .unwrap_or_else(|| {
                let assigned = fallback_id;
                fallback_id = fallback_id.saturating_add(1);
                assigned
            });
        let weight = fields
            .get(8)
            .and_then(|s| s.trim().parse::<u8>().ok())
            .unwrap_or(5);

        let text = unescape_xml_entities(raw_text);
        if text.trim().is_empty() {
            continue;
        }

        items.push(ParsedDanmaku {
            id,
            time_ms,
            mode,
            font_size,
            color_rgb,
            send_ts,
            pool,
            sender_hash,
            weight,
            text,
        });
    }

    items.sort_by_key(|item| (item.time_ms, item.id));
    items
}

pub fn to_zig_danmaku_inputs(items: &[ParsedDanmaku], font_px_scale: f32) -> Vec<DanmakuInput> {
    let safe_scale = if font_px_scale.is_finite() && font_px_scale > 0.0 {
        font_px_scale
    } else {
        1.0
    };
    items
        .iter()
        .map(|item| {
            let font_px = (item.font_size * safe_scale).max(1.0);
            let measured_width = estimate_text_width_px(&item.text, font_px);
            let duration_ms = match item.mode {
                4 | 5 => 4_000,
                _ => 6_000,
            };
            DanmakuInput {
                id: item.id,
                start_ms: item.time_ms,
                duration_ms,
                mode: item.mode,
                weight: item.weight,
                color_rgb: item.color_rgb,
                font_px,
                measured_width,
            }
        })
        .collect()
}

pub fn unescape_xml_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after_amp = &rest[amp_idx + 1..];
        let Some(semi_idx) = after_amp.find(';') else {
            out.push('&');
            rest = after_amp;
            continue;
        };
        let entity = &after_amp[..semi_idx];
        let decoded = match entity {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "amp" => Some('&'),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                u32::from_str_radix(&entity[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
            }
            _ if entity.starts_with('#') => entity[1..]
                .parse::<u32>()
                .ok()
                .and_then(char::from_u32),
            _ => None,
        };
        if let Some(ch) = decoded {
            out.push(ch);
            rest = &after_amp[semi_idx + 1..];
        } else {
            out.push('&');
            rest = after_amp;
        }
    }
    out.push_str(rest);
    out
}

fn estimate_text_width_px(text: &str, font_px: f32) -> f32 {
    let units: f32 = text
        .chars()
        .map(|ch| if ch.is_ascii() { 0.58 } else { 1.0 })
        .sum();
    (units * font_px).max(font_px)
}

fn extract_attr_value<'a>(attrs: &'a str, name: &str) -> Option<&'a str> {
    let pattern_dq = format!("{name}=\"");
    if let Some(pos) = attrs.find(&pattern_dq) {
        let rest = &attrs[pos + pattern_dq.len()..];
        let end = rest.find('"')?;
        return Some(&rest[..end]);
    }
    let pattern_sq = format!("{name}='");
    if let Some(pos) = attrs.find(&pattern_sq) {
        let rest = &attrs[pos + pattern_sq.len()..];
        let end = rest.find('\'')?;
        return Some(&rest[..end]);
    }
    None
}

fn normalize_mask_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("http://") {
        if rest.starts_with("127.0.0.1")
            || rest.starts_with("localhost")
            || rest.starts_with("[::1]")
        {
            trimmed.to_string()
        } else {
            format!("https://{rest}")
        }
    } else if trimmed.starts_with("//") {
        format!("https:{trimmed}")
    } else {
        trimmed.to_string()
    }
}

fn infer_mask_format(url: &str, hint: Option<&str>) -> MaskFormat {
    let lower_hint = hint.unwrap_or("").to_ascii_lowercase();
    let lower_url = url.to_ascii_lowercase();
    if lower_hint.contains("mob") || lower_url.contains(".mobmask") {
        MaskFormat::MobMask
    } else {
        MaskFormat::WebMask
    }
}

fn parse_web_view_meta(bytes: &[u8]) -> DanmakuWebViewMeta {
    let looks_json = bytes.iter().copied().find(|b| !b.is_ascii_whitespace()) == Some(b'{');
    if let Some(json) = looks_json
        .then(|| serde_json::from_slice::<Value>(bytes).ok())
        .flatten()
    {
        let count = json
            .pointer("/data/count")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let web_url = json
            .pointer("/data/dm_mask/web_mask")
            .or_else(|| json.pointer("/data/dm_mask/url"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let mob_url = json
            .pointer("/data/dm_mask/mob_mask")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if let Some(url) = web_url {
            return DanmakuWebViewMeta {
                count,
                mask_url: Some(normalize_mask_url(url)),
                mask_format: Some("webmask".to_string()),
            };
        }
        if let Some(url) = mob_url {
            return DanmakuWebViewMeta {
                count,
                mask_url: Some(normalize_mask_url(url)),
                mask_format: Some("mobmask".to_string()),
            };
        }
        return DanmakuWebViewMeta {
            count,
            mask_url: None,
            mask_format: None,
        };
    }

    // Fallback scan for .webmask / .mobmask URLs embedded inside binary protobuf responses.
    let lossy = String::from_utf8_lossy(bytes);
    if let Some(found) = extract_mask_url_from_text(&lossy, ".webmask") {
        return DanmakuWebViewMeta {
            count: 0,
            mask_url: Some(normalize_mask_url(&found)),
            mask_format: Some("webmask".to_string()),
        };
    }
    if let Some(found) = extract_mask_url_from_text(&lossy, ".mobmask") {
        return DanmakuWebViewMeta {
            count: 0,
            mask_url: Some(normalize_mask_url(&found)),
            mask_format: Some("mobmask".to_string()),
        };
    }
    DanmakuWebViewMeta {
        count: 0,
        mask_url: None,
        mask_format: None,
    }
}

fn extract_mask_url_from_text(text: &str, ext: &str) -> Option<String> {
    let ext_pos = text.find(ext)?;
    let prefix = &text[..ext_pos];
    let start = prefix
        .rfind("https://")
        .or_else(|| prefix.rfind("http://"))
        .or_else(|| prefix.rfind("//"))?;
    let tail = &text[start..];
    let end = tail
        .find(|c: char| !(c.is_ascii_graphic()) || matches!(c, '"' | '\'' | '<' | '>'))
        .unwrap_or(tail.len());
    let candidate = &tail[..end];
    if candidate.contains(ext) {
        Some(candidate.to_string())
    } else {
        None
    }
}

// ---------------- Pure-Rust RFC 1951 DEFLATE / Zlib / Gzip Decoder ----------------

const MAX_HUFF_BITS: usize = 15;
const CODE_LEN_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];
const LEN_BASE: [usize; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEN_EXTRA: [u32; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [usize; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u32; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    buf: u64,
    bits: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            buf: 0,
            bits: 0,
        }
    }

    fn ensure(&mut self, count: u32) -> Result<(), CoreError> {
        while self.bits < count {
            let Some(&byte) = self.data.get(self.pos) else {
                return Err(CoreError::Danmaku("unexpected end of deflate stream".to_string()));
            };
            self.buf |= u64::from(byte) << self.bits;
            self.bits += 8;
            self.pos += 1;
        }
        Ok(())
    }

    fn read_bits(&mut self, count: u32) -> Result<u32, CoreError> {
        if count == 0 {
            return Ok(0);
        }
        self.ensure(count)?;
        let mask = (1u64 << count) - 1;
        let val = (self.buf & mask) as u32;
        self.buf >>= count;
        self.bits -= count;
        Ok(val)
    }

    fn align_byte(&mut self) {
        let drop_bits = self.bits % 8;
        self.buf >>= drop_bits;
        self.bits -= drop_bits;
    }

    fn read_bytes(&mut self, count: usize) -> Result<Vec<u8>, CoreError> {
        self.align_byte();
        let mut out = Vec::with_capacity(count);
        for _ in 0..count {
            out.push(self.read_bits(8)? as u8);
        }
        Ok(out)
    }
}

struct HuffmanTable {
    counts: [u32; MAX_HUFF_BITS + 1],
    first_code: [u32; MAX_HUFF_BITS + 1],
    first_sym: [u32; MAX_HUFF_BITS + 1],
    symbols: Vec<u16>,
}

impl HuffmanTable {
    fn build(lengths: &[u8]) -> Result<Self, CoreError> {
        let mut counts = [0u32; MAX_HUFF_BITS + 1];
        for &len in lengths {
            if usize::from(len) > MAX_HUFF_BITS {
                return Err(CoreError::Danmaku("Huffman code length > 15".to_string()));
            }
            if len > 0 {
                counts[usize::from(len)] += 1;
            }
        }

        let mut first_code = [0u32; MAX_HUFF_BITS + 1];
        let mut first_sym = [0u32; MAX_HUFF_BITS + 1];
        let mut code = 0u32;
        let mut sym_offset = 0u32;
        for bits in 1..=MAX_HUFF_BITS {
            code = (code + counts[bits - 1]) << 1;
            if code + counts[bits] > (1u32 << bits) {
                return Err(CoreError::Danmaku("oversubscribed Huffman tree".to_string()));
            }
            first_code[bits] = code;
            first_sym[bits] = sym_offset;
            sym_offset += counts[bits];
        }

        let mut offsets = first_sym;
        let mut symbols = vec![0u16; sym_offset as usize];
        for (sym, &len) in lengths.iter().enumerate() {
            if len > 0 {
                let b = usize::from(len);
                let idx = offsets[b] as usize;
                symbols[idx] = sym as u16;
                offsets[b] += 1;
            }
        }

        Ok(Self {
            counts,
            first_code,
            first_sym,
            symbols,
        })
    }

    fn decode(&self, br: &mut BitReader<'_>) -> Result<u16, CoreError> {
        let mut code = 0u32;
        for bits in 1..=MAX_HUFF_BITS {
            code = (code << 1) | br.read_bits(1)?;
            let count = self.counts[bits];
            let first = self.first_code[bits];
            if count > 0 && code >= first && (code - first) < count {
                let idx = (self.first_sym[bits] + (code - first)) as usize;
                return Ok(self.symbols[idx]);
            }
        }
        Err(CoreError::Danmaku("invalid Huffman symbol".to_string()))
    }
}

fn fixed_huffman_tables() -> Result<(HuffmanTable, HuffmanTable), CoreError> {
    let mut litlen = [0u8; 288];
    for len in &mut litlen[0..=143] {
        *len = 8;
    }
    for len in &mut litlen[144..=255] {
        *len = 9;
    }
    for len in &mut litlen[256..=279] {
        *len = 7;
    }
    for len in &mut litlen[280..=287] {
        *len = 8;
    }
    let dist = [5u8; 32];
    Ok((HuffmanTable::build(&litlen)?, HuffmanTable::build(&dist)?))
}

fn dynamic_huffman_tables(br: &mut BitReader<'_>) -> Result<(HuffmanTable, HuffmanTable), CoreError> {
    let hlit = br.read_bits(5)? as usize + 257;
    let hdist = br.read_bits(5)? as usize + 1;
    let hclen = br.read_bits(4)? as usize + 4;
    if hlit > 286 || hdist > 30 {
        return Err(CoreError::Danmaku("invalid dynamic Huffman counts".to_string()));
    }

    let mut code_len_lens = [0u8; 19];
    for &idx in CODE_LEN_ORDER.iter().take(hclen) {
        code_len_lens[idx] = br.read_bits(3)? as u8;
    }
    let code_len_table = HuffmanTable::build(&code_len_lens)?;

    let total = hlit + hdist;
    let mut lengths = Vec::with_capacity(total);
    while lengths.len() < total {
        let sym = code_len_table.decode(br)?;
        match sym {
            0..=15 => lengths.push(sym as u8),
            16 => {
                let Some(&prev) = lengths.last() else {
                    return Err(CoreError::Danmaku("repeat code with no previous length".to_string()));
                };
                let repeat = br.read_bits(2)? as usize + 3;
                for _ in 0..repeat {
                    if lengths.len() >= total {
                        return Err(CoreError::Danmaku("Huffman length overflow".to_string()));
                    }
                    lengths.push(prev);
                }
            }
            17 => {
                let repeat = br.read_bits(3)? as usize + 3;
                for _ in 0..repeat {
                    if lengths.len() >= total {
                        return Err(CoreError::Danmaku("Huffman length overflow".to_string()));
                    }
                    lengths.push(0);
                }
            }
            18 => {
                let repeat = br.read_bits(7)? as usize + 11;
                for _ in 0..repeat {
                    if lengths.len() >= total {
                        return Err(CoreError::Danmaku("Huffman length overflow".to_string()));
                    }
                    lengths.push(0);
                }
            }
            _ => return Err(CoreError::Danmaku("invalid code-length symbol".to_string())),
        }
    }

    Ok((
        HuffmanTable::build(&lengths[..hlit])?,
        HuffmanTable::build(&lengths[hlit..])?,
    ))
}

pub fn inflate_raw_deflate(input: &[u8], max_output_bytes: usize) -> Result<Vec<u8>, CoreError> {
    let mut br = BitReader::new(input);
    let mut out = Vec::new();

    loop {
        let bfinal = br.read_bits(1)?;
        let btype = br.read_bits(2)?;
        match btype {
            0 => {
                let hdr = br.read_bytes(4)?;
                let len = u16::from_le_bytes([hdr[0], hdr[1]]);
                let nlen = u16::from_le_bytes([hdr[2], hdr[3]]);
                if len != !nlen {
                    return Err(CoreError::Danmaku("stored deflate block length mismatch".to_string()));
                }
                let len_usize = usize::from(len);
                if out.len().saturating_add(len_usize) > max_output_bytes {
                    return Err(CoreError::Danmaku("inflated danmaku exceeds size limit".to_string()));
                }
                let block = br.read_bytes(len_usize)?;
                out.extend_from_slice(&block);
            }
            1 | 2 => {
                let (litlen, dist) = if btype == 1 {
                    fixed_huffman_tables()?
                } else {
                    dynamic_huffman_tables(&mut br)?
                };
                loop {
                    let sym = litlen.decode(&mut br)? as usize;
                    if sym < 256 {
                        if out.len() >= max_output_bytes {
                            return Err(CoreError::Danmaku("inflated danmaku exceeds size limit".to_string()));
                        }
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else if sym <= 285 {
                        let lidx = sym - 257;
                        let length = LEN_BASE[lidx] + br.read_bits(LEN_EXTRA[lidx])? as usize;
                        let dsym = dist.decode(&mut br)? as usize;
                        if dsym >= DIST_BASE.len() {
                            return Err(CoreError::Danmaku("invalid deflate distance symbol".to_string()));
                        }
                        let distance = DIST_BASE[dsym] + br.read_bits(DIST_EXTRA[dsym])? as usize;
                        if distance == 0 || distance > out.len() {
                            return Err(CoreError::Danmaku("deflate distance out of bounds".to_string()));
                        }
                        if out.len().saturating_add(length) > max_output_bytes {
                            return Err(CoreError::Danmaku("inflated danmaku exceeds size limit".to_string()));
                        }
                        for _ in 0..length {
                            let byte = out[out.len() - distance];
                            out.push(byte);
                        }
                    } else {
                        return Err(CoreError::Danmaku("invalid deflate literal/length symbol".to_string()));
                    }
                }
            }
            _ => return Err(CoreError::Danmaku("reserved deflate block type".to_string())),
        }

        if bfinal != 0 {
            break;
        }
    }

    Ok(out)
}

fn decompress_zlib(input: &[u8], max_output_bytes: usize) -> Result<Vec<u8>, CoreError> {
    if input.len() < 6 {
        return Err(CoreError::Danmaku("zlib stream too short".to_string()));
    }
    let flg = input[1];
    let offset = if (flg & 0x20) != 0 { 6 } else { 2 };
    if offset >= input.len() - 4 {
        return Err(CoreError::Danmaku("zlib header truncated".to_string()));
    }
    inflate_raw_deflate(&input[offset..input.len() - 4], max_output_bytes)
}

fn decompress_gzip(input: &[u8], max_output_bytes: usize) -> Result<Vec<u8>, CoreError> {
    if input.len() < 18 || input[0] != 0x1F || input[1] != 0x8B || input[2] != 8 {
        return Err(CoreError::Danmaku("invalid gzip header".to_string()));
    }
    let flags = input[3];
    let mut pos = 10usize;
    if (flags & 0x04) != 0 {
        if pos + 2 > input.len() {
            return Err(CoreError::Danmaku("truncated gzip FEXTRA".to_string()));
        }
        let xlen = u16::from_le_bytes([input[pos], input[pos + 1]]) as usize;
        pos = pos.saturating_add(2 + xlen);
    }
    if (flags & 0x08) != 0 {
        while pos < input.len() && input[pos] != 0 {
            pos += 1;
        }
        pos += 1;
    }
    if (flags & 0x10) != 0 {
        while pos < input.len() && input[pos] != 0 {
            pos += 1;
        }
        pos += 1;
    }
    if (flags & 0x02) != 0 {
        pos = pos.saturating_add(2);
    }
    if pos >= input.len().saturating_sub(8) {
        return Err(CoreError::Danmaku("truncated gzip payload".to_string()));
    }
    inflate_raw_deflate(&input[pos..input.len() - 8], max_output_bytes)
}
