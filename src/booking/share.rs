use crate::work::unique;
use std::fs::{self, File, TryLockError};
use std::io::{self, ErrorKind};
use std::path::Path;
use std::sync::OnceLock;

const RUNNING: &str = "run";

/// Shows other runs of the program that this one works. The lock ends with the process, also after a kill.
#[derive(Debug)]
struct Run {
    name: String,
    _held: File,
}

fn join(dir: &Path) -> io::Result<Run> {
    crate::private::closed_folder(dir)?;
    let own = format!("{}-{}", std::process::id(), unique());
    let (new, name) = (dir.join(format!("{own}.new")), format!("{own}.{RUNNING}"));
    let held = File::create_new(&new)?;
    held.try_lock()?;
    fs::rename(new, dir.join(&name))?;
    Ok(Run { name, _held: held })
}

/// Counts the other runs and removes what an ended one left. It never waits.
fn others(dir: &Path, own: &Run) -> io::Result<u64> {
    let mut count = 0;
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_none_or(|ending| ending != RUNNING) || path.ends_with(&own.name) {
            continue;
        }
        let file = match File::open(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        // Two runs that look at the same time do not count each other's look.
        match file.try_lock_shared() {
            Err(TryLockError::WouldBlock) => count += 1,
            Err(TryLockError::Error(e)) => return Err(e),
            Ok(()) => match fs::remove_file(path) {
                Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
                _ => (),
            },
        }
    }
    Ok(count)
}

fn part(cpus: u64, others: u64) -> u64 {
    (cpus / (others + 1)).max(1)
}

/// The processors for one job, when each run of the program that works now takes an equal part.
pub(super) fn workers(dir: &Path, cpus: u64) -> u64 {
    static OWN: OnceLock<Option<Run>> = OnceLock::new();
    OWN.get_or_init(|| join(dir).ok())
        .as_ref()
        .and_then(|own| others(dir, own).ok())
        .map_or(cpus, |others| part(cpus, others))
}

#[cfg(test)]
mod tests {
    use super::super::limit_tests::{Test, temp};
    use super::*;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    #[test]
    fn each_run_gets_an_equal_part_and_never_none() {
        assert_eq!(
            [0, 1, 2, 7, 20].map(|others| part(8, others)),
            [8, 4, 2, 1, 1]
        );
    }

    #[test]
    fn runs_that_start_together_see_each_other_and_an_ended_one_is_cleared() -> Test {
        let dir = temp();
        let (one, two) = (join(&dir)?, join(&dir)?);
        assert_eq!((others(&dir, &one)?, others(&dir, &two)?), (1, 1));
        // As at the end of a program. A program that another test starts can hold a copy of the open file for a moment.
        two._held.unlock()?;
        drop(two);
        assert_eq!(others(&dir, &one)?, 0);
        assert_eq!(fs::read_dir(&dir)?.count(), 1);
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn an_ended_run_that_another_one_looks_at_is_not_counted() -> Test {
        let dir = temp();
        let own = join(&dir)?;
        let ended = File::create_new(dir.join(format!("ended.{RUNNING}")))?;
        ended.try_lock_shared()?;
        assert_eq!(others(&dir, &own)?, 0);
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn a_second_program_halves_the_workers_until_it_is_killed() -> Test {
        const CHILD: &str = "BOOKING_SHARE_DIR";
        if let Some(dir) = std::env::var_os(CHILD) {
            workers(Path::new(&dir), 8);
            std::thread::sleep(Duration::from_secs(30));
            return Ok(());
        }
        let dir = temp();
        assert_eq!(workers(&dir, 8), 8);
        let mut child = Command::new(std::env::current_exe()?)
            .args([
                "--exact",
                "booking::share::tests::a_second_program_halves_the_workers_until_it_is_killed",
            ])
            .env(CHILD, &dir)
            .stdout(Stdio::null())
            .spawn()?;
        let until = Instant::now() + Duration::from_secs(10);
        while workers(&dir, 8) == 8 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        let shared = workers(&dir, 8);
        child.kill()?;
        child.wait()?;
        assert_eq!((shared, workers(&dir, 8)), (4, 8));
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
