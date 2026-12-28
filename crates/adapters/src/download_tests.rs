//! Tests of a download that is cut and goes on, against a server of the test's own.

use super::{Pinned, download};
use crate::image_making::Hold;
use crate::restore_cache::beside;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// What the server serves.
fn body() -> Vec<u8> {
    (0..=u8::MAX).cycle().take(300_000).collect()
}

#[derive(Clone, Copy, PartialEq)]
enum Serves {
    /// Parts of the file, each call cut after this many bytes.
    Parts(usize),
    /// The whole file only.
    Whole,
    /// Nothing: it is not there.
    Nothing,
}

/// A server of [`body`]; its address and the first bytes each GET asked for.
fn server(serves: Serves) -> (String, Arc<Mutex<Vec<usize>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/file", listener.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&asked);
    std::thread::Builder::new()
        .spawn(move || {
            for s in listener.incoming().flatten() {
                answer(s, serves, &log);
            }
        })
        .unwrap();
    (url, asked)
}

fn answer(mut s: TcpStream, serves: Serves, log: &Mutex<Vec<usize>>) {
    let mut lines = BufReader::new(s.try_clone().unwrap()).lines();
    let first = lines.next().and_then(Result::ok).unwrap_or_default();
    let mut from = 0;
    for l in lines.map_while(Result::ok).take_while(|l| !l.is_empty()) {
        let l = l.to_lowercase();
        if let Some(r) = l.strip_prefix("range: bytes=") {
            from = r.trim_end_matches('-').parse().unwrap();
        }
    }
    let all = body();
    if serves == Serves::Nothing {
        let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
        return;
    }
    if first.starts_with("GET") {
        log.lock().unwrap().push(from);
    }
    let (head, rest, cut) = match serves {
        Serves::Parts(cut) if from > 0 => (
            format!(
                "206 Partial Content\r\nContent-Range: bytes {from}-{}/{}",
                all.len() - 1,
                all.len()
            ),
            &all[from..],
            cut,
        ),
        Serves::Parts(cut) => ("200 OK".to_owned(), &all[..], cut),
        Serves::Whole | Serves::Nothing => ("200 OK".to_owned(), &all[..], all.len()),
    };
    let head = format!("HTTP/1.1 {head}\r\nContent-Length: {}\r\n\r\n", rest.len());
    let _ = s.write_all(head.as_bytes());
    if first.starts_with("GET") {
        let _ = s.write_all(&rest[..cut.min(rest.len())]);
    }
}

/// A folder and its lock.
struct Dir(PathBuf, Hold);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn dir(name: &str) -> Dir {
    let d = std::env::temp_dir().join(format!("twin-download-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    let hold = Hold::try_take(&d, ".lock").unwrap().unwrap();
    Dir(d, hold)
}

#[test]
fn a_cut_download_goes_on_from_the_byte_it_had() {
    let d = dir("cut");
    let to = d.0.join("file");
    let (url, asked) = server(Serves::Parts(200_000));
    // What a run that was ended left.
    fs::write(beside(&to, ".part"), &body()[..50_000]).unwrap();
    let mut heard = Vec::new();
    download(&url, (&to, Some(300_000)), &d.1, &mut |have, size| {
        assert_eq!(size, Some(300_000));
        heard.push(have);
    })
    .unwrap();
    assert_eq!(fs::read(&to).unwrap(), body());
    assert!(!beside(&to, ".part").exists());
    assert_eq!(*asked.lock().unwrap(), [50_000, 250_000]);
    assert_eq!(heard.first(), Some(&50_000));
    assert_eq!(heard.last(), Some(&300_000));
    assert!(heard.is_sorted(), "{heard:?}");
}

#[test]
fn a_size_nobody_knew_is_asked_of_the_server() {
    let d = dir("size");
    let to = d.0.join("file");
    let (url, _) = server(Serves::Parts(usize::MAX));
    let mut sizes = Vec::new();
    download(&url, (&to, None), &d.1, &mut |_, size| sizes.push(size)).unwrap();
    assert_eq!(fs::read(&to).unwrap(), body());
    assert!(sizes.iter().all(|s| *s == Some(300_000)), "{sizes:?}");
}

#[test]
fn a_server_without_parts_is_asked_for_the_whole_file_again() {
    let d = dir("whole");
    let to = d.0.join("file");
    let (url, _) = server(Serves::Whole);
    fs::write(beside(&to, ".part"), &body()[..50_000]).unwrap();
    download(&url, (&to, Some(300_000)), &d.1, &mut |_, _| {}).unwrap();
    assert_eq!(fs::read(&to).unwrap(), body());
}

#[test]
fn what_is_not_there_fails_at_once_and_keeps_what_came() {
    let d = dir("gone");
    let to = d.0.join("file");
    let (url, _) = server(Serves::Nothing);
    fs::write(beside(&to, ".part"), "half").unwrap();
    let e = download(&url, (&to, Some(300_000)), &d.1, &mut |_, _| {}).unwrap_err();
    assert!(e.message.contains("404"), "{}", e.message);
    assert!(e.message.contains("run again to resume"), "{}", e.message);
    assert_eq!(fs::read(beside(&to, ".part")).unwrap(), b"half");
}

#[test]
fn a_download_that_never_began_is_not_waited_for() {
    let d = dir("closed");
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr();
    let url = format!("http://{}/file", port.unwrap());
    let started = crate::clock::now();
    let e = download(&url, (&d.0.join("file"), Some(1)), &d.1, &mut |_, _| {}).unwrap_err();
    assert!(e.message.contains("run again"), "{}", e.message);
    assert!(started.elapsed().as_millis() < 900, "no wait");
}

#[test]
fn a_file_that_is_not_the_pinned_one_goes() {
    let d = dir("digest");
    let to = d.0.join("file");
    let (url, _) = server(Serves::Parts(usize::MAX));
    let mut p = Pinned {
        url: &url,
        sha256: "00",
        size: 300_000,
    };
    assert_eq!(p.here(&to), 0);
    let e = p.get(&to, &d.1, &mut |_, _| {}).unwrap_err();
    assert!(
        e.message.contains("not the published file"),
        "{}",
        e.message
    );
    assert!(!to.exists());
    p.sha256 = "5576a58a474142a55f619be58eea2c14d7d7937cb99d5ef600a704fcde5ddbd8";
    p.get(&to, &d.1, &mut |_, _| {}).unwrap();
    assert_eq!(p.here(&to), 300_000);
}
