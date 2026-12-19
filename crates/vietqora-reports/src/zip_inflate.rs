use crate::ReportError;
const LEN_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEN_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
const CL_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];
struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    buf: u64,
    count: u8,
}
impl<'a> Bits<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            buf: 0,
            count: 0,
        }
    }
    fn read(&mut self, n: u8) -> Result<u32, ReportError> {
        if n == 0 {
            return Ok(0);
        }
        while self.count < n {
            let byte = *self
                .data
                .get(self.pos)
                .ok_or_else(|| ReportError::InvalidInput("truncated DEFLATE stream".into()))?;
            self.pos += 1;
            self.buf |= u64::from(byte) << self.count;
            self.count += 8;
        }
        let value = (self.buf & ((1u64 << n) - 1)) as u32;
        self.buf >>= n;
        self.count -= n;
        Ok(value)
    }
    fn align(&mut self) {
        let n = self.count % 8;
        self.buf >>= n;
        self.count -= n;
    }
    fn aligned_bytes(
        &mut self,
        len: usize,
        out: &mut Vec<u8>,
        max: usize,
    ) -> Result<(), ReportError> {
        if out.len().checked_add(len).is_none_or(|n| n > max) {
            return Err(ReportError::ZipBombLimitExceeded);
        }
        for _ in 0..len {
            out.push(self.read(8)? as u8);
        }
        Ok(())
    }
}
struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}
impl Huffman {
    fn new(lengths: &[u8]) -> Result<Self, ReportError> {
        let mut counts = [0u16; 16];
        for &length in lengths {
            if length > 15 {
                return Err(ReportError::InvalidInput(
                    "invalid DEFLATE code length".into(),
                ));
            }
            if length > 0 {
                counts[length as usize] = counts[length as usize]
                    .checked_add(1)
                    .ok_or_else(|| ReportError::InvalidInput("too many Huffman codes".into()))?;
            }
        }
        if counts.iter().skip(1).all(|&n| n == 0) {
            return Err(ReportError::InvalidInput("empty Huffman tree".into()));
        }
        let mut left: i32 = 1;
        for &count in counts.iter().skip(1) {
            left = (left << 1) - i32::from(count);
            if left < 0 {
                return Err(ReportError::InvalidInput(
                    "oversubscribed Huffman tree".into(),
                ));
            }
        }
        let mut offsets = [0usize; 16];
        for bits in 1..16 {
            offsets[bits] = offsets[bits - 1] + usize::from(counts[bits - 1]);
        }
        let mut symbols = vec![0u16; offsets[15] + usize::from(counts[15])];
        for (symbol, &length) in lengths.iter().enumerate() {
            if length > 0 {
                symbols[offsets[length as usize]] = symbol as u16;
                offsets[length as usize] += 1;
            }
        }
        Ok(Self { counts, symbols })
    }
    fn decode(&self, bits: &mut Bits<'_>) -> Result<u16, ReportError> {
        let mut code = 0i32;
        let mut first = 0i32;
        let mut index = 0usize;
        for length in 1..16 {
            code |= bits.read(1)? as i32;
            let count = i32::from(self.counts[length]);
            if code >= first && code - first < count {
                let at = index
                    .checked_add((code - first) as usize)
                    .ok_or_else(|| ReportError::InvalidInput("invalid Huffman symbol".into()))?;
                return self
                    .symbols
                    .get(at)
                    .copied()
                    .ok_or_else(|| ReportError::InvalidInput("invalid Huffman symbol".into()));
            }
            index += count as usize;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err(ReportError::InvalidInput("Huffman symbol not found".into()))
    }
}
fn checked_distance(ds: usize) -> Result<usize, ReportError> {
    if ds >= DIST_BASE.len() {
        return Err(ReportError::InvalidInput(
            "invalid DEFLATE distance symbol".into(),
        ));
    }
    Ok(usize::from(DIST_BASE[ds]))
}
fn fixed() -> Result<(Huffman, Option<Huffman>), ReportError> {
    let mut lit = [0u8; 288];
    lit[..144].fill(8);
    lit[144..256].fill(9);
    lit[256..280].fill(7);
    lit[280..].fill(8);
    Ok((Huffman::new(&lit)?, Some(Huffman::new(&[5u8; 32])?)))
}
pub fn inflate_raw(input: &[u8], max_output_bytes: usize) -> Result<Vec<u8>, ReportError> {
    let mut bits = Bits::new(input);
    let mut out = Vec::new();
    loop {
        let final_block = bits.read(1)? != 0;
        let block_type = bits.read(2)?;
        match block_type {
            0 => {
                bits.align();
                let len = bits.read(16)? as usize;
                let nlen = bits.read(16)? as u16;
                if (len as u16) != !nlen {
                    return Err(ReportError::InvalidInput(
                        "invalid stored DEFLATE block".into(),
                    ));
                }
                bits.aligned_bytes(len, &mut out, max_output_bytes)?;
            }
            1 | 2 => {
                let (lit, dist) = if block_type == 1 {
                    fixed()?
                } else {
                    let hlit = bits.read(5)? as usize + 257;
                    let hdist = bits.read(5)? as usize + 1;
                    if hlit > 286 || hdist > 30 {
                        return Err(ReportError::InvalidInput(
                            "invalid DEFLATE dynamic tree sizes".into(),
                        ));
                    }
                    let hclen = bits.read(4)? as usize + 4;
                    let mut code_lengths = [0u8; 19];
                    for &idx in CL_ORDER.iter().take(hclen) {
                        code_lengths[idx] = bits.read(3)? as u8;
                    }
                    let tree = Huffman::new(&code_lengths)?;
                    let total = hlit + hdist;
                    let mut lengths = Vec::with_capacity(total);
                    while lengths.len() < total {
                        match tree.decode(&mut bits)? {
                            value @ 0..=15 => lengths.push(value as u8),
                            16 => {
                                let previous = *lengths.last().ok_or_else(|| {
                                    ReportError::InvalidInput("invalid repeat code".into())
                                })?;
                                let count = bits.read(2)? as usize + 3;
                                if lengths.len() + count > total {
                                    return Err(ReportError::InvalidInput(
                                        "DEFLATE length overflow".into(),
                                    ));
                                }
                                lengths.extend(std::iter::repeat_n(previous, count));
                            }
                            17 => {
                                let count = bits.read(3)? as usize + 3;
                                if lengths.len() + count > total {
                                    return Err(ReportError::InvalidInput(
                                        "DEFLATE length overflow".into(),
                                    ));
                                }
                                lengths.extend(std::iter::repeat_n(0, count));
                            }
                            18 => {
                                let count = bits.read(7)? as usize + 11;
                                if lengths.len() + count > total {
                                    return Err(ReportError::InvalidInput(
                                        "DEFLATE length overflow".into(),
                                    ));
                                }
                                lengths.extend(std::iter::repeat_n(0, count));
                            }
                            _ => {
                                return Err(ReportError::InvalidInput(
                                    "invalid DEFLATE length symbol".into(),
                                ));
                            }
                        }
                    }
                    let distance_lengths = &lengths[hlit..];
                    let distance_tree = if distance_lengths.iter().all(|&length| length == 0) {
                        None
                    } else {
                        Some(Huffman::new(distance_lengths)?)
                    };
                    (Huffman::new(&lengths[..hlit])?, distance_tree)
                };
                loop {
                    let symbol = lit.decode(&mut bits)?;
                    match symbol {
                        0..=255 => {
                            if out.len() >= max_output_bytes {
                                return Err(ReportError::ZipBombLimitExceeded);
                            }
                            out.push(symbol as u8);
                        }
                        256 => break,
                        257..=285 => {
                            let idx = (symbol - 257) as usize;
                            let length =
                                usize::from(LEN_BASE[idx]) + bits.read(LEN_EXTRA[idx])? as usize;
                            let dist = dist.as_ref().ok_or_else(|| {
                                ReportError::InvalidInput(
                                    "distance tree is empty for a back-reference".into(),
                                )
                            })?;
                            let ds = dist.decode(&mut bits)? as usize;
                            let distance =
                                checked_distance(ds)? + bits.read(DIST_EXTRA[ds])? as usize;
                            if distance == 0
                                || distance > out.len()
                                || out
                                    .len()
                                    .checked_add(length)
                                    .is_none_or(|n| n > max_output_bytes)
                            {
                                return Err(ReportError::ZipBombLimitExceeded);
                            }
                            for _ in 0..length {
                                let byte = out[out.len() - distance];
                                out.push(byte);
                            }
                        }
                        _ => {
                            return Err(ReportError::InvalidInput(
                                "invalid DEFLATE length symbol".into(),
                            ));
                        }
                    }
                }
            }
            _ => return Err(ReportError::InvalidInput("reserved DEFLATE block".into())),
        }
        if final_block {
            return Ok(out);
        }
    }
}
#[cfg(test)]
#[path = "zip_inflate_tests.rs"]
mod tests;
