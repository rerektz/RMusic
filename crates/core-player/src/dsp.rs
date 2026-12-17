use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct DspSettings {
    #[serde(default)]
    pub eq_bands: [f32; 10],
    #[serde(default)]
    pub preamp_db: f32,
    pub bass_db: f32,
    pub mid_db: f32,
    pub treble_db: f32,
    pub normalize: bool,
    #[serde(default)]
    pub crossfade_seconds: f32,
    #[serde(default = "default_true")]
    pub eq_enabled: bool,
    #[serde(default = "default_true")]
    pub auto_headroom: bool,
    #[serde(default)]
    pub crossfeed: f32,
    #[serde(default)]
    pub balance: f32,
}

impl Default for DspSettings {
    fn default() -> Self {
        Self {
            eq_bands: [0.0; 10],
            preamp_db: 0.0,
            bass_db: 0.0,
            mid_db: 0.0,
            treble_db: 0.0,
            normalize: false,
            crossfade_seconds: 0.0,
            eq_enabled: true,
            auto_headroom: true,
            crossfeed: 0.0,
            balance: 0.0,
        }
    }
}

/// Handle allowing external control over smooth audio fade-out (e.g. track switching).
#[derive(Clone)]
pub struct FadeHandle {
    trigger: Arc<AtomicBool>,
}

impl FadeHandle {
    pub fn trigger_fade_out(&self) {
        self.trigger.store(true, Ordering::SeqCst);
    }

    pub fn is_fading_out(&self) -> bool {
        self.trigger.load(Ordering::SeqCst)
    }
}

#[derive(Clone, Copy, Default)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

