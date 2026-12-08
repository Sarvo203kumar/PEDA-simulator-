"""Pytest configuration allowing `pytest --backend=local` across all 520 files."""
import os
import pytest


def pytest_addoption(parser):
    parser.addoption(
        "--backend",
        action="store",
        default=os.environ.get("SIMULATOR_BACKEND", "numpy_ref"),
        help="Simulator backend: numpy_ref, local, pennylane, perceval, sf",
    )


@pytest.fixture
def backend(request):
    return request.config.getoption("--backend")
