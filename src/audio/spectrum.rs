use super::monitor::{DEFAULT_WAVEFORM_SIZE as N, Monitor};
use rustfft::{Fft, FftPlanner, num_complex::Complex32};
use std::sync::Arc;

// Owned by the render worker. No FFT planning or scratch allocation in the audio callback.
pub struct Analyzer {
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    bins: Vec<Complex32>,
    scratch: Vec<Complex32>,
    levels: [f32; 3],
    pulse: f32,
}

impl Analyzer {
    pub fn new() -> Self {
        let fft = FftPlanner::new().plan_fft_forward(N);
        Self {
            scratch: vec![Complex32::default(); fft.get_inplace_scratch_len()],
            fft,
            window: (0..N)
                .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos())
                .collect(),
            bins: vec![Complex32::default(); N],
            levels: [0.; 3],
            pulse: 0.,
        }
    }

    pub fn analyze(&mut self, monitor: &Monitor, sensitivity: u8, dt: f32) -> [f32; 4] {
        if sensitivity == 0 {
            self.levels = [0.; 3];
            self.pulse = 0.;
            return [0.; 4];
        }
        let mut samples = [0.; N];
        monitor.waveform.read_latest(N, &mut samples);
        for ((bin, sample), window) in self.bins.iter_mut().zip(samples).zip(&self.window) {
            *bin = Complex32::new(sample * window, 0.);
        }
        self.fft
            .process_with_scratch(&mut self.bins, &mut self.scratch);
        let bin_hz = monitor.sample_rate() as f32 / N as f32;
        let mut energy = [0f32; 3];
        for (i, bin) in self.bins[..N / 2].iter().enumerate().skip(1) {
            let hz = i as f32 * bin_hz;
            let band = if hz < 180. {
                0
            } else if hz < 3000. {
                1
            } else {
                2
            };
            energy[band] += bin.norm_sqr();
        }
        // Normalize the Hann window and boost the usually quieter treble.
        let gain = sensitivity as f32 / 50.;
        let mut onset = 0f32;
        for ((level, power), weight) in self.levels.iter_mut().zip(energy).zip([3., 3., 7.]) {
            let target = (power.sqrt() * 4. / N as f32 * gain * weight).tanh();
            let delta = target - *level;
            onset = onset.max(delta);
            let tau = if delta > 0. { 0.025 } else { 0.16 };
            *level += delta * (1. - (-dt / tau).exp());
        }
        self.pulse = (self.pulse * (-dt / 0.115).exp()).max((onset - 0.10).max(0.));
        let [bass, mid, high] = self.levels;
        [bass, mid, high, self.pulse]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separates_tones_at_different_sample_rates() {
        let monitor = Monitor::default();
        for rate in [44100, 48000, 96000] {
            monitor.set_sample_rate(rate);
            for (band, hz) in [94., 900., 6500.].into_iter().enumerate() {
                for i in 0..N {
                    monitor
                        .waveform
                        .push(0.2 * (std::f32::consts::TAU * hz * i as f32 / rate as f32).sin());
                }
                let mut analyzer = Analyzer::new();
                let levels = analyzer.analyze(&monitor, 50, 0.1);
                assert!(levels[band] > 0.5 && levels[3] > 0.3);
                for i in 0..3 {
                    if i != band {
                        assert!(levels[i] < 0.1, "{levels:?}")
                    }
                }
                assert_eq!(analyzer.analyze(&monitor, 0, 0.1), [0.; 4]);
                assert!(analyzer.analyze(&monitor, 100, 0.1)[band] > levels[band]);
            }
        }
    }
}
