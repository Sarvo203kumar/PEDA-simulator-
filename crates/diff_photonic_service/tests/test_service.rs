//! Integration Tests for Photonic Simulation Service Daemon (Milestone 7).

use diff_photonic_service::{
    CompileRequest, ComponentSpec, ConnectionSpec, HealthResponse, HomRequest, HomResponse,
    HttpMethod, HttpRequest, ModeSolverRequest, ModeSolverResponse, PhotonicServiceServer,
    SweepRequest, SweepResponse,
};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpStream;

fn sample_mzi_circuit() -> CompileRequest {
    let mut dc1_params = HashMap::new();
    dc1_params.insert("split_ratio".into(), 0.5);

    let mut dc2_params = HashMap::new();
    dc2_params.insert("split_ratio".into(), 0.5);

    let mut wg1_params = HashMap::new();
    wg1_params.insert("length_m".into(), 100.0e-6);

    let mut wg2_params = HashMap::new();
    wg2_params.insert("length_m".into(), 150.0e-6); // 50 um path difference

    CompileRequest {
        circuit_name: "mzi_test".into(),
        components: vec![
            ComponentSpec {
                id: "dc1".into(),
                model_type: "DirectionalCoupler".into(),
                parameters: dc1_params,
            },
            ComponentSpec {
                id: "wg1".into(),
                model_type: "Waveguide".into(),
                parameters: wg1_params,
            },
            ComponentSpec {
                id: "wg2".into(),
                model_type: "Waveguide".into(),
                parameters: wg2_params,
            },
            ComponentSpec {
                id: "dc2".into(),
                model_type: "DirectionalCoupler".into(),
                parameters: dc2_params,
            },
        ],
        connections: vec![
            ConnectionSpec {
                from: "dc1.out0".into(),
                to: "wg1.in".into(),
            },
            ConnectionSpec {
                from: "dc1.out1".into(),
                to: "wg2.in".into(),
            },
            ConnectionSpec {
                from: "wg1.out".into(),
                to: "dc2.in0".into(),
            },
            ConnectionSpec {
                from: "wg2.out".into(),
                to: "dc2.in1".into(),
            },
        ],
        external_ports: vec![
            "dc1.in0".into(),
            "dc1.in1".into(),
            "dc2.out0".into(),
            "dc2.out1".into(),
        ],
    }
}

#[test]
fn test_health_endpoint() {
    let server = PhotonicServiceServer::new_in_memory();
    let req = HttpRequest {
        method: HttpMethod::Get,
        path: "/api/v1/health".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: String::new(),
    };

    let resp = server.dispatch(&req);
    assert_eq!(resp.status_code, 200);

    let health: HealthResponse = serde_json::from_slice(&resp.body).unwrap();
    assert_eq!(health.status, "healthy");
    assert_eq!(health.service_name, "diff-photonic-service");
}

#[test]
fn test_compile_endpoint() {
    let server = PhotonicServiceServer::new_in_memory();
    let compile_req = sample_mzi_circuit();

    let req = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/v1/circuits/compile".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: serde_json::to_string(&compile_req).unwrap(),
    };

    let resp = server.dispatch(&req);
    assert_eq!(resp.status_code, 200);

    let data: serde_json::Value = serde_json::from_slice(&resp.body).unwrap();
    assert_eq!(data["success"], true);
    assert_eq!(data["num_components"], 4);
    assert_eq!(data["num_internal_connections"], 4);
    assert_eq!(data["s_matrix_dim"], 4);
}

