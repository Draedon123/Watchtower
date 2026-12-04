use crate::{base_64, bit_vec::BitVec};

const U64_BITS: usize = u64::BITS as usize;
const U32_BITS: usize = u32::BITS as usize;
const U8_BITS: usize = u8::BITS as usize;

const INITIAL_HASH: [u32; 5] =
  [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];

struct Message<'a> {
  pub len: usize,
  pub bits: BitVec<'a>,
}

impl<'a> Message<'a> {
  pub fn from_bytes(bytes: &'a [u8]) -> Self {
    let len = bytes.len() * U8_BITS;
    let bits = BitVec::from_bytes(bytes);

    Self { len, bits }
  }
}

fn ch(x: u32, y: u32, z: u32) -> u32 {
  (x & y) ^ (!x & z)
}

fn parity(x: u32, y: u32, z: u32) -> u32 {
  x ^ y ^ z
}

fn maj(x: u32, y: u32, z: u32) -> u32 {
  (x & y) ^ (x & z) ^ (y & z)
}

fn f(x: u32, y: u32, z: u32, t: usize) -> u32 {
  if t <= 19 {
    ch(x, y, z)
  } else if t <= 39 {
    parity(x, y, z)
  } else if t <= 59 {
    maj(x, y, z)
  } else {
    parity(x, y, z)
  }
}

fn k(t: usize) -> u32 {
  if t <= 19 {
    0x5a827999
  } else if t <= 39 {
    0x6ed9eba1
  } else if t <= 59 {
    0x8f1bbcdc
  } else {
    0xca62c1d6
  }
}

fn pad(message: &mut Message) {
  let padding = (447 + 512 - (message.len % 512)) % 512;

  message.bits.resize(message.len + padding + 1 + U64_BITS);
  message.bits.set(message.len, true);
  message.bits.set_u64_be_aligned(
    (message.bits.len() - U64_BITS) / U8_BITS,
    message.len as u64,
  );
}

pub struct Sha1 {
  words: [u32; 5],
}

impl Sha1 {
  pub fn new(data: &[u8]) -> Self {
    let mut message = Message::from_bytes(data);
    pad(&mut message);

    let mut h = INITIAL_HASH;

    for i in 0..message.bits.len() / 512 {
      let mut w = [0u32; 80];

      (0..80).for_each(|t| {
        w[t] = if t <= 15 {
          message
            .bits
            .get_u32_be_aligned((U32_BITS / U8_BITS) * (i * 16 + t))
            .unwrap()
        } else {
          (w[t - 3] ^ w[t - 8] ^ w[t - 14] ^ w[t - 16]).rotate_left(1)
        }
      });

      let mut a = h[0];
      let mut b = h[1];
      let mut c = h[2];
      let mut d = h[3];
      let mut e = h[4];

      (0..80usize).for_each(|t| {
        let temp = a
          .rotate_left(5)
          .wrapping_add(f(b, c, d, t))
          .wrapping_add(e)
          .wrapping_add(k(t))
          .wrapping_add(w[t]);

        e = d;
        d = c;
        c = b.rotate_left(30);
        b = a;
        a = temp;
      });

      h[0] = h[0].wrapping_add(a);
      h[1] = h[1].wrapping_add(b);
      h[2] = h[2].wrapping_add(c);
      h[3] = h[3].wrapping_add(d);
      h[4] = h[4].wrapping_add(e);
    }

    Self { words: h }
  }

  pub fn words(&self) -> &[u32] {
    &self.words
  }

  pub fn to_bytes(&self) -> [u8; 20] {
    let mut bytes = [0u8; 20];

    for (i, word) in self.words.iter().enumerate() {
      bytes[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }

    bytes
  }

  pub fn to_base64(&self) -> String {
    base_64::encode(&self.to_bytes())
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn pad_test() {
    // ascii
    let a: u8 = 0x61;
    let b: u8 = 0x62;
    let c: u8 = 0x63;

    let data = vec![a, b, c];
    let bit_length = 8 * data.len() as u64;

    let mut message = Message::from_bytes(&data);
    pad(&mut message);

    assert_eq!(message.bits.len(), 512);

    assert_eq!(message.bits.get_u64_be_aligned(0), Some(0x6162638000000000));
    assert_eq!(message.bits.get_u64_be_aligned(8), Some(0));
    assert_eq!(message.bits.get_u64_be_aligned(2 * 8), Some(0));
    assert_eq!(message.bits.get_u64_be_aligned(3 * 8), Some(0));
    assert_eq!(message.bits.get_u64_be_aligned(4 * 8), Some(0));
    assert_eq!(message.bits.get_u64_be_aligned(5 * 8), Some(0));
    assert_eq!(message.bits.get_u64_be_aligned(6 * 8), Some(0));
    assert_eq!(message.bits.get_u64_be_aligned(7 * 8), Some(bit_length));
  }

  // https://di-mgt.com.au/sha_testvectors.html
  #[test]
  fn basic() {
    assert_eq!(
      Sha1::new(b"abc").words(),
      [0xa9993e36, 0x4706816a, 0xba3e2571, 0x7850c26c, 0x9cd0d89d]
    );
  }

  #[test]
  fn empty() {
    assert_eq!(
      Sha1::new(b"").words(),
      [0xda39a3ee, 0x5e6b4b0d, 0x3255bfef, 0x95601890, 0xafd80709]
    );
  }

  #[test]
  fn boundary() {
    assert_eq!(
      Sha1::new(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq")
        .words(),
      [0x84983e44, 0x1c3bd26e, 0xbaae4aa1, 0xf95129e5, 0xe54670f1]
    );

    assert_eq!(
      Sha1::new(
        b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmn\
      hijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu",
      )
      .words(),
      [0xa49b2446, 0xa02c645b, 0xf419f995, 0xb6709125, 0x3a04a259]
    );
  }

  #[test]
  fn long_hash() {
    let mut one_million_a = Vec::<u8>::with_capacity(1000000);
    one_million_a.resize(1000000, b'a');

    assert_eq!(
      Sha1::new(&one_million_a).words(),
      [0x34aa973c, 0xd4c4daa4, 0xf61eeb2b, 0xdbad2731, 0x6534016f]
    );
  }

  #[test]
  #[ignore = "expensive"]
  fn very_long_hash() {
    let one_gb =
      b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmno"
        .repeat(16777216);

    assert_eq!(
      Sha1::new(&one_gb).words(),
      [0x7789f0c9, 0xef7bfc40, 0xd9331114, 0x3dfbe69e, 0x2017f592]
    );
  }
}
