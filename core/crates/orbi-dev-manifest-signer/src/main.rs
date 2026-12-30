//! Development-only signer for QEMU kernel manifests.
//! The embedded seed is a public test vector and MUST NOT be used for releases.
use ed25519_dalek::{Signer, SigningKey};
use std::env;

const DEVELOPMENT_SEED: [u8; 32] = [
    0x9d, 0x61, 0xb1, 0x9d, 0xef, 0xfd, 0x5a, 0x60, 0xba, 0x84, 0x4a, 0xf4, 0x92, 0xec, 0x2c, 0xc4,
    0x44, 0x49, 0xc5, 0x69, 0x7b, 0x32, 0x69, 0x19, 0x70, 0x3b, 0xac, 0x03, 0x1c, 0xae, 0x7f, 0x60,
];

fn main() {
    let mut args = env::args().skip(1);
    let Some(hex) = args.next() else {
        eprintln!("usage: orbi-dev-manifest-signer CANONICAL_MESSAGE_HEX");
        std::process::exit(2);
    };
    if args.next().is_some() || hex.len() != 220 || !hex.is_ascii() {
        eprintln!("canonical message must be exactly 110 bytes encoded as hex");
        std::process::exit(2);
    }
    let mut message = [0u8; 110];
    for (index, byte) in message.iter_mut().enumerate() {
        let pair = &hex[index * 2..index * 2 + 2];
        *byte = u8::from_str_radix(pair, 16).unwrap_or_else(|_| {
            eprintln!("canonical message contains invalid hexadecimal");
            std::process::exit(2);
        });
    }
    let signing_key = SigningKey::from_bytes(&DEVELOPMENT_SEED);
    let signature = signing_key.sign(&message).to_bytes();
    for byte in signature {
        print!("{byte:02x}");
    }
    println!();
}
