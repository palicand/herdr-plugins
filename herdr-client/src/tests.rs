use super::*;

#[test]
fn exchanges_one_json_line() -> Result<()> {
    let (client, mut server) = UnixStream::pair()?;
    writeln!(
        server,
        "{}",
        json!({"id":"herdr-client","result":{"ok":true}})
    )?;
    let params = json!({"pane_id":"w1:p1"});
    assert_eq!(
        exchange(client, "pane.get", params.clone())?,
        json!({"ok":true})
    );
    let mut line = String::new();
    BufReader::new(server).read_line(&mut line)?;
    assert!(line.ends_with('\n'));
    assert_eq!(
        serde_json::from_str::<Value>(&line)?,
        json!({"id":"herdr-client","method":"pane.get","params":params})
    );
    Ok(())
}

#[test]
fn rejects_invalid_replies_without_logging_server_messages() -> Result<()> {
    for (reply, expected) in [
        (
            json!({"error":{"code":"gone","message":"private"}}),
            "pane.get: gone",
        ),
        (json!({}), "Missing Herdr result"),
    ] {
        let (client, mut server) = UnixStream::pair()?;
        writeln!(server, "{reply}")?;
        let error = exchange(client, "pane.get", json!({})).unwrap_err();
        assert_eq!(error.to_string(), expected);
    }
    Ok(())
}
