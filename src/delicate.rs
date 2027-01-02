/// A name with one of these parts holds sign-in, rights or payments. Signs between the words do not count.
const RIGHT_STEMS: &str = "auth billing checkout cookie credential crypt invoice login logout password paypal payment permission \
    policies policy privilege rbac refund secret security session signin signout signup stripe subscription tenant";
/// These hold data, prices or a flow of the project.
const DATA_STEMS: &str = "coupon middleware migration pricing schema transaction workflow";
/// These count as a whole word only, because other words hold them too.
const RIGHT_WORDS: &str = "acl admin csrf iam jwt jwts pay payout payouts rls role roles sso";
const DATA_WORDS: &str = "access account accounts balance balances charge charges database databases db discount discounts guard \
    guards ledger money order orders price prices prisma rule rules seed seeds sql tax taxes token tokens wallet";

/// Whether a repair in this file is read with the whole change again.
pub fn is_delicate(path: &str) -> bool {
    path.split('/').any(|part| {
        let words = words(part);
        holds(&words, RIGHT_STEMS, RIGHT_WORDS) || holds(&words, DATA_STEMS, DATA_WORDS)
    })
}

/// Whether the words of one name say sign-in, rights or payments.
pub(crate) fn holds_rights(words: &[String]) -> bool {
    holds(words, RIGHT_STEMS, RIGHT_WORDS)
}

fn holds(words: &[String], stems: &str, whole: &str) -> bool {
    let joined = words.concat();
    let holds_stem = |stem: &str| match stem {
        "auth" => words.iter().any(|word| says_auth(word)),
        _ => joined.contains(stem),
    };
    stems.split_whitespace().any(holds_stem)
        || words
            .iter()
            .any(|word| whole.split_whitespace().any(|one| one == word))
}

/// Whether the word starts with a form of auth. An author and an authority give no right.
fn says_auth(word: &str) -> bool {
    let is_form = |rest: &str| {
        rest.starts_with("auth")
            && (!rest.starts_with("author")
                || rest.starts_with("authoriz")
                || rest.starts_with("authoris"))
    };
    ["", "o", "un", "re", "next", "basic"]
        .iter()
        .filter_map(|before| word.strip_prefix(before))
        .any(is_form)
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