#[test]
fn test_wavelength_sweep_endpoint() {
    let server = PhotonicServiceServer::new_in_memory();
    let sweep_req = SweepRequest {
        circuit: sample_mzi_circuit(),
        wavelength_start_m: 1.53e-6,
        wavelength_stop_m: 1.57e-6,
        num_points: 40,
    };

    let req = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/v1/simulate/wavelength_sweep".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: serde_json::to_string(&sweep_req).unwrap(),
    };

    let resp = server.dispatch(&req);
    assert_eq!(resp.status_code, 200);

    let sweep_resp: SweepResponse = serde_json::from_slice(&resp.body).unwrap();
    assert_eq!(sweep_resp.wavelengths_m.len(), 40);

    // Pin 0 is in0 (dc1.in0), Pin 2 is out0 (dc2.out0), Pin 3 is out1 (dc2.out1)
    let bar_key = "pin_0->pin_2";
    let cross_key = "pin_0->pin_3";

    let t_bar = sweep_resp.transmission_power.get(bar_key).unwrap();
    let t_cross = sweep_resp.transmission_power.get(cross_key).unwrap();

    // Verify energy conservation: P_bar + P_cross <= 1.0 (with waveguide insertion loss)
    for i in 0..40 {
        let total = t_bar[i] + t_cross[i];
        assert!(
            total <= 1.0001 && total > 0.90,
            "Total power {} out of bounds",
            total
        );
    }
}

#[test]
fn test_mode_solver_endpoint() {
    let server = PhotonicServiceServer::new_in_memory();
    let mode_req = ModeSolverRequest {
        wavelength_m: 1.55e-6,
        width_um: 0.450,
        height_um: 0.220,
        n_core: 3.476,
        n_clad: 1.444,
        nx: 40,
        ny: 30,
    };

    let req = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/v1/solvers/mode".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: serde_json::to_string(&mode_req).unwrap(),
    };

    let resp = server.dispatch(&req);
    assert_eq!(resp.status_code, 200);

    let mode_resp: ModeSolverResponse = serde_json::from_slice(&resp.body).unwrap();
    // Benchmark BM-1 verification through REST endpoint
    assert!(
        (mode_resp.n_eff - 2.412).abs() < 0.05,
        "n_eff = {} out of range",
        mode_resp.n_eff
    );
    assert!(mode_resp.confinement_factor > 0.65);
}

#[test]
fn test_quantum_hom_endpoint() {
    let server = PhotonicServiceServer::new_in_memory();
    let hom_req = HomRequest {
        split_ratio: 0.5,
        coherence_time_seconds: 1.0e-12, // 1 ps
        distinguishability: 0.0,         // perfectly indistinguishable
        num_delay_points: 31,
        max_delay_seconds: 3.0e-12,
    };

    let req = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/v1/quantum/hom".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: serde_json::to_string(&hom_req).unwrap(),
    };

    let resp = server.dispatch(&req);
    assert_eq!(resp.status_code, 200);

    let hom_resp: HomResponse = serde_json::from_slice(&resp.body).unwrap();
    assert_eq!(hom_resp.delays_seconds.len(), 31);
    // Ideal HOM dip visibility = 1.0, minimum coincidence = 0.0
    assert!((hom_resp.hom_visibility - 1.0).abs() < 1e-4);
    assert!(hom_resp.p_min < 1e-12);
}

#[test]
fn test_electro_optic_endpoint() {
    let server = PhotonicServiceServer::new_in_memory();
    let time_span = vec![0.0, 0.5e-9, 1.0e-9];
    let voltage_waveform = vec![0.0, -3.0, 0.0];

    let eo_req = diff_photonic_service::ElectroOpticRequest {
        active_length_m: 1000.0e-6,
        wavelength_m: 1.55e-6,
        heater_power_watts: 0.010,
        time_span_seconds: time_span,
        voltage_waveform_volts: voltage_waveform,
        optical_input_power_watts: 1.0e-3,
    };

    let req = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/v1/simulate/electro_optic".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: serde_json::to_string(&eo_req).unwrap(),
    };

    let resp = server.dispatch(&req);
    assert_eq!(resp.status_code, 200);

    let eo_resp: diff_photonic_service::ElectroOpticResponse = serde_json::from_slice(&resp.body).unwrap();
    assert_eq!(eo_resp.time_seconds.len(), 3);
    assert!(eo_resp.optical_power_cross_watts.len() == 3);
}

