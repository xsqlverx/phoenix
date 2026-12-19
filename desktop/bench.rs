// Included in both launchers. No telemetry or logging in ordinary use.
use std::{
    fs::OpenOptions,
    io::Write,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
pub fn enabled() -> bool {
    std::env::args_os().any(|s| s == "--benchmark")
}
pub fn mark(event: &str) {
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open("phoenix-bench.tsv")
    {
        let _ = writeln!(
            file,
            "{}\t{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_millis(),
            event
        );
    }
}
pub enum Action {
    Tab(usize),
    Minimize,
    Restore,
    Tray,
    Quit,
}
pub fn run(send: impl Fn(Action) + Send + 'static) {
    mark("ready");
    std::thread::spawn(move || {
        let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
        wait(1500);
        mark("wave");
        wait(6000);
        mark("settling");
        wait(5000);
        mark("idle");
        wait(15000);
        mark("navigation");
        for i in 1..=32 {
            send(Action::Tab(i % 4));
            wait(500);
        }
        mark("minimizing");
        send(Action::Minimize);
        wait(3000);
        mark("minimized");
        wait(15000);
        mark("restoring");
        send(Action::Restore);
        wait(2000);
        mark("closing");
        send(Action::Tray);
        wait(6000);
        mark("tray");
        wait(15000);
        mark("finished");
        send(Action::Quit);
    });
}
