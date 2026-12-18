//! Microphone DSP, off the real-time device callback. RNNoise uses 48 kHz i16-scale floats.
use super::FRAME;
pub const INPUT_RATE: u32 = 48_000;
pub const INPUT_FRAME: usize = 960;

pub struct Transmitter {
    processor: Processor,
    encoder: super::OpusEncoder,
    pre_roll: std::collections::VecDeque<[f32; FRAME]>,
    was_open: bool,
}
pub struct Transmission {
    pub packets: Vec<Vec<u8>>,
    pub speaking: bool,
}
impl Transmitter {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            processor: Processor::default(),
            encoder: super::encoder()?,
            pre_roll: std::collections::VecDeque::new(),
            was_open: false,
        })
    }
    pub fn pause(&mut self) {
        self.processor.pause();
        self.pre_roll.clear();
        self.was_open = false;
    }
    pub fn process(
        &mut self,
        input: &[f32; INPUT_FRAME],
        open: bool,
        noise: bool,
        permitted: bool,
    ) -> Result<Transmission, String> {
        if !permitted {
            self.pause();
            return Ok(Transmission {
                packets: Vec::new(),
                speaking: false,
            });
        }
        let processed = self.processor.process(input, noise);
        if open && !processed.speaking {
            self.pre_roll.push_back(processed.pcm);
            while self.pre_roll.len() > 3 {
                self.pre_roll.pop_front();
            }
            self.was_open = false;
            return Ok(Transmission {
                packets: Vec::new(),
                speaking: false,
            });
        }
        let mut packets = Vec::with_capacity(4);
        if open && !self.was_open {
            for pcm in self.pre_roll.drain(..) {
                packets.push(super::encode(&mut self.encoder, &pcm)?);
            }
        } else {
            self.pre_roll.clear();
        }
        self.was_open = true;
        packets.push(super::encode(&mut self.encoder, &processed.pcm)?);
        Ok(Transmission {
            packets,
            speaking: processed.speaking,
        })
    }
}

