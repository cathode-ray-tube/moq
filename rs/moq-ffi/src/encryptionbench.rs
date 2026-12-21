// src/encryptionbench.rs

use std::time::Instant;

use ed25519_dalek::SigningKey as Ed25519SigningKey;
use fips204::traits::{KeyGen, SerDes};
use moq_secure::{
    decrypt_frame, encrypt_frame, InMemoryKeyStore, SigningKey, VerifyingKey,
};
use rand::{rngs::OsRng, RngCore};

use crate::error::MoqError;

const ITERATIONS: u32 = 100;
const KEY_ID: u8 = 1;

const ENCRYPTION_UNENCRYPTED: u8 = 0;
const ENCRYPTION_CHACHA20_POLY1305: u8 = 1;
const ENCRYPTION_AES_256_GCM: u8 = 2;

const ENCRYPTION_MODES: [(&str, u8); 3] = [
    ("unencrypted", ENCRYPTION_UNENCRYPTED),
    ("chacha20-poly1305", ENCRYPTION_CHACHA20_POLY1305),
    ("aes-256-gcm", ENCRYPTION_AES_256_GCM),
];

#[derive(Clone, Copy)]
enum SignatureAlgorithm {
    Ed25519,
    MlDsa44,
    MlDsa65,
    MlDsa87,
}

impl SignatureAlgorithm {
    const ALL: [Self; 4] = [
        Self::Ed25519,
        Self::MlDsa44,
        Self::MlDsa65,
        Self::MlDsa87,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Ed25519 => "ed25519",
            Self::MlDsa44 => "ml-dsa-44",
            Self::MlDsa65 => "ml-dsa-65",
            Self::MlDsa87 => "ml-dsa-87",
        }
    }
}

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

/// Run round-trip benchmarks for all supported signing and encryption
/// algorithms. Each sample uses a fresh AEAD key and starts its counter at 0.
///
/// Each frame is signed (`n_signed = 1`, `maybe_sign = true`). Key generation,
/// payload generation, and frame serialization are outside the timed sections.
#[uniffi::export]
pub fn benchmark_secure_round_trip() -> Result<CryptoBenchResult, MoqError> {
    let mut rng = OsRng;
    let mut samples =
        Vec::with_capacity(SignatureAlgorithm::ALL.len() * ENCRYPTION_MODES.len() * PROFILES.len());

    for signature_algorithm in SignatureAlgorithm::ALL {
        let mut signing_seed = [0u8; 32];
        rng.try_fill_bytes(&mut signing_seed)
            .map_err(|e| MoqError::BenchmarkRandom(e.to_string()))?;

        let (signing_key, verifying_key) =
            make_signing_keys(signature_algorithm, &signing_seed)?;

        for &(encryption_label, encryption_type) in &ENCRYPTION_MODES {
            // Use a fresh key for each algorithm/encryption combination.
            let mut aead_key = [0u8; 32];
            rng.try_fill_bytes(&mut aead_key)
                .map_err(|e| MoqError::BenchmarkRandom(e.to_string()))?;

            let mut key_store = InMemoryKeyStore::empty();
            key_store.set_key(KEY_ID, aead_key);

            for profile in &PROFILES {
                let mut payloads = Vec::with_capacity(ITERATIONS as usize);
                for _ in 0..ITERATIONS {
                    let mut payload = vec![0u8; profile.payload_size];
                    rng.try_fill_bytes(&mut payload)
                        .map_err(|e| MoqError::BenchmarkRandom(e.to_string()))?;
                    payloads.push(payload);
                }

                let mut frames = Vec::with_capacity(ITERATIONS as usize);
                let mut next_counter = 0u64;
                let encrypt_started = Instant::now();

                for payload in &payloads {
                    let counter = next_counter;
                    next_counter = next_counter
                        .checked_add(1)
                        .ok_or(MoqError::EncryptionCounterExhausted)?;

                    let frame = encrypt_frame(
                        &key_store,
                        &signing_key,
                        KEY_ID,
                        counter,
                        1, // Sign every frame.
                        true,
                        encryption_type,
                        0, // No padding.
                        payload,
                    )
                    .map_err(|e| MoqError::Secure(e.to_string()))?;

                    frames.push(frame);
                }

                let encrypt_ns = elapsed_ns(encrypt_started)?;

                // Serialization is intentionally excluded from both timings.
                let serialized_frames: Vec<Vec<u8>> = frames
                    .iter()
                    .map(|frame| frame.serialize())
                    .collect::<Result<_, _>>()
                    .map_err(|e| MoqError::Secure(e.to_string()))?;

                let mut lease_remaining = 0u8;
                let decrypt_started = Instant::now();

                for (frame_bytes, expected_payload) in
                    serialized_frames.iter().zip(&payloads)
                {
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
                    label: format!(
                        "{} / {} / {}",
                        signature_algorithm.label(),
                        encryption_label,
                        profile.label,
                    ),
                    payload_bytes: u32::try_from(profile.payload_size)
                        .map_err(|_| MoqError::BenchmarkTimingOverflow)?,
                    iterations: ITERATIONS,
                    encrypt_ns,
                    decrypt_ns,
                });
            }
        }
    }

    Ok(CryptoBenchResult {
        samples,
        round_trip_ok: true,
    })
}

