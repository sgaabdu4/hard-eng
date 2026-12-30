use hard_eng::work::TempFolder;
use serde_json::Value;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::Command;

/// One test of the add-on for each fault that it must keep catching.
const PROOFS: &[&str] = &[
    "test_health.Health.test_check_refuses_an_add_on_older_than_the_base_branch",
    "test_health.Health.test_check_lists_cards_in_doing_whose_pr_merged_over_an_hour_ago",
    "test_health.Health.test_unresolved_tracker_issues_block_a_healthy_report",
    "test_health.Health.test_an_open_issue_with_no_owner_stays_listed_while_the_count_is_unchanged",
    "test_health.Health.test_a_returning_issue_reopens_the_card_of_its_owner",
    "test_cards.Cards.test_new_refuses_likely_duplicate_unless_overridden_with_reason",
    "test_health.Health.test_board_writes_require_a_live_run_id_in_the_main_checkout",
    "test_cards.Cards.test_new_refuses_description_question_without_tagging_comment",
    "test_report.Report.test_a_new_comment_on_an_old_done_card_is_listed",
    "test_due.Due.test_a_padded_or_other_date_is_refused",
    "test_due.Due.test_a_missed_date_is_reported_as_a_slip_and_stays",
    "test_health.Health.test_check_refuses_a_linked_worktree",
    "test_text.Text.test_the_main_text_and_each_reference_stay_within_their_byte_limits",
    "test_text.Text.test_every_host_that_starts_workers_says_how_to_read_their_run_state",
    "test_text.Text.test_no_worker_asks_for_a_secret_and_key_files_are_read_first",
    "test_due.Due.test_words_that_may_mean_another_day_set_no_date",
    "test_due.Due.test_a_relative_word_needs_the_owners_offset",
    "test_due.Due.test_a_missed_date_is_told_in_the_zone_it_was_given",
    "test_answers.Answers.test_an_answer_of_the_wrong_shape_stops_check_and_keeps_the_state",
    "test_answers.Answers.test_a_write_with_no_proof_of_it_is_not_told_as_done",
    "test_report.Report.test_a_later_event_hides_no_request_and_no_order",
    "test_lost.Lost.test_our_comment_with_a_lost_answer_is_never_the_owners",
    "test_secrets.Secrets.test_a_secret_is_refused_before_anything_is_sent",
    "test_due.Due.test_a_weekday_with_another_counting_word_sets_no_date",
    "test_due.Due.test_a_full_date_is_taken_with_its_own_weekday",
    "test_due.Due.test_the_date_of_another_event_is_never_the_due_date",
    "test_due.Due.test_a_number_that_counts_no_day_moves_no_weekday",
    "test_due.Due.test_words_out_of_a_comment_count_from_the_time_of_the_comment",
    "test_lost.Lost.test_a_testing_move_is_done_once",
    "test_lost.Lost.test_steps_in_between_lose_no_record_of_the_comment",
    "test_lost.Lost.test_the_same_words_are_posted_again_after_a_repeated_step_found_them",
    "test_lost.Lost.test_a_comment_that_only_check_found_stops_no_later_one",
    "test_privacy.Privacy.test_a_phone_number_in_any_spelling_is_refused",
    "test_privacy.Privacy.test_an_ordinary_text_is_no_phone_number",
    "test_privacy.Privacy.test_a_word_that_holds_a_key_prefix_is_no_key",
    "test_privacy.Privacy.test_a_long_run_of_digits_is_checked_fast",
    "test_requests.Requests.test_unreadable_history_stops_every_step_and_is_not_rewritten",
    "test_requests.Requests.test_an_edit_by_hand_from_the_shared_account_is_listed",
    "test_requests.Requests.test_a_deleted_comment_leaves_the_requests",
    "test_requests.Requests.test_an_edit_just_before_the_last_check_is_read_once",
    "test_requests.Requests.test_a_reorder_claims_no_earlier_change_as_ours",
    "test_requests.Requests.test_a_card_that_comes_onto_the_board_is_a_request",
    "test_requests.Requests.test_a_move_records_its_own_action_and_no_other",
    "test_requests.Requests.test_an_earlier_move_to_the_same_list_is_not_claimed",
    "test_requests.Requests.test_a_move_is_ours_when_the_card_left_another_list_than_read",
    "test_requests.Requests.test_a_deletion_on_many_cards_reads_the_saved_events_once",
    "test_requests.Requests.test_a_later_move_to_the_same_list_is_not_claimed_instead_of_ours",
    "test_requests.Requests.test_our_move_is_found_behind_twenty_later_changes",
    "test_requests.Requests.test_an_old_move_behind_twenty_changes_is_not_claimed",
    "test_faults.Faults.test_a_link_to_another_board_or_card_is_refused_in_each_comment",
    "test_faults.Faults.test_a_new_card_keeps_its_description_when_the_comment_fails",
    "test_faults.Faults.test_open_work_beside_finished_work_waits_on_us",
    "test_faults.Faults.test_the_word_unresolved_is_no_wait_for_the_resolve",
    "test_faults.Faults.test_a_done_card_asks_for_no_needs_label",
    "test_faults.Faults.test_a_rename_keeps_the_card_number",
    "test_faults.Faults.test_a_link_with_a_title_gives_its_address_alone",
    "test_faults.Faults.test_an_interrupted_answer_is_reported",
    "test_faults.Faults.test_a_damaged_trigger_file_is_told_apart_from_none",
    "test_faults.Faults.test_a_long_attachment_name_is_saved",
    "test_faults.Faults.test_a_bad_date_or_undecodable_text_is_an_error_message",
    "test_faults.Faults.test_markdown_hides_no_prose_rule",
];