#[derive(Clone, Copy, Default)]
struct BiquadState {
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl BiquadState {
    #[inline(always)]
    fn process(&mut self, x: f64, c: &BiquadCoeffs) -> f64 {
        let y = c.b0 * x + c.b1 * self.x1 + c.b2 * self.x2 - c.a1 * self.y1 - c.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

fn calc_low_shelf(f0: f64, db_gain: f64, fs: f64) -> BiquadCoeffs {
    if db_gain.abs() < 0.05 || fs <= 0.0 {
        return BiquadCoeffs { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0 };
    }
    let f0 = f0.min(fs * 0.42);
    let a = 10.0f64.powf(db_gain / 40.0);
    let w0 = 2.0 * std::f64::consts::PI * f0 / fs;
    let cos_w0 = w0.cos();
    let sin_w0 = w0.sin();
    let alpha = sin_w0 / std::f64::consts::SQRT_2;
    let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

    let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
    let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
    let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
    let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
    let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
    let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;

    let inv_a0 = 1.0 / a0;
    BiquadCoeffs {
        b0: b0 * inv_a0,
        b1: b1 * inv_a0,
        b2: b2 * inv_a0,
        a1: a1 * inv_a0,
        a2: a2 * inv_a0,
    }
}

fn calc_peaking(f0: f64, db_gain: f64, q: f64, fs: f64) -> BiquadCoeffs {
    if db_gain.abs() < 0.05 || fs <= 0.0 {
        return BiquadCoeffs { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0 };
    }
    let f0 = f0.min(fs * 0.42);
    let a = 10.0f64.powf(db_gain / 40.0);
    let w0 = 2.0 * std::f64::consts::PI * f0 / fs;
    let cos_w0 = w0.cos();
    let sin_w0 = w0.sin();
    let alpha = sin_w0 / (2.0 * q);

    let b0 = 1.0 + alpha * a;
    let b1 = -2.0 * cos_w0;
    let b2 = 1.0 - alpha * a;
    let a0 = 1.0 + alpha / a;
    let a1 = -2.0 * cos_w0;
    let a2 = 1.0 - alpha / a;

    let inv_a0 = 1.0 / a0;
    BiquadCoeffs {
        b0: b0 * inv_a0,
        b1: b1 * inv_a0,
        b2: b2 * inv_a0,
        a1: a1 * inv_a0,
        a2: a2 * inv_a0,
    }
}

fn calc_high_shelf(f0: f64, db_gain: f64, fs: f64) -> BiquadCoeffs {
    if db_gain.abs() < 0.05 || fs <= 0.0 {
        return BiquadCoeffs { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0 };
    }
    let f0 = f0.min(fs * 0.42);
    let a = 10.0f64.powf(db_gain / 40.0);
    let w0 = 2.0 * std::f64::consts::PI * f0 / fs;
    let cos_w0 = w0.cos();
    let sin_w0 = w0.sin();
    let alpha = sin_w0 / std::f64::consts::SQRT_2;
    let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

    let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
    let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
    let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
    let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
    let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
    let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;

    let inv_a0 = 1.0 / a0;
    BiquadCoeffs {
        b0: b0 * inv_a0,
        b1: b1 * inv_a0,
        b2: b2 * inv_a0,
        a1: a1 * inv_a0,
        a2: a2 * inv_a0,
    }
}

pub struct DspFilterSource<I> {
    input: I,
    dsp_settings: Arc<Mutex<DspSettings>>,
    current_settings: DspSettings,
    channels: usize,
    sample_rate: f32,
    current_channel: usize,
    bass_coeffs: BiquadCoeffs,
    mid_coeffs: BiquadCoeffs,
    treble_coeffs: BiquadCoeffs,
    bass_states: Vec<BiquadState>,
    mid_states: Vec<BiquadState>,
    treble_states: Vec<BiquadState>,
    graphic_coeffs: [BiquadCoeffs; 10],
    graphic_states: Vec<Vec<BiquadState>>,
    cf_lp_l: f64,
    cf_lp_r: f64,
    cf_alpha: f64,
    sample_counter: usize,

    // Loudness Normalization & Peak Limiter state
    loudness_env: f32,
    current_gain: f32,
    peak_env: f32,

    // Equal-Power Crossfade / Smooth Transition state
    fade_in_total_frames: usize,
    current_fade_in_frame: usize,
    fade_out_trigger: Arc<AtomicBool>,
    fade_out_total_frames: usize,
    current_fade_out_frame: usize,
    is_fading_out: bool,
    fade_out_complete: bool,
    current_fade_factor: f32,
}

fn eq_coeffs_for(s: &DspSettings, sr: f64) -> (BiquadCoeffs, BiquadCoeffs, BiquadCoeffs) {
    (
        calc_low_shelf(140.0, s.bass_db as f64, sr),
        calc_peaking(1000.0, s.mid_db as f64, 0.85, sr),
        calc_high_shelf(4000.0, s.treble_db as f64, sr),
    )
}

const GRAPHIC_FREQS: [f64; 10] = [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];

fn graphic_coeffs_for(s: &DspSettings, sr: f64) -> [BiquadCoeffs; 10] {
    std::array::from_fn(|i| {
        calc_peaking(GRAPHIC_FREQS[i], s.eq_bands[i].clamp(-12.0, 12.0) as f64, std::f64::consts::SQRT_2, sr)
    })
}

impl<I> DspFilterSource<I>
where
    I: rodio::Source<Item = rodio::Sample>,
{
    pub fn new(input: I, dsp_settings: Arc<Mutex<DspSettings>>) -> Self {
        let ch = (input.channels().get() as usize).max(1);
        let sr = input.sample_rate().get() as f32;
        let sr64 = sr.max(1.0) as f64;
        let s = *dsp_settings.lock().unwrap_or_else(|e| e.into_inner());
        let (bass_coeffs, mid_coeffs, treble_coeffs) = eq_coeffs_for(&s, sr64);
        let graphic_coeffs = graphic_coeffs_for(&s, sr64);
        let rc = 1.0 / (2.0 * std::f64::consts::PI * 700.0);
        let dt = 1.0 / sr64;
        let cf_alpha = dt / (rc + dt);

        let xfade = s.crossfade_seconds;
        let fade_in_secs = if xfade >= 0.05 { xfade } else { 0.04 };
        let fade_out_secs = if xfade >= 0.05 { xfade } else { 0.04 };
        let fade_in_total_frames = (sr * fade_in_secs).round() as usize;
        let fade_out_total_frames = (sr * fade_out_secs).round() as usize;

        Self {
            input,
            dsp_settings,
            current_settings: s,
            channels: ch,
            sample_rate: sr,
            current_channel: 0,
            bass_coeffs,
            mid_coeffs,
            treble_coeffs,
            bass_states: vec![BiquadState::default(); ch],
            mid_states: vec![BiquadState::default(); ch],
            treble_states: vec![BiquadState::default(); ch],
            graphic_coeffs,
            graphic_states: (0..10).map(|_| vec![BiquadState::default(); ch]).collect(),
            cf_lp_l: 0.0,
            cf_lp_r: 0.0,
            cf_alpha,
            sample_counter: 0,
            loudness_env: 0.04,
            current_gain: 1.0,
            peak_env: 0.0,
            fade_in_total_frames,
            current_fade_in_frame: 0,
            fade_out_trigger: Arc::new(AtomicBool::new(false)),
            fade_out_total_frames,
            current_fade_out_frame: 0,
            is_fading_out: false,
            fade_out_complete: false,
            current_fade_factor: 1.0,
        }
    }

    /// Obtain a handle to smoothly fade out this audio source when stopping or switching tracks.
    pub fn fade_handle(&self) -> FadeHandle {
        FadeHandle {
            trigger: self.fade_out_trigger.clone(),
        }
    }
}

impl<I> Iterator for DspFilterSource<I>
where
    I: rodio::Source<Item = rodio::Sample>,
{
    type Item = rodio::Sample;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        if self.fade_out_complete {
            return None;
        }

        let mut sample = self.input.next()?;

        let ch = self.current_channel;
        self.current_channel = (self.current_channel + 1) % self.channels;

        // Advance equal-power fade envelopes frame by frame (aligned across all channels)
        if ch == 0 {
            if !self.is_fading_out && self.fade_out_trigger.load(Ordering::Relaxed) {
                self.is_fading_out = true;
                self.current_fade_out_frame = 0;
            }

            let mut factor = 1.0f32;

            if self.current_fade_in_frame < self.fade_in_total_frames {
                let t = self.current_fade_in_frame as f32 / self.fade_in_total_frames as f32;
                factor *= (t * std::f32::consts::FRAC_PI_2).sin();
                self.current_fade_in_frame += 1;
            }

            if self.is_fading_out {
                if self.current_fade_out_frame < self.fade_out_total_frames {
                    let t = self.current_fade_out_frame as f32 / self.fade_out_total_frames as f32;
                    factor *= (t * std::f32::consts::FRAC_PI_2).cos().max(0.0);
                    self.current_fade_out_frame += 1;
                } else {
                    self.fade_out_complete = true;
                    return None;
                }
            }

            self.current_fade_factor = factor;
        }

        sample *= self.current_fade_factor;

        self.sample_counter += 1;
        if self.sample_counter >= 128 {
            self.sample_counter = 0;
            if let Ok(latest) = self.dsp_settings.try_lock() {
                if (latest.bass_db - self.current_settings.bass_db).abs() > 0.05
                    || (latest.mid_db - self.current_settings.mid_db).abs() > 0.05
                    || (latest.treble_db - self.current_settings.treble_db).abs() > 0.05
                    || latest.eq_bands != self.current_settings.eq_bands
                    || (latest.preamp_db - self.current_settings.preamp_db).abs() > 0.05
                    || latest.normalize != self.current_settings.normalize
                    || (latest.crossfade_seconds - self.current_settings.crossfade_seconds).abs() > 0.05
                    || latest.eq_enabled != self.current_settings.eq_enabled
                    || latest.auto_headroom != self.current_settings.auto_headroom
                    || (latest.crossfeed - self.current_settings.crossfeed).abs() > 0.005
                    || (latest.balance - self.current_settings.balance).abs() > 0.005
                {
                    let sr64 = self.sample_rate.max(1.0) as f64;
                    self.current_settings = *latest;
                    let (b, m, t) = eq_coeffs_for(&self.current_settings, sr64);
                    self.bass_coeffs = b;
                    self.mid_coeffs = m;
                    self.treble_coeffs = t;
                    self.graphic_coeffs = graphic_coeffs_for(&self.current_settings, sr64);
                    let xfade = self.current_settings.crossfade_seconds;
                    let fade_out_secs = if xfade >= 0.05 { xfade } else { 0.04 };
                    self.fade_out_total_frames = (self.sample_rate * fade_out_secs).round() as usize;
                }
            }
        }

        let eq_on = self.current_settings.eq_enabled;
        let is_eq_active = eq_on
            && (self.current_settings.bass_db.abs() > 0.05
                || self.current_settings.mid_db.abs() > 0.05
                || self.current_settings.treble_db.abs() > 0.05);
        let is_graphic_active = eq_on && self.current_settings.eq_bands.iter().any(|v| v.abs() > 0.05);
        let crossfeed_amt = self.current_settings.crossfeed.clamp(0.0, 1.0);
        let balance_amt = self.current_settings.balance.clamp(-1.0, 1.0);
        let is_crossfeed_active = self.channels == 2 && crossfeed_amt >= 0.01;
        let is_balance_active = self.channels == 2 && balance_amt.abs() >= 0.01;

        let is_fading = self.current_fade_in_frame < self.fade_in_total_frames || self.is_fading_out;

        // Pristine bit-perfect passthrough when DSP chain is flat/bypassed and not fading
        if !is_eq_active
            && !is_graphic_active
            && (!eq_on || self.current_settings.preamp_db.abs() < 0.05)
            && !self.current_settings.normalize
            && !is_crossfeed_active
            && !is_balance_active
            && !is_fading
        {
            return Some(sample.clamp(-1.0, 1.0));
        }

        if ch < self.channels {
            let mut s64 = sample as f64;

            // Optional auto-headroom scales EQ boosts (not Preamp) so Preamp remains genuine gain control
            if self.current_settings.auto_headroom && (is_eq_active || is_graphic_active) {
                let max_boost = if is_eq_active {
                    self.current_settings
                        .bass_db
                        .max(self.current_settings.mid_db)
                        .max(self.current_settings.treble_db)
                        .max(0.0)
                } else {
                    0.0
                }
                .max(if is_graphic_active {
                    self.current_settings.eq_bands.iter().copied().fold(0.0f32, f32::max)
                } else {
                    0.0
                });
                if max_boost > 0.05 {
                    let headroom = 10.0f64.powf(-((max_boost as f64) * 0.5).min(6.0) / 20.0);
                    s64 *= headroom;
                }
            }

            if is_eq_active {
                s64 = self.bass_states[ch].process(s64, &self.bass_coeffs);
                s64 = self.mid_states[ch].process(s64, &self.mid_coeffs);
                s64 = self.treble_states[ch].process(s64, &self.treble_coeffs);
            }
            if is_graphic_active {
                for band in 0..10 {
                    s64 = self.graphic_states[band][ch].process(s64, &self.graphic_coeffs[band]);
                }
            }

            if eq_on && self.current_settings.preamp_db.abs() >= 0.05 {
                s64 *= 10.0f64.powf(self.current_settings.preamp_db.clamp(-12.0, 12.0) as f64 / 20.0);
            }

            if is_crossfeed_active {
                let input_ch = s64;
                let feed = crossfeed_amt as f64 * 0.28;
                if ch == 0 {
                    s64 = input_ch + feed * self.cf_lp_r;
                    self.cf_lp_l += self.cf_alpha * (input_ch - self.cf_lp_l);
                } else {
                    s64 = input_ch + feed * self.cf_lp_l;
                    self.cf_lp_r += self.cf_alpha * (input_ch - self.cf_lp_r);
                }
            }

            if is_balance_active {
                let b = balance_amt as f64;
                let bal_gain = if ch == 0 { 1.0 - b.max(0.0) } else { 1.0 + b.min(0.0) };
                s64 *= bal_gain;
            }

            sample = s64 as f32;

            if self.current_settings.normalize {
                // 1. Stereo-linked RMS loudness leveler (Spotify -14 LUFS style, zero pumping/muffling)
                let sr = self.sample_rate.max(8000.0);
                let s_sq = sample * sample;
                let rms_alpha = if s_sq > self.loudness_env {
                    1.0 / (sr * 0.12)
                } else {
                    1.0 / (sr * 0.80)
                };
                self.loudness_env += rms_alpha * (s_sq - self.loudness_env);

                if ch == 0 {
                    let rms = self.loudness_env.max(0.0).sqrt();
                    const NOISE_FLOOR: f32 = 0.008;
                    const TARGET_RMS: f32 = 0.28;
                    let target_gain = if rms > NOISE_FLOOR {
                        (TARGET_RMS / rms).clamp(0.50, 2.4)
                    } else {
                        1.0
                    };
                    let gain_alpha = 1.0 / (sr * 0.06);
                    self.current_gain += gain_alpha * (target_gain - self.current_gain);
                }

                sample *= self.current_gain;

                // 2. Transparent peak limiter only on true overs (> -0.7 dBFS)
                let abs_boosted = sample.abs();
                if abs_boosted > self.peak_env {
                    self.peak_env += 0.25 * (abs_boosted - self.peak_env);
                } else {
                    self.peak_env += 0.0005 * (abs_boosted - self.peak_env);
                }
                if self.peak_env > 0.92 {
                    sample *= 0.92 / self.peak_env;
                }
            }
        }

        // Smooth saturation knee at -0.54 dBFS (0.94) preserves full track punch while preventing digital overs
        let abs_out = sample.abs();
        let clamped = if abs_out > 0.94 {
            sample.signum() * (0.94 + 0.06 * ((abs_out - 0.94) / 0.06).tanh())
        } else {
            sample
        };
        Some(clamped.clamp(-1.0, 1.0))
    }
}

impl<I> rodio::Source for DspFilterSource<I>
where
    I: rodio::Source<Item = rodio::Sample>,
{
    #[inline]
    fn current_span_len(&self) -> Option<usize> {
        self.input.current_span_len()
    }

    #[inline]
    fn channels(&self) -> std::num::NonZero<u16> {
        self.input.channels()
    }

    #[inline]
    fn sample_rate(&self) -> std::num::NonZero<u32> {
        self.input.sample_rate()
    }

    #[inline]
    fn total_duration(&self) -> Option<Duration> {
        self.input.total_duration()
    }

    #[inline]
    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        for state in &mut self.bass_states {
            *state = BiquadState::default();
        }
        for state in &mut self.mid_states {
            *state = BiquadState::default();
        }
        for state in &mut self.treble_states {
            *state = BiquadState::default();
        }
        for states in &mut self.graphic_states {
            for state in states {
                *state = BiquadState::default();
            }
        }
        self.cf_lp_l = 0.0;
        self.cf_lp_r = 0.0;
        self.loudness_env = 0.04;
        self.current_gain = 1.0;
        self.peak_env = 0.0;
        // Smooth 30ms de-click fade-in after seeking
        self.current_fade_in_frame = 0;
        self.fade_in_total_frames = (self.sample_rate * 0.03).round() as usize;
        self.is_fading_out = false;
        self.fade_out_complete = false;
        self.fade_out_trigger.store(false, Ordering::Relaxed);
        self.input.try_seek(pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct SineSource {
        freq: f32,
        amplitude: f32,
        idx: usize,
        len: usize,
    }

    impl Iterator for SineSource {
        type Item = f32;
        fn next(&mut self) -> Option<f32> {
            if self.idx >= self.len {
                return None;
            }
            let t = self.idx as f32 / 48000.0;
            self.idx += 1;
            Some(self.amplitude * (2.0 * std::f32::consts::PI * self.freq * t).sin())
        }
    }

    impl rodio::Source for SineSource {
        fn current_span_len(&self) -> Option<usize> { None }
        fn channels(&self) -> std::num::NonZero<u16> { std::num::NonZero::new(1).unwrap() }
        fn sample_rate(&self) -> std::num::NonZero<u32> { std::num::NonZero::new(48000).unwrap() }
        fn total_duration(&self) -> Option<Duration> { None }
        fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
            self.idx = (pos.as_secs_f32() * 48000.0) as usize;
            Ok(())
        }
    }

    fn measure_rms(freq: f32, settings: DspSettings) -> f32 {
        let dsp = Arc::new(Mutex::new(settings));
        let src = DspFilterSource::new(SineSource { freq, amplitude: 0.2, idx: 0, len: 4800 }, dsp);
        let samples: Vec<f32> = src.skip(1000).collect();
        let sum_sq: f32 = samples.iter().map(|s| s * s).sum();
        (sum_sq / samples.len() as f32).sqrt()
    }

    #[test]
    fn dsp_eq_modifies_frequency_response() {
        let flat_low = measure_rms(80.0, DspSettings::default());
        let boosted_low = measure_rms(80.0, DspSettings { bass_db: 12.0, ..DspSettings::default() });
        assert!(boosted_low > flat_low * 1.2, "expected 80Hz RMS boost: flat={flat_low}, boosted={boosted_low}");

        let flat_high = measure_rms(7000.0, DspSettings::default());
        let boosted_high = measure_rms(7000.0, DspSettings { treble_db: 12.0, ..DspSettings::default() });
        assert!(boosted_high > flat_high * 1.2, "expected 7kHz RMS boost: flat={flat_high}, boosted={boosted_high}");
    }

    #[test]
    fn dsp_normalization_levels_quiet_audio() {
        // Quiet audio at 0.04 amplitude (-28 dBFS)
        let dsp_off = Arc::new(Mutex::new(DspSettings { normalize: false, ..DspSettings::default() }));
        let src_off = DspFilterSource::new(SineSource { freq: 440.0, amplitude: 0.04, idx: 0, len: 9600 }, dsp_off);
        let samples_off: Vec<f32> = src_off.skip(4000).collect();
        let rms_off: f32 = (samples_off.iter().map(|s| s * s).sum::<f32>() / samples_off.len() as f32).sqrt();

        let dsp_on = Arc::new(Mutex::new(DspSettings { normalize: true, ..DspSettings::default() }));
        let src_on = DspFilterSource::new(SineSource { freq: 440.0, amplitude: 0.04, idx: 0, len: 9600 }, dsp_on);
        let samples_on: Vec<f32> = src_on.skip(4000).collect();
        let rms_on: f32 = (samples_on.iter().map(|s| s * s).sum::<f32>() / samples_on.len() as f32).sqrt();

        // Leveler must boost quiet track loudness significantly towards target
        assert!(rms_on > rms_off * 1.4, "Normalization should boost quiet tracks: off={rms_off}, on={rms_on}");
    }

    #[test]
    fn dsp_normalization_limits_loud_peaks() {
        // Blasting audio at 1.1 amplitude
        let dsp = Arc::new(Mutex::new(DspSettings { normalize: true, ..DspSettings::default() }));
        let src = DspFilterSource::new(SineSource { freq: 440.0, amplitude: 1.1, idx: 0, len: 9600 }, dsp);
        let samples: Vec<f32> = src.collect();
        let max_peak = samples.iter().map(|s| s.abs()).fold(0.0f32, f32::max);

        // Peak limiter strictly enforces <= 0.95 to eliminate clipping distortion
        assert!(max_peak <= 0.96, "Peak limiter must clamp overs below 0.96: peak={max_peak}");
    }

    #[test]
    fn dsp_crossfade_fade_in_starts_at_zero_and_ramps_smoothly() {
        let dsp = Arc::new(Mutex::new(DspSettings { crossfade_seconds: 0.05, ..DspSettings::default() }));
        let src = DspFilterSource::new(SineSource { freq: 440.0, amplitude: 0.8, idx: 0, len: 4800 }, dsp);
        let samples: Vec<f32> = src.take(2400).collect();

        // First sample must start close to 0 to avoid harsh cuts / clicks
        assert!(samples[0].abs() < 0.05, "First sample must be near zero: got {}", samples[0]);
        // After fade-in finishes (around 2400 frames at 48kHz for 0.05s), amplitude reaches peak
        let late_peak = samples[2000..2400].iter().map(|s| s.abs()).fold(0.0f32, f32::max);
        assert!(late_peak > 0.7, "Late amplitude should reach full scale: got {late_peak}");
    }

    #[test]
    fn dsp_seek_resets_smoothing_state() {
        // Seek discontinuity must reset limiter/loudness state so a second segment
        // starts from neutral gain (1.0) instead of carrying prior attenuation.
        let dsp = Arc::new(Mutex::new(DspSettings { normalize: true, ..DspSettings::default() }));
        let mut src = DspFilterSource::new(SineSource { freq: 440.0, amplitude: 1.1, idx: 0, len: 96000 }, dsp);

        // Run hot: limiter engages and current_gain drops below 1.0
        let _: Vec<f32> = (&mut src).take(4000).collect();
        let gain_before = src.current_gain;
        assert!(gain_before <= 0.999, "gain must have been attenuated, got {gain_before}");

        // Seek forces reset of smoothing state
        use rodio::Source as _;
        src.try_seek(Duration::from_secs(1)).expect("seek should succeed");
        assert_eq!(src.current_gain, 1.0, "current_gain must reset to neutral after seek");
        assert_eq!(src.loudness_env, 0.04, "loudness_env must reset after seek");
        assert_eq!(src.peak_env, 0.0, "peak_env must reset after seek");
        assert!(!src.is_fading_out, "fade-out state must reset after seek");
        assert!(!src.fade_out_complete, "fade-out complete flag must reset after seek");
        // 30ms de-click fade-in rearmed: first sample after seek must start near zero
        let after: Vec<f32> = (&mut src).take(2400).collect();
        assert!(after[0].abs() < 0.05, "first post-seek sample must be near zero, got {}", after[0]);
    }

    #[test]
    fn dsp_crossfade_fade_out_terminates_source_cleanly() {
        let dsp = Arc::new(Mutex::new(DspSettings { crossfade_seconds: 0.05, ..DspSettings::default() }));
        let mut src = DspFilterSource::new(SineSource { freq: 440.0, amplitude: 0.8, idx: 0, len: 9600 }, dsp);
        let fade_h = src.fade_handle();

        // Read past initial fade in
        let _ = (&mut src).take(2500).count();

        // Trigger fade out
        fade_h.trigger_fade_out();

        // Consume until EOF
        let remaining: Vec<f32> = src.collect();
        // Fade out must complete within ~2400 frames and return None
        assert!(!remaining.is_empty(), "Should yield fade-out samples");
        assert!(remaining.len() <= 2600, "Should cleanly terminate after fade-out length: got {}", remaining.len());
        // Last sample before None must be near zero
        let last_val = remaining.last().copied().unwrap_or(1.0);
        assert!(last_val.abs() < 0.05, "Last sample before EOF must be near zero: got {last_val}");
    }

    /// All samples must be finite (not NaN or Infinity) for any sane input/settings combination.
    fn assert_all_finite(samples: &[f32], label: &str) {
        for (i, &s) in samples.iter().enumerate() {
            assert!(s.is_finite(), "{label}: sample[{i}] is not finite: {s}");
        }
    }

    /// Clamped output must always stay within [-1.0, 1.0].
    fn assert_bounded(samples: &[f32], label: &str) {
        for (i, &s) in samples.iter().enumerate() {
            assert!((s >= -1.0) && (s <= 1.0), "{label}: sample[{i}] out of bounds: {s}");
        }
    }

    #[test]
    fn dsp_flat_signal_always_finite_and_bounded() {
        let settings = DspSettings { preamp_db: 0.0, ..DspSettings::default() };
        let dsp = Arc::new(Mutex::new(settings));
        let src = DspFilterSource::new(SineSource { freq: 440.0, amplitude: 0.5, idx: 0, len: 4800 }, dsp);
        let samples: Vec<f32> = src.skip(500).collect();
        assert_all_finite(&samples, "flat_signal");
        assert_bounded(&samples, "flat_signal");
    }

    #[test]
    fn dsp_max_eq_boost_always_finite_and_bounded() {
        // All bands at +12 dB: most aggressive safe user-configurable EQ
        let settings = DspSettings {
            bass_db: 12.0,
            mid_db: 12.0,
            treble_db: 12.0,
            eq_bands: [12.0; 10],
            normalize: true,
            ..DspSettings::default()
        };
        let dsp = Arc::new(Mutex::new(settings));
        let src = DspFilterSource::new(SineSource { freq: 440.0, amplitude: 0.5, idx: 0, len: 4800 }, dsp);
        let samples: Vec<f32> = src.skip(500).collect();
        assert_all_finite(&samples, "max_boost");
        assert_bounded(&samples, "max_boost");
    }

    #[test]
    fn dsp_extreme_preamp_always_finite_and_bounded() {
        // Preamp at max safe clamp (+12 dB) with full-scale input
        let settings = DspSettings {
            preamp_db: 12.0,
            bass_db: 12.0,
            mid_db: 12.0,
            treble_db: 12.0,
            ..DspSettings::default()
        };
        let dsp = Arc::new(Mutex::new(settings));
        let src = DspFilterSource::new(SineSource { freq: 440.0, amplitude: 1.0, idx: 0, len: 4800 }, dsp);
        let samples: Vec<f32> = src.skip(500).collect();
        assert_all_finite(&samples, "extreme_preamp");
        assert_bounded(&samples, "extreme_preamp");
    }

    #[test]
    fn dsp_negative_preamp_always_finite_and_bounded() {
        // Deep attenuation -12 dB
        let settings = DspSettings { preamp_db: -12.0, ..DspSettings::default() };
        let dsp = Arc::new(Mutex::new(settings));
        let src = DspFilterSource::new(SineSource { freq: 440.0, amplitude: 1.0, idx: 0, len: 4800 }, dsp);
        let samples: Vec<f32> = src.skip(500).collect();
        assert_all_finite(&samples, "negative_preamp");
        assert_bounded(&samples, "negative_preamp");
    }

    #[test]
    fn dsp_soft_saturation_tanh_prevents_blowing_past_bounds() {
        // Massive EQ boost that would clip without tanh soft saturation
        let settings = DspSettings {
            bass_db: 20.0,
            mid_db: 20.0,
            treble_db: 20.0,
            eq_bands: [20.0; 10],
            normalize: false,
            preamp_db: 20.0,
            ..DspSettings::default()
        };
        let dsp = Arc::new(Mutex::new(settings));
        let src = DspFilterSource::new(SineSource { freq: 440.0, amplitude: 1.0, idx: 0, len: 4800 }, dsp);
        let samples: Vec<f32> = src.skip(500).collect();
        assert_all_finite(&samples, "soft_saturation");
        // tanh asymptotic limit is ~0.995, well within [-1,1]
        assert!(samples.iter().all(|&s| s >= -1.0 && s <= 1.0),
            "Soft saturation must keep samples in [-1,1]");
    }

    #[test]
    fn dsp_normalization_with_max_eq_boost_peak_still_bounded() {
        let settings = DspSettings {
            bass_db: 12.0,
            mid_db: 12.0,
            treble_db: 12.0,
            eq_bands: [12.0; 10],
            normalize: true,
            ..DspSettings::default()
        };
        let dsp = Arc::new(Mutex::new(settings));
        let src = DspFilterSource::new(SineSource { freq: 440.0, amplitude: 0.8, idx: 0, len: 9600 }, dsp);
        let samples: Vec<f32> = src.skip(2000).collect();
        let max_peak = samples.iter().map(|s| s.abs()).fold(0.0f32, f32::max);
        assert!(max_peak <= 0.97, "Normalization+EQ peak must stay ≤0.97: got {max_peak}");
    }

    struct StereoSource {
        freq: f32,
        left_amp: f32,
        right_amp: f32,
        frame: usize,
        ch: usize,
        frames: usize,
    }

    impl Iterator for StereoSource {
        type Item = f32;
        fn next(&mut self) -> Option<f32> {
            if self.frame >= self.frames {
                return None;
            }
            let t = self.frame as f32 / 48000.0;
            let amp = if self.ch == 0 { self.left_amp } else { self.right_amp };
            let s = amp * (2.0 * std::f32::consts::PI * self.freq * t).sin();
            if self.ch == 0 {
                self.ch = 1;
            } else {
                self.ch = 0;
                self.frame += 1;
            }
            Some(s)
        }
    }

    impl rodio::Source for StereoSource {
        fn current_span_len(&self) -> Option<usize> { None }
        fn channels(&self) -> std::num::NonZero<u16> { std::num::NonZero::new(2).unwrap() }
        fn sample_rate(&self) -> std::num::NonZero<u32> { std::num::NonZero::new(48000).unwrap() }
        fn total_duration(&self) -> Option<Duration> { None }
    }

    #[test]
    fn dsp_eq_bypass_is_bit_perfect() {
        let flat = measure_rms(125.0, DspSettings::default());
        let bypassed = measure_rms(
            125.0,
            DspSettings {
                eq_enabled: false,
                eq_bands: [12.0; 10],
                preamp_db: 6.0,
                ..DspSettings::default()
            },
        );
        assert!((flat - bypassed).abs() < 1e-6, "Bypassed EQ must match flat: flat={flat}, bypassed={bypassed}");
    }

    #[test]
    fn dsp_balance_attenuates_opposite_channel() {
        let dsp = Arc::new(Mutex::new(DspSettings { balance: 1.0, ..DspSettings::default() }));
        let src = DspFilterSource::new(
            StereoSource { freq: 440.0, left_amp: 0.5, right_amp: 0.5, frame: 0, ch: 0, frames: 4800 },
            dsp,
        );
        let samples: Vec<f32> = src.skip(1000).collect();
        let left_peak = samples.iter().step_by(2).map(|s| s.abs()).fold(0.0f32, f32::max);
        let right_peak = samples.iter().skip(1).step_by(2).map(|s| s.abs()).fold(0.0f32, f32::max);
        assert!(left_peak < 1e-5, "Left channel should be silent at balance +1.0: got {left_peak}");
        assert!(right_peak > 0.4, "Right channel should remain intact at balance +1.0: got {right_peak}");
    }

    #[test]
    fn dsp_crossfeed_blends_stereo_channels() {
        let dsp = Arc::new(Mutex::new(DspSettings { crossfeed: 0.75, ..DspSettings::default() }));
        let src = DspFilterSource::new(
            StereoSource { freq: 200.0, left_amp: 0.6, right_amp: 0.0, frame: 0, ch: 0, frames: 4800 },
            dsp,
        );
        let samples: Vec<f32> = src.skip(1000).collect();
        let right_peak = samples.iter().skip(1).step_by(2).map(|s| s.abs()).fold(0.0f32, f32::max);
        assert!(right_peak > 0.02, "Crossfeed should blend low-frequency L signal into R: got {right_peak}");
    }

    #[test]
    fn dsp_normalization_preserves_clarity_on_loud_dynamic_track() {
        let dsp = Arc::new(Mutex::new(DspSettings { normalize: true, ..DspSettings::default() }));
        let src = DspFilterSource::new(
            StereoSource { freq: 440.0, left_amp: 0.42, right_amp: 0.42, frame: 0, ch: 0, frames: 24000 },
            dsp,
        );
        let samples: Vec<f32> = src.skip(8000).collect();
        let rms: f32 = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt();
        assert!(rms >= 0.20, "RMS normalizer must not crush/muffle normal tracks: rms={rms}");
        for pair in samples.chunks_exact(2) {
            assert!((pair[0] - pair[1]).abs() < 1e-6, "Stereo-linked gain must preserve L/R balance");
        }
    }

}
