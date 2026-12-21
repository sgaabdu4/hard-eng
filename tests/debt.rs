use hard_eng::debt::{Fault, allowed};

#[test]
fn a_first_count_of_twenty_steps_down_by_two_and_ends_at_the_tenth() {
    let after: Vec<_> = (1..=11).map(|counted| allowed(20, counted)).collect();
    assert_eq!(
        after,
        [18, 16, 14, 12, 10, 8, 6, 4, 2, 0, 0].map(Ok::<u64, Fault>)
    );
}

#[test]
fn a_first_count_of_one_falls_due_at_the_tenth_and_not_before() {
    let after: Vec<_> = (1..=11).map(|counted| allowed(1, counted)).collect();
    assert_eq!(
        after,
        [1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0].map(Ok::<u64, Fault>)
    );
}

#[test]
fn a_product_that_does_not_fit_is_named_and_not_wrapped() {
    let largest = 1_844_674_407_370_955_161;
    assert_eq!(allowed(largest, 0), Ok(largest));
    assert_eq!(allowed(largest + 1, 0), Err(Fault::TooLarge));
    assert_eq!(allowed(u64::MAX, 8), Err(Fault::TooLarge));
    assert_eq!(allowed(u64::MAX, 9), Ok(1_844_674_407_370_955_162));
    assert_eq!(allowed(u64::MAX, 10), Ok(0));
    assert_eq!(allowed(u64::MAX, u64::MAX), Ok(0));
}
