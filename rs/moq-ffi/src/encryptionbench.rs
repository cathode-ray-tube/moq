// src/encryptionbench.rs

use std::time::Instant;

use ed25519_dalek::SigningKey;
use moq_secure::{decrypt_frame, encrypt_frame, InMemoryKeyStore};
use rand::{rngs::OsRng, RngCore};

use crate::error::MoqError;

const ITERATIONS: u32 = 100;
const KEY_ID: u8 = 1;

// From moq-secure's wire format:
// ENCRYPTION_CHACHA20_POLY1305 = 1
const ENCRYPTION_CHACHA20_POLY1305: u8 = 1;

struct Profile {
    label: &'static str,
    payload_size: usize,
}

const PROFILES: [Profile; 3] = [
    Profile {
        label: "audio packet",
        payload_size: 256,
    },
    Profile {
        label: "video frame",
        payload_size: 8 * 1024,
    },
    Profile {
        label: "video keyframe",
        payload_size: 64 * 1024,
    },
];

#[derive(uniffi::Record)]
pub struct CryptoBenchSample {
    pub label: String,
    pub payload_bytes: u32,
    pub iterations: u32,
    pub encrypt_ns: u64,
    pub decrypt_ns: u64,
}

#[derive(uniffi::Record)]
pub struct CryptoBenchResult {
    pub samples: Vec<CryptoBenchSample>,
    pub round_trip_ok: bool,
}

/// Run an encryption/decryption benchmark with fresh test keys and payloads.
///
/// Timing boundaries:
/// - Encryption: calls to `encrypt_frame` and storing the resulting frames.
/// - Decryption: `decrypt_frame`, including frame parsing and verification.
///
/// Frame serialization is outside those timed sections.
#[uniffi::export]
pub fn benchmark_secure_round_trip() -> Result<CryptoBenchResult, MoqError> {
    let mut rng = OsRng;

    // Fresh keys for every invocation. Each run therefore starts its counter
    // at zero without reusing a counter with the same key.
    let mut aead_key = [0u8; 32];
    let mut signing_key_bytes = [0u8; 32];

    rng.try_fill_bytes(&mut aead_key)
        .map_err(|e| MoqError::BenchmarkRandom(e.to_string()))?;
    rng.try_fill_bytes(&mut signing_key_bytes)
        .map_err(|e| MoqError::BenchmarkRandom(e.to_string()))?;

    let mut key_store = InMemoryKeyStore::empty();
    key_store.set_key(KEY_ID, aead_key);

    let signing_key = SigningKey::from_bytes(&signing_key_bytes);
    let verifying_key = signing_key.verifying_key();

    let mut samples = Vec::with_capacity(PROFILES.len());
    let mut next_counter = 0u64;

    for profile in &PROFILES {
        // Generate payloads before timing. These are random byte buffers of
        // representative sizes, not codec-generated media bitstreams.
        let mut payloads = Vec::with_capacity(ITERATIONS as usize);
        for _ in 0..ITERATIONS {
            let mut payload = vec![0u8; profile.payload_size];
            rng.try_fill_bytes(&mut payload)
                .map_err(|e| MoqError::BenchmarkRandom(e.to_string()))?;
            payloads.push(payload);
        }

        let mut frames = Vec::with_capacity(ITERATIONS as usize);

        let encrypt_started = Instant::now();

        for payload in &payloads {
            let ctr = next_counter;
            next_counter = next_counter
                .checked_add(1)
                .ok_or(MoqError::EncryptionCounterExhausted)?;

            let frame = encrypt_frame(
                &key_store,
                &signing_key,
                KEY_ID,
                ctr,
                1,     // n_signed: sign each frame
                true,  // maybe_sign
                ENCRYPTION_CHACHA20_POLY1305,
                0,     // pad_len
                payload,
            )
            .map_err(|e| MoqError::Secure(e.to_string()))?;

            frames.push(frame);
        }

        let encrypt_ns = elapsed_ns(encrypt_started)?;

        // Serialization is required because decrypt_frame accepts wire bytes.
        // Keep it outside the encryption and decryption timing intervals.
        let serialized_frames: Vec<Vec<u8>> =
            frames.iter().map(|frame| frame.serialize()).collect();

        let mut lease_remaining = 0u8;
        let decrypt_started = Instant::now();

        for (frame_bytes, expected_payload) in serialized_frames.iter().zip(&payloads) {
            let plaintext = decrypt_frame(
                &key_store,
                &verifying_key,
                &mut lease_remaining,
                frame_bytes,
            )
            .map_err(|e| MoqError::Secure(e.to_string()))?;

            if plaintext.as_slice() != expected_payload.as_slice() {
                return Err(MoqError::BenchmarkMismatch);
            }
        }

        let decrypt_ns = elapsed_ns(decrypt_started)?;

        samples.push(CryptoBenchSample {
            label: profile.label.to_owned(),
            payload_bytes: u32::try_from(profile.payload_size)
                .map_err(|_| MoqError::BenchmarkTimingOverflow)?,
            iterations: ITERATIONS,
            encrypt_ns,
            decrypt_ns,
        });
    }

    Ok(CryptoBenchResult {
        samples,
        round_trip_ok: true,
    })
}

fn elapsed_ns(started: Instant) -> Result<u64, MoqError> {
    u64::try_from(started.elapsed().as_nanos())
        .map_err(|_| MoqError::BenchmarkTimingOverflow)
}
