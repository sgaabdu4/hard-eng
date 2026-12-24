//! The part of the stored fault list that names the packages of one lock. The scanner reads each
//! record of the list that it gets, and the whole one has more than 230,000.
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{BufReader, BufWriter, Cursor, Read, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// The package name of a record whose packages cannot be read. Such a record is in each part.
const ANY: &str = "";

#[derive(Deserialize)]
struct Fault {
    #[serde(default)]
    affected: Vec<Affected>,
}

#[derive(Deserialize)]
struct Affected {
    package: Option<Named>,
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

fn names(record: &[u8]) -> BTreeSet<String> {
    let any = || BTreeSet::from([ANY.to_owned()]);
    let Ok(fault) = serde_json::from_slice::<Fault>(record) else {
        return any();
    };
    let names: Option<BTreeSet<String>> = fault
        .affected
        .into_iter()
        .map(|affected| affected.package.map(|package| package.name))
        .collect();
    names.filter(|names| !names.is_empty()).unwrap_or_else(any)
}

type Index = BTreeMap<String, Vec<usize>>;

/// For each package name, the numbers of the records that name it, as JSON.
pub(crate) fn build(list: &[u8]) -> Result<Vec<u8>, String> {
    let failed = |error: &dyn std::fmt::Display| format!("the fault list cannot be read: {error}");
    let count = ZipArchive::new(Cursor::new(list))
        .map_err(|error| failed(&error))?
        .len();
    let workers = std::thread::available_parallelism().map_or(1, usize::from);
    let read = |worker: usize| -> Result<Index, String> {
        let mut list = ZipArchive::new(Cursor::new(list)).map_err(|error| failed(&error))?;
        let (mut index, mut record) = (Index::new(), Vec::new());
        for number in (worker..count).step_by(workers) {
            record.clear();
            let mut file = list.by_index(number).map_err(|error| failed(&error))?;
            file.read_to_end(&mut record)
                .map_err(|error| failed(&error))?;
            for name in names(&record) {
                index.entry(name).or_default().push(number);
            }
        }
        Ok(index)
    };
    let mut whole = Index::new();
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..workers)
            .map(|worker| scope.spawn(move || read(worker)))
            .collect();
        for worker in workers {
            for (name, mut numbers) in worker.join().map_err(|_| "a reader stopped")?? {
                whole.entry(name).or_default().append(&mut numbers);
            }
        }
        Ok::<_, String>(())
    })?;
    serde_json::to_vec(&whole).map_err(|error| failed(&error))
}

/// Writes the records for these packages as a list of its own.
pub(crate) fn part(
    list: &Path,
    index: &[u8],
    packages: &BTreeSet<&str>,
    target: &Path,
) -> Result<(), String> {
    let failed = |error: &dyn std::fmt::Display| format!("the fault list cannot be read: {error}");
    let index: BTreeMap<&str, Vec<usize>> =
        serde_json::from_slice(index).map_err(|error| failed(&error))?;
    let numbers: BTreeSet<usize> = packages
        .iter()
        .chain([&ANY])
        .filter_map(|name| index.get(name))
        .flatten()
        .copied()
        .collect();
    let list = File::open(list).map_err(|error| failed(&error))?;
    let mut list = ZipArchive::new(BufReader::new(list)).map_err(|error| failed(&error))?;
    let file = File::create(target).map_err(|error| failed(&error))?;
    let mut part = ZipWriter::new(BufWriter::new(file));
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for number in numbers {
        // The read compares the sum of the record.
        let mut record = Vec::new();
        let mut file = list.by_index(number).map_err(|error| failed(&error))?;
        file.read_to_end(&mut record)
            .map_err(|error| failed(&error))?;
        let name = file.name().map_err(|error| failed(&error))?.into_owned();
        part.start_file(name, stored)
            .and_then(|()| Ok(part.write_all(&record)?))
            .map_err(|error| failed(&error))?;
    }
    part.finish()
        .map_err(|error| failed(&error))?
        .flush()
        .map_err(|error| failed(&error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    type Fine = Result<(), Box<dyn std::error::Error>>;

    fn list(records: &[(&str, &str)]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, record) in records {
            zip.start_file(*name, SimpleFileOptions::default())?;
            zip.write_all(record.as_bytes())?;
        }
        Ok(zip.finish()?.into_inner())
    }

    fn of(name: &str) -> String {
        format!(r#"{{"affected":[{{"package":{{"ecosystem":"npm","name":"{name}"}}}}]}}"#)
    }

    #[test]
    fn a_part_holds_each_record_that_can_be_about_its_packages() -> Fine {
        let two = of("@s/a").replace("]}", r#",{"package":{"ecosystem":"PyPI","name":"b"}}]}"#);
        let text = list(&[
            ("a.json", &of("a")),
            ("two.json", &two),
            ("c.json", &of("c")),
            ("a-long.json", &of("a-long")),
            ("again.json", &of("a")),
            ("no-package.json", r#"{"affected":[{"ranges":[]}]}"#),
            ("no-affected.json", "{}"),
            ("no-json.json", "{"),
        ])?;
        let folder = crate::private::PrivateFolder::create(&crate::git::temp_dir(), "part")?;
        let (whole, target) = (folder.path().join("all"), folder.path().join("part"));
        fs::write(&whole, &text)?;
        let index = build(&text)?;
        let always = ["no-package.json", "no-affected.json", "no-json.json"];
        for (packages, wanted) in [
            (&["a"][..], &["a.json", "again.json"][..]),
            (&["@s/a", "unknown"], &["two.json"]),
            (&["b", "c"], &["two.json", "c.json"]),
            (&[], &[]),
        ] {
            part(&whole, &index, &packages.iter().copied().collect(), &target)?;
            let part = ZipArchive::new(File::open(&target)?)?;
            let names: Result<BTreeSet<_>, _> = part.file_names().collect();
            assert_eq!(
                names?,
                always
                    .iter()
                    .chain(wanted)
                    .map(|name| (*name).into())
                    .collect()
            );
        }
        Ok(())
    }

    #[test]
    fn a_damaged_record_is_refused() -> Fine {
        let mut text = list(&[("a.json", &of("a"))])?;
        let index = build(&text)?;
        let folder = crate::private::PrivateFolder::create(&crate::git::temp_dir(), "part")?;
        let whole = folder.path().join("all");
        let byte = text.get_mut(45).ok_or("a short list")?;
        *byte ^= 1;
        fs::write(&whole, &text)?;
        let target = folder.path().join("part");
        assert!(part(&whole, &index, &["a"].into(), &target).is_err());
        assert!(build(b"no zip").is_err());
        Ok(())
    }
}