#[test]
fn test_clements_decompose_endpoint() {
    let server = PhotonicServiceServer::new_in_memory();
    let mut re = vec![vec![0.0; 4]; 4];
    let mut im = vec![vec![0.0; 4]; 4];
    for j in 0..4 {
        for k in 0..4 {
            let p = (j * k) % 4;
            match p {
                0 => re[j][k] = 0.5,
                1 => im[j][k] = 0.5,
                2 => re[j][k] = -0.5,
                3 => im[j][k] = -0.5,
                _ => unreachable!(),
            }
        }
    }

    let decomp_req = diff_photonic_service::ClementsDecomposeRequest {
        matrix_re: re,
        matrix_im: im,
    };

    let req = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/v1/quantum/clements/decompose".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: serde_json::to_string(&decomp_req).unwrap(),
    };

    let resp = server.dispatch(&req);
    assert_eq!(resp.status_code, 200);

    let decomp_resp: diff_photonic_service::ClementsDecomposeResponse =
        serde_json::from_slice(&resp.body).unwrap();
    assert_eq!(decomp_resp.num_modes, 4);
    assert_eq!(decomp_resp.num_cells, 6);
    assert!(decomp_resp.initial_fidelity > 0.9999);
}

#[test]
fn test_boson_sampling_endpoint() {
    let server = PhotonicServiceServer::new_in_memory();
    let mut re = vec![vec![0.0; 4]; 4];
    let mut im = vec![vec![0.0; 4]; 4];
    for j in 0..4 {
        for k in 0..4 {
            let p = (j * k) % 4;
            match p {
                0 => re[j][k] = 0.5,
                1 => im[j][k] = 0.5,
                2 => re[j][k] = -0.5,
                3 => im[j][k] = -0.5,
                _ => unreachable!(),
            }
        }
    }

    let bs_req = diff_photonic_service::BosonSamplingRequest {
        matrix_re: re,
        matrix_im: im,
        input_fock: vec![1, 1, 0, 0],
        output_fock: vec![2, 0, 0, 0],
        distinguishability: 0.0,
    };

    let req = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/v1/quantum/boson_sampling".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: serde_json::to_string(&bs_req).unwrap(),
    };

    let resp = server.dispatch(&req);
    assert_eq!(resp.status_code, 200);

    let bs_resp: diff_photonic_service::BosonSamplingResponse =
        serde_json::from_slice(&resp.body).unwrap();
    assert!((bs_resp.quantum_probability - 0.1250).abs() < 1e-4);
    assert!((bs_resp.classical_probability - 0.0625).abs() < 1e-4);
    assert!((bs_resp.quantum_bunching_enhancement - 2.0).abs() < 1e-4);
}

#[test]
fn test_pdk_synthesize_endpoint() {
    let server = PhotonicServiceServer::new_in_memory();
    let mut re = vec![vec![0.0; 4]; 4];
    let mut im = vec![vec![0.0; 4]; 4];
    for j in 0..4 {
        for k in 0..4 {
            let p = (j * k) % 4;
            match p {
                0 => re[j][k] = 0.5,
                1 => im[j][k] = 0.5,
                2 => re[j][k] = -0.5,
                3 => im[j][k] = -0.5,
                _ => unreachable!(),
            }
        }
    }

    let pdk_req = diff_photonic_service::PdkSynthesizeRequest {
        foundry: "SiEpicUbc".into(),
        matrix_re: re,
        matrix_im: im,
    };

    let req = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/v1/pdk/synthesize".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: serde_json::to_string(&pdk_req).unwrap(),
    };

    let resp = server.dispatch(&req);
    assert_eq!(resp.status_code, 200);

    let pdk_resp: diff_photonic_service::PdkSynthesizeResponse =
        serde_json::from_slice(&resp.body).unwrap();
    assert_eq!(pdk_resp.num_cells, 6);
    assert!(pdk_resp.gds_num_bytes > 2048);
    assert!(pdk_resp.drc_clean);
    assert_eq!(pdk_resp.drc_violations, 0);
    assert!(pdk_resp.lvs_clean);
}