fn make_signing_keys(
    algorithm: SignatureAlgorithm,
    seed: &[u8; 32],
) -> Result<(SigningKey, VerifyingKey), MoqError> {
    let keys = match algorithm {
        SignatureAlgorithm::Ed25519 => {
            let dalek_key = Ed25519SigningKey::from_bytes(seed);
            let public_key_bytes = dalek_key.verifying_key().to_bytes();

            let signing_key = SigningKey::import_ed25519_private_key(seed)
                .map_err(|e| MoqError::Secure(e.to_string()))?;
            let verifying_key =
                VerifyingKey::import_ed25519_public_key(&public_key_bytes)
                    .map_err(|e| MoqError::Secure(e.to_string()))?;

            (signing_key, verifying_key)
        }
        SignatureAlgorithm::MlDsa44 => {
            let (public_key, _) =
                fips204::ml_dsa_44::KG::keygen_from_seed(seed);
            let public_key_bytes = public_key.into_bytes();

            let signing_key = SigningKey::import_ml_dsa_44_private_key(seed)
                .map_err(|e| MoqError::Secure(e.to_string()))?;
            let verifying_key =
                VerifyingKey::import_ml_dsa_44_public_key(&public_key_bytes)
                    .map_err(|e| MoqError::Secure(e.to_string()))?;

            (signing_key, verifying_key)
        }
        SignatureAlgorithm::MlDsa65 => {
            let (public_key, _) =
                fips204::ml_dsa_65::KG::keygen_from_seed(seed);
            let public_key_bytes = public_key.into_bytes();

            let signing_key = SigningKey::import_ml_dsa_65_private_key(seed)
                .map_err(|e| MoqError::Secure(e.to_string()))?;
            let verifying_key =
                VerifyingKey::import_ml_dsa_65_public_key(&public_key_bytes)
                    .map_err(|e| MoqError::Secure(e.to_string()))?;

            (signing_key, verifying_key)
        }
        SignatureAlgorithm::MlDsa87 => {
            let (public_key, _) =
                fips204::ml_dsa_87::KG::keygen_from_seed(seed);
            let public_key_bytes = public_key.into_bytes();

            let signing_key = SigningKey::import_ml_dsa_87_private_key(seed)
                .map_err(|e| MoqError::Secure(e.to_string()))?;
            let verifying_key =
                VerifyingKey::import_ml_dsa_87_public_key(&public_key_bytes)
                    .map_err(|e| MoqError::Secure(e.to_string()))?;

            (signing_key, verifying_key)
        }
    };

    Ok(keys)
}

fn elapsed_ns(started: Instant) -> Result<u64, MoqError> {
    u64::try_from(started.elapsed().as_nanos())
        .map_err(|_| MoqError::BenchmarkTimingOverflow)
}
