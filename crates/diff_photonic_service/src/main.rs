//! Standalone daemon and CLI dispatcher entrypoint for Photonic EDA REST Simulation Server.

use diff_photonic_service::{HttpMethod, HttpRequest, PhotonicServiceServer};
use std::collections::HashMap;
use std::env;
use std::io::{self, Read, Write};

fn main() -> std::io::Result<()> {
    let args: Vec<String> = env::args().collect();

    // Check for direct CLI dispatch mode: e.g. `diff_photonic_service --route /api/v1/health`
    if let Some(pos) = args.iter().position(|a| a == "--route") {
        if pos + 1 < args.len() {
            let route = &args[pos + 1];
            let method = if let Some(m_pos) = args.iter().position(|a| a == "--method") {
                match args.get(m_pos + 1).map(|s| s.to_uppercase()).as_deref() {
                    Some("GET") => HttpMethod::Get,
                    Some("POST") => HttpMethod::Post,
                    Some("OPTIONS") => HttpMethod::Options,
                    _ => HttpMethod::Post,
                }
            } else if route.contains("/health") {
                HttpMethod::Get
            } else {
                HttpMethod::Post
            };

            let mut body = String::new();
            if let Some(b_pos) = args.iter().position(|a| a == "--body") {
                if b_pos + 1 < args.len() {
                    body = args[b_pos + 1].clone();
                }
            } else if method != HttpMethod::Get {
                let _ = io::stdin().read_to_string(&mut body);
            }

            let req = HttpRequest {
                method,
                path: route.to_string(),
                query_params: HashMap::new(),
                headers: HashMap::new(),
                body,
            };

            let server = PhotonicServiceServer::new_in_memory();
            let resp = server.dispatch(&req);

            io::stdout().write_all(&resp.body)?;
            io::stdout().flush()?;

            if resp.status_code >= 400 {
                std::process::exit(1);
            }
            return Ok(());
        }
    }

    let host = env::var("HOST").unwrap_or_else(|_| "127.0.0.1".into());
    let port = env::var("PORT").unwrap_or_else(|_| "8080".into());
    let bind_target = format!("{host}:{port}");

    let mut server = PhotonicServiceServer::bind(&bind_target)?;
    let local_addr = server.local_addr();
    println!("PHOTONIC_SERVICE_READY http://{local_addr}");

    server.start()?;

    // Keep main thread alive
    loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}
