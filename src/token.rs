//! Parser token generation: 32 random bytes, base64 raw-url encoded
//! (identical to `internal/token` in the Go original).

use base64::Engine;
use rand::RngCore;

const TOKEN_SIZE: usize = 32;

pub fn generate_token() -> String {
    let mut bytes = [0u8; TOKEN_SIZE];
    rand::rng().fill_bytes(&mut bytes);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}
