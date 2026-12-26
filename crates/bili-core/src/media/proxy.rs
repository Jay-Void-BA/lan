use std::collections::HashMap;
use std::fmt::Write as _;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use lan_zig_ffi::{MediaRingBuffer, RingStats};
use rand::rngs::OsRng;
use rand::RngCore;
use reqwest::header::{CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, ORIGIN, RANGE, REFERER};
use reqwest::Method;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{watch, Mutex, RwLock};
use tokio::task::JoinHandle;
use url::Url;

use crate::error::CoreError;
use crate::http::headers::{is_bilibili_domain, BILIBILI_ORIGIN, BILIBILI_REFERER};

pub const DEFAULT_RING_CAPACITY_BYTES: usize = 4 * 1024 * 1024;
const MAX_REQUEST_HEADER_BYTES: usize = 16 * 1024;

#[derive(Clone, Copy, Debug)]
pub struct HlsVariant<'a> {
    pub bandwidth: u64,
    pub width: u32,
    pub height: u32,
    pub codecs: &'a str,
    pub playlist_url: &'a str,
    pub audio_group: Option<&'a str>,
}

#[derive(Clone, Copy, Debug)]
pub struct HlsAudioRendition<'a> {
    pub group_id: &'a str,
    pub name: &'a str,
    pub language: &'a str,
    pub playlist_url: &'a str,
    pub is_default: bool,
}