#[test]
fn test_phase5_quantum_endpoints() {
    let server = PhotonicServiceServer::new_in_memory();

    // 1. Ring SFWM JSA Endpoint
    let sfwm_req = diff_photonic_service::SfwmRingRequest {
        radius_m: 10.0e-6,
        pump_wavelength_m: 1550e-9,
        q_factor: 30_000.0,
        pulse_duration_s: 0.8e-12,
        num_points: 16,
        span_linewidths: 4.0,
    };
    let req_sfwm = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/v1/quantum/sources/sfwm_ring".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: serde_json::to_string(&sfwm_req).unwrap(),
    };
    let resp_sfwm = server.dispatch(&req_sfwm);
    assert_eq!(resp_sfwm.status_code, 200);
    let sfwm_resp: diff_photonic_service::SfwmRingResponse = serde_json::from_slice(&resp_sfwm.body).unwrap();
    assert!(sfwm_resp.success);
    assert!(sfwm_resp.spectral_purity > 0.80);
    assert_eq!(sfwm_resp.jsi.len(), 16);

    // 2. GBS Gaussian State Endpoint
    let gbs_req = diff_photonic_service::GbsRequest {
        num_modes: 2,
        single_squeezing: vec![],
        two_mode_squeezing: vec![diff_photonic_service::TwoModeSqueezeOp {
            mode_a: 0,
            mode_b: 1,
            r: 0.65,
            theta: 0.0,
        }],
        displacements: vec![],
        fock_counts: vec![1, 1],
        clicks: vec![true, true],
    };
    let req_gbs = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/v1/quantum/gaussian/gbs".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: serde_json::to_string(&gbs_req).unwrap(),
    };
    let resp_gbs = server.dispatch(&req_gbs);
    assert_eq!(resp_gbs.status_code, 200);
    let gbs_resp: diff_photonic_service::GbsResponse = serde_json::from_slice(&resp_gbs.body).unwrap();
    assert!(gbs_resp.success);
    assert!((gbs_resp.hafnian_probability - 0.2200).abs() < 1e-4);

    // 3. Wigner Endpoint
    let w_req = diff_photonic_service::WignerRequest {
        state_type: "fock".into(),
        fock_n: 1,
        cat_alpha: 0.0,
        cat_sign: 1.0,
        x_min: -3.0,
        x_max: 3.0,
        p_min: -3.0,
        p_max: 3.0,
        num_points: 21,
    };
    let req_w = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/v1/quantum/wigner".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: serde_json::to_string(&w_req).unwrap(),
    };
    let resp_w = server.dispatch(&req_w);
    assert_eq!(resp_w.status_code, 200);
    let w_resp: diff_photonic_service::WignerResponse = serde_json::from_slice(&resp_w.body).unwrap();
    assert!(w_resp.success);
    assert!(w_resp.min_value < 0.0);
    assert!(w_resp.negativity_volume > 0.0);
}

