//! The output of a program, also when a process that it left holds its pipes.
use super::within::drain;
use std::fs::File;
use std::io;
use std::time::{Duration, Instant};

/// After the end of the first program: the longest time with no new byte, and the longest time in all.
const QUIET: Duration = Duration::from_secs(1);
const AFTER_END: Duration = Duration::from_secs(3);
/// How often the end of the first program is looked for while no byte comes.
const STEP: Duration = Duration::from_millis(50);
/// Far more than a pipe holds, so all that the first program wrote is read by then.
const IN_THE_PIPES: usize = 4 << 20;

/// The program whose report and exit code count.
pub(super) trait First {
    fn has_ended(&mut self) -> io::Result<bool>;
    /// Called while it runs. An error ends the wait.
    fn look(&mut self) -> io::Result<()>;
    /// Stops what it left, as far as that is its own.
    fn stop_rest(&mut self) {}
}

fn size(read: &[Vec<u8>; 2]) -> usize {
    read.iter().map(Vec::len).sum()
}

/// Reads until the pipes close. After the end of the first program they get only a short time.
pub(super) fn output(
    mut pipes: [Option<File>; 2],
    first: &mut impl First,
) -> io::Result<[Vec<u8>; 2]> {
    let mut read = [Vec::new(), Vec::new()];
    let mut seen = 0;
    let mut last_byte = Instant::now();
    let mut ended: Option<Instant> = None;
    while pipes.iter().any(Option::is_some) {
        drain(&mut pipes, &mut read, Instant::now() + STEP)?;
        let now = Instant::now();
        if size(&read) > seen {
            seen = size(&read);
            last_byte = now;
        }
        match ended {
            None => {
                first.look()?;
                if first.has_ended()? {
                    ended = Some(now);
                    last_byte = now;
                }
            }
            Some(ended) if now >= (ended + AFTER_END).min(last_byte + QUIET) => {
                first.stop_rest();
                waiting(&mut pipes, &mut read)?;
                break;
            }
            Some(_) => {}
        }
    }
    Ok(read)
}

/// Takes what is in the pipes now, so a reader that was slow loses nothing.
fn waiting(pipes: &mut [Option<File>; 2], read: &mut [Vec<u8>; 2]) -> io::Result<()> {
    let most = size(read) + IN_THE_PIPES;
    loop {
        let before = size(read);
        drain(pipes, read, Instant::now() + STEP)?;
        if size(read) == before || size(read) >= most {
            return Ok(());
        }
    }
}
