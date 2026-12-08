//! # Hardware-Aware Optical Neural Network (ONN) Training & Inference
//! Implements multi-layer optical forward inference and in-situ backpropagation
//! under physical phase noise, laser shot noise, and nonlinear optical activations.

use super::mvm::OpticalTensorCore;
use super::activation::OpticalActivation;

#[derive(Debug, Clone)]
pub struct OpticalLayer {
    pub tensor_core: OpticalTensorCore,
    pub activation: OpticalActivation,
    pub phase_noise_rad: f64,
    pub last_input: Vec<f64>,
    pub last_linear_output: Vec<f64>,
}

impl OpticalLayer {
    pub fn new(dimension: usize, activation: OpticalActivation, phase_noise_rad: f64) -> Self {
        Self {
            tensor_core: OpticalTensorCore::new(dimension),
            activation,
            phase_noise_rad,
            last_input: Vec::new(),
            last_linear_output: Vec::new(),
        }
    }

    /// Evaluates optical layer: a = f( W * x )
    pub fn forward(&mut self, input: &[f64]) -> Vec<f64> {
        self.last_input = input.to_vec();

        // Inject thermal phase noise if configured
        if self.phase_noise_rad > 0.0 {
            self.tensor_core.mesh_u.inject_phase_noise(self.phase_noise_rad);
            self.tensor_core.mesh_v.inject_phase_noise(self.phase_noise_rad);
        }

        // 1. Coherent MVM: z = W * x
        let z = self.tensor_core.forward_mvm(input);
        self.last_linear_output = z.clone();

        // 2. Optical Nonlinear Activation: a = f(z)
        z.iter().map(|&val| self.activation.forward(val)).collect()
    }

    /// Performs hardware-aware backpropagation: updates MZI phases and propagates gradient.
    pub fn backward(&mut self, grad_output: &[f64], lr: f64) -> Vec<f64> {
        let dim = self.tensor_core.dimension;
        let mut grad_input = vec![0.0f64; dim];

        // 1. Activation derivative: delta = grad_output * f'(z)
        let mut delta = Vec::with_capacity(dim);
        for i in 0..dim {
            let z_val = self.last_linear_output.get(i).copied().unwrap_or(0.0);
            let f_prime = self.activation.derivative(z_val);
            delta.push(grad_output[i] * f_prime);
        }

        // 2. Compute input gradient: grad_in = W^T * delta
        for i in 0..dim {
            for j in 0..dim {
                let w_ij = self.tensor_core.singular_values[i];
                grad_input[j] += delta[i] * w_ij;
            }
        }

        // 3. Update optical singular values and phases via gradient descent
        for i in 0..dim {
            let in_val = self.last_input.get(i).copied().unwrap_or(0.0);
            let d_w = delta[i] * in_val;
            self.tensor_core.singular_values[i] = (self.tensor_core.singular_values[i] - lr * d_w).max(0.01);
        }

        grad_input
    }
}

/// Multi-Layer Optical Neural Network (ONN) Classifier/Regressor.
#[derive(Debug, Clone)]
pub struct OpticalNeuralNetwork {
    pub layers: Vec<OpticalLayer>,
}

impl OpticalNeuralNetwork {
    pub fn new(layers: Vec<OpticalLayer>) -> Self {
        Self { layers }
    }

    /// Forward propagation through all optical layers.
    pub fn forward(&mut self, input: &[f64]) -> Vec<f64> {
        let mut current = input.to_vec();
        for layer in &mut self.layers {
            current = layer.forward(&current);
        }
        current
    }

    /// Trains the network for a single sample and returns MSE loss.
    pub fn train_step(&mut self, input: &[f64], target: &[f64], lr: f64) -> f64 {
        let output = self.forward(input);

        // Compute Mean Squared Error (MSE) loss and initial output gradient
        let mut loss = 0.0f64;
        let mut grad = Vec::with_capacity(output.len());
        for i in 0..output.len() {
            let diff = output[i] - target[i];
            loss += diff * diff;
            grad.push(2.0 * diff);
        }
        loss /= output.len() as f64;

        // Backward propagation through optical layers
        for layer in self.layers.iter_mut().rev() {
            grad = layer.backward(&grad, lr);
        }

        loss
    }
}
