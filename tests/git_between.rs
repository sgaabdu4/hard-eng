mod commits;
mod scratch;

use commits::Commits;
use hard_eng::git::{MergeBaseError, merge_base};
use scratch::scratch;
use std::error::Error;

const BAD_IDS: [&str; 9] = [
    "",
    "HEAD",
    "c1",
    "--all",
    "0123456789abcdef0123456789abcdef0123456",
    "0123456789abcdef0123456789abcdef012345678",
    "0123456789ABCDEF0123456789ABCDEF01234567",
    "0123456789abcdef0123456789abcdef0123456 ",
    "0123456789abcdef0123456789abcdef0123456g",
];

#[test]
fn the_merge_base_is_the_one_shared_commit_or_an_error_with_its_reason()
-> Result<(), Box<dyn Error>> {
    for format in ["sha1", "sha256"] {
        let root = scratch(&format!("merge-base-{format}"))?;
        let mut commits = Commits::new(&root, format)?;
        let first = commits.add(&[], &[]);
        let main = commits.add(&[first], &[]);
        let work = commits.add(&[first], &[]);
        let later = commits.add(&[work], &[]);
        let other = commits.add(&[], &[]);
        let cross = commits.add(&[main, work], &[]);
        let crossed = commits.add(&[work, main], &[]);
        let ids = commits.ids()?;
        let id = |place: usize| ids[place].as_str();
        for (row, a, b, wanted) in [
            ("two branches", main, later, Ok(id(first).to_owned())),
            ("an older commit", work, later, Ok(id(work).to_owned())),
            ("the same commit", later, later, Ok(id(later).to_owned())),
            ("no shared commit", main, other, Err(MergeBaseError::None)),
            (
                "two shared commits",
                cross,
                crossed,
                Err(MergeBaseError::Several),
            ),
        ] {
            assert_eq!(merge_base(&root, id(a), id(b)), wanted, "{format}: {row}");
            assert_eq!(merge_base(&root, id(b), id(a)), wanted, "{format}: {row}");
        }
        for bad in BAD_IDS {
            let refused = Err(MergeBaseError::BadCommit);
            assert_eq!(merge_base(&root, bad, id(main)), refused, "{bad}");
            assert_eq!(merge_base(&root, id(main), bad), refused, "{bad}");
        }
        let lost = "1".repeat(id(main).len());
        for (a, b) in [(lost.as_str(), id(main)), (id(main), lost.as_str())] {
            let error = merge_base(&root, a, b);
            assert!(matches!(error, Err(MergeBaseError::Git(_))), "{error:?}");
        }
    }
    Ok(())
}
