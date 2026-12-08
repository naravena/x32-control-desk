//! Documented X32 blocks only; never reinterpret an unknown OSC blob as floats.
use crate::state::Error;
pub fn blocks(
    osc_block: u16,
    blob: &[u8],
    sequence: u32,
    session: u64,
) -> Result<Vec<(u16, Vec<u8>)>, Error> {
    let values = decode_blob(osc_block, blob)?;
    let parts: Vec<(u16, u16, Vec<f32>)> = match osc_block {
        1 => vec![
            (1, 1, values[..32].to_vec()),
            (2, 2, values[32..64].iter().map(|v| (-v).max(0.0)).collect()),
            (3, 2, values[64..].iter().map(|v| (-v).max(0.0)).collect()),
        ],
        2 => vec![
            (4, 1, values[..25].to_vec()),
            (5, 2, values[25..].iter().map(|v| (-v).max(0.0)).collect()),
        ],
        15 => vec![(6, 3, values)],
        _ => return Err(Error::Unknown),
    };
    parts
        .into_iter()
        .map(|(block, unit, values)| {
            packet(block, sequence, session, unit, &values).map(|p| (block, p))
        })
        .collect()
}
pub fn decode_blob(block: u16, blob: &[u8]) -> Result<Vec<f32>, Error> {
    let count = u32::from_le_bytes(
        blob.get(..4)
            .ok_or(Error::Packet)?
            .try_into()
            .map_err(|_| Error::Packet)?,
    ) as usize;
    let expected = match block {
        1 => 96,
        2 => 49,
        15 => 50,
        _ => return Err(Error::Unknown),
    };
    if count != expected || blob.len() != 4 + count * 4 {
        return Err(Error::Packet);
    }
    let mut result = Vec::new();
    if block == 15 {
        for sample in blob[4..].as_chunks::<2>().0 {
            result.push(f32::from(i16::from_le_bytes([sample[0], sample[1]])) / 256.0);
        }
    } else {
        for sample in blob[4..].as_chunks::<4>().0 {
            let value = f32::from_le_bytes(*sample);
            if !value.is_finite() || value < 0.0 {
                return Err(Error::Packet);
            }
            result.push(if value == 0.0 {
                -120.0
            } else {
                (20.0 * value.log10()).max(-120.0)
            });
        }
    }
    Ok(result)
}
pub fn packet(
    block: u16,
    sequence: u32,
    session: u64,
    unit: u16,
    samples: &[f32],
) -> Result<Vec<u8>, Error> {
    if samples.len() > 256 || samples.iter().any(|v| !v.is_finite()) || !(1..=3).contains(&unit) {
        return Err(Error::Range);
    }
    let mut bytes = Vec::from(*b"X32M");
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&block.to_le_bytes());
    bytes.extend_from_slice(&(32u32 + samples.len() as u32 * 4).to_le_bytes());
    bytes.extend_from_slice(&sequence.to_le_bytes());
    bytes.extend_from_slice(&session.to_le_bytes());
    bytes.extend_from_slice(&(samples.len() as u16).to_le_bytes());
    bytes.extend_from_slice(&unit.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    for sample in samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    Ok(bytes)
}
