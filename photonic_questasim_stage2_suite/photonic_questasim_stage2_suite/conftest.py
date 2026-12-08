"""Pytest integration for Stage 2 Photonics QuestaSim Benchmark Suite."""
import os
import pytest


def pytest_addoption(parser):
    parser.addoption(
        "--backend",
        action="store",
        default=os.environ.get("SIMULATOR_BACKEND", "numpy_ref"),
        help="Simulator backend: local or numpy_ref",
    )
    parser.addoption(
        "--adapter-path",
        action="store",
        default=os.environ.get("SIMULATOR_ADAPTER_PATH", None),
        help="Path to Stage 1 simulator_adapter.py",
    )


@pytest.fixture
def backend(request):
    return request.config.getoption("--backend")


@pytest.fixture
def adapter_path(request):
    return request.config.getoption("--adapter-path")
