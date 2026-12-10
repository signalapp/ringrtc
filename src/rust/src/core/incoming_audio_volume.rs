//
// Copyright 2026 Signal Messenger, LLC
// SPDX-License-Identifier: AGPL-3.0-only
//

//! Changes the volume of one remote device's audio on this device only.
//!
//! WebRTC decodes and mixes incoming audio itself, so the only place RingRTC sees one
//! device's audio on its own is the Opus frame it decrypts. To change the volume, each
//! decrypted frame is decoded, scaled and encoded again before WebRTC gets it. This uses
//! the Opus library that is already part of WebRTC.

/// The plaintext buffer to ask for when a frame will be encoded again: room for the
/// largest Opus packet (120 ms, six 20 ms frames of up to 1275 bytes, plus the header).
pub const MAX_FRAME_SIZE: usize = 6 * 1275 + 7;

/// The loudest volume allowed, as a multiple of the original.
pub const MAX_VOLUME: f32 = 2.0;

// An Opus packet this small is DTX (silence); it is passed on unchanged.
const OPUS_DTX_MAX_FRAME_SIZE: usize = 2;

#[derive(Default)]
pub struct IncomingAudioVolume {
    // The volume asked for, and the volume the last frame ended at. A change is spread
    // over the next frame, so it doesn't click.
    target_volume: f32,
    applied_volume: f32,
    transcoder: Option<opus::Transcoder>,
    transcoder_failed: bool,
}

impl IncomingAudioVolume {
    pub fn new(volume: f32) -> Self {
        Self {
            target_volume: volume,
            applied_volume: volume,
            ..Default::default()
        }
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.target_volume = volume;
    }

    /// True once the volume is back to normal, so frames can be left alone again.
    pub fn is_unchanged(&self) -> bool {
        self.target_volume == 1.0 && self.applied_volume == 1.0
    }

    /// Rewrites the Opus frame in `buffer[..len]` at the new volume and returns its new
    /// length. If the frame can't be decoded or encoded again, it is left as it was.
    pub fn process(&mut self, buffer: &mut [u8], len: usize) -> usize {
        if len <= OPUS_DTX_MAX_FRAME_SIZE {
            return len;
        }
        if self.transcoder.is_none() && !self.transcoder_failed {
            self.transcoder = opus::Transcoder::new();
            if self.transcoder.is_none() {
                warn!("IncomingAudioVolume: can't create an Opus decoder and encoder");
                self.transcoder_failed = true;
            }
        }
        if self.transcoder_failed {
            // Frames play at their original volume, so a return to 1.0 is already done.
            self.applied_volume = self.target_volume;
            return len;
        }
        let Some(transcoder) = &mut self.transcoder else {
            return len;
        };

        let (from, to) = (self.applied_volume, self.target_volume);
        match transcoder.transcode(buffer, len, |samples| apply_volume(samples, from, to)) {
            Some(new_len) => {
                self.applied_volume = to;
                new_len
            }
            None => len,
        }
    }
}

/// Scales the samples, moving evenly from one volume to the other across them.
fn apply_volume(samples: &mut [i16], from: f32, to: f32) {
    let step = (to - from) / samples.len().max(1) as f32;
    for (i, sample) in samples.iter_mut().enumerate() {
        let volume = from + step * (i + 1) as f32;
        *sample = (f32::from(*sample) * volume)
            .round()
            .clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16;
    }
}

#[cfg(feature = "native")]
mod opus {
    use std::os::raw::{c_int, c_uchar};

    const SAMPLE_RATE: i32 = 48_000;
    // Group calls send mono.
    const CHANNELS: c_int = 1;
    // 120 ms, the longest Opus packet.
    const MAX_SAMPLES: usize = 5760;

    const OPUS_OK: c_int = 0;
    const OPUS_APPLICATION_VOIP: c_int = 2048;
    const OPUS_SET_BITRATE_REQUEST: c_int = 4002;
    const OPUS_SET_COMPLEXITY_REQUEST: c_int = 4010;
    // The frames are only decoded again on this device, so the bitrate can be well
    // above what was sent, to keep the quality.
    const BITRATE: c_int = 64_000;
    const COMPLEXITY: c_int = 5;

