// Pure-Rust RSA-PKCS#1 v1.5 public-key encryption (zero extra crates, GPL-3.0-only).
//
// Implements just enough of RSA for the BiliPai password-login flow:
//   * ASN.1 DER / PEM SPKI parsing to recover the `modulus` and `publicExponent`.
//   * Little-endian `u64` big-integer arithmetic with a binary long-division reducer.
//   * Modular exponentiation via square-and-multiply.
//   * PKCS#1 v1.5 type-2 padding with non-zero random padding bytes from `rand`.
//
// This module never touches private key material: it only consumes a public SPKI PEM.

use std::cmp::Ordering;

use base64::Engine as _;
use rand::rngs::OsRng;
use rand::RngCore;

use crate::error::CoreError;

const RSA_ENCRYPTION_OID: [u8; 9] = [0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x01, 0x01];

/// Minimal arbitrary-precision unsigned integer backed by little-endian `u64` limbs.
#[derive(Clone, Debug, PartialEq, Eq)]
struct BigUint {
    limbs: Vec<u64>,
}

impl BigUint {
    fn zero() -> Self {
        Self { limbs: Vec::new() }
    }

    fn one() -> Self {
        Self { limbs: vec![1] }
    }

    fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    fn normalize(mut limbs: Vec<u64>) -> Self {
        while limbs.last().copied() == Some(0) {
            limbs.pop();
        }
        Self { limbs }
    }

    fn from_be_bytes(bytes: &[u8]) -> Self {
        let mut limbs = Vec::with_capacity(bytes.len() / 8 + 1);
        let mut end = bytes.len();
        while end > 0 {
            let start = end.saturating_sub(8);
            let mut word: u64 = 0;
            for &byte in &bytes[start..end] {
                word = (word << 8) | u64::from(byte);
            }
            limbs.push(word);
            end = start;
        }
        Self::normalize(limbs)
    }

    fn bit_len(&self) -> usize {
        match self.limbs.last() {
            None => 0,
            Some(&top) => (self.limbs.len() - 1) * 64 + (64 - top.leading_zeros() as usize),
        }
    }

    fn byte_len(&self) -> usize {
        self.bit_len().div_ceil(8)
    }

    fn bit(&self, index: usize) -> bool {
        let limb = index / 64;
        let offset = index % 64;
        self.limbs
            .get(limb)
            .is_some_and(|word| (word >> offset) & 1 == 1)
    }

    fn set_low_bit(&mut self) {
        if let Some(first) = self.limbs.first_mut() {
            *first |= 1;
        } else {
            self.limbs.push(1);
        }
    }

    fn shl_one(&mut self) {
        let mut carry = 0u64;
        for limb in self.limbs.iter_mut() {
            let next = *limb >> 63;
            *limb = (*limb << 1) | carry;
            carry = next;
        }
        if carry != 0 {
            self.limbs.push(carry);
        }
    }

    fn compare(&self, other: &Self) -> Ordering {
        if self.limbs.len() != other.limbs.len() {
            return self.limbs.len().cmp(&other.limbs.len());
        }
        for (left, right) in self.limbs.iter().rev().zip(other.limbs.iter().rev()) {
            match left.cmp(right) {
                Ordering::Equal => continue,
                ord => return ord,
            }
        }
        Ordering::Equal
    }

    fn subtract_in_place(&mut self, other: &Self) {
        let mut borrow: u128 = 0;
        for (index, limb) in self.limbs.iter_mut().enumerate() {
            let current = u128::from(*limb);
            let subtrahend = u128::from(other.limbs.get(index).copied().unwrap_or(0)) + borrow;
            if current >= subtrahend {
                *limb = (current - subtrahend) as u64;
                borrow = 0;
            } else {
                *limb = ((1u128 << 64) + current - subtrahend) as u64;
                borrow = 1;
            }
        }
        while self.limbs.last().copied() == Some(0) {
            self.limbs.pop();
        }
    }

    fn mul_big(&self, other: &Self) -> Self {
        if self.is_zero() || other.is_zero() {
            return Self::zero();
        }
        let mut result = vec![0u64; self.limbs.len() + other.limbs.len() + 1];
        for (i, &left) in self.limbs.iter().enumerate() {
            let mut carry: u128 = 0;
            let multiplier = u128::from(left);
            for (j, &right) in other.limbs.iter().enumerate() {
                let index = i + j;
                let acc = u128::from(result[index]);
                let product = multiplier * u128::from(right) + acc + carry;
                result[index] = product as u64;
                carry = product >> 64;
            }
            let mut index = i + other.limbs.len();
            while carry != 0 {
                let acc = u128::from(result[index]) + carry;
                result[index] = acc as u64;
                carry = acc >> 64;
                index += 1;
            }
        }
        Self::normalize(result)
    }

    fn rem_big(&self, divisor: &Self) -> Self {
        if divisor.is_zero() {
            return Self::zero();
        }
        if self.compare(divisor) == Ordering::Less {
            return self.clone();
        }
        let mut remainder = Self::zero();
        for index in (0..self.bit_len()).rev() {
            remainder.shl_one();
            if self.bit(index) {
                remainder.set_low_bit();
            }
            if remainder.compare(divisor) != Ordering::Less {
                remainder.subtract_in_place(divisor);
            }
        }
        remainder
    }