pub fn generate_ios_fmp4_hls_master(
    variants: &[HlsVariant<'_>],
    audio_renditions: &[HlsAudioRendition<'_>],
) -> String {
    let mut out = String::from("#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-INDEPENDENT-SEGMENTS\n");
    for audio in audio_renditions {
        let default_flag = if audio.is_default { "YES" } else { "NO" };
        let _ = writeln!(
            out,
            "#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"{}\",NAME=\"{}\",LANGUAGE=\"{}\",DEFAULT={default_flag},AUTOSELECT={default_flag},URI=\"{}\"",
            audio.group_id, audio.name, audio.language, audio.playlist_url
        );
    }
    for variant in variants {
        let _ = write!(
            out,
            "#EXT-X-STREAM-INF:BANDWIDTH={},RESOLUTION={}x{},CODECS=\"{}\"",
            variant.bandwidth, variant.width, variant.height, variant.codecs
        );
        if let Some(audio_group) = variant.audio_group {
            let _ = write!(out, ",AUDIO=\"{audio_group}\"");
        }
        let _ = writeln!(out, "\n{}", variant.playlist_url);
    }
    out
}

pub fn generate_ios_fmp4_hls_media(
    stream_url: &str,
    init_range: (u64, u64),
    index_range: (u64, u64),
    total_bytes: Option<u64>,
    duration_secs: f64,
) -> String {
    let safe_duration = if duration_secs.is_finite() && duration_secs > 0.0 {
        duration_secs
    } else {
        1.0
    };
    let target_duration = (safe_duration.ceil() as u64).max(1);
    let init_len = init_range.1.saturating_sub(init_range.0).saturating_add(1);
    let media_start = index_range.1.saturating_add(1);

    let mut out = String::new();
    let _ = writeln!(out, "#EXTM3U");
    let _ = writeln!(out, "#EXT-X-VERSION:7");
    let _ = writeln!(out, "#EXT-X-TARGETDURATION:{target_duration}");
    let _ = writeln!(out, "#EXT-X-MEDIA-SEQUENCE:0");
    let _ = writeln!(out, "#EXT-X-PLAYLIST-TYPE:VOD");
    let _ = writeln!(
        out,
        "#EXT-X-MAP:URI=\"{stream_url}\",BYTERANGE=\"{init_len}@{}\"",
        init_range.0
    );
    let _ = writeln!(out, "#EXTINF:{safe_duration:.3},");
    if let Some(total) = total_bytes.filter(|&t| t > media_start) {
        let seg_len = total.saturating_sub(media_start);
        let _ = writeln!(out, "#EXT-X-BYTERANGE:{seg_len}@{media_start}");
    }
    let _ = writeln!(out, "{stream_url}");
    let _ = writeln!(out, "#EXT-X-ENDLIST");
    out
}

#[derive(Clone)]
struct RegisteredStream {
    upstream_url: String,
    backup_urls: Vec<String>,
    content_type: String,
    send_bilibili_referer: bool,
    ring: Arc<Mutex<MediaRingBuffer>>,
    total_len: Arc<AtomicU64>,
}

#[derive(Clone)]
struct ProxyState {
    client: reqwest::Client,
    token: String,
    ring_capacity: usize,
    streams: Arc<RwLock<HashMap<String, RegisteredStream>>>,
}

pub struct LoopbackProxy {
    addr: SocketAddr,
    state: ProxyState,
    shutdown_tx: Option<watch::Sender<bool>>,
    task_handle: Option<JoinHandle<()>>,
}

impl LoopbackProxy {
    pub async fn start(client: reqwest::Client) -> Result<Self, CoreError> {
        Self::start_with_ring_capacity(client, DEFAULT_RING_CAPACITY_BYTES).await
    }

    pub async fn start_with_ring_capacity(
        client: reqwest::Client,
        ring_capacity: usize,
    ) -> Result<Self, CoreError> {
        if ring_capacity == 0 {
            return Err(CoreError::Proxy(
                "ring buffer capacity must be positive".to_string(),
            ));
        }

        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|err| CoreError::Proxy(err.to_string()))?;
        let addr = listener
            .local_addr()
            .map_err(|err| CoreError::Proxy(err.to_string()))?;

        let state = ProxyState {
            client,
            token: generate_token_128bit(),
            ring_capacity,
            streams: Arc::new(RwLock::new(HashMap::new())),
        };

        let (shutdown_tx, mut shutdown_rx) = watch::channel(false);
        let loop_state = state.clone();
        let task_handle = tokio::spawn(async move {
            loop {
                tokio::select! {
                    changed = shutdown_rx.changed() => {
                        if changed.is_err() || *shutdown_rx.borrow() {
                            break;
                        }
                    }
                    accepted = listener.accept() => {
                        let Ok((socket, _)) = accepted else {
                            break;
                        };
                        let conn_state = loop_state.clone();
                        tokio::spawn(async move {
                            let _ = handle_connection(socket, conn_state).await;
                        });
                    }
                }
            }
        });

        Ok(Self {
            addr,
            state,
            shutdown_tx: Some(shutdown_tx),
            task_handle: Some(task_handle),
        })
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn token(&self) -> &str {
        &self.state.token
    }

    pub async fn register_stream(
        &self,
        stream_id: &str,
        upstream_url: String,
        backup_urls: Vec<String>,
        content_type: String,
    ) -> Result<String, CoreError> {
        self.register_stream_inner(
            stream_id,
            "stream",
            upstream_url,
            backup_urls,
            content_type,
            false,
        )
        .await
    }

    pub async fn register_stream_with_referer(
        &self,
        stream_id: &str,
        filename: &str,
        upstream_url: String,
        backup_urls: Vec<String>,
        content_type: String,
        send_bilibili_referer: bool,
    ) -> Result<String, CoreError> {
        self.register_stream_inner(
            stream_id,
            filename,
            upstream_url,
            backup_urls,
            content_type,
            send_bilibili_referer,
        )
        .await
    }

    async fn register_stream_inner(
        &self,
        stream_id: &str,
        filename: &str,
        upstream_url: String,
        backup_urls: Vec<String>,
        content_type: String,
        send_bilibili_referer: bool,
    ) -> Result<String, CoreError> {
        validate_path_segment(stream_id, "stream_id")?;
        validate_path_segment(filename, "filename")?;

        let ring = MediaRingBuffer::new(self.state.ring_capacity, 0)
            .map_err(|err| CoreError::Proxy(format!("ring buffer init failed: {err}")))?;
        let registered = RegisteredStream {
            upstream_url,
            backup_urls,
            content_type,
            send_bilibili_referer,
            ring: Arc::new(Mutex::new(ring)),
            total_len: Arc::new(AtomicU64::new(0)),
        };

        self.state
            .streams
            .write()
            .await
            .insert(stream_id.to_string(), registered);

        Ok(format!(
            "http://127.0.0.1:{}/s/{}/{}/{}",
            self.addr.port(),
            self.state.token,
            stream_id,
            filename
        ))
    }

    pub async fn unregister_stream(&self, stream_id: &str) {
        self.state.streams.write().await.remove(stream_id);
    }

    pub async fn stream_ring_stats(&self, stream_id: &str) -> Option<RingStats> {
        let stream = self.state.streams.read().await.get(stream_id).cloned()?;
        let ring = stream.ring.lock().await;
        ring.stats().ok()
    }

    pub async fn shutdown(mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(true);
        }
        if let Some(handle) = self.task_handle.take() {
            let _ = handle.await;
        }
    }
}

impl Drop for LoopbackProxy {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(true);
        }
        if let Some(handle) = self.task_handle.take() {
            handle.abort();
        }
    }
}

