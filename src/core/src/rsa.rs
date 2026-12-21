//! The RSA Plasmo Voice uses to hand over its audio key, written on `num-bigint` (the big
//! number crate the game already uses), so Earshot adds no crypto crate the game doesn't have.
//!
//! What Plasmo Voice needs, and all this does: make a key pair, give the public half as X.509
//! SubjectPublicKeyInfo DER (Java's `PublicKey.getEncoded`), and undo PKCS#1 v1.5 encryption
//! (Java's `Cipher.getInstance("RSA")`). The key lives for one connection and decrypts one
//! message the server sends; `encrypt` is the server's side, for the tests.
//!
//! The arithmetic isn't constant-time. That's acceptable here: the key is fresh for each
//! connection and decrypts a single message, so there's nothing to time repeatedly.
use num_bigint::BigUint;
use num_traits::{One, Zero};

/// The public exponent Java's `KeyPairGenerator` uses.
const E: u32 = 65_537;
/// Miller-Rabin rounds per candidate: a composite passes all of them with odds below 2^-80.
const ROUNDS: usize = 40;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    NoRandom,
    KeySize,
    /// The ciphertext isn't one this key made, or its padding is wrong.
    Decrypt,
    Der,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Error::NoRandom => "no random numbers from the system",
            Error::KeySize => "unsupported RSA key size",
            Error::Decrypt => "RSA decryption failed",
            Error::Der => "not an RSA public key",
        })
    }
}

fn random_bytes(n: usize) -> Result<Vec<u8>, Error> {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).map_err(|_| Error::NoRandom)?;
    Ok(b)
}

/// The odd primes below 2000, to throw out most candidates before Miller-Rabin.
fn small_primes() -> Vec<u32> {
    (3..2000u32).step_by(2).filter(|n| (3..).step_by(2).take_while(|d| d * d <= *n).all(|d| n % d != 0)).collect()
}

/// A random number in `[2, n - 2]`, for `n > 4`.
fn random_below(n: &BigUint) -> Result<BigUint, Error> {
    let bytes = (n.bits() as usize).div_ceil(8) + 8;
    let r = BigUint::from_bytes_be(&random_bytes(bytes)?);
    let two = BigUint::from(2u32);
    Ok(r % (n - 3u32) + two)
}

fn probably_prime(n: &BigUint, small: &[u32]) -> Result<bool, Error> {
    for &p in small {
        if (n % p).is_zero() {
            return Ok(*n == BigUint::from(p));
        }
    }
    let one = BigUint::one();
    let n1 = n - 1u32;
    let s = n1.trailing_zeros().unwrap_or(0);
    let d = &n1 >> s;
    'round: for _ in 0..ROUNDS {
        let a = random_below(n)?;
        let mut x = a.modpow(&d, n);
        if x == one || x == n1 {
            continue;
        }
        for _ in 1..s {
            x = x.modpow(&BigUint::from(2u32), n);
            if x == n1 {
                continue 'round;
            }
        }
        return Ok(false);
    }
    Ok(true)
}

/// A random prime of exactly `bits` bits, with its top two bits set (so two of them multiply to
/// exactly twice as many), and `p - 1` coprime to `E`.
fn random_prime(bits: usize, small: &[u32]) -> Result<BigUint, Error> {
    let bytes = bits.div_ceil(8);
    loop {
        let mut b = random_bytes(bytes)?;
        let extra = bytes * 8 - bits;
        b[0] &= 0xff >> extra;
        b[0] |= 0xc0 >> extra;
        *b.last_mut().unwrap() |= 1;
        let candidate = BigUint::from_bytes_be(&b);
        if ((&candidate - 1u32) % E).is_zero() {
            continue;
        }
        if probably_prime(&candidate, small)? {
            return Ok(candidate);
        }
    }
}

fn gcd(a: &BigUint, b: &BigUint) -> BigUint {
    let (mut a, mut b) = (a.clone(), b.clone());
    while !b.is_zero() {
        let r = &a % &b;
        a = b;
        b = r;
    }
    a
}

/// The public half: modulus and exponent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicKey {
    n: BigUint,
    e: BigUint,
}

/// A private key, with the public half it belongs to.
pub struct PrivateKey {
    public: PublicKey,
    d: BigUint,
}

impl PrivateKey {
    /// A new key pair with a modulus of `bits` bits (an even number from 512).
    pub fn generate(bits: usize) -> Result<Self, Error> {
        if bits < 512 || bits % 2 != 0 {
            return Err(Error::KeySize);
        }
        let small = small_primes();
        let e = BigUint::from(E);
        loop {
            let p = random_prime(bits / 2, &small)?;
            let q = random_prime(bits / 2, &small)?;
            if p == q {
                continue;
            }
            let n = &p * &q;
            if n.bits() as usize != bits {
                continue;
            }
            let (p1, q1) = (&p - 1u32, &q - 1u32);
            let lambda = &p1 / gcd(&p1, &q1) * &q1;
            let Some(d) = e.modinv(&lambda) else { continue };
            return Ok(Self { public: PublicKey { n, e }, d });
        }
    }

