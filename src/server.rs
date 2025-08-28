use std::net::{TcpListener, TcpStream};
use std::io::{Read, Write};
use std::{thread};

use crate::resp::{self, RespType, ParseError};
use crate::store::{self, SharedStore};

const PONG: &[u8] = b"+PONG\r\n";
const OK: &[u8] = b"+OK\r\n";
const NULL: &[u8] = b"$-1\r\n";

pub fn run(addr: &str) {
    let listener = TcpListener::bind(addr).unwrap();
    println!("Server Running on port 6379");
    let store = store::new();

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let store = store.clone();
                thread::spawn(move || {
                    handle_client(stream, store)
                });
            }
            Err(e) => {
                println!("error: {}", e);
            }
        }
    }
}

fn handle_client(mut stream: TcpStream, store: SharedStore) {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];

    loop {
        let mut consumed = 0usize;
        while consumed < buf.len() {
            match resp::parse_at(&buf[consumed..]) {
                Ok((value, used)) => {
                    consumed += used;

                    match value {
                        RespType::Array(Some(items)) => {
                            if let Some(RespType::BulkString(Some(cmd_bytes))) = items.get(0) {
                                let cmd = String::from_utf8_lossy(cmd_bytes).to_lowercase();
                                if cmd == "echo" {
                                    if let Some(RespType::BulkString(Some(arg_bytes))) = items.get(1) {
                                        let mut resp = format!("${}\r\n", arg_bytes.len()).into_bytes();
                                        resp.extend_from_slice(arg_bytes);
                                        resp.extend_from_slice(b"\r\n");
                                        stream.write_all(&resp).unwrap();
                                    } else {
                                        stream.write_all(NULL).unwrap();
                                    }
                                } else if cmd == "ping" {
                                    stream.write_all(PONG).unwrap();
                                } else if cmd == "set" {
                                    if let (Some(RespType::BulkString(Some(key_bytes))),
                                            Some(RespType::BulkString(Some(val_bytes)))) = (items.get(1), items.get(2)) {
                                        let key = String::from_utf8_lossy(key_bytes).to_string();
                                        let mut px_ms: Option<u64> = None;
                                        if let Some(RespType::BulkString(Some(opt_bytes))) = items.get(3) {
                                            let opt = String::from_utf8_lossy(opt_bytes).to_lowercase();
                                            if opt == "px" {
                                                if let Some(RespType::BulkString(Some(ms_bytes))) = items.get(4) {
                                                    let ms_str = String::from_utf8_lossy(ms_bytes);
                                                    match ms_str.parse::<u64>() {
                                                        Ok(ms) => px_ms = Some(ms),
                                                        Err(_) => {
                                                            stream.write_all(b"-ERR value is not an integer or out of range\r\n").unwrap();
                                                            continue;
                                                        }
                                                    }
                                                } else {
                                                    stream.write_all(b"-ERR syntax error\r\n").unwrap();
                                                    continue;
                                                }
                                            }
                                        }
                                        store::set(&store, key, val_bytes.clone(), px_ms);
                                        stream.write_all(OK).unwrap();
                                    } else {
                                        stream.write_all(b"-ERR wrong number of arguments for 'set'\r\n").unwrap();
                                    }
                                } else if cmd == "get" {
                                    if let Some(RespType::BulkString(Some(key_bytes))) = items.get(1) {
                                        let key = String::from_utf8_lossy(key_bytes).to_string();
                                        if let Some(val) = store::get(&store, &key) {
                                            let mut resp = format!("${}\r\n", val.len()).into_bytes();
                                            resp.extend_from_slice(&val);
                                            resp.extend_from_slice(b"\r\n");
                                            stream.write_all(&resp).unwrap();
                                        } else {
                                            stream.write_all(NULL).unwrap();
                                        }
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
                Err(ParseError::Incomplete) => {
                    break;
                }
                Err(ParseError::Other(e)) => {
                    let error_msg = format!("-ERR {}\r\n", e);
                    stream.write_all(error_msg.as_bytes()).unwrap();
                    consumed = buf.len();
                    break;
                }
            }
        }

        if consumed > 0 {
            buf.drain(0..consumed);
        }

        match stream.read(&mut tmp) {
            Ok(0) => return, // connection closed
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            Err(e) => {
                eprintln!("read error: {}", e);
                return;
            }
        }
    }
}
