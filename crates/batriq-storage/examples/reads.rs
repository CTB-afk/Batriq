//! Can the app read this made-up data? Asked before a window is opened on it. Works on a copy. Usage: reads <batriq.db>
use batriq_storage::Store;
fn main() {
    let from = std::path::PathBuf::from(std::env::args().nth(1).unwrap());
    assert!(from.components().any(|c| c.as_os_str() == ".test-data"), "made-up data only");
    let to = std::env::temp_dir().join(format!("batriq-reads-{}", std::process::id()));
    std::fs::create_dir_all(&to).unwrap();
    let copy = to.join("batriq.db");
    std::fs::copy(&from, &copy).unwrap();
    let said = Store::open(&copy).and_then(|(mut s, _)| s.everything()).map(|e| e.rooms.len());
    std::fs::remove_dir_all(&to).ok();
    match said {
        Ok(n) => println!("reads: {n} projects"),
        Err(e) => {
            println!("does not read: {e}");
            std::process::exit(1)
        }
    }
}