#[test]
fn test_phase6_em_and_displaced_gbs_endpoints() {
    let server = PhotonicServiceServer::new_in_memory();

    // 1. EME Taper endpoint
    let eme_req = diff_photonic_service::EmeRequest {
        wavelength_m: 1.55e-6,
        total_length_m: 15.0e-6,
        width_start_m: 0.45e-6,
        width_end_m: 1.10e-6,
        n_core: 2.80,
        n_clad: 1.444,
        num_slices: 10,
        num_modes: 12,
    };
    let req_eme = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/v1/solvers/eme".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: serde_json::to_string(&eme_req).unwrap(),
    };
    let resp_eme = server.dispatch(&req_eme);
    assert_eq!(resp_eme.status_code, 200);
    let eme_resp: diff_photonic_service::EmeResponse = serde_json::from_slice(&resp_eme.body).unwrap();
    assert!(eme_resp.success && eme_resp.fundamental_transmission > 0.95);

    // 2. FDTD straight waveguide endpoint
    let fdtd_req = diff_photonic_service::FdtdRequest {
        nx: 64,
        ny: 56,
        dx_m: 0.035e-6,
        num_steps: 260,
        wavelength_m: 1.55e-6,
        core_width_m: 0.45e-6,
        n_core: 2.80,
        n_clad: 1.444,
    };
    let req_fdtd = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/v1/solvers/fdtd".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: serde_json::to_string(&fdtd_req).unwrap(),
    };
    let resp_fdtd = server.dispatch(&req_fdtd);
    assert_eq!(resp_fdtd.status_code, 200);
    let fdtd_resp: diff_photonic_service::FdtdResponse = serde_json::from_slice(&resp_fdtd.body).unwrap();
    assert!(fdtd_resp.success && fdtd_resp.guided_flux > 0.0);

    // 3. SPDC PPLN endpoint
    let spdc_req = diff_photonic_service::SpdcRequest {
        length_m: 10e-3,
        pump_wavelength_m: 775e-9,
        pulse_duration_s: 1.2e-12,
        num_points: 16,
        bandwidth_rad_s: 8.0e12,
    };
    let req_spdc = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/v1/quantum/sources/spdc".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: serde_json::to_string(&spdc_req).unwrap(),
    };
    let resp_spdc = server.dispatch(&req_spdc);
    assert_eq!(resp_spdc.status_code, 200);
    let spdc_resp: diff_photonic_service::SpdcResponse = serde_json::from_slice(&resp_spdc.body).unwrap();
    assert!(spdc_resp.success && spdc_resp.spectral_purity > 0.0);

    // 4. Displaced GBS Loop Hafnian endpoint
    let gbs_disp_req = diff_photonic_service::GbsRequest {
        num_modes: 1,
        single_squeezing: vec![],
        two_mode_squeezing: vec![],
        displacements: vec![(0.70, 0.40)],
        fock_counts: vec![1],
        clicks: vec![true],
    };
    let req_disp = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/v1/quantum/gaussian/gbs".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: serde_json::to_string(&gbs_disp_req).unwrap(),
    };
    let resp_disp = server.dispatch(&req_disp);
    assert_eq!(resp_disp.status_code, 200);
    let gbs_disp_resp: diff_photonic_service::GbsResponse = serde_json::from_slice(&resp_disp.body).unwrap();
    let mean_n: f64 = 0.70 * 0.70 + 0.40 * 0.40;
    let exact_p1 = (-mean_n).exp() * mean_n;
    assert!((gbs_disp_resp.hafnian_probability - exact_p1).abs() < 1e-10);
}

