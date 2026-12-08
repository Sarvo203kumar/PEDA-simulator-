//! Multi-Threaded Photonic Simulation Service Daemon.
//!
//! Listens on TCP, parses HTTP/1.1 requests, and routes them to solver handlers.

use crate::handlers::*;
use crate::http::{HttpMethod, HttpRequest, HttpResponse};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

/// Photonic EDA REST Simulation Server.
pub struct PhotonicServiceServer {
    listener: Option<TcpListener>,
    addr: SocketAddr,
    is_running: Arc<AtomicBool>,
    worker_handle: Option<JoinHandle<()>>,
}

impl PhotonicServiceServer {
    /// Bind to address (e.g. "127.0.0.1:0" for automatic ephemeral port assignment).
    pub fn bind(addr: &str) -> std::io::Result<Self> {
        init_server_time();
        let listener = TcpListener::bind(addr)?;
        listener.set_nonblocking(true)?;
        let bound_addr = listener.local_addr()?;

        Ok(Self {
            listener: Some(listener),
            addr: bound_addr,
            is_running: Arc::new(AtomicBool::new(false)),
            worker_handle: None,
        })
    }

    /// Construct in-memory dispatcher instance without binding TCP socket.
    pub fn new_in_memory() -> Self {
        init_server_time();
        Self {
            listener: None,
            addr: "127.0.0.1:0".parse().unwrap(),
            is_running: Arc::new(AtomicBool::new(false)),
            worker_handle: None,
        }
    }

    /// Bound local socket address.
    pub fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    /// Direct in-memory request dispatcher (useful for testing and zero-overhead embedded calls).
    pub fn dispatch(&self, req: &HttpRequest) -> HttpResponse {
        match (req.method, req.path.as_str()) {
            (HttpMethod::Options, _) => {
                let mut resp = HttpResponse::new(204, "No Content");
                resp.headers.insert("Allow".into(), "GET, POST, OPTIONS".into());
                resp
            }
            (HttpMethod::Get, "/api/v1/health") | (HttpMethod::Get, "/health") => {
                handle_health(req)
            }
            (HttpMethod::Post, "/api/v1/circuits/compile") => {
                handle_compile(req)
            }
            (HttpMethod::Post, "/api/v1/simulate/wavelength_sweep") => {
                handle_wavelength_sweep(req)
            }
            (HttpMethod::Post, "/api/v1/simulate/monte_carlo") => {
                handle_monte_carlo(req)
            }
            (HttpMethod::Post, "/api/v1/solvers/mode") => {
                handle_mode_solver(req)
            }
            (HttpMethod::Post, "/api/v1/quantum/hom") => {
                handle_hom(req)
            }
            (HttpMethod::Post, "/api/v1/simulate/electro_optic") => {
                handle_electro_optic(req)
            }
            (HttpMethod::Post, "/api/v1/quantum/clements/decompose") => {
                handle_clements_decompose(req)
            }
            (HttpMethod::Post, "/api/v1/quantum/boson_sampling") => {
                handle_boson_sampling(req)
            }
            (HttpMethod::Post, "/api/v1/pdk/synthesize") => {
                handle_pdk_synthesize(req)
            }
            (HttpMethod::Post, "/api/v1/quantum/sources/sfwm_ring") => {
                handle_sfwm_ring(req)
            }
            (HttpMethod::Post, "/api/v1/quantum/gaussian/gbs") => {
                handle_gbs(req)
            }
            (HttpMethod::Post, "/api/v1/quantum/wigner") => {
                handle_wigner(req)
            }
            (HttpMethod::Post, "/api/v1/photon-eda/bridge-eval") => {
                handle_photon_eda_bridge_eval(req)
            }
            (HttpMethod::Post, "/api/v1/photon-eda/signoff") => {
                handle_photon_eda_signoff(req)
            }
            (HttpMethod::Post, "/api/v1/photon-eda/research") => {
                handle_photon_eda_research(req)
            }
            (HttpMethod::Post, "/api/v1/photon-eda/ultra") => {
                handle_photon_eda_ultra(req)
            }
            (HttpMethod::Post, "/api/v1/solvers/eme") => {
                handle_eme(req)
            }
            (HttpMethod::Post, "/api/v1/solvers/fdtd") => {
                handle_fdtd(req)
            }
            (HttpMethod::Post, "/api/v1/solvers/inverse_design") => {
                handle_inverse_design(req)
            }
            (HttpMethod::Post, "/api/v1/quantum/sources/spdc") => {
                handle_spdc(req)
            }
            (HttpMethod::Post, "/api/v1/solvers/bend_compare") => {
                handle_bend_compare(req)
            }
            (HttpMethod::Post, "/api/v1/solvers/robust_splitter") => {
                handle_robust_splitter(req)
            }
            (HttpMethod::Post, "/api/v1/quantum/heralded_wigner") => {
                handle_heralded_wigner(req)
            }
            (HttpMethod::Post, "/api/v1/simulate/kerr_bistability") => {
                handle_kerr_bistability(req)
            }
            _ => HttpResponse::not_found(&format!("No route for {} {}", format!("{:?}", req.method), req.path)),
        }
    }

    /// Start listening in a background thread.
    pub fn start(&mut self) -> std::io::Result<()> {
        let listener = self.listener.take().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::Other, "Server already started or listener taken")
        })?;

        self.is_running.store(true, Ordering::SeqCst);
        let running = Arc::clone(&self.is_running);

        let handle = thread::spawn(move || {
            while running.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((mut stream, _client_addr)) => {
                        let _ = stream.set_nonblocking(false);
                        thread::spawn(move || {
                            Self::handle_connection(&mut stream);
                        });
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(std::time::Duration::from_millis(5));
                    }
                    Err(_) => {
                        break;
                    }
                }
            }
        });

        self.worker_handle = Some(handle);
        Ok(())
    }

    /// Handle single TCP connection request.
    fn handle_connection(stream: &mut TcpStream) {
        if let Ok(Some(req)) = HttpRequest::parse(stream) {
            let server_dummy = PhotonicServiceServer {
                listener: None,
                addr: stream.local_addr().unwrap(),
                is_running: Arc::new(AtomicBool::new(true)),
                worker_handle: None,
            };
            let resp = server_dummy.dispatch(&req);
            let _ = resp.write_to(stream);
        }
    }

    /// Stop server background listener.
    pub fn stop(&mut self) {
        self.is_running.store(false, Ordering::SeqCst);
        if let Some(handle) = self.worker_handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for PhotonicServiceServer {
    fn drop(&mut self) {
        self.stop();
    }
}
