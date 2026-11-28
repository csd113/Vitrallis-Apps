mod gfx;
mod secret;
mod ssh;
mod store;
mod ui;

fn main() -> std::process::ExitCode {
    // Do not put app/Vault/PTY process memory into a core file.
    unsafe {
        libc::setrlimit(
            libc::RLIMIT_CORE,
            &libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            },
        )
    };
    #[cfg(target_os = "linux")]
    unsafe {
        libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0)
    };
    if ssh::is_askpass() {
        return if ssh::askpass().is_ok() {
            std::process::ExitCode::SUCCESS
        } else {
            std::process::ExitCode::FAILURE
        };
    }
    if let Err(err) = ui::run() {
        eprintln!("Vitrallis SSH: {err}");
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}
