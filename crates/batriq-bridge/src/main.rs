//! Started by the browser for the extension. It passes messages between the browser and the app, and reads, keeps and sends nothing itself.
use batriq_bridge::{EXTENSION, pipe, read_frame, write_frame};
use std::process::ExitCode;
use tokio::io::{stdin, stdout};
use tokio::net::windows::named_pipe::ClientOptions;

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    // the browser says which extension asks
    if std::env::args().nth(1).as_deref() != Some(EXTENSION) {
        eprintln!("only the extension of the app is served");
        return ExitCode::from(2);
    }
    // the app is closed: the extension sees that this has ended, and asks again later
    let Ok(app) = ClientOptions::new().open(pipe()) else { return ExitCode::from(3) };
    let (mut from_app, mut to_app) = tokio::io::split(app);
    let (mut from_browser, mut to_browser) = (stdin(), stdout());
    let up = async {
        while let Ok(Some(m)) = read_frame(&mut from_browser).await {
            if write_frame(&mut to_app, &m).await.is_err() {
                break;
            }
        }
    };
    let down = async {
        while let Ok(Some(m)) = read_frame(&mut from_app).await {
            if write_frame(&mut to_browser, &m).await.is_err() {
                break;
            }
        }
    };
    tokio::select! {
        () = up => {}
        () = down => {}
    }
    // a read of the browser may still be waiting: it is not waited for
    std::process::exit(0);
}
