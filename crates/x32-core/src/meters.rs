//! Documented X32 blocks only; never reinterpret an unknown OSC blob as floats.
use crate::state::Error;
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Binding {
    pub target: crate::state::Target,
    pub block: u16,
    pub index: usize,
    pub kind: String,
    pub label: String,
}
pub fn bindings() -> Vec<Binding> {
    use crate::state::Target;
    let mut result = vec![];
    for channel in 1..=32 {
        for (block, kind, label) in [
            (1, "level", "Nivel de entrada"),
            (2, "gate", "Reducción de puerta"),
            (3, "comp", "Reducción de compresión"),
        ] {
            result.push(Binding {
                target: Target::Channel { index: channel },
                block,
                index: channel as usize - 1,
                kind: kind.into(),
                label: label.into(),
            });
        }
        for bus in 1..=16 {
            result.push(Binding {
                target: Target::Send {
                    index: channel,
                    bus,
                },
                block: 1,
                index: channel as usize - 1,
                kind: "level".into(),
                label: "Nivel de entrada, no nivel del envío".into(),
            });
        }
    }
    for index in 0..24 {
        let target = match index {
            0..=15 => Target::Bus {
                index: index as u8 + 1,
            },
            16..=21 => Target::Matrix {
                index: index as u8 - 15,
            },
            22 => Target::Main,
            _ => Target::Mono,
        };
        for (block, kind, label) in [
            (7, "level", "Nivel de salida"),
            (5, "comp", "Reducción de compresión"),
        ] {
            result.push(Binding {
                target: target.clone(),
                block,
                index,
                kind: kind.into(),
                label: label.into(),
            });
        }
    }
    result
}
pub fn iem_bindings(bus: u8) -> Vec<Binding> {
    use crate::state::Target;
    if !(1..=16).contains(&bus) {
        return vec![];
    }
    bindings()
        .into_iter()
        .filter_map(|mut binding| match binding.target {
            Target::Send {
                bus: destination, ..
            } if destination == bus => Some(binding),
            Target::Bus { index } if index == bus => {
                binding.block = if binding.kind == "level" { 8 } else { 9 };
                binding.index = 0;
                Some(binding)
            }
            _ => None,
        })
        .collect()
}
/// Core-only projection: one bus output/GR; never send the other outputs to IEM.
pub fn iem_packets(
    bus: u8,
    buffers: &std::collections::BTreeMap<u16, Vec<u8>>,
) -> Result<Vec<Vec<u8>>, Error> {
    if !(1..=16).contains(&bus) {
        return Err(Error::Range);
    }
    let mut result = vec![];
    // All 32 input levels correspond to the 32 sends in this musician's bus.
    if let Some(inputs) = buffers.get(&1) {
        result.push(inputs.clone());
    }
    for (source, destination, unit) in [(7, 8, 1), (5, 9, 2)] {
        let Some(bytes) = buffers.get(&source) else {
            continue;
        };
        if bytes.len() != 128 || bytes.get(..4) != Some(b"X32M") {
            return Err(Error::Packet);
        }
        let sequence = u32::from_le_bytes(
            bytes
                .get(12..16)
                .ok_or(Error::Packet)?
                .try_into()
                .map_err(|_| Error::Packet)?,
        );
        let session = u64::from_le_bytes(
            bytes
                .get(16..24)
                .ok_or(Error::Packet)?
                .try_into()
                .map_err(|_| Error::Packet)?,
        );
        let offset = 32 + (usize::from(bus) - 1) * 4;
        let sample = f32::from_le_bytes(
            bytes
                .get(offset..offset + 4)
                .ok_or(Error::Packet)?
                .try_into()
                .map_err(|_| Error::Packet)?,
        );
        result.push(packet(destination, sequence, session, unit, &[sample])?);
    }
    Ok(result)
}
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
            (
                7,
                1,
                values[..22]
                    .iter()
                    .copied()
                    .chain([values[22].max(values[23]), values[24]])
                    .collect(),
            ),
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
