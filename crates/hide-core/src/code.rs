//! The code a person shares: their public key written as an `npub` (NIP-19, bech32), as Code.swift
//! and the HIDE web write it.

use crate::keys::KEY_BYTES;

const PREFIX: &str = "npub";
const ALPHABET: &[u8; 32] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";

/// The code of a public key.
pub(crate) fn encode(public_key: &[u8; KEY_BYTES]) -> String {
    let mut groups = Vec::with_capacity(52 + 6);
    let (mut buffer, mut bits) = (0u32, 0u32);
    for &byte in public_key {
        buffer = (buffer << 8 | u32::from(byte)) & 0xfff;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            groups.push((buffer >> bits & 31) as u8);
        }
    }
    if bits > 0 {
        groups.push((buffer << (5 - bits) & 31) as u8);
    }
    let mut values = expanded(PREFIX);
    values.extend_from_slice(&groups);
    values.extend_from_slice(&[0; 6]);
    let check = polymod(&values) ^ 1;
    groups.extend((0..6).map(|i| (check >> (5 * (5 - i)) & 31) as u8));

    let mut code = String::with_capacity(PREFIX.len() + 1 + groups.len());
    code.push_str(PREFIX);
    code.push('1');
    code.extend(groups.iter().map(|&g| char::from(ALPHABET[usize::from(g)])));
    code
}

fn expanded(prefix: &str) -> Vec<u8> {
    let bytes = prefix.as_bytes();
    let mut values: Vec<u8> = bytes.iter().map(|b| b >> 5).collect();
    values.push(0);
    values.extend(bytes.iter().map(|b| b & 31));
    values
}

fn polymod(values: &[u8]) -> u32 {
    const GENERATORS: [u32; 5] = [
        0x3b6a_57b2,
        0x2650_8e6d,
        0x1ea1_19fa,
        0x3d42_33dd,
        0x2a14_62b3,
    ];
    let mut check: u32 = 1;
    for &value in values {
        let top = check >> 25;
        check = (check & 0x1ff_ffff) << 5 ^ u32::from(value);
        for (bit, generator) in GENERATORS.iter().enumerate() {
            if top >> bit & 1 == 1 {
                check ^= generator;
            }
        }
    }
    check
}