struct ParsedRequest {
    method: Method,
    path: String,
    range_header: Option<String>,
}

#[derive(Clone, Copy, Debug)]
struct ByteRange {
    start: u64,
    end: Option<u64>,
}

async fn handle_connection(mut socket: TcpStream, state: ProxyState) -> Result<(), std::io::Error> {
    let req = match read_http_request(&mut socket).await {
        Ok(Some(req)) => req,
        Ok(None) => return Ok(()),
        Err(431) => return write_simple_response(&mut socket, 431, "Header Too Large").await,
        Err(_) => return write_simple_response(&mut socket, 400, "Bad Request").await,
    };

    if req.method != Method::GET && req.method != Method::HEAD {
        return write_simple_response(&mut socket, 405, "Method Not Allowed").await;
    }

    let path_only = req.path.split('?').next().unwrap_or(&req.path);
    let mut segments = path_only.trim_start_matches('/').split('/');
    let prefix = segments.next().unwrap_or("");
    let req_token = segments.next().unwrap_or("");
    let stream_id = segments.next().unwrap_or("");
    let has_rest = segments.next().is_some();

    if prefix != "s"
        || stream_id.is_empty()
        || !has_rest
        || !constant_time_eq(req_token.as_bytes(), state.token.as_bytes())
    {
        return write_simple_response(&mut socket, 403, "Forbidden").await;
    }

    let Some(stream) = state.streams.read().await.get(stream_id).cloned() else {
        return write_simple_response(&mut socket, 404, "Not Found").await;
    };

    let parsed_range = match req.range_header.as_deref() {
        Some(raw) => match parse_range_header(raw) {
            Some(range) => Some(range),
            None => return write_simple_response(&mut socket, 416, "Range Not Satisfiable").await,
        },
        None => None,
    };

    // Serve bounded byte-range hits straight out of Zig MediaRingBuffer.
    if let Some(ByteRange {
        start,
        end: Some(end),
    }) = parsed_range.filter(|_| req.method == Method::GET)
    {
        let cached = try_read_ring_range(&stream, start, end, state.ring_capacity).await;
        if let Some(data) = cached {
            let total = stream.total_len.load(Ordering::Relaxed);
            let total_str = if total > 0 {
                total.to_string()
            } else {
                "*".to_string()
            };
            let header = format!(
                "HTTP/1.1 206 Partial Content\r\nContent-Type: {}\r\nContent-Range: bytes {start}-{end}/{total_str}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nX-Lan-Cache: hit\r\nConnection: close\r\n\r\n",
                stream.content_type,
                data.len()
            );
            socket.write_all(header.as_bytes()).await?;
            socket.write_all(&data).await?;
            socket.flush().await?;
            return Ok(());
        }
    }

    let candidates = std::iter::once(stream.upstream_url.as_str())
        .chain(stream.backup_urls.iter().map(String::as_str));

    let mut upstream_resp = None;
    for candidate in candidates {
        let Ok(parsed_url) = Url::parse(candidate) else {
            continue;
        };
        let mut builder = state.client.request(req.method.clone(), parsed_url.as_str());
        if stream.send_bilibili_referer || parsed_url.host_str().is_some_and(is_bilibili_domain) {
            builder = builder
                .header(REFERER, BILIBILI_REFERER)
                .header(ORIGIN, BILIBILI_ORIGIN);
        }
        if let Some(ref raw_range) = req.range_header {
            builder = builder.header(RANGE, raw_range.as_str());
        }
        match builder.send().await {
            Ok(resp) if !resp.status().is_server_error() => {
                upstream_resp = Some(resp);
                break;
            }
            _ => continue,
        }
    }

    let Some(mut resp) = upstream_resp else {
        return write_simple_response(&mut socket, 502, "Bad Gateway").await;
    };

    let status_code = resp.status().as_u16();
    let content_type = resp
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or(stream.content_type.as_str())
        .to_string();
    let content_range = resp
        .headers()
        .get(CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let content_length = resp
        .headers()
        .get(CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok());

    let mut write_offset = parsed_range.map_or(0, |r| r.start);
    if let Some((start, total)) = content_range
        .as_deref()
        .and_then(parse_content_range_header)
    {
        write_offset = start;
        if let Some(total_len) = total {
            stream.total_len.store(total_len, Ordering::Relaxed);
        }
    } else if let Some(len) = content_length.filter(|_| status_code == 200) {
        stream.total_len.store(len, Ordering::Relaxed);
    }

    let mut header = format!(
        "HTTP/1.1 {status_code} {}\r\nContent-Type: {content_type}\r\nAccept-Ranges: bytes\r\nX-Lan-Cache: miss\r\nConnection: close\r\n",
        status_reason(status_code)
    );
    if let Some(ref cr) = content_range {
        let _ = write!(header, "Content-Range: {cr}\r\n");
    }
    if let Some(len) = content_length {
        let _ = write!(header, "Content-Length: {len}\r\n");
    }
    header.push_str("\r\n");
    socket.write_all(header.as_bytes()).await?;

    if req.method == Method::HEAD {
        socket.flush().await?;
        return Ok(());
    }

    let should_cache = status_code == 200 || status_code == 206;
    loop {
        match resp.chunk().await {
            Ok(Some(chunk)) => {
                if should_cache && !chunk.is_empty() {
                    append_to_ring(&stream.ring, write_offset, &chunk).await;
                    write_offset = write_offset.saturating_add(chunk.len() as u64);
                }
                socket.write_all(&chunk).await?;
            }
            Ok(None) => break,
            Err(_) => return Ok(()),
        }
    }

    socket.flush().await?;
    Ok(())
}

async fn try_read_ring_range(
    stream: &RegisteredStream,
    start: u64,
    end: u64,
    ring_capacity: usize,
) -> Option<Vec<u8>> {
    if end < start {
        return None;
    }
    let len = end.saturating_sub(start).saturating_add(1);
    let len_usize = usize::try_from(len).ok()?;
    if len_usize > ring_capacity {
        return None;
    }

    let ring = stream.ring.lock().await;
    let stats = ring.stats().ok()?;
    if start < stats.start_offset || end >= stats.end_offset {
        return None;
    }

    let mut buf = vec![0u8; len_usize];
    let read = ring.read_at(start, &mut buf).ok()?;
    if read == len_usize {
        Some(buf)
    } else {
        None
    }
}

async fn append_to_ring(ring_lock: &Arc<Mutex<MediaRingBuffer>>, offset: u64, chunk: &[u8]) {
    let mut ring = ring_lock.lock().await;
    let Ok(stats) = ring.stats() else {
        return;
    };
    if offset == stats.end_offset {
        let _ = ring.write(offset, chunk);
    } else if offset < stats.start_offset || offset > stats.end_offset {
        if ring.seek_reset(offset).is_ok() {
            let _ = ring.write(offset, chunk);
        }
    } else if let Some(overlap) = usize::try_from(stats.end_offset.saturating_sub(offset))
        .ok()
        .filter(|&overlap| chunk.len() > overlap)
    {
        let _ = ring.write(stats.end_offset, &chunk[overlap..]);
    }
}

async fn read_http_request(socket: &mut TcpStream) -> Result<Option<ParsedRequest>, u16> {
    let mut buf = Vec::with_capacity(1024);
    let mut temp = [0u8; 1024];

    let header_end = loop {
        let n = socket.read(&mut temp).await.map_err(|_| 400u16)?;
        if n == 0 {
            return Ok(None);
        }
        buf.extend_from_slice(&temp[..n]);
        if let Some(pos) = find_header_end(&buf) {
            break pos;
        }
        if buf.len() > MAX_REQUEST_HEADER_BYTES {
            return Err(431);
        }
    };

    let text = std::str::from_utf8(&buf[..header_end]).map_err(|_| 400u16)?;
    let mut lines = text.split("\r\n");
    let request_line = lines.next().ok_or(400u16)?;
    let mut parts = request_line.split_whitespace();
    let method_str = parts.next().ok_or(400u16)?;
    let path = parts.next().ok_or(400u16)?.to_string();
    let _version = parts.next().ok_or(400u16)?;

    let method = Method::from_bytes(method_str.as_bytes()).map_err(|_| 400u16)?;
    let mut range_header = None;
    for line in lines {
        if let Some((_, value)) = line
            .split_once(':')
            .filter(|(name, _)| name.trim().eq_ignore_ascii_case("range"))
        {
            range_header = Some(value.trim().to_string());
        }
    }

    Ok(Some(ParsedRequest {
        method,
        path,
        range_header,
    }))
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|window| window == b"\r\n\r\n")
}

