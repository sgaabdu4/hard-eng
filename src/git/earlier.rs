use super::*;

pub(crate) struct Earlier {
    pub(crate) path: String,
    pub(crate) commit: String,
    pub(crate) content: Arc<[u8]>,
    /// The lines that this commit added and that neither the base nor the working tree holds in the
    /// same file.
    /// `None`: the content has no lines.
    pub(crate) lines: Option<BTreeSet<u32>>,
    /// The text of the same file in the base, which is sent already.
    pub(crate) sent: Arc<str>,
    /// The packed states of the same file in the base, the working tree and the parents.
    pub(crate) known: Vec<Arc<[u8]>>,
}

pub(crate) fn earlier(
    root: &Path,
    base: &str,
    passed: &[Passed],
    changes: &[Change],
) -> Result<Vec<Earlier>, GitError> {
    if passed.is_empty() {
        return Ok(Vec::new());
    }
    let old = blob_ids(root, base)?;
    // The folder can hold a file that Git ignores now, and nobody reads that one.
    let read: BTreeSet<&str> = changes
        .iter()
        .filter(|change| !change.deleted)
        .map(|change| change.path.as_str())
        .collect();
    let mut ids = BTreeSet::new();
    for one in passed {
        ids.insert(one.after.as_str());
        ids.extend(old.get(&one.path).map(String::as_str));
        let before = one.before.iter().map(String::as_str);
        ids.extend(before.filter(|id| !is_no_object(id)));
    }
    let ids: Vec<&str> = ids.into_iter().collect();
    let blobs = blobs(root, &ids)?.into_iter().map(Arc::from);
    let contents: BTreeMap<&str, Arc<[u8]>> = ids.iter().copied().zip(blobs).collect();
    let text = |id: &str| {
        let text = str::from_utf8(contents.get(id)?).ok()?;
        (!text.contains('\0')).then_some(text)
    };
    let added = |one: &Passed| {
        let after = text(&one.after)?;
        let here = read
            .contains(one.path.as_str())
            .then(|| read_project_file(root, &one.path));
        let here = here.flatten().unwrap_or_default();
        let here = str::from_utf8(&here).unwrap_or_default();
        let base = old.get(&one.path).and_then(|id| text(id));
        let known = base.unwrap_or_default().lines().chain(here.lines());
        let known: BTreeSet<&str> = known.collect();
        let mut lines: BTreeSet<u32> = (1..)
            .zip(after.lines())
            .filter(|(_, line)| !known.contains(line))
            .map(|(number, _)| number)
            .collect();
        for before in &one.before {
            let inserted = inserted_lines(text(before).unwrap_or_default(), after);
            lines.retain(|line| inserted.contains(line));
        }
        Some(lines)
    };
    let mut sent: BTreeMap<&str, Arc<str>> = BTreeMap::new();
    let packed: BTreeMap<&str, Arc<[u8]>> = contents
        .iter()
        .filter(|(_, bytes)| opens_as_packed(bytes))
        .map(|(id, bytes)| (*id, bytes.clone()))
        .collect();
    let mut here: BTreeMap<&str, Option<Arc<[u8]>>> = BTreeMap::new();
    let mut found = Vec::new();
    for one in passed {
        let lines = added(one);
        if lines.as_ref().is_none_or(|lines| !lines.is_empty()) {
            let mut known: Vec<Arc<[u8]>> = Vec::new();
            if packed.contains_key(one.after.as_str()) {
                let tree = here.entry(&one.path).or_insert_with(|| {
                    let bytes = read
                        .contains(one.path.as_str())
                        .then(|| read_project_file(root, &one.path));
                    let bytes = bytes.flatten().filter(|bytes| opens_as_packed(bytes));
                    bytes.map(Arc::from)
                });
                let base = old.get(&one.path).map(String::as_str);
                let states = base
                    .into_iter()
                    .chain(one.before.iter().map(String::as_str));
                let states = states.filter_map(|id| packed.get(id));
                known.extend(states.chain(tree.as_ref()).cloned());
            }
            found.push(Earlier {
                path: one.path.clone(),
                commit: one.commit.clone(),
                content: contents
                    .get(one.after.as_str())
                    .cloned()
                    .unwrap_or_default(),
                lines,
                sent: sent
                    .entry(&one.path)
                    .or_insert_with(|| {
                        let base = old.get(&one.path).and_then(|id| text(id));
                        base.unwrap_or_default().into()
                    })
                    .clone(),
                known,
            });
        }
    }
    Ok(found)
}