    fn modpow(&self, exponent: &Self, modulus: &Self) -> Self {
        if modulus.is_zero() {
            return Self::zero();
        }
        let mut result = Self::one().rem_big(modulus);
        let mut base = self.rem_big(modulus);
        for index in 0..exponent.bit_len() {
            if exponent.bit(index) {
                result = result.mul_big(&base).rem_big(modulus);
            }
            base = base.mul_big(&base).rem_big(modulus);
        }
        result
    }

    fn to_be_bytes_fixed(&self, len: usize) -> Vec<u8> {
        let mut out = vec![0u8; len];
        for (limb_index, &limb) in self.limbs.iter().enumerate() {
            let bytes = limb.to_be_bytes();
            for (byte_index, &byte) in bytes.iter().enumerate() {
                let pos_from_right = limb_index * 8 + (7 - byte_index);
                if pos_from_right < len {
                    out[len - 1 - pos_from_right] = byte;
                }
            }
        }
        out
    }
}

/// DER TLV reader restricted to the subset used by SubjectPublicKeyInfo.
struct DerReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> DerReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn read_tlv(&mut self) -> Result<(u8, &'a [u8]), CoreError> {
        let tag = *self
            .data
            .get(self.pos)
            .ok_or_else(|| der_error("truncated tag"))?;
        self.pos += 1;

        let first = *self
            .data
            .get(self.pos)
            .ok_or_else(|| der_error("truncated length"))?;
        self.pos += 1;

        let length = if first & 0x80 == 0 {
            usize::from(first)
        } else {
            let count = usize::from(first & 0x7F);
            if count == 0 || count > 4 {
                return Err(der_error("unsupported DER length encoding"));
            }
            let mut value: usize = 0;
            for _ in 0..count {
                let byte = *self
                    .data
                    .get(self.pos)
                    .ok_or_else(|| der_error("truncated long length"))?;
                self.pos += 1;
                value = (value << 8) | usize::from(byte);
            }
            value
        };

        let end = self
            .pos
            .checked_add(length)
            .ok_or_else(|| der_error("DER length overflow"))?;
        let value = self
            .data
            .get(self.pos..end)
            .ok_or_else(|| der_error("truncated DER value"))?;
        self.pos = end;
        Ok((tag, value))
    }
}

fn der_error(message: &str) -> CoreError {
    CoreError::Auth(format!("invalid RSA public key DER: {message}"))
}

fn strip_leading_zeros(bytes: &[u8]) -> &[u8] {
    let mut index = 0;
    while index + 1 < bytes.len() && bytes[index] == 0 {
        index += 1;
    }
    &bytes[index..]
}

fn parse_spki(der: &[u8]) -> Result<(Vec<u8>, Vec<u8>), CoreError> {
    let mut outer = DerReader::new(der);
    let (outer_tag, outer_body) = outer.read_tlv()?;
    if outer_tag != 0x30 {
        return Err(der_error("SubjectPublicKeyInfo is not a SEQUENCE"));
    }

    let mut spki = DerReader::new(outer_body);
    let (algorithm_tag, algorithm_body) = spki.read_tlv()?;
    if algorithm_tag != 0x30 {
        return Err(der_error("AlgorithmIdentifier is not a SEQUENCE"));
    }
    if !algorithm_body
        .windows(RSA_ENCRYPTION_OID.len())
        .any(|window| window == RSA_ENCRYPTION_OID.as_slice())
    {
        return Err(der_error("AlgorithmIdentifier is not rsaEncryption"));
    }

    let (bit_string_tag, bit_string_body) = spki.read_tlv()?;
    if bit_string_tag != 0x03 {
        return Err(der_error("missing subjectPublicKey BIT STRING"));
    }
    let unused_bits = *bit_string_body
        .first()
        .ok_or_else(|| der_error("empty subjectPublicKey BIT STRING"))?;
    if unused_bits != 0 {
        return Err(der_error("unsupported non-zero BIT STRING unused bits"));
    }
    let rsa_der = bit_string_body
        .get(1..)
        .ok_or_else(|| der_error("truncated subjectPublicKey BIT STRING"))?;

    let mut rsa_reader = DerReader::new(rsa_der);
    let (rsa_tag, rsa_body) = rsa_reader.read_tlv()?;
    if rsa_tag != 0x30 {
        return Err(der_error("RSAPublicKey is not a SEQUENCE"));
    }

    let mut integers = DerReader::new(rsa_body);
    let (modulus_tag, modulus_bytes) = integers.read_tlv()?;
    if modulus_tag != 0x02 {
        return Err(der_error("modulus is not an INTEGER"));
    }
    let (exponent_tag, exponent_bytes) = integers.read_tlv()?;
    if exponent_tag != 0x02 {
        return Err(der_error("publicExponent is not an INTEGER"));
    }

    Ok((
        strip_leading_zeros(modulus_bytes).to_vec(),
        strip_leading_zeros(exponent_bytes).to_vec(),
    ))
}