fn parse_range_header(raw: &str) -> Option<ByteRange> {
    let trimmed = raw.trim();
    let spec = trimmed
        .strip_prefix("bytes=")
        .or_else(|| trimmed.strip_prefix("BYTES="))?;
    if spec.contains(',') {
        return None;
    }
    let (start_str, end_str) = spec.split_once('-')?;
    let start = start_str.trim().parse::<u64>().ok()?;
    let end = if end_str.trim().is_empty() {
        None
    } else {
        let parsed = end_str.trim().parse::<u64>().ok()?;
        if parsed < start {
            return None;
        }
        Some(parsed)
    };
    Some(ByteRange { start, end })
}

fn parse_content_range_header(raw: &str) -> Option<(u64, Option<u64>)> {
    let rest = raw.trim().strip_prefix("bytes ")?;
    let (range_part, total_part) = rest.split_once('/')?;
    let (start_str, _end_str) = range_part.split_once('-')?;
    let start = start_str.trim().parse::<u64>().ok()?;
    let total = if total_part.trim() == "*" {
        None
    } else {
        total_part.trim().parse::<u64>().ok()
    };
    Some((start, total))
}

async fn write_simple_response(
    socket: &mut TcpStream,
    status: u16,
    body: &str,
) -> Result<(), std::io::Error> {
    let resp = format!(
        "HTTP/1.1 {status} {}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        status_reason(status),
        body.len()
    );
    socket.write_all(resp.as_bytes()).await?;
    socket.flush().await
}

fn status_reason(code: u16) -> &'static str {
    match code {
        200 => "OK",
        206 => "Partial Content",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        416 => "Range Not Satisfiable",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        504 => "Gateway Timeout",
        _ => "",
    }
}

fn generate_token_128bit() -> String {
    let mut bytes = [0u8; 16];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&lhs, &rhs) in a.iter().zip(b.iter()) {
        diff |= lhs ^ rhs;
    }
    diff == 0
}

fn validate_path_segment(segment: &str, label: &str) -> Result<(), CoreError> {
    if segment.is_empty()
        || segment == "."
        || segment == ".."
        || !segment
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(CoreError::Proxy(format!("invalid {label}: {segment}")));
    }
    Ok(())
}
