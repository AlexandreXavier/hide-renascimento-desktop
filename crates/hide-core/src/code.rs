//! The code a person shares: their public key written as an `npub` (NIP-19, bech32), as Code.swift
//! and the HIDE web write it.

use crate::keys::{self, KEY_BYTES};

const PREFIX: &str = "npub";
const ALPHABET: &[u8; 32] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";
/// 32 bytes in 5-bit groups, and the 6 of the checksum.
const DATA_LENGTH: usize = 52 + 6;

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

/// The public key in a code, or in any text that contains one: a link, a line of a message, in
/// capitals or not. `None` when there is no code, its checksum fails or it is not a point of the
/// curve.
pub(crate) fn public_key_in(text: &str) -> Option<[u8; KEY_BYTES]> {
    let lowered: Vec<char> = text.to_lowercase().chars().collect();
    let start: Vec<char> = format!("{PREFIX}1").chars().collect();
    let length = start.len() + DATA_LENGTH;
    if lowered.len() < length {
        return None;
    }
    (0..=lowered.len() - length)
        .filter(|&at| lowered[at..at + start.len()] == start[..])
        .find_map(|at| decoded(&lowered[at + start.len()..at + length]))
}

/// The public key of the 58 characters after `npub1`, when they are one.
fn decoded(body: &[char]) -> Option<[u8; KEY_BYTES]> {
    let groups: Vec<u8> = body
        .iter()
        .map(|&c| {
            ALPHABET
                .iter()
                .position(|&a| char::from(a) == c)
                .map(|at| at as u8)
        })
        .collect::<Option<_>>()?;
    let mut values = expanded(PREFIX);
    values.extend_from_slice(&groups);
    if polymod(&values) != 1 {
        return None;
    }
    let mut bytes = Vec::with_capacity(KEY_BYTES);
    let (mut buffer, mut bits) = (0u32, 0u32);
    for &group in &groups[..groups.len() - 6] {
        buffer = (buffer << 5 | u32::from(group)) & 0xfff;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            bytes.push((buffer >> bits & 255) as u8);
        }
    }
    // What is left over is padding and must be zero.
    let key: [u8; KEY_BYTES] = bytes.try_into().ok()?;
    (buffer & ((1 << bits) - 1) == 0 && keys::is_public_key(&key)).then_some(key)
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