fn pem_to_der(pem: &str) -> Result<Vec<u8>, CoreError> {
    let mut body = String::new();
    let mut in_body = false;
    for raw_line in pem.lines() {
        let line = raw_line.trim();
        if line.starts_with("-----BEGIN") {
            in_body = true;
            continue;
        }
        if line.starts_with("-----END") {
            break;
        }
        if in_body {
            body.push_str(line);
        }
    }
    if body.is_empty() {
        return Err(CoreError::Auth(
            "RSA public key PEM has no body".to_string(),
        ));
    }
    base64::engine::general_purpose::STANDARD
        .decode(body.as_bytes())
        .map_err(|err| CoreError::Auth(format!("invalid RSA public key base64: {err}")))
}

/// An RSA public key recovered from a PEM-encoded SubjectPublicKeyInfo.
#[derive(Clone, Debug)]
pub struct RsaPublicKey {
    modulus: BigUint,
    exponent: BigUint,
}

impl RsaPublicKey {
    /// Parses a PEM `-----BEGIN PUBLIC KEY-----` SubjectPublicKeyInfo block.
    pub fn from_pem_spki(pem: &str) -> Result<Self, CoreError> {
        let der = pem_to_der(pem)?;
        let (modulus_bytes, exponent_bytes) = parse_spki(&der)?;
        let modulus = BigUint::from_be_bytes(&modulus_bytes);
        let exponent = BigUint::from_be_bytes(&exponent_bytes);
        if modulus.is_zero() || exponent.is_zero() {
            return Err(CoreError::Auth(
                "RSA public key is degenerate".to_string(),
            ));
        }
        Ok(Self { modulus, exponent })
    }

    /// Length of the modulus in bytes (`k` in PKCS#1).
    pub fn key_size_bytes(&self) -> usize {
        self.modulus.byte_len()
    }

    /// Big-endian modulus bytes without a leading sign byte.
    pub fn modulus_be(&self) -> Vec<u8> {
        self.modulus.to_be_bytes_fixed(self.modulus.byte_len())
    }

    /// Big-endian public exponent bytes.
    pub fn exponent_be(&self) -> Vec<u8> {
        let mut bytes = self.exponent.to_be_bytes_fixed(self.exponent.byte_len().max(1));
        if bytes.is_empty() {
            bytes.push(0);
        }
        bytes
    }

    /// RSA-encrypts `message` with PKCS#1 v1.5 type-2 padding, returning `k` ciphertext bytes.
    pub fn encrypt(&self, message: &[u8]) -> Result<Vec<u8>, CoreError> {
        let block = pkcs1v15_pad(message, self.key_size_bytes())?;
        self.raw_public_op(&block)
    }

    /// Applies the raw textbook RSA public operation (`block^e mod n`) to a full-size block.
    pub fn raw_public_op(&self, block: &[u8]) -> Result<Vec<u8>, CoreError> {
        let base = BigUint::from_be_bytes(block);
        if base.compare(&self.modulus) != Ordering::Less {
            return Err(CoreError::Auth(
                "RSA input block is not smaller than the modulus".to_string(),
            ));
        }
        let cipher = base.modpow(&self.exponent, &self.modulus);
        Ok(cipher.to_be_bytes_fixed(self.key_size_bytes()))
    }
}

/// Builds a PKCS#1 v1.5 type-2 padded block `00 || 02 || PS || 00 || M`.
pub fn pkcs1v15_pad(message: &[u8], key_len: usize) -> Result<Vec<u8>, CoreError> {
    if key_len < 11 || message.len() + 11 > key_len {
        return Err(CoreError::InvalidInput(
            "RSA message too long for the key size".to_string(),
        ));
    }
    let padding_len = key_len - message.len() - 3;

    let mut out = Vec::with_capacity(key_len);
    out.push(0x00);
    out.push(0x02);

    let mut rng = OsRng;
    let mut padding = vec![0u8; padding_len];
    for slot in padding.iter_mut() {
        let mut candidate = 0u8;
        while candidate == 0 {
            rng.fill_bytes(std::slice::from_mut(&mut candidate));
        }
        *slot = candidate;
    }
    out.extend_from_slice(&padding);
    out.push(0x00);
    out.extend_from_slice(message);
    Ok(out)
}

/// Computes `base^exponent mod modulus` for big-endian byte inputs, returning a fixed-size result.
pub fn modpow_bytes(base_be: &[u8], exponent_be: &[u8], modulus_be: &[u8]) -> Vec<u8> {
    let modulus = BigUint::from_be_bytes(modulus_be);
    if modulus.is_zero() {
        return vec![0u8; modulus_be.len()];
    }
    let base = BigUint::from_be_bytes(base_be).rem_big(&modulus);
    let exponent = BigUint::from_be_bytes(exponent_be);
    base.modpow(&exponent, &modulus)
        .to_be_bytes_fixed(modulus_be.len())
}
