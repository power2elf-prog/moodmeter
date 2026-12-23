//! Энергокотики. Процесс без аргументов — планировщик без окна.
//! Окно всегда живёт в дочернем процессе `--ask`: код выхода 0 = пользователь выбрал котика.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod store;
mod window;

use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;
use std::process::{Command, ExitCode};
use std::thread;
use std::time::{Duration, SystemTime};

fn main() -> ExitCode {
    let dir = store::app_dir();
    let panic_dir = dir.clone();
    std::panic::set_hook(Box::new(move |info| {
        store::log_error(&panic_dir, &info.to_string());
    }));

    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        None => schedule(&dir),
        Some("--ask") => window::run(&dir, None),
        // Для проверки в CI: --screenshot out.png [1..5 — на какого котика «навести»]
        Some("--screenshot") => match args.next() {
            Some(file) => {
                let hover = args.next().and_then(|s| s.parse::<usize>().ok());
                let hover = hover.filter(|n| (1..=5).contains(n)).map(|n| n - 1);
                window::run(
                    &dir,
                    Some(window::Shot {
                        file: file.into(),
                        hover,
                    }),
                )
            }
            None => ExitCode::FAILURE,
        },
        Some(other) => {
            store::log_error(&dir, &format!("неизвестный аргумент: {other}"));
            ExitCode::FAILURE
        }
    }
}

fn schedule(dir: &Path) -> ExitCode {
    // Только один планировщик. `lock` живёт до конца процесса, после аварии ОС снимет её сама.
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("cat-energy.lock"));
    if matches!(
        lock.as_ref().map(File::try_lock),
        Ok(Err(TryLockError::WouldBlock))
    ) {
        return ExitCode::SUCCESS;
    }
    store::interval(dir); // сразу создать config.toml, если его нет

    let mut fails: u64 = 0;
    loop {
        let answered = std::env::current_exe()
            .and_then(|exe| Command::new(exe).arg("--ask").status())
            .is_ok_and(|status| status.success());
        if !answered {
            // Окно убили или оно не открылось: показываем снова с растущей паузой.
            fails += 1;
            if fails <= 5 {
                store::log_error(dir, "окно закрылось без выбора, открываю снова");
            }
            thread::sleep(Duration::from_secs(fails.saturating_mul(2).min(60)));
            continue;
        }
        fails = 0;
        // Не один длинный sleep: так переживаем сон/гибернацию и перевод часов
        // (часы назад -> elapsed() = Err -> окно сразу), а конфиг перечитывается на ходу.
        let since = SystemTime::now();
        while since
            .elapsed()
            .is_ok_and(|passed| passed < store::interval(dir))
        {
            thread::sleep(Duration::from_secs(5));
        }
    }
}
