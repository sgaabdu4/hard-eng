use hard_eng::install::marked_block;
use std::collections::BTreeSet;
use std::error::Error;
use std::process::Command;

type Tested = Result<(), Box<dyn Error>>;

const RECORD: &str = "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it.";

fn usage_words() -> Result<BTreeSet<String>, Box<dyn Error>> {
    let out = Command::new(env!("CARGO_BIN_EXE_hard-eng")).output()?;
    let usage = String::from_utf8(out.stderr)?;
    let forms = usage
        .trim()
        .strip_prefix("usage: hard-eng ")
        .ok_or("the binary printed no usage line")?;
    Ok(forms
        .split(" | ")
        .filter_map(|form| form.split(' ').next())
        .flat_map(|first| first.split('|'))
        .filter(|word| !word.starts_with('-'))
        .map(str::to_owned)
        .collect())
}

fn block_words() -> BTreeSet<String> {
    marked_block()
        .split("`hard-eng ")
        .skip(1)
        .filter_map(|rest| rest.split([' ', '`']).next())
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_marked_block_is_under_two_kilobytes() {
    let block = marked_block();
    assert!(block.len() < 2048, "{} bytes", block.len());
}

#[test]
fn the_record_sentence_and_its_three_actions_share_one_line() -> Tested {
    let block = marked_block();
    let line = block
        .lines()
        .find(|line| line.contains(RECORD))
        .ok_or("the block lacks the record sentence")?;
    for action in [
        "fix faults at their cause",
        "merge copies of that code",
        "move code to its owner",
        "one commit each",
    ] {
        assert!(line.contains(action), "the record line lacks {action:?}");
    }
    Ok(())
}

#[test]
fn the_block_names_each_command_of_the_usage_and_no_other() -> Tested {
    let usage = usage_words()?;
    assert!(usage.contains("check"), "usage words: {usage:?}");
    assert_eq!(block_words(), usage);
    Ok(())
}