    pub fn public(&self) -> &PublicKey {
        &self.public
    }

    /// PKCS#1 v1.5 decryption (RFC 8017 7.2.2).
    pub fn decrypt(&self, data: &[u8]) -> Result<Vec<u8>, Error> {
        let k = self.public.size();
        if data.len() != k || k < 11 {
            return Err(Error::Decrypt);
        }
        let c = BigUint::from_bytes_be(data);
        if c >= self.public.n {
            return Err(Error::Decrypt);
        }
        let em = left_pad(&c.modpow(&self.d, &self.public.n).to_bytes_be(), k);
        if em[0] != 0 || em[1] != 2 {
            return Err(Error::Decrypt);
        }
        let zero = em[2..].iter().position(|&b| b == 0).ok_or(Error::Decrypt)? + 2;
        // At least 8 bytes of padding before the zero.
        if zero < 10 {
            return Err(Error::Decrypt);
        }
        Ok(em[zero + 1..].to_vec())
    }
}

fn left_pad(b: &[u8], k: usize) -> Vec<u8> {
    let mut out = vec![0u8; k.saturating_sub(b.len())];
    out.extend_from_slice(b);
    out
}

impl PublicKey {
    /// The modulus's length in bytes.
    pub fn size(&self) -> usize {
        (self.n.bits() as usize).div_ceil(8)
    }

    /// PKCS#1 v1.5 encryption (RFC 8017 7.2.1), as the server does it.
    pub fn encrypt(&self, message: &[u8]) -> Result<Vec<u8>, Error> {
        let k = self.size();
        if message.len() + 11 > k {
            return Err(Error::Decrypt);
        }
        let mut em = vec![0u8, 2];
        while em.len() < k - message.len() - 1 {
            em.extend(random_bytes(k)?.into_iter().filter(|&b| b != 0).take(k - message.len() - 1 - em.len()));
        }
        em.push(0);
        em.extend_from_slice(message);
        let c = BigUint::from_bytes_be(&em).modpow(&self.e, &self.n);
        Ok(left_pad(&c.to_bytes_be(), k))
    }

    /// X.509 SubjectPublicKeyInfo, DER: rsaEncryption with NULL parameters, then the PKCS#1
    /// RSAPublicKey (modulus and exponent) in a BIT STRING.
    pub fn to_der(&self) -> Vec<u8> {
        let rsa_key = der(0x30, &[der_uint(&self.n), der_uint(&self.e)].concat());
        let mut bits = vec![0u8];
        bits.extend_from_slice(&rsa_key);
        let algorithm = der(0x30, &[der(0x06, &RSA_ENCRYPTION), vec![0x05, 0x00]].concat());
        der(0x30, &[algorithm, der(0x03, &bits)].concat())
    }

    /// Reads what [`Self::to_der`] writes (and what Java's `getEncoded` gives).
    pub fn from_der(data: &[u8]) -> Result<Self, Error> {
        let mut spki = Der(data).take(0x30)?;
        let mut algorithm = spki.take(0x30)?;
        if algorithm.take(0x06)?.0 != RSA_ENCRYPTION {
            return Err(Error::Der);
        }
        let bits = spki.take(0x03)?.0;
        let (&0, rsa_key) = bits.split_first().ok_or(Error::Der)? else { return Err(Error::Der) };
        let mut rsa_key = Der(rsa_key).take(0x30)?;
        let n = BigUint::from_bytes_be(rsa_key.take(0x02)?.0);
        let e = BigUint::from_bytes_be(rsa_key.take(0x02)?.0);
        Ok(Self { n, e })
    }
}

/// 1.2.840.113549.1.1.1
const RSA_ENCRYPTION: [u8; 9] = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01];

fn der(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    let len = body.len();
    if len < 0x80 {
        out.push(len as u8);
    } else {
        let bytes: Vec<u8> = len.to_be_bytes().into_iter().skip_while(|&b| b == 0).collect();
        out.push(0x80 | bytes.len() as u8);
        out.extend(bytes);
    }
    out.extend_from_slice(body);
    out
}

/// A non-negative INTEGER: a leading zero when the top bit is set.
fn der_uint(n: &BigUint) -> Vec<u8> {
    let mut b = n.to_bytes_be();
    if b[0] & 0x80 != 0 {
        b.insert(0, 0);
    }
    der(0x02, &b)
}

/// A DER reader over one value's contents.
struct Der<'a>(&'a [u8]);