    #[repr(C)]
    struct OpusDecoder {
        _private: [u8; 0],
    }

    #[repr(C)]
    struct OpusEncoder {
        _private: [u8; 0],
    }

    // From the Opus library linked into WebRTC (opus.h).
    unsafe extern "C" {
        fn opus_decoder_create(fs: i32, channels: c_int, error: *mut c_int) -> *mut OpusDecoder;
        fn opus_decode(
            st: *mut OpusDecoder,
            data: *const c_uchar,
            len: i32,
            pcm: *mut i16,
            frame_size: c_int,
            decode_fec: c_int,
        ) -> c_int;
        fn opus_decoder_destroy(st: *mut OpusDecoder);
        fn opus_encoder_create(
            fs: i32,
            channels: c_int,
            application: c_int,
            error: *mut c_int,
        ) -> *mut OpusEncoder;
        fn opus_encode(
            st: *mut OpusEncoder,
            pcm: *const i16,
            frame_size: c_int,
            data: *mut c_uchar,
            max_data_bytes: i32,
        ) -> i32;
        fn opus_encoder_ctl(st: *mut OpusEncoder, request: c_int, ...) -> c_int;
        fn opus_encoder_destroy(st: *mut OpusEncoder);
    }

    pub struct Transcoder {
        decoder: *mut OpusDecoder,
        encoder: *mut OpusEncoder,
        samples: Vec<i16>,
        encoded: Vec<u8>,
    }

    // The decoder and encoder are plain memory that is only used through &mut self.
    unsafe impl Send for Transcoder {}

    impl Transcoder {
        pub fn new() -> Option<Self> {
            let mut error: c_int = 0;
            let decoder = unsafe { opus_decoder_create(SAMPLE_RATE, CHANNELS, &mut error) };
            if decoder.is_null() || error != OPUS_OK {
                return None;
            }
            let encoder = unsafe {
                opus_encoder_create(SAMPLE_RATE, CHANNELS, OPUS_APPLICATION_VOIP, &mut error)
            };
            // From here on, Drop frees whatever was created.
            let transcoder = Self {
                decoder,
                encoder,
                samples: vec![0; MAX_SAMPLES],
                encoded: vec![0; super::MAX_FRAME_SIZE],
            };
            if encoder.is_null() || error != OPUS_OK {
                return None;
            }
            unsafe {
                opus_encoder_ctl(encoder, OPUS_SET_BITRATE_REQUEST, BITRATE);
                opus_encoder_ctl(encoder, OPUS_SET_COMPLEXITY_REQUEST, COMPLEXITY);
            }
            Some(transcoder)
        }

