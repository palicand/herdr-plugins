use serde_json::{Value, json};
use std::error::Error;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

pub type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub fn request(socket: &str, method: &str, params: Value) -> Result<Value> {
    exchange(UnixStream::connect(socket)?, method, params)
}

fn exchange(mut stream: UnixStream, method: &str, params: Value) -> Result<Value> {
    let timeout = Some(Duration::from_secs(5));
    stream.set_read_timeout(timeout)?;
    stream.set_write_timeout(timeout)?;
    let payload = json!({"id": "herdr-client", "method": method, "params": params});
    writeln!(stream, "{payload}")?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line)?;
    let mut reply: Value = serde_json::from_str(&line)?;
    if let Some(error) = reply.get("error") {
        // Server messages can include private pane content.
        let code = error["code"].as_str().unwrap_or("unknown error");
        return Err(format!("{method}: {code}").into());
    }
    Ok(reply
        .get_mut("result")
        .ok_or("Missing Herdr result")?
        .take())
}

#[cfg(test)]
mod tests;
