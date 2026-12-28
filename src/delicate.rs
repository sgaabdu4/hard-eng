/// A name with one of these parts holds rights, payments or data. Signs between the words do not count.
const STEMS: &str = "auth billing checkout cookie coupon credential crypt invoice login logout migration middleware \
    password paypal payment permission policies policy pricing privilege rbac refund schema secret security \
    session signin signout signup stripe subscription tenant transaction workflow";
/// These count as a whole word only, because other words hold them too.
const WORDS: &str = "access account accounts acl admin balance balances charge charges csrf database databases db discount discounts guard guards iam jwt \
    jwts ledger money order orders pay payout payouts price prices prisma rls role roles rules seed \
    seeds sql sso tax taxes token tokens wallet";

/// Whether a repair in this file is read with the whole change again.
pub fn is_delicate(path: &str) -> bool {
    path.split('/').any(|part| {
        let words = words(part);
        let joined = words.concat();
        STEMS.split_whitespace().any(|stem| joined.contains(stem))
            || words
                .iter()
                .any(|word| WORDS.split_whitespace().any(|one| one == word))
    })
}

/// The lower-case words of a name, cut at signs, at digits, and where a capital starts a word.
pub(crate) fn words(name: &str) -> Vec<String> {
    let letters: Vec<char> = name.chars().collect();
    let mut words = vec![String::new()];
    for (place, letter) in letters.iter().enumerate() {
        let is_after_small = place > 0 && letters[place - 1].is_lowercase();
        let is_before_small = letters
            .get(place + 1)
            .is_some_and(|next| next.is_lowercase());
        let is_cut = letter.is_uppercase() && (is_after_small || is_before_small);
        if is_cut || !letter.is_alphabetic() {
            words.push(String::new());
        }
        if letter.is_alphabetic()
            && let Some(word) = words.last_mut()
        {
            word.extend(letter.to_lowercase());
        }
    }
    words.retain(|word| !word.is_empty());
    words
}
