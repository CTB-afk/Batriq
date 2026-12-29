//! Runs a line inside the walls, to see by hand what a tool can and cannot do there: shut <folder of its own> <folder of the tool> <program> <arguments…>
use batriq_system::shut::{Room, exec};
use std::path::PathBuf;
#[tokio::main]
async fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (dir, tool) = (PathBuf::from(&a[0]), PathBuf::from(&a[1]));
    let more = std::env::var("SHUT_NODE").unwrap_or_default();
    let room = Room { time: std::time::Duration::from_secs(15), ..Default::default() };
    let env = [("NODE_OPTIONS", more.as_str()), ("CI", "1")];
    println!("{:#?}", exec(a[2..].to_vec(), dir, Some(&tool), room, &env, &Default::default()).await);
}
