//! This module owns keep.retention-evidence.json/1 for constructed records.

use super::{Error, io_error};
use serde_json::Value;
use std::{collections::BTreeMap, io};

pub(super) fn encode(value: &Value) -> Result<Vec<u8>, Error> {
    let mut output = Vec::new();
    write(value, &mut output)?;
    Ok(output)
}

fn write(value: &Value, output: &mut Vec<u8>) -> Result<(), Error> {
    match value {
        Value::Object(fields) => {
            output.push(b'{');
            let ordered = fields.iter().collect::<BTreeMap<_, _>>();
            for (index, (name, member)) in ordered.into_iter().enumerate() {
                if !name.is_ascii() {
                    return Err(io_error(io::Error::other("non-ASCII retention key")));
                }
                if index != 0 {
                    output.push(b',');
                }
                string(name, output)?;
                output.push(b':');
                write(member, output)?;
            }
            output.push(b'}');
        }
        Value::Array(values) => {
            output.push(b'[');
            for (index, member) in values.iter().enumerate() {
                if index != 0 {
                    output.push(b',');
                }
                write(member, output)?;
            }
            output.push(b']');
        }
        Value::Null => output.extend_from_slice(b"null"),
        Value::Bool(true) => output.extend_from_slice(b"true"),
        Value::Bool(false) => output.extend_from_slice(b"false"),
        Value::Number(number) => {
            let integer = number
                .as_u64()
                .ok_or_else(|| io_error(io::Error::other("invalid retention integer")))?;
            output.extend_from_slice(integer.to_string().as_bytes());
        }
        Value::String(text) => string(text, output)?,
    }
    Ok(())
}

fn string(text: &str, output: &mut Vec<u8>) -> Result<(), Error> {
    serde_json::to_writer(output, text).map_err(|source| io_error(io::Error::other(source)))
}

#[cfg(test)]
mod tests {
    use super::encode;
    use serde_json::json;

    #[test]
    fn profile_orders_keys_escapes_controls_and_refuses_nonintegers()
    -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(
            encode(&json!({"z":"\n\u{001f}é","a":[true,null,42]}))?,
            "{\"a\":[true,null,42],\"z\":\"\\n\\u001fé\"}".as_bytes()
        );
        super::super::assert_refusal(encode(&json!(0.5)), "invalid retention integer");
        super::super::assert_refusal(encode(&json!(-1)), "invalid retention integer");
        super::super::assert_refusal(encode(&json!({"é":true})), "non-ASCII retention key");
        Ok(())
    }
}