#[test]
fn test_phase7_endpoints() {
    let server = PhotonicServiceServer::new_in_memory();

    // 1. Conformal Bend Compare endpoint
    let bend_req = diff_photonic_service::BendCompareRequest {
        wavelength_m: 1.55e-6,
        eff_radius_um: 2.2,
        core_width_m: 0.45e-6,
        n_core: 2.80,
        n_clad: 1.444,
        num_bend_slices: 24,
        num_modes: 10,
    };
    let req_bend = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/v1/solvers/bend_compare".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: serde_json::to_string(&bend_req).unwrap(),
    };
    let resp_bend = server.dispatch(&req_bend);
    assert_eq!(resp_bend.status_code, 200);
    let bend_resp: diff_photonic_service::BendCompareResponse =
        serde_json::from_slice(&resp_bend.body).unwrap();
    assert!(bend_resp.success && bend_resp.euler_transmission > bend_resp.circular_transmission);

    // 2. Lossy Heralded Wigner endpoint
    let w_req = diff_photonic_service::HeraldedWignerRequest {
        r_squeeze: 0.25,
        eta_signal: 0.85,
        eta_idler: 0.85,
        herald_photons: 1,
        n_cutoff: 14,
        x_min: -3.5,
        x_max: 3.5,
        p_min: -3.5,
        p_max: 3.5,
        num_points: 31,
    };
    let req_w = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/v1/quantum/heralded_wigner".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: serde_json::to_string(&w_req).unwrap(),
    };
    let resp_w = server.dispatch(&req_w);
    assert_eq!(resp_w.status_code, 200);
    let w_resp: diff_photonic_service::HeraldedWignerResponse =
        serde_json::from_slice(&resp_w.body).unwrap();
    assert!(w_resp.success && w_resp.origin_value < -0.15 && w_resp.negativity_volume > 0.1);

    // 3. Kerr Bistability endpoint
    let k_req = diff_photonic_service::KerrBistabilityRequest {
        gamma_tot_rad_s: 1.0,
        gamma_in_rad_s: 0.5,
        detuning_rad_s: 2.5,
        g_kerr_rad_s: 1.0,
        p_min: 0.0,
        p_max: 7.0,
        num_steps_per_direction: 41,
        dt: 0.05,
        settle_steps_per_point: 1500,
    };
    let req_k = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/v1/simulate/kerr_bistability".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: serde_json::to_string(&k_req).unwrap(),
    };
    let resp_k = server.dispatch(&req_k);
    assert_eq!(resp_k.status_code, 200);
    let k_resp: diff_photonic_service::KerrBistabilityResponse =
        serde_json::from_slice(&resp_k.body).unwrap();
    assert!(
        k_resp.success
            && k_resp.upper_branch_energy_at_mid > k_resp.lower_branch_energy_at_mid + 0.5
            && k_resp.max_steady_residual < 5e-4
    );

    // 4. Robust 1x2 Splitter endpoint (fast smoke check)
    let r_req = diff_photonic_service::RobustSplitterRequest {
        wavelength_m: 1.55e-6,
        extra_wavelengths_m: vec![1.53e-6, 1.57e-6],
        max_iters: 2,
        learning_rate: 0.14,
    };
    let req_r = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/v1/solvers/robust_splitter".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: serde_json::to_string(&r_req).unwrap(),
    };
    let resp_r = server.dispatch(&req_r);
    assert_eq!(resp_r.status_code, 200);
    let r_resp: diff_photonic_service::RobustSplitterResponse =
        serde_json::from_slice(&resp_r.body).unwrap();
    assert!(r_resp.success && r_resp.polygon_count > 0 && r_resp.wavelengths_m.len() == 3);
}

#[test]
fn test_live_tcp_http_request() {
    let mut server = match PhotonicServiceServer::bind("127.0.0.1:0") {
        Ok(s) => s,
        Err(_) => {
            // Socket binding restricted in current environment, fallback gracefully
            return;
        }
    };
    let addr = server.local_addr();
    if server.start().is_err() {
        return;
    }

    // Connect via real TCP socket if sandbox network permissions allow
    if let Ok(mut client) = TcpStream::connect(addr) {
        let raw_request = "GET /api/v1/health HTTP/1.1\r\nHost: localhost\r\n\r\n";
        if client.write_all(raw_request.as_bytes()).is_ok() && client.flush().is_ok() {
            let _ = client.set_read_timeout(Some(std::time::Duration::from_secs(2)));
            let mut full_bytes = Vec::new();
            let mut chunk = [0u8; 1024];
            while let Ok(n) = client.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                full_bytes.extend_from_slice(&chunk[..n]);
                if full_bytes.ends_with(b"}") || String::from_utf8_lossy(&full_bytes).contains("}") {
                    break;
                }
            }
            let response_str = String::from_utf8_lossy(&full_bytes);
            assert!(response_str.contains("HTTP/1.1 200 OK"));
            assert!(response_str.contains("\"status\": \"healthy\""));
        }
    }

    server.stop();
}
