//! Lightweight, Pure-Rust HTTP/1.1 Protocol Engine.
//!
//! Provides zero-dependency HTTP parsing, routing, and JSON response generation.

use serde::Serialize;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HttpMethod {
    Get,
    Post,
    Options,
    Head,
    Unknown,
}

impl HttpMethod {
    pub fn from_str(s: &str) -> Self {
        match s {
            "GET" => Self::Get,
            "POST" => Self::Post,
            "OPTIONS" => Self::Options,
            "HEAD" => Self::Head,
            _ => Self::Unknown,
        }
    }
}

#[derive(Clone, Debug)]
pub struct HttpRequest {
    pub method: HttpMethod,
    pub path: String,
    pub query_params: HashMap<String, String>,
    pub headers: HashMap<String, String>,
    pub body: String,
}

impl HttpRequest {
    pub fn parse(stream: &mut TcpStream) -> std::io::Result<Option<Self>> {
        let mut reader = BufReader::new(stream);
        let mut request_line = String::new();

        if reader.read_line(&mut request_line)? == 0 {
            return Ok(None);
        }

        let parts: Vec<&str> = request_line.trim().split_whitespace().collect();
        if parts.len() < 2 {
            return Ok(None);
        }

        let method = HttpMethod::from_str(parts[0]);
        let full_path = parts[1];

        let (path, query_params) = Self::parse_path_and_query(full_path);

        let mut headers = HashMap::new();
        let mut content_length = 0usize;

        loop {
            let mut line = String::new();
            let bytes_read = reader.read_line(&mut line)?;
            if bytes_read == 0 || line == "\r\n" || line == "\n" {
                break;
            }
            if let Some((k, v)) = line.split_once(':') {
                let key = k.trim().to_lowercase();
                let val = v.trim().to_string();
                if key == "content-length" {
                    content_length = val.parse().unwrap_or(0);
                }
                headers.insert(key, val);
            }
        }

        let mut body = String::new();
        if content_length > 0 {
            let mut buffer = vec![0u8; content_length];
            reader.read_exact(&mut buffer)?;
            body = String::from_utf8_lossy(&buffer).into_owned();
        }

        Ok(Some(Self {
            method,
            path,
            query_params,
            headers,
            body,
        }))
    }

    fn parse_path_and_query(full_path: &str) -> (String, HashMap<String, String>) {
        let mut query = HashMap::new();
        if let Some((p, q)) = full_path.split_once('?') {
            for pair in q.split('&') {
                if let Some((k, v)) = pair.split_once('=') {
                    query.insert(k.to_string(), v.to_string());
                } else if !pair.is_empty() {
                    query.insert(pair.to_string(), "".to_string());
                }
            }
            (p.to_string(), query)
        } else {
            (full_path.to_string(), query)
        }
    }
}

#[derive(Clone, Debug)]
pub struct HttpResponse {
    pub status_code: u16,
    pub status_text: String,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    pub fn new(status_code: u16, status_text: impl Into<String>) -> Self {
        let mut headers = HashMap::new();
        headers.insert("Content-Type".into(), "application/json".into());
        headers.insert("Access-Control-Allow-Origin".into(), "*".into());
        headers.insert(
            "Access-Control-Allow-Methods".into(),
            "GET, POST, OPTIONS".into(),
        );
        headers.insert(
            "Access-Control-Allow-Headers".into(),
            "Content-Type, Authorization".into(),
        );
        headers.insert("Server".into(), "diff-photonic-service/1.0".into());

        Self {
            status_code,
            status_text: status_text.into(),
            headers,
            body: Vec::new(),
        }
    }

    pub fn ok_json<T: Serialize>(data: &T) -> Self {
        let mut resp = Self::new(200, "OK");
        let json_bytes = serde_json::to_vec_pretty(data).unwrap_or_default();
        resp.body = json_bytes;
        resp
    }

    pub fn bad_request(message: &str) -> Self {
        let mut resp = Self::new(400, "Bad Request");
        let err_json = serde_json::json!({ "error": message });
        resp.body = serde_json::to_vec(&err_json).unwrap_or_default();
        resp
    }

    pub fn not_found(message: &str) -> Self {
        let mut resp = Self::new(404, "Not Found");
        let err_json = serde_json::json!({ "error": message });
        resp.body = serde_json::to_vec(&err_json).unwrap_or_default();
        resp
    }

    pub fn internal_error(message: &str) -> Self {
        let mut resp = Self::new(500, "Internal Server Error");
        let err_json = serde_json::json!({ "error": message });
        resp.body = serde_json::to_vec(&err_json).unwrap_or_default();
        resp
    }

    pub fn write_to<W: Write>(&self, writer: &mut W) -> std::io::Result<()> {
        let mut out = Vec::with_capacity(256 + self.body.len());
        out.extend_from_slice(format!("HTTP/1.1 {} {}\r\n", self.status_code, self.status_text).as_bytes());

        for (k, v) in &self.headers {
            out.extend_from_slice(format!("{}: {}\r\n", k, v).as_bytes());
        }

        out.extend_from_slice(format!("Content-Length: {}\r\n\r\n", self.body.len()).as_bytes());
        if !self.body.is_empty() {
            out.extend_from_slice(&self.body);
        }

        writer.write_all(&out)?;
        writer.flush()
    }
}
