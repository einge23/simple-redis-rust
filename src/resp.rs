use std::str;

pub enum RespType {
    SimpleString(String),
    Error(String),
    Integer(i64),
    BulkString(Option<Vec<u8>>),
    Array(Option<Vec<RespType>>),
}

#[derive(Debug)]
pub enum ParseError {
    Incomplete,
    Other(String),
}

pub fn parse_at(input: &[u8]) -> Result<(RespType, usize), ParseError> {
    fn find_crlf(input: &[u8]) -> Option<usize> {
        input.windows(2).position(|w| w == b"\r\n")
    }

    if input.is_empty() {
        return Err(ParseError::Incomplete);
    }

    match input[0] {
        b'+' => {
            let pos = find_crlf(input).ok_or(ParseError::Incomplete)?;
            let s = str::from_utf8(&input[1..pos]).map_err(|e| ParseError::Other(e.to_string()))?;
            Ok((RespType::SimpleString(s.to_string()), pos + 2))
        }
        b'-' => {
            let pos = find_crlf(input).ok_or(ParseError::Incomplete)?;
            let s = str::from_utf8(&input[1..pos]).map_err(|e| ParseError::Other(e.to_string()))?;
            Ok((RespType::Error(s.to_string()), pos + 2))
        }
        b':' => {
            let pos = find_crlf(input).ok_or(ParseError::Incomplete)?;
            let n_str = str::from_utf8(&input[1..pos]).map_err(|e| ParseError::Other(e.to_string()))?;
            let n = n_str.parse::<i64>().map_err(|_| ParseError::Other("invalid integer".into()))?;
            Ok((RespType::Integer(n), pos + 2))
        }
        b'$' => {
            let pos = find_crlf(input).ok_or(ParseError::Incomplete)?;
            let len_str = str::from_utf8(&input[1..pos]).map_err(|e| ParseError::Other(e.to_string()))?;
            let len = len_str.parse::<isize>().map_err(|_| ParseError::Other("invalid bulk length".into()))?;
            let mut cur = pos + 2;
            if len == -1 {
                return Ok((RespType::BulkString(None), cur));
            }
            if len < 0 {
                return Err(ParseError::Other("negative bulk length".into()));
            }
            let l = len as usize;
            if cur + l + 2 > input.len() {
                return Err(ParseError::Incomplete);
            }
            let payload = input[cur..cur + l].to_vec();
            cur += l;
            if input.get(cur) != Some(&b'\r') || input.get(cur + 1) != Some(&b'\n') {
                return Err(ParseError::Other("missing CRLF after bulk payload".into()));
            }
            cur += 2;
            Ok((RespType::BulkString(Some(payload)), cur))
        }
        b'*' => {
            let pos = find_crlf(input).ok_or(ParseError::Incomplete)?;
            let cnt_str = str::from_utf8(&input[1..pos]).map_err(|e| ParseError::Other(e.to_string()))?;
            let cnt = cnt_str.parse::<isize>().map_err(|_| ParseError::Other("invalid array count".into()))?;
            let mut cur = pos + 2;
            if cnt == -1 {
                return Ok((RespType::Array(None), cur));
            }
            if cnt < 0 {
                return Err(ParseError::Other("negative array count".into()));
            }
            let mut items = Vec::with_capacity(cnt as usize);
            for _ in 0..cnt {
                if cur >= input.len() {
                    return Err(ParseError::Incomplete);
                }
                match parse_at(&input[cur..]) {
                    Ok((item, used)) => {
                        items.push(item);
                        cur += used;
                    }
                    Err(ParseError::Incomplete) => return Err(ParseError::Incomplete),
                    Err(ParseError::Other(e)) => return Err(ParseError::Other(e)),
                }
            }
            Ok((RespType::Array(Some(items)), cur))
        }
        _ => Err(ParseError::Other("unknown RESP type byte".into())),
    }
}