impl<'a> Der<'a> {
    /// The next value, which must have `tag`: its contents.
    fn take(&mut self, tag: u8) -> Result<Der<'a>, Error> {
        let (&t, rest) = self.0.split_first().ok_or(Error::Der)?;
        let (&first, mut rest) = rest.split_first().ok_or(Error::Der)?;
        if t != tag {
            return Err(Error::Der);
        }
        let len = if first < 0x80 {
            first as usize
        } else {
            let n = (first & 0x7f) as usize;
            if n == 0 || n > 4 || rest.len() < n {
                return Err(Error::Der);
            }
            let len = rest[..n].iter().fold(0usize, |a, &b| a << 8 | b as usize);
            rest = &rest[n..];
            len
        };
        if rest.len() < len {
            return Err(Error::Der);
        }
        let (body, after) = rest.split_at(len);
        self.0 = after;
        Ok(Der(body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_1024() {
        let key = PrivateKey::generate(1024).unwrap();
        assert_eq!(key.public().size(), 128);
        let sealed = key.public().encrypt(&[7u8; 16]).unwrap();
        assert_eq!(sealed.len(), 128);
        assert_eq!(key.decrypt(&sealed).unwrap(), [7u8; 16]);
    }

    #[test]
    fn der_round_trip_and_shape() {
        let key = PrivateKey::generate(1024).unwrap();
        let der = key.public().to_der();
        // SEQUENCE, long length, then the algorithm SEQUENCE: as Java writes a 1024-bit key
        // (30 81 9f 30 0d 06 09 2a 86 48 86 f7 0d 01 01 01 05 00 03 81 8d 00 30 81 89 02 81 81 00).
        assert_eq!(&der[..25], &[0x30, 0x81, 0x9f, 0x30, 0x0d, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01, 0x05, 0x00, 0x03, 0x81, 0x8d, 0x00, 0x30, 0x81, 0x89]);
        assert_eq!(der.len(), 162);
        assert_eq!(&der[der.len() - 5..], &[0x02, 0x03, 0x01, 0x00, 0x01], "e = 65537");
        assert_eq!(PublicKey::from_der(&der).unwrap(), *key.public());
    }

    #[test]
    fn known_key_decrypts_known_ciphertext() {
        // A fixed key from two known primes, 2^256 - 189 and 2^255 - 19, and a ciphertext made
        // by hand with fixed padding.
        let p = BigUint::parse_bytes(b"ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff43", 16).unwrap();
        let q = BigUint::parse_bytes(b"7fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffed", 16).unwrap();
        let small = small_primes();
        assert!(probably_prime(&p, &small).unwrap() && probably_prime(&q, &small).unwrap());
        let n = &p * &q;
        let (p1, q1) = (&p - 1u32, &q - 1u32);
        let lambda = &p1 / gcd(&p1, &q1) * &q1;
        let e = BigUint::from(E);
        let d = e.modinv(&lambda).unwrap();
        let key = PrivateKey { public: PublicKey { n: n.clone(), e: e.clone() }, d };
        // EM = 00 02 PS(0x11 x 45) 00 "hi" for a 64-byte modulus, encrypted by hand.
        let mut em = vec![0u8, 2];
        em.extend(std::iter::repeat_n(0x11u8, 64 - 3 - 2));
        em.push(0);
        em.extend_from_slice(b"hi");
        let c = left_pad(&BigUint::from_bytes_be(&em).modpow(&e, &n).to_bytes_be(), 64);
        assert_eq!(key.decrypt(&c).unwrap(), b"hi");
    }

    #[test]
    fn bad_padding_and_sizes_are_refused() {
        let key = PrivateKey::generate(512).unwrap();
        assert_eq!(key.decrypt(&[1u8; 10]), Err(Error::Decrypt));
        // A ciphertext of the right size whose plaintext isn't 00 02 ...: encrypt 00 01 ... raw.
        let k = key.public().size();
        let mut em = vec![0u8, 1];
        em.extend(std::iter::repeat_n(0xffu8, k - 3));
        em.push(0);
        let c = left_pad(&BigUint::from_bytes_be(&em).modpow(&key.public.e, &key.public.n).to_bytes_be(), k);
        assert_eq!(key.decrypt(&c), Err(Error::Decrypt));
        assert_eq!(PrivateKey::generate(511).err(), Some(Error::KeySize));
        assert_eq!(PublicKey::from_der(&[0x30, 0x00]), Err(Error::Der));
    }

    #[test]
    fn small_numbers_are_classified() {
        let small = small_primes();
        for (n, prime) in [(2003u32, true), (2005, false), (7919, true), (7917, false), (104_729, true)] {
            assert_eq!(probably_prime(&BigUint::from(n), &small).unwrap(), prime, "{n}");
        }
        // A Carmichael number.
        assert!(!probably_prime(&BigUint::from(561u32), &small).unwrap());
    }
}