        /// Decodes the frame in `buffer[..len]`, changes its samples and encodes it back
        /// into `buffer`. Returns the new length, or None if the frame was left alone.
        pub fn transcode(
            &mut self,
            buffer: &mut [u8],
            len: usize,
            change: impl FnOnce(&mut [i16]),
        ) -> Option<usize> {
            let decoded = unsafe {
                opus_decode(
                    self.decoder,
                    buffer.as_ptr(),
                    i32::try_from(len).ok()?,
                    self.samples.as_mut_ptr(),
                    MAX_SAMPLES as c_int,
                    0,
                )
            };
            let decoded = usize::try_from(decoded).ok().filter(|&n| n > 0)?;

            change(&mut self.samples[..decoded]);

            let encoded = unsafe {
                opus_encode(
                    self.encoder,
                    self.samples.as_ptr(),
                    decoded as c_int,
                    self.encoded.as_mut_ptr(),
                    self.encoded.len() as i32,
                )
            };
            let encoded = usize::try_from(encoded).ok().filter(|&n| n > 0)?;
            buffer
                .get_mut(..encoded)?
                .copy_from_slice(&self.encoded[..encoded]);
            Some(encoded)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn rms(samples: &[i16]) -> f64 {
            let sum: f64 = samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
            (sum / samples.len() as f64).sqrt()
        }

        fn decode(transcoder: &mut Transcoder, packet: &[u8]) -> Vec<i16> {
            let decoded = unsafe {
                opus_decode(
                    transcoder.decoder,
                    packet.as_ptr(),
                    packet.len() as i32,
                    transcoder.samples.as_mut_ptr(),
                    MAX_SAMPLES as c_int,
                    0,
                )
            };
            transcoder.samples[..usize::try_from(decoded).unwrap()].to_vec()
        }

        #[test]
        fn transcode_changes_the_volume() {
            // A sender, the filter, and two receivers: one gets the original frames,
            // the other the frames at half volume.
            let sender = Transcoder::new().unwrap();
            let mut filter = Transcoder::new().unwrap();
            let mut original_receiver = Transcoder::new().unwrap();
            let mut filtered_receiver = Transcoder::new().unwrap();

            let (mut original, mut filtered) = (Vec::new(), Vec::new());
            for frame in 0..25 {
                // 20 ms of a 440 Hz tone.
                let tone: Vec<i16> = (0..960)
                    .map(|i| {
                        let t = (frame * 960 + i) as f32 / SAMPLE_RATE as f32;
                        ((2.0 * std::f32::consts::PI * 440.0 * t).sin() * 8000.0) as i16
                    })
                    .collect();
                let mut packet = vec![0u8; super::super::MAX_FRAME_SIZE];
                let len = unsafe {
                    opus_encode(
                        sender.encoder,
                        tone.as_ptr(),
                        960,
                        packet.as_mut_ptr(),
                        packet.len() as i32,
                    )
                };
                let len = usize::try_from(len).unwrap();

                let decoded = decode(&mut original_receiver, &packet[..len]);
                let new_len = filter
                    .transcode(&mut packet, len, |samples| {
                        super::super::apply_volume(samples, 0.5, 0.5)
                    })
                    .unwrap();
                let decoded_filtered = decode(&mut filtered_receiver, &packet[..new_len]);

                // Skip the first frames while the codecs settle.
                if frame >= 10 {
                    original.extend(decoded);
                    filtered.extend(decoded_filtered);
                }
            }

            let ratio = rms(&filtered) / rms(&original);
            assert!((0.45..0.55).contains(&ratio), "volume ratio {ratio}");
        }
    }

    impl Drop for Transcoder {
        fn drop(&mut self) {
            unsafe {
                if !self.decoder.is_null() {
                    opus_decoder_destroy(self.decoder);
                }
                if !self.encoder.is_null() {
                    opus_encoder_destroy(self.encoder);
                }
            }
        }
    }
}

// Without WebRTC (as in tests) there is no Opus, so frames are left alone.
#[cfg(not(feature = "native"))]
mod opus {
    pub struct Transcoder;

    impl Transcoder {
        pub fn new() -> Option<Self> {
            None
        }

        pub fn transcode(
            &mut self,
            _buffer: &mut [u8],
            _len: usize,
            _change: impl FnOnce(&mut [i16]),
        ) -> Option<usize> {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_volume_scales_and_ramps() {
        let mut samples = [1000i16; 4];
        apply_volume(&mut samples, 1.0, 1.0);
        assert_eq!(samples, [1000; 4]);

        apply_volume(&mut samples, 0.5, 0.5);
        assert_eq!(samples, [500; 4]);

        // Spread from 1x to 2x over the frame, ending exactly at 2x.
        let mut samples = [1000i16; 4];
        apply_volume(&mut samples, 1.0, 2.0);
        assert_eq!(samples, [1250, 1500, 1750, 2000]);
    }

    #[test]
    fn apply_volume_clips_instead_of_wrapping() {
        let mut samples = [30000i16, -30000];
        apply_volume(&mut samples, 2.0, 2.0);
        assert_eq!(samples, [i16::MAX, i16::MIN]);
    }

    #[test]
    fn dtx_frames_are_left_alone() {
        let mut volume = IncomingAudioVolume::new(0.5);
        let mut buffer = [1u8, 2, 3];
        assert_eq!(volume.process(&mut buffer, 2), 2);
        assert_eq!(buffer, [1, 2, 3]);
    }

    #[test]
    fn is_unchanged_waits_for_the_volume_to_settle() {
        let mut volume = IncomingAudioVolume::new(0.5);
        assert!(!volume.is_unchanged());
        volume.set_volume(1.0);
        // The last frame still played at 0.5.
        assert!(!volume.is_unchanged());
        assert!(IncomingAudioVolume::new(1.0).is_unchanged());
    }
}
