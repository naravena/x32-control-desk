//! Strict multiargument OSC codec. X32 meter blob interpretation lives separately.
use crate::state::Error;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Int(i32),
    Float(f32),
    Text(String),
    Blob(Vec<u8>),
}
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub address: String,
    pub values: Vec<Value>,
}

fn string(bytes: &[u8], offset: &mut usize) -> Result<String, Error> {
    let tail = bytes.get(*offset..).ok_or(Error::Packet)?;
    let len = tail.iter().position(|v| *v == 0).ok_or(Error::Packet)?;
    let end = (*offset + len + 4) & !3;
    if end > bytes.len() || bytes[*offset + len..end].iter().any(|v| *v != 0) {
        return Err(Error::Packet);
    }
    let text = std::str::from_utf8(&tail[..len])
        .map_err(|_| Error::Packet)?
        .to_owned();
    *offset = end;
    Ok(text)
}
fn word(bytes: &[u8], offset: &mut usize) -> Result<[u8; 4], Error> {
    let result = bytes
        .get(*offset..*offset + 4)
        .ok_or(Error::Packet)?
        .try_into()
        .map_err(|_| Error::Packet)?;
    *offset += 4;
    Ok(result)
}
pub fn decode(bytes: &[u8]) -> Result<Message, Error> {
    if bytes.len() > 65504 || !bytes.len().is_multiple_of(4) {
        return Err(Error::Packet);
    }
    let mut offset = 0;
    let address = string(bytes, &mut offset)?;
    if !address.starts_with('/') && address != "node" {
        return Err(Error::Packet);
    }
    let tags = string(bytes, &mut offset)?;
    let tags = tags.strip_prefix(',').ok_or(Error::Packet)?;
    if tags.len() > 256 {
        return Err(Error::Packet);
    }
    let mut values = Vec::new();
    for tag in tags.bytes() {
        values.push(match tag {
            b'i' => Value::Int(i32::from_be_bytes(word(bytes, &mut offset)?)),
            b'f' => {
                let value = f32::from_be_bytes(word(bytes, &mut offset)?);
                if !value.is_finite() {
                    return Err(Error::Packet);
                }
                Value::Float(value)
            }
            b's' => Value::Text(string(bytes, &mut offset)?),
            b'b' => {
                let len = u32::from_be_bytes(word(bytes, &mut offset)?) as usize;
                let end = offset.checked_add(len).ok_or(Error::Packet)?;
                let blob = bytes.get(offset..end).ok_or(Error::Packet)?.to_vec();
                offset = (end + 3) & !3;
                if offset > bytes.len() || bytes[end..offset].iter().any(|v| *v != 0) {
                    return Err(Error::Packet);
                }
                Value::Blob(blob)
            }
            b'T' => Value::Int(1),
            b'F' => Value::Int(0),
            _ => return Err(Error::Packet),
        });
    }
    if offset != bytes.len() {
        return Err(Error::Packet);
    }
    Ok(Message { address, values })
}
fn push_string(text: &str, bytes: &mut Vec<u8>) -> Result<(), Error> {
    if text.contains('\0') {
        return Err(Error::Packet);
    }
    bytes.extend_from_slice(text.as_bytes());
    bytes.push(0);
    while !bytes.len().is_multiple_of(4) {
        bytes.push(0);
    }
    Ok(())
}
pub fn encode(address: &str, values: &[Value]) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    push_string(address, &mut bytes)?;
    let mut tags = String::from(",");
    for value in values {
        tags.push(match value {
            Value::Int(_) => 'i',
            Value::Float(_) => 'f',
            Value::Text(_) => 's',
            Value::Blob(_) => 'b',
        });
    }
    push_string(&tags, &mut bytes)?;
    for value in values {
        match value {
            Value::Int(v) => bytes.extend_from_slice(&v.to_be_bytes()),
            Value::Float(v) => {
                if !v.is_finite() {
                    return Err(Error::Range);
                }
                bytes.extend_from_slice(&v.to_be_bytes());
            }
            Value::Text(v) => push_string(v, &mut bytes)?,
            Value::Blob(v) => {
                let len = u32::try_from(v.len()).map_err(|_| Error::Packet)?;
                bytes.extend_from_slice(&len.to_be_bytes());
                bytes.extend_from_slice(v);
                while !bytes.len().is_multiple_of(4) {
                    bytes.push(0);
                }
            }
        }
    }
    if bytes.len() > 65504 {
        return Err(Error::Packet);
    }
    Ok(bytes)
}