pub struct Processor {
    denoiser: Box<nnnoiseless::DenoiseState<'static>>,
    gate: SpeechGate,
    gain: f32,
}
impl Default for Processor {
    fn default() -> Self {
        Self {
            denoiser: nnnoiseless::DenoiseState::new(),
            gate: SpeechGate::default(),
            gain: 1.0,
        }
    }
}
pub struct Processed {
    pub pcm: [f32; FRAME],
    pub speaking: bool,
}
impl Processor {
    pub fn process(&mut self, input: &[f32; INPUT_FRAME], noise: bool) -> Processed {
        let mut clean = [0.0; INPUT_FRAME];
        let mut probability = 0.0f32;
        if noise {
            for (raw, output) in input
                .as_chunks::<480>()
                .0
                .iter()
                .zip(clean.as_chunks_mut::<480>().0.iter_mut())
            {
                let mut scaled = [0.0; 480];
                for (v, sample) in scaled.iter_mut().zip(raw) {
                    *v = if sample.is_finite() {
                        sample.clamp(-1.0, 1.0) * 32767.0
                    } else {
                        0.0
                    };
                }
                probability = probability.max(self.denoiser.process_frame(output, &scaled));
                for sample in output {
                    *sample /= 32768.0;
                }
            }
        } else {
            for (out, sample) in clean.iter_mut().zip(input) {
                *out = if sample.is_finite() {
                    sample.clamp(-1.0, 1.0)
                } else {
                    0.0
                };
            }
        }
        // Softly attenuate residual non-speech; restore gain quickly for consonants.
        let target = if noise {
            (0.2 + probability / 0.35 * 0.8).clamp(0.2, 1.0)
        } else {
            1.0
        };
        self.gain += (target - self.gain) * if target > self.gain { 0.8 } else { 0.12 };
        let mut pcm = [0.0; FRAME];
        for (out, samples) in pcm.iter_mut().zip(clean.as_chunks::<3>().0.iter()) {
            *out = ((samples[0] + samples[1] + samples[2]) / 3.0).clamp(-1.0, 1.0);
        }
        let rms = (pcm.iter().map(|x| x * x).sum::<f32>() / FRAME as f32).sqrt();
        let voiced = rms > 0.006 && (!noise || probability > 0.35);
        for sample in &mut pcm {
            *sample *= self.gain;
        }
        Processed {
            pcm,
            speaking: self.gate.step(voiced),
        }
    }
    pub fn pause(&mut self) {
        self.gate = SpeechGate::default();
    }
}
#[derive(Default)]
struct SpeechGate {
    remaining: u8,
}
impl SpeechGate {
    fn step(&mut self, speech: bool) -> bool {
        if speech {
            self.remaining = 15;
        } else {
            self.remaining = self.remaining.saturating_sub(1);
        }
        self.remaining > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn open_stream_skips_silence_and_cannot_send_when_not_permitted() {
        let mut tx = Transmitter::new().unwrap();
        let silent = [0.0; INPUT_FRAME];
        assert!(
            tx.process(&silent, true, false, true)
                .unwrap()
                .packets
                .is_empty()
        );
        let mut wave = silent;
        for (i, x) in wave.iter_mut().enumerate() {
            *x = (i as f32 * 0.03).sin() * 0.1;
        }
        assert!(
            tx.process(&wave, true, false, false)
                .unwrap()
                .packets
                .is_empty()
        );
        let spoken = tx.process(&wave, true, false, true).unwrap();
        assert!(spoken.speaking && !spoken.packets.is_empty() && spoken.packets.len() <= 4);
        let mut decoder = super::super::OpusDecoder::new(super::super::RATE, 1).unwrap();
        let mut pcm = [0.0; FRAME];
        for packet in spoken.packets {
            assert_eq!(decoder.decode(&packet, FRAME, &mut pcm).unwrap(), FRAME);
        }
        tx.pause();
        assert!(
            tx.process(&silent, true, false, true)
                .unwrap()
                .packets
                .is_empty()
        );
        assert_eq!(
            tx.process(&silent, false, false, true)
                .unwrap()
                .packets
                .len(),
            1
        );
    }
    #[test]
    fn gate_holds_syllable_gaps_then_closes_and_pause_resets_it() {
        let mut gate = SpeechGate::default();
        assert!(!gate.step(false));
        assert!(gate.step(true));
        for _ in 0..14 {
            assert!(gate.step(false));
        }
        assert!(!gate.step(false));
        let mut p = Processor::default();
        assert!(!p.process(&[0.0; INPUT_FRAME], true).speaking);
        let mut wave = [0.0; INPUT_FRAME];
        for (i, x) in wave.iter_mut().enumerate() {
            *x = (i as f32 * 0.03).sin() * 0.1;
        }
        assert!(p.process(&wave, false).speaking);
        p.pause();
        assert!(!p.process(&[0.0; INPUT_FRAME], false).speaking);
    }
    #[test]
    fn rnnoise_attenuates_stationary_noise_and_keeps_samples_finite() {
        let mut p = Processor::default();
        let mut seed = 17u32;
        let mut input_energy = 0.0;
        let mut output_energy = 0.0;
        for frame in 0..1000 {
            let mut noise = [0.0; INPUT_FRAME];
            for sample in &mut noise {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                *sample = ((seed >> 8) as f32 / 16777216.0 * 2.0 - 1.0) * 0.025;
            }
            let output = p.process(&noise, true);
            assert!(output.pcm.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
            if frame > 950 {
                input_energy += noise
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|s| ((s[0] + s[1] + s[2]) / 3.0).powi(2))
                    .sum::<f32>();
                output_energy += output.pcm.iter().map(|x| x * x).sum::<f32>();
            }
        }
        assert!(
            output_energy < input_energy * 0.7,
            "noise energy ratio {}",
            output_energy / input_energy
        );
    }
}
