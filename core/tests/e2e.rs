//! End-to-end on loopback: pair a "PC" with a "phone", then send files and verify them.

use anyhow::Result;
use quicksend_core::pairing::{try_pair_at, PairingTicket};
use quicksend_core::receiver::{IncomingFile, ReceiveHandler, ReceiverNode};
use quicksend_core::sender::{send_file, Sender};
use quicksend_core::{Identity, Peer};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct DirHandler {
    out: PathBuf,
    results: Mutex<Vec<(String, Result<(), String>)>>,
}

impl ReceiveHandler for DirHandler {
    fn open(&self, file: &IncomingFile) -> Result<std::fs::File> {
        Ok(std::fs::File::create(self.out.join(&file.name))?)
    }
    fn finished(&self, file: &IncomingFile, result: Result<(), String>) {
        self.results.lock().unwrap().push((file.name.clone(), result));
    }
}

fn pseudo_random(len: usize, seed: u64) -> Vec<u8> {
    let mut x = seed | 1;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as u8
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pair_and_send() -> Result<()> {
    let phone_dir = tempfile::tempdir()?;
    let out_dir = tempfile::tempdir()?;
    let pc_dir = tempfile::tempdir()?;
    let src_dir = tempfile::tempdir()?;

    let handler = Arc::new(DirHandler { out: out_dir.path().into(), results: Mutex::new(vec![]) });
    let phone = ReceiverNode::new(phone_dir.path(), "Test Phone".into(), handler.clone())?;
    let port = phone.start(0)?;
    let addr = format!("127.0.0.1:{port}").parse()?;

    let pc_identity = Identity::load_or_create(pc_dir.path())?;
    let sender = Sender::new(pc_identity.clone())?;

    // An unpaired PC is refused (TLS 1.3 rejects the client certificate right after
    // the client finishes its handshake, so the failure shows up on first use).
    let stranger = Peer { fp: phone.identity().fingerprint().into(), name: "x".into(), addr: Some(addr), paired_at_ms: 0 };
    let probe = src_dir.path().join("probe.txt");
    std::fs::write(&probe, b"hi")?;
    match sender.connect(&stranger).await {
        Ok((conn, _)) => assert!(send_file(&conn, &probe, |_| {}).await.is_err()),
        Err(_) => {}
    }
    assert!(!out_dir.path().join("probe.txt").exists());

    // Pairing.
    let ticket = PairingTicket::new(&pc_identity, "Test PC")?;
    let phone2 = phone.clone();
    let uri = ticket.to_uri();
    let wait = tokio::spawn(async move { phone2.pair(&uri, Duration::from_secs(10)).await });
    tokio::time::sleep(Duration::from_millis(100)).await;
    let paired_phone = try_pair_at(sender.endpoint(), &pc_identity, &ticket, addr).await?;
    let paired_pc = wait.await??;
    assert_eq!(paired_phone.fp, phone.identity().fingerprint());
    assert_eq!(paired_phone.name, "Test Phone");
    assert_eq!(paired_pc.fp, pc_identity.fingerprint());

    // A wrong token is rejected by the PC.
    let mut bad = PairingTicket::new(&pc_identity, "Test PC")?;
    let phone3 = phone.clone();
    let uri = bad.to_uri();
    let wait = tokio::spawn(async move { phone3.pair(&uri, Duration::from_secs(3)).await });
    tokio::time::sleep(Duration::from_millis(100)).await;
    bad.token = "forged".into();
    assert!(try_pair_at(sender.endpoint(), &pc_identity, &bad, addr).await.is_err());
    let _ = wait.await;

    // Files: empty, small, and 200 MB, sent in parallel over one connection.
    let files = [("empty.txt", 0usize), ("photo.jpg", 123_457), ("video.mp4", 200 * 1024 * 1024)];
    let mut paths = vec![];
    for (i, (name, len)) in files.iter().enumerate() {
        let p = src_dir.path().join(name);
        std::fs::write(&p, pseudo_random(*len, i as u64 + 7))?;
        paths.push(p);
    }
    let (conn, _) = sender.connect(&paired_phone).await?;
    let start = Instant::now();
    let tasks: Vec<_> = paths
        .iter()
        .cloned()
        .map(|p| {
            let conn = conn.clone();
            tokio::spawn(async move { send_file(&conn, &p, |_| {}).await })
        })
        .collect();
    for t in tasks {
        t.await??;
    }
    let elapsed = start.elapsed();
    let total: usize = files.iter().map(|f| f.1).sum();
    println!("sent {} MB in {:?} = {:.0} MB/s (loopback)", total / 1_048_576, elapsed, total as f64 / 1_048_576.0 / elapsed.as_secs_f64());

    for (name, _) in files {
        assert_eq!(std::fs::read(src_dir.path().join(name))?, std::fs::read(out_dir.path().join(name))?, "{name}");
    }
    let results = handler.results.lock().unwrap();
    assert_eq!(results.len(), 3);
    assert!(results.iter().all(|(_, r)| r.is_ok()));
    Ok(())
}
