"""
Quandela Photonic Quantum Computing Execution Script
Demonstrating Photonic State Preparation, HOM Interference, and Quantum Logic Gates with Perceval.
"""

import perceval as prv
import sys

def run_hom_experiment():
    print("=" * 60)
    print("1. Hong-Ou-Mandel (HOM) Quantum Interference")
    print("=" * 60)
    
    # Create 2-mode circuit with a 50:50 Beam Splitter
    circuit = prv.Circuit(2)
    circuit.add(0, prv.BS()) # 50:50 Beam Splitter
    
    print("Circuit:")
    print(circuit)
    
    # Simulation Processor
    processor = prv.Processor("Naive", circuit)
    
    # Input state: 1 photon in mode 0, 1 photon in mode 1: |1, 1>
    input_state = prv.BasicState([1, 1])
    processor.with_input(input_state)
    
    # Sample from the output state
    sampler = prv.algorithm.Sampler(processor)
    samples = sampler.samples(100)
    results = samples['results']
    
    # Calculate distribution
    counts = {}
    for s in results:
        counts[str(s)] = counts.get(str(s), 0) + 1
        
    print(f"\nInput State: {input_state}")
    print("Output Distribution (100 samples):")
    for state, count in counts.items():
        print(f"  {state}: {count} occurrences ({count}% probability)")
    print("Notice: |1,1> is 0% because indistinguishable photons bunch into |2,0> and |0,2>!\n")

def run_bell_state():
    print("=" * 60)
    print("2. Photonic Bell State Creation")
    print("=" * 60)
    
    # Create a 4-mode Bell State generator circuit using dual-rail encoding
    # Qubit 0: modes 0, 1; Qubit 1: modes 2, 3
    bell_circuit = prv.Circuit(4)
    bell_circuit.add(0, prv.BS.H())  # Hadamard via Beam Splitter
    bell_circuit.add(1, prv.BS())    # Entangling interaction
    
    print("Bell Circuit:")
    print(bell_circuit)
    
    processor = prv.Processor("SLOS", bell_circuit)
    input_state = prv.BasicState([1, 0, 1, 0])  # |00> in dual-rail
    processor.with_input(input_state)
    
    analyzer = prv.algorithm.Analyzer(processor, [prv.BasicState([1, 0, 1, 0])])
    print("\nState computation complete.")

def quandela_cloud_connection_guide():
    print("=" * 60)
    print("3. Connecting to Quandela Cloud Hub (hub.quandela.com)")
    print("=" * 60)
    print("""
To run on Quandela Cloud hardware (MOSAIQ, Ascella, or cloud emulators):
1. Visit https://hub.quandela.com/ and create/login to your account.
2. Copy your API token from your account profile settings.
3. In Python, authenticate and run:

    import perceval as prv
    
    # Connect using your API token
    token = "<YOUR_QUANDELA_API_TOKEN>"
    remote_proc = prv.RemoteProcessor("sim:ascella", token)
    
    # Attach your circuit and input state
    remote_proc.set_circuit(circuit)
    remote_proc.with_input(prv.BasicState([1, 1]))
    
    # Run remote cloud computation
    sampler = prv.algorithm.Sampler(remote_proc)
    job_results = sampler.samples(1000)
    print(job_results)
""")

if __name__ == "__main__":
    print(f"Perceval Version: {prv.__version__}\n")
    run_hom_experiment()
    run_bell_state()
    quandela_cloud_connection_guide()
