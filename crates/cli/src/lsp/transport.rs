//! Bound input before allocation and keep malformed JSON inside its own frame.
use crossbeam_channel::{Receiver, bounded};
use lsp_server::{ErrorCode, Notification, Request, Response};
use rattle_tools_host::MAX_INPUT_BYTES;
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{self, BufRead, Read, Write};
use std::thread;

const MAX_HEADERS: u64 = 8192;
// A byte of source can expand to six bytes in a JSON string escape.
const MAX_BODY: usize = 6 * MAX_INPUT_BYTES + 1024 * 1024;

pub(super) enum Incoming {
    Request(Request),
    Response(Response),
    Notification(Notification),
    Invalid(ErrorCode),
}

pub(super) struct Transport<W> {
    pub input: Receiver<io::Result<Incoming>>,
    pub output: W,
}

pub(super) fn stdio() -> io::Result<Transport<impl Write>> {
    let output = crate::output()?;
    // One blocked reader can hold one frame. It has no access to the session.
    // Exit must not join it while an editor still holds stdin open.
    let (writer, input) = bounded(0);
    thread::Builder::new()
        .name("lsp-reader".into())
        .spawn(move || {
            let mut reader = io::stdin().lock();
            loop {
                let frame = match read_frame(&mut reader) {
                    Ok(Some(frame)) => frame,
                    Ok(None) => break,
                    Err(error) => {
                        let _ = writer.send(Err(error));
                        break;
                    }
                };
                let message = if frame.utf8 {
                    decode(&frame.data)
                } else {
                    Some(Incoming::Invalid(ErrorCode::ParseError))
                };
                if let Some(message) = message
                    && writer.send(Ok(message)).is_err()
                {
                    break;
                }
            }
        })?;
    Ok(Transport { input, output })
}

fn invalid_frame() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid or oversized LSP frame")
}

struct Frame {
    data: Vec<u8>,
    utf8: bool,
}

fn read_frame(reader: &mut impl BufRead) -> io::Result<Option<Frame>> {
    let mut utf8 = true;
    let mut headers = reader.take(MAX_HEADERS);
    let mut length = None;
    let mut line = Vec::new();
    loop {
        line.clear();
        let n = headers.read_until(b'\n', &mut line)?;
        if n == 0 && headers.limit() == MAX_HEADERS {
            return Ok(None);
        }
        let header = line.strip_suffix(b"\r\n").ok_or_else(invalid_frame)?;
        if header.is_empty() {
            break;
        }
        if !header
            .iter()
            .all(|b| b.is_ascii_graphic() || matches!(b, b' ' | b'\t'))
        {
            return Err(invalid_frame());
        }
        let (key, value) = std::str::from_utf8(header)
            .ok()
            .and_then(|line| line.split_once(':'))
            .ok_or_else(invalid_frame)?;
        if key.is_empty() || !key.bytes().all(|v| v.is_ascii_alphanumeric() || v == b'-') {
            return Err(invalid_frame());
        }
        if key.eq_ignore_ascii_case("Content-Type") {
            for parameter in value.split(';').skip(1) {
                if let Some((name, charset)) = parameter.split_once('=')
                    && name.trim().eq_ignore_ascii_case("charset")
                {
                    let charset = charset.trim().trim_matches('"');
                    utf8 &= charset.eq_ignore_ascii_case("utf-8")
                        || charset.eq_ignore_ascii_case("utf8");
                }
            }
        }
        if key.eq_ignore_ascii_case("Content-Length") {
            let value = value.trim();
            if length.is_some() || !value.bytes().all(|v| v.is_ascii_digit()) {
                return Err(invalid_frame());
            }
            length = Some(value.parse::<usize>().map_err(|_| invalid_frame())?);
        }
    }
    let size = length
        .filter(|n| *n <= MAX_BODY)
        .ok_or_else(invalid_frame)?;
    let mut data = vec![0; size];
    reader.read_exact(&mut data).map_err(|e| {
        if e.kind() == io::ErrorKind::UnexpectedEof {
            invalid_frame()
        } else {
            e
        }
    })?;
    Ok(Some(Frame { data, utf8 }))
}

// serde_json::Value normally keeps the last occurrence of a key. Require
// unique keys throughout, including nested root and document choices.
struct Unique(Value);

impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(Fields).map(Self)
    }
}

struct Fields;

impl<'de> serde::de::Visitor<'de> for Fields {
    type Value = Value;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("JSON with unique object keys")
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut obj = serde_json::Map::new();
        while let Some(key) = map.next_key::<String>()? {
            if obj.contains_key(&key) {
                return Err(serde::de::Error::custom("Duplicate message field"));
            }
            obj.insert(key, map.next_value::<Unique>()?.0);
        }
        Ok(Value::Object(obj))
    }

    fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut list = Vec::new();
        while let Some(Unique(item)) = seq.next_element()? {
            list.push(item)
        }
        Ok(Value::Array(list))
    }

    fn visit_bool<E>(self, v: bool) -> Result<Value, E> {
        Ok(v.into())
    }
    fn visit_str<E>(self, v: &str) -> Result<Value, E> {
        Ok(v.into())
    }
    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_i64<E>(self, v: i64) -> Result<Value, E> {
        Ok(v.into())
    }
    fn visit_u64<E>(self, v: u64) -> Result<Value, E> {
        Ok(v.into())
    }
    fn visit_f64<E>(self, v: f64) -> Result<Value, E> {
        Ok(v.into())
    }
}

fn decode(data: &[u8]) -> Option<Incoming> {
    let invalid = Some(Incoming::Invalid(ErrorCode::InvalidRequest));
    let mut obj = match serde_json::from_slice(data) {
        Ok(Unique(Value::Object(obj))) => obj,
        Ok(_) => return invalid,
        Err(e) if e.is_data() => return invalid,
        Err(_) => return Some(Incoming::Invalid(ErrorCode::ParseError)),
    };
    if obj.contains_key("result") || obj.contains_key("error") {
        // Never answer a response, even one with an invalid envelope.
        if obj.contains_key("method") {
            return invalid;
        }
        if obj.get("jsonrpc").and_then(Value::as_str) != Some("2.0")
            || obj.contains_key("params")
            // Serde also accepts a struct's fields as a positional array.
            || obj.get("error").is_some_and(|e| !e.is_object() || obj.contains_key("result"))
        {
            return None;
        }
        return serde_json::from_value(Value::Object(obj))
            .ok()
            .map(Incoming::Response);
    }
    if obj.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return invalid;
    }
    let Some(Value::String(method)) = obj.remove("method") else {
        return invalid;
    };
    let params = obj.remove("params").unwrap_or(Value::Null);
    // A null ID is present and invalid. Only an absent ID means notification.
    match obj.remove("id") {
        None => Some(Incoming::Notification(Notification { method, params })),
        Some(raw) => match serde_json::from_value(raw) {
            Ok(id) => Some(Incoming::Request(Request { id, method, params })),
            Err(_) => invalid,
        },
    }
}

// lsp_server::Response requires a concrete ID. A malformed envelope has none.
pub(super) fn reject(out: &mut impl Write, code: ErrorCode) -> io::Result<()> {
    let message = if matches!(code, ErrorCode::ParseError) {
        "Parse error"
    } else {
        "Invalid request"
    };
    let data = serde_json::to_vec(
        &json!({"jsonrpc":"2.0","id":null,"error":{"code":code as i32,"message":message}}),
    )?;
    write!(out, "Content-Length: {}\r\n\r\n", data.len())?;
    out.write_all(&data)?;
    out.flush()
}
