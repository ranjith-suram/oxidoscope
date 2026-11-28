// `async fn` with several `.await`s, `.await?`, and an `async move` block (opaque).
//
// handle: each awaiting statement is an Await node (parallelogram); `.await?` also gets the
// dashed error edge. The spawned `async move { … }` is one opaque node: its inner `.await`
// and `?` belong to the task, not to `handle`.

pub async fn handle(conn: &mut Conn, pool: &Pool) -> Result<(), Error> {
    let request = conn.read_request().await?;
    let db = pool.get().await?;
    let rows = db.query(&request.sql).await?;
    if rows.is_empty() {
        conn.write_not_found().await?;
        return Ok(());
    }
    let audit = tokio::spawn(async move {
        let log = open_log().await?;
        log.append(rows.len()).await
    });
    conn.write_rows(&rows).await?;
    audit.await.expect("audit task panicked")?;
    Ok(())
}