struct Run {
    success: bool,
    report: Value,
    log: String,
}

fn run_tests(folder: &Path) -> Result<Run, Box<dyn Error>> {
    let temp = TempFolder::create("board")?;
    let report = temp.path().join("report.json");
    let runner = Path::new(env!("CARGO_MANIFEST_DIR")).join("addons/board/tests/run.py");
    let output = Command::new("python3")
        .args(["-I", "-B"])
        .args([&runner, &report])
        .arg(folder)
        .current_dir(temp.path())
        .env_clear()
        .env("PATH", std::env::var_os("PATH").ok_or("no PATH")?)
        .env("TMPDIR", temp.path())
        .output()?;
    Ok(Run {
        success: output.status.success(),
        report: serde_json::from_slice(&fs::read(&report)?)?,
        log: String::from_utf8(output.stderr)?,
    })
}

/// The runner's own report decides: each test ran and passed, and each proof is among them.
fn judge(report: &Value, proofs: &[&str]) -> Result<(), String> {
    let names = |key: &str| -> Result<Vec<&str>, String> {
        let list = report[key].as_array().ok_or_else(|| format!("no {key}"))?;
        list.iter()
            .map(|name| name.as_str().ok_or_else(|| format!("no name in {key}")))
            .collect()
    };
    let (passed, failed, skipped) = (names("passed")?, names("failed")?, names("skipped")?);
    if !failed.is_empty() || !skipped.is_empty() {
        return Err(format!("failed {failed:?}, skipped {skipped:?}"));
    }
    if passed.is_empty() {
        return Err("no test passed".into());
    }
    let missing: Vec<_> = proofs
        .iter()
        .filter(|name| !passed.contains(name))
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!("did not pass {missing:?}"))
    }
}

#[test]
fn the_tests_of_the_board_add_on_pass() -> Result<(), Box<dyn Error>> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("addons/board/tests");
    let run = run_tests(&folder)?;
    judge(&run.report, PROOFS).map_err(|fault| format!("{fault}\n{}", run.log))?;
    assert!(run.success, "{}", run.log);
    Ok(())
}

#[test]
fn a_failing_skipped_or_missing_test_of_the_add_on_is_refused() -> Result<(), Box<dyn Error>> {
    let planted = TempFolder::create("board-planted")?;
    fs::write(
        planted.path().join("test_planted.py"),
        "import unittest\n\n\nclass Planted(unittest.TestCase):\n    def test_holds(self):\n        pass\n",
    )?;
    let good = run_tests(planted.path())?;
    assert!(good.success, "{}", good.log);
    judge(&good.report, &["test_planted.Planted.test_holds"])?;
    let absent = judge(&good.report, &["test_planted.Planted.test_gone"]);
    assert!(absent.is_err_and(|fault| fault.contains("test_gone")));

    for (body, name) in [
        ("self.fail('planted')", "test_fails"),
        ("self.skipTest('planted')", "test_skips"),
    ] {
        fs::write(
            planted.path().join("test_planted.py"),
            format!(
                "import unittest\n\n\nclass Planted(unittest.TestCase):\n    def {name}(self):\n        {body}\n"
            ),
        )?;
        let bad = run_tests(planted.path())?;
        assert!(!bad.success, "{name}");
        let refused = judge(&bad.report, &[]);
        assert!(refused.is_err_and(|fault| fault.contains(name)), "{name}");
    }
    fs::write(planted.path().join("test_planted.py"), "")?;
    let none = run_tests(planted.path())?;
    assert!(!none.success);
    assert!(judge(&none.report, &[]).is_err());
    Ok(())
}
