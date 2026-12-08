"""
Local Quandela QPU Cloud Server & RPC Handler:
A drop-in local emulator of api.cloud.quandela.com.
Supports both:
1. LocalRPCHandler: In-process direct execution for zero-network sandboxed environments.
2. LocalQuandelaServer: Standalone HTTP server on 127.0.0.1 for external REST clients.
"""

import json
import uuid
import threading
from http.server import HTTPServer, BaseHTTPRequestHandler
from urllib.parse import urlparse, unquote

import perceval as prv
from perceval.serialization import serialize, deserialize

JOBS_DB = {}

def execute_payload(payload: dict) -> dict:
    """Executes a deserialized Perceval experiment payload."""
    inner_payload = payload.get("payload", {})
    command = inner_payload.get("command", "samples")

    raw_exp = inner_payload.get("experiment")
    experiment = deserialize(raw_exp, strict=False)

    processor = prv.Processor("SLOS", experiment)
    sampler = prv.algorithm.Sampler(processor)

    count = inner_payload.get("max_samples", inner_payload.get("count", 100))
    if "max_shots" in inner_payload and inner_payload["max_shots"] < count:
        count = inner_payload["max_shots"]

    if command == "sample_count":
        results = sampler.sample_count(count)
    elif command == "probs":
        results = sampler.probs()
    else:
        results = sampler.samples(count)

    return results


class LocalRPCHandler:
    """In-process drop-in RPCHandler for Perceval RemoteProcessor."""
    def __init__(self, name="sim:ascella"):
        self.name = name
        self.url = "http://127.0.0.1:local"
        self.proxies = None
        self.headers = {"Authorization": "Bearer local-sim-token"}
        self.jobs_db = {}

    def fetch_platform_details(self):
        return {
            "name": self.name,
            "type": "simulator",
            "status": "online",
            "specs": serialize({
                "available_commands": ["sample_count", "samples", "probs"],
                "constraints": {
                    "min_mode_count": 1,
                    "max_mode_count": 12,
                    "min_photon_count": 1,
                    "max_photon_count": 6,
                    "support_multi_photon": True
                },
                "detector": "threshold"
            }),
            "perfs": {
                "Transmittance (%)": 0.15
            }
        }

    def create_job(self, payload: dict) -> str:
        job_id = str(uuid.uuid4())
        results = execute_payload(payload)
        self.jobs_db[job_id] = {
            "status": "SUCCESS",
            "results": results
        }
        return job_id

    def get_job_status(self, job_id: str) -> dict:
        return {"status": "SUCCESS", "progress": 1.0}

    def get_job_results(self, job_id: str) -> dict:
        job = self.jobs_db.get(job_id)
        if not job:
            raise RuntimeError(f"Job {job_id} not found")
        return {"results": json.dumps(serialize(job["results"]))}

    def cancel_job(self, job_id: str):
        pass

    def rerun_job(self, job_id: str):
        return job_id

    def get_job_availability(self):
        return {"available": True}


class QuandelaQpuHandler(BaseHTTPRequestHandler):
    def _send_json(self, status_code, data):
        body = json.dumps(data).encode("utf-8")
        self.send_response(status_code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        parsed = urlparse(self.path)
        path = unquote(parsed.path)

        if path.startswith("/api/platform") or path.startswith("/api/platforms"):
            parts = [p for p in path.split("/") if p]
            platform_name = parts[2] if len(parts) > 2 else "sim:ascella"
            handler = LocalRPCHandler(platform_name)
            return self._send_json(200, handler.fetch_platform_details())

        if path.startswith("/api/job/status/"):
            job_id = path.replace("/api/job/status/", "").strip("/")
            if job_id in JOBS_DB:
                return self._send_json(200, {"status": "SUCCESS", "progress": 1.0})
            return self._send_json(404, {"error": "Job not found"})

        if path.startswith("/api/job/result/"):
            job_id = path.replace("/api/job/result/", "").strip("/")
            if job_id in JOBS_DB:
                job_data = JOBS_DB[job_id]
                return self._send_json(200, {"results": json.dumps(serialize(job_data["results"]))})
            return self._send_json(404, {"error": "Job not found"})

        if path.startswith("/api/jobs/availability") or path.startswith("/api/job/availability"):
            return self._send_json(200, {"available": True})

        self._send_json(404, {"error": f"Endpoint {path} not found"})

    def do_POST(self):
        parsed = urlparse(self.path)
        path = unquote(parsed.path)

        if path.rstrip("/") == "/api/job":
            content_length = int(self.headers.get("Content-Length", 0))
            body = self.rfile.read(content_length).decode("utf-8")
            req_data = json.loads(body)

            job_id = str(uuid.uuid4())
            results = execute_payload(req_data)
            JOBS_DB[job_id] = {
                "id": job_id,
                "status": "SUCCESS",
                "results": results
            }
            return self._send_json(200, {"job_id": job_id})

        self._send_json(404, {"error": f"Endpoint {path} not found"})

    def log_message(self, format, *args):
        return


class LocalQuandelaServer:
    def __init__(self, host="127.0.0.1", port=8000):
        self.host = host
        self.port = port
        self.server = HTTPServer((self.host, self.port), QuandelaQpuHandler)
        self.thread = None

    def start(self):
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)
        self.thread.start()
        print(f"[LocalQuandelaServer] Running at http://{self.host}:{self.port}")

    def stop(self):
        self.server.shutdown()
        self.server.server_close()
        print(f"[LocalQuandelaServer] Stopped.")
