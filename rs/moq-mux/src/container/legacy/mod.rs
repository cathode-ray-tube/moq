//! The original hang wire format.
//!
//! Each moq frame holds one media frame: a VarInt-encoded timestamp
//! followed by the raw codec bitstream. Simple but ad-hoc; new
//! broadcasts should use [`crate::container::loc`] instead.

use std::{
    sync::atomic::{AtomicU64, Ordering},
    task::Poll,
};

use bytes::Buf;
use moq_secure::{encrypt_frame, InMemoryKeyStore, SigningKey};

use crate::container::{Container, Frame};

/// One encryption key supplied through the Kotlin/native boundary.
#[derive(Clone)]
pub struct EncryptionKey {
    pub id: u8,
    pub key: [u8; 32],
}

/// Encryption and signing settings shared by the per-track Wire instances.
///
/// `key_id` is deliberately not here: each Wire is constructed for a
/// specific track and receives that track's selected key ID separately.
#[derive(Clone)]
pub struct EncryptionConfig {
    pub keys: Vec<EncryptionKey>,
    /// A 32-byte seed imported according to `signature_type`.
    pub signing_key: [u8; 32],
    /// One of moq-secure's `SIG_*` constants.
    pub signature_type: u8,
    pub initial_counter: u64,
    pub n_signed: u8,
    pub maybe_sign: bool,
    pub encryption_type: u8,
    pub pad_len: u32,
}

/// Plaintext legacy wire format.
///
/// Kept as a value named `Wire` for compatibility with callers that passed
/// `Wire` directly as a value before it became a stateful struct.
#[allow(non_upper_case_globals)]
pub const Wire: Wire = Wire { secure: None };

/// Hang Legacy wire format. One instance serves one track.
pub struct Wire {
    secure: Option<SecureConfig>,
}

struct SecureConfig {
    key_store: InMemoryKeyStore,
    signing_key: SigningKey,
    key_id: u8,
    counter: AtomicU64,
    n_signed: u8,
    maybe_sign: bool,
    encryption_type: u8,
    pad_len: u32,
}

impl Default for Wire {
    fn default() -> Self {
        Self { secure: None }
    }
}

impl Wire {
    /// Construct a Wire for one track.
    ///
    /// `key_id` selects that track's encryption key from `config.keys`.
    /// Pass `None` for `config` to leave this Wire unencrypted.
    pub fn new(
        config: Option<EncryptionConfig>,
        key_id: u8,
    ) -> Result<Self, crate::Error> {
        let Some(config) = config else {
            return Ok(Self::default());
        };

        let signing_key = match config.signature_type {
            moq_secure::SIG_ED25519 => {
                SigningKey::import_ed25519_private_key(&config.signing_key)
            }
            moq_secure::SIG_ML_DSA_44 => {
                SigningKey::import_ml_dsa_44_private_key(&config.signing_key)
            }
            moq_secure::SIG_ML_DSA_65 => {
                SigningKey::import_ml_dsa_65_private_key(&config.signing_key)
            }
            moq_secure::SIG_ML_DSA_87 => {
                SigningKey::import_ml_dsa_87_private_key(&config.signing_key)
            }
            other => {
                return Err(crate::Error::Secure(format!(
                    "unsupported signature type: {other}"
                )));
            }
        }
        .map_err(|err| crate::Error::Secure(err.to_string()))?;

        let mut key_store = InMemoryKeyStore::empty();
        for key in config.keys {
            key_store.set_key(key.id, key.key);
        }

        Ok(Self {
            secure: Some(SecureConfig {
                key_store,
                signing_key,
                key_id,
                counter: AtomicU64::new(config.initial_counter),
                n_signed: config.n_signed,
                maybe_sign: config.maybe_sign,
                encryption_type: config.encryption_type,
                pad_len: config.pad_len,
            }),
        })
    }
}

impl Container for Wire {
    type Error = crate::Error;

   fn write(
    &self,
    group: &mut moq_net::group::Producer,
    frames: &[Frame],
) -> Result<(), Self::Error> {
    for frame in frames {
        let hang_frame = hang::container::Frame {
            timestamp: frame.timestamp,
            payload: frame.payload.clone(),
        };

        if let Some(secure) = &self.secure {
            // Encode the complete legacy frame: timestamp VarInt + media payload.
            let mut plaintext = bytes::BytesMut::new();
            hang_frame.encode(&mut plaintext)?;

            // Reserve a unique counter value; never wrap and reuse it.
            let ctr = secure
                .counter
                .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |ctr| {
                    ctr.checked_add(1)
                })
                .map_err(|_| crate::Error::EncryptionCounterExhausted)?;

            let secure_payload: bytes::Bytes = encrypt_frame(
                &secure.key_store,
                &secure.signing_key,
                secure.key_id,
                ctr,
                secure.n_signed,
                secure.maybe_sign,
                secure.encryption_type,
                secure.pad_len,
                &plaintext,
            )
            .map_err(|err| crate::Error::Secure(err.to_string()))?
            .serialize()
            .map_err(|err| crate::Error::Secure(err.to_string()))?
            .into();

            // Write directly so hang_frame.write_to doesn't prepend a plaintext
            // timestamp VarInt in front of the secure-frame bytes.
            let info = moq_net::frame::Info {
                size: secure_payload.len() as u64,
                timestamp: frame.timestamp,
            };
            let mut moq_frame = group.create_frame(info)?;
            moq_frame.write(secure_payload)?;
            moq_frame.finish()?;
        } else {
            hang_frame.write_to(group)?;
        }
    }

    Ok(())
}


    fn poll_read(
        &self,
        group: &mut moq_net::group::Consumer,
        waiter: &kio::Waiter,
    ) -> Poll<Result<Option<Vec<Frame>>, Self::Error>> {
        use std::task::ready;

        loop {
            let Some(data) =
                ready!(group.poll_read_frame(waiter).map_err(hang::Error::from)?)
            else {
                return Poll::Ready(Ok(None));
            };

            let mut hang_frame = hang::container::Frame::decode(data.payload)?;
            if !hang_frame.payload.has_remaining() {
                continue;
            }

            let payload = hang_frame
                .payload
                .copy_to_bytes(hang_frame.payload.remaining());

            return Poll::Ready(Ok(Some(vec![Frame {
                timestamp: hang_frame.timestamp,
                payload,
                // Legacy doesn't carry the keyframe bit on the wire; the
                // wrapping Consumer fills it in from group position.
                keyframe: false,
                // Legacy carries no per-frame duration.
                duration: None,
            }])));
        }
    }
}
