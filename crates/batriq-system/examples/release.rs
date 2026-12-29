//! For whoever puts out a version: makes a key, and packs a folder of the app into a signed package.
//! release key <file>            a new secret key into this file (keep it away from the project), and its open half on the screen
//! release open <key file>       the open half again
//! release pack <app folder> <key file> <paper.json> <to.batriq>
//! The paper holds version, channel, at, schema, from, link, extension and notes.
use batriq_system::update::{Release, open_half, pack};
use std::path::Path;

fn secret(file: &str) -> [u8; 32] {
    let text = std::fs::read_to_string(file).expect("the key file");
    let b: Vec<u8> = (0..32).map(|i| u8::from_str_radix(&text.trim()[i * 2..i * 2 + 2], 16).expect("a key")).collect();
    b.try_into().expect("32 bytes")
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["key", file] => {
            assert!(!Path::new(file).exists(), "there is a key in this file already");
            let k = [uuid::Uuid::new_v4().into_bytes(), uuid::Uuid::new_v4().into_bytes()].concat();
            // two of those have a few fixed bits: all of it is mixed into one key
            let k: [u8; 32] =
                <sha2::Sha256 as sha2::Digest>::digest([k, uuid::Uuid::new_v4().into_bytes().to_vec()].concat()).into();
            std::fs::write(file, k.iter().map(|b| format!("{b:02x}")).collect::<String>()).expect("written");
            println!("{}", open_half(&k));
        }
        ["open", file] => println!("{}", open_half(&secret(file))),
        ["pack", app, key, paper, to] => {
            let r: Release = serde_json::from_slice(&std::fs::read(paper).expect("the paper")).expect("a paper");
            let r = pack(Path::new(app), r, &secret(key), Path::new(to)).expect("packed");
            println!("{} {} files", r.version, r.files.len());
        }
        _ => println!("release key|open|pack"),
    }
}
