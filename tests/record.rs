mod archives;

use archives::{Entry, at_limit, broken, counted, padded, patched, written};
use hard_eng::record::{
    Evidence, Kind, Outcome, Packed, Record, Report, Subject, Unread, Writer, read_archive,
};
use serde_json::{Value, json};
use std::error::Error;
use std::io::{Cursor, Write};
use zip::CompressionMethod::{Deflated, Stored};
use zip::write::SimpleFileOptions;

fn sample() -> Record {
    Record {
        kind: Kind::CheckJob { job: "test".into() },
        writer: Writer::CiRun {
            workflow: "ci".into(),
            run_id: "1001".into(),
            attempt: 2,
        },
        subject: Subject {
            tree: "tree-1".into(),
            base: "base-1".into(),
            paths: vec!["packages/shared".into()],
        },
        inputs: "key-1".into(),
        result: Outcome::Success,
        evidence: Evidence::ToolReport {
            path: "out/report.sarif".into(),
        },
    }
}

fn sample_json() -> Result<Value, Box<dyn Error>> {
    Ok(serde_json::from_str(&sample().to_json()?)?)
}

fn read(value: &Value) -> Result<Record, serde_json::Error> {
    Record::from_json(&value.to_string())
}

#[test]
fn every_kind_writer_result_and_evidence_round_trips() -> Result<(), Box<dyn Error>> {
    let kinds = [Kind::CheckJob { job: "lint".into() }];
    let writers = [
        Writer::CiRun {
            workflow: "ci".into(),
            run_id: "7".into(),
            attempt: 1,
        },
        Writer::DeveloperMachine {},
    ];
    let results = [
        Outcome::Success,
        Outcome::Failure,
        Outcome::Skipped,
        Outcome::Cancelled,
        Outcome::Neutral,
    ];
    let evidences = [
        Evidence::ToolReport {
            path: "out/report.sarif".into(),
        },
        Evidence::StoreHit {
            path: "out/js-test.junit.xml".into(),
            key: "0".repeat(64),
        },
    ];
    let mut count = 0;
    for kind in &kinds {
        for writer in &writers {
            for result in results {
                for evidence in &evidences {
                    let record = Record {
                        kind: kind.clone(),
                        writer: writer.clone(),
                        result,
                        evidence: evidence.clone(),
                        ..sample()
                    };
                    assert_eq!(Record::from_json(&record.to_json()?)?, record);
                    count += 1;
                }
            }
        }
    }
    assert_eq!(count, 20);
    Ok(())
}

#[test]
fn the_sample_serialises_to_the_six_fields() -> Result<(), Box<dyn Error>> {
    let value = sample_json()?;
    let mut keys: Vec<&str> = value
        .as_object()
        .ok_or("not an object")?
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["evidence", "inputs", "kind", "result", "subject", "writer"]
    );
    Ok(())
}

#[test]
fn an_unknown_field_is_refused_at_every_level() -> Result<(), Box<dyn Error>> {
    for pointer in ["", "/kind", "/writer", "/subject", "/evidence"] {
        let mut value = sample_json()?;
        let target = if pointer.is_empty() {
            &mut value
        } else {
            value.pointer_mut(pointer).ok_or("no such level")?
        };
        target
            .as_object_mut()
            .ok_or("not an object")?
            .insert("extra".into(), json!(1));
        assert!(read(&value).is_err(), "extra field accepted at {pointer:?}");
    }
    Ok(())
}

#[test]
fn an_unknown_field_in_a_unit_like_writer_is_refused() -> Result<(), Box<dyn Error>> {
    let mut value = sample_json()?;
    value["writer"] = json!({"type": "developer_machine", "host": "laptop"});
    assert!(read(&value).is_err());
    value["writer"] = json!({"type": "developer_machine"});
    assert_eq!(read(&value)?.writer, Writer::DeveloperMachine {});
    Ok(())
}

#[test]
fn a_missing_field_is_refused_at_every_level() -> Result<(), Box<dyn Error>> {
    let cases = [
        ("", "kind"),
        ("", "writer"),
        ("", "subject"),
        ("", "inputs"),
        ("", "result"),
        ("", "evidence"),
        ("/kind", "job"),
        ("/writer", "workflow"),
        ("/writer", "run_id"),
        ("/writer", "attempt"),
        ("/subject", "tree"),
        ("/subject", "base"),
        ("/subject", "paths"),
        ("/evidence", "path"),
    ];
    for (pointer, field) in cases {
        let mut value = sample_json()?;
        let target = if pointer.is_empty() {
            &mut value
        } else {
            value.pointer_mut(pointer).ok_or("no such level")?
        };
        target
            .as_object_mut()
            .ok_or("not an object")?
            .remove(field)
            .ok_or("field absent in sample")?;
        assert!(read(&value).is_err(), "missing {pointer}/{field} accepted");
    }
    Ok(())
}

#[test]
fn an_unknown_result_value_is_refused() -> Result<(), Box<dyn Error>> {
    for bad in ["passed", "SUCCESS", "", "unknown"] {
        let mut value = sample_json()?;
        value["result"] = json!(bad);
        assert!(read(&value).is_err(), "result {bad:?} accepted");
    }
    let mut value = sample_json()?;
    value["result"] = json!(7);
    assert!(read(&value).is_err());
    Ok(())
}

#[test]
fn an_unknown_kind_or_writer_type_is_refused() -> Result<(), Box<dyn Error>> {
    let mut value = sample_json()?;
    value["kind"] = json!({"type": "wish", "job": "test"});
    assert!(read(&value).is_err());
    let mut value = sample_json()?;
    value["writer"] = json!({"type": "robot"});
    assert!(read(&value).is_err());
    Ok(())
}

#[test]
fn an_attempt_that_is_not_a_whole_number_is_refused() -> Result<(), Box<dyn Error>> {
    for bad in [json!("2"), json!(-1), json!(1.5)] {
        let mut value = sample_json()?;
        value["writer"]["attempt"] = bad;
        assert!(read(&value).is_err());
    }
    Ok(())
}

#[test]
fn a_ci_writer_with_an_empty_workflow_an_empty_run_id_or_attempt_zero_is_refused()
-> Result<(), Box<dyn Error>> {
    for (field, bad) in [
        ("workflow", json!("")),
        ("run_id", json!("")),
        ("attempt", json!(0)),
    ] {
        let mut value = sample_json()?;
        value["writer"][field] = bad;
        let error = read(&value).err().map(|error| error.to_string());
        assert!(
            error.is_some_and(|text| text.contains(field)),
            "{field} accepted or not named"
        );
    }
    Ok(())
}

const NOT_ZIP: &str = "not a zip archive";
const NOT_PLAIN: &str = "a zip archive that is not in the plain form";
const UNOPENABLE: &str = "an entry that cannot be opened";
const LARGE: &str = "an entry over 8 MiB";
const BROKEN: &str = "an entry that does not read to its end";
const NOT_TEXT: &str = "an entry that is not text";
const DOUBLED: &str = "two entries with one name";
const MAX_RECORD: usize = 8 * 1024 * 1024;
const FIRST: &[u8] = b"{\"first\":1}";
const SECOND: &[u8] = b"{\"second\":2}";

type Form = (&'static str, Vec<u8>, Result<usize, &'static str>);

fn files_of(bytes: &[u8]) -> Result<usize, &'static str> {
    read_archive(bytes, Packed::ByGithub)
        .map(|archive| archive.files)
        .map_err(Unread::word)
}

fn number(bytes: &[u8], at: usize, width: usize) -> Result<usize, Box<dyn Error>> {
    let field = bytes
        .get(at..at + width)
        .ok_or("the archive is too short")?;
    Ok(field
        .iter()
        .rev()
        .fold(0, |value, byte| value << 8 | usize::from(*byte)))
}

fn set(bytes: &mut [u8], at: usize, value: &[u8]) -> Result<(), Box<dyn Error>> {
    bytes
        .get_mut(at..at + value.len())
        .ok_or("the archive is too short")?
        .copy_from_slice(value);
    Ok(())
}

fn end_of(bytes: &[u8]) -> Result<usize, Box<dyn Error>> {
    Ok(bytes
        .len()
        .checked_sub(22)
        .ok_or("the archive is too short")?)
}

fn list_of(bytes: &[u8]) -> Result<(usize, usize), Box<dyn Error>> {
    let end = end_of(bytes)?;
    Ok((number(bytes, end + 16, 4)?, number(bytes, end + 12, 4)?))
}

fn joined(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

fn streamed(entries: &[Entry]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = zip::ZipWriter::new_stream(Vec::new());
    for (name, body, method) in entries {
        writer.start_file(
            *name,
            SimpleFileOptions::default().compression_method(*method),
        )?;
        writer.write_all(body)?;
    }
    Ok(writer.finish()?.into_inner())
}

fn commented(entries: &[Entry]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, body, method) in entries {
        writer.start_file(
            *name,
            SimpleFileOptions::default().compression_method(*method),
        )?;
        writer.write_all(body)?;
    }
    writer.set_comment("x")?;
    Ok(writer.finish()?.into_inner())
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn unicode_paths(entries: &[(&str, Option<&str>)]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, path) in entries {
        let mut options = zip::write::FullFileOptions::default().compression_method(Stored);
        if let Some(path) = path {
            let mut data = vec![1];
            data.extend_from_slice(&crc32(name.as_bytes()).to_le_bytes());
            data.extend_from_slice(path.as_bytes());
            options.add_extra_field(0x7075, data, false)?;
        }
        writer.start_file(*name, options)?;
        writer.write_all(FIRST)?;
    }
    Ok(writer.finish()?.into_inner())
}

fn byte_named(bytes: Vec<u8>, from: &[u8], to: &[u8]) -> Vec<u8> {
    let mut bytes = bytes;
    let mut at = 0;
    while let Some(found) = bytes
        .get(at..)
        .and_then(|rest| rest.windows(from.len()).position(|window| window == from))
    {
        let start = at + found;
        if let Some(slot) = bytes.get_mut(start..start + from.len()) {
            slot.copy_from_slice(to);
        }
        at = start + from.len();
    }
    bytes
}

fn extended() -> Result<Vec<u8>, Box<dyn Error>> {
    let mut options = zip::write::FullFileOptions::default().compression_method(Stored);
    options.add_extra_field(0x6666, b"data", false)?;
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, body) in [("t/a.json", FIRST), ("t/b.json", SECOND)] {
        writer.start_file(name, options.clone())?;
        writer.write_all(body)?;
    }
    Ok(writer.finish()?.into_inner())
}

fn linked(mut bytes: Vec<u8>) -> Result<Vec<u8>, Box<dyn Error>> {
    let (start, _) = list_of(&bytes)?;
    set(&mut bytes, start + 5, &[3])?;
    set(&mut bytes, start + 38, &(0o120_777_u32 << 16).to_le_bytes())?;
    Ok(bytes)
}

fn trailing_list(good: &[u8], at: usize, value: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let end = end_of(good)?;
    let (start, size) = list_of(good)?;
    let list = good.get(start..start + size).ok_or("no list")?;
    let mut record = good.get(end..).ok_or("no end record")?.to_vec();
    set(&mut record, at, value)?;
    set(&mut record, 16, &u32::try_from(good.len())?.to_le_bytes())?;
    Ok(joined(&[good, list, &record]))
}

fn zip64(good: &[u8], marked: bool) -> Result<Vec<u8>, Box<dyn Error>> {
    let end = end_of(good)?;
    let (start, size) = list_of(good)?;
    let mut bytes = good.get(..end).ok_or("no list")?.to_vec();
    let record_at = u64::try_from(bytes.len())?;
    bytes.extend_from_slice(b"PK\x06\x06");
    bytes.extend_from_slice(&44_u64.to_le_bytes());
    bytes.extend_from_slice(&[45, 0, 45, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    bytes.extend_from_slice(&1_u64.to_le_bytes());
    bytes.extend_from_slice(&1_u64.to_le_bytes());
    bytes.extend_from_slice(&u64::try_from(size)?.to_le_bytes());
    bytes.extend_from_slice(&u64::try_from(start)?.to_le_bytes());
    bytes.extend_from_slice(b"PK\x06\x07\0\0\0\0");
    bytes.extend_from_slice(&record_at.to_le_bytes());
    bytes.extend_from_slice(&1_u32.to_le_bytes());
    let mut record = good.get(end..).ok_or("no end record")?.to_vec();
    set(&mut record, 8, &[1, 0, 1, 0])?;
    if marked {
        set(&mut record, 8, &[0xFF; 12])?;
    }
    bytes.extend_from_slice(&record);
    Ok(bytes)
}

fn list_tail(good: &[u8], tail: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let end = end_of(good)?;
    let (_, size) = list_of(good)?;
    let mut record = good.get(end..).ok_or("no end record")?.to_vec();
    set(
        &mut record,
        12,
        &u32::try_from(size + tail.len())?.to_le_bytes(),
    )?;
    Ok(joined(&[good.get(..end).ok_or("no list")?, tail, &record]))
}

fn long_comment(good: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let (start, _) = list_of(good)?;
    let mut bytes = good.to_vec();
    set(&mut bytes, start + 32, &[4, 0])?;
    Ok(bytes)
}

fn local_damaged(mut bytes: Vec<u8>) -> Result<Vec<u8>, Box<dyn Error>> {
    set(&mut bytes, 0, b"Q")?;
    Ok(bytes)
}

fn method_12(bytes: Vec<u8>) -> Result<Vec<u8>, Box<dyn Error>> {
    patched(bytes, 8, 10, |field| field & 0xFFFF_0000 | 12)
}

fn forms() -> Result<Vec<Form>, Box<dyn Error>> {
    let pair: Vec<Entry> = vec![("t/a.json", FIRST, Stored), ("t/b.json", SECOND, Stored)];
    let two = written(&pair)?;
    let local = |at: usize, value: &[u8]| -> Result<Vec<u8>, Box<dyn Error>> {
        let mut bytes = two.clone();
        set(&mut bytes, at, value)?;
        Ok(bytes)
    };
    let with = |extra: Entry| -> Result<Vec<u8>, Box<dyn Error>> {
        let mut entries = pair.clone();
        entries.push(extra);
        written(&entries)
    };
    let noted = || -> Result<Vec<u8>, Box<dyn Error>> {
        let mut entries: Vec<Entry> = vec![("t/notes.txt", b"notes", Stored)];
        entries.extend(pair.iter().copied());
        written(&entries)
    };
    let names: Vec<String> = (0..65_535).map(|index| format!("{index}")).collect();
    let many: Vec<Entry> = names
        .iter()
        .map(|name| (name.as_str(), &b""[..], Stored))
        .collect();
    let pads: Vec<String> = (0..511).map(|index| format!("pad/{index}.txt")).collect();
    let mut over: Vec<Entry> = vec![("t/a.json", FIRST, Stored)];
    over.extend(pads.iter().map(|pad| (pad.as_str(), &b""[..], Stored)));
    over.push(("pad/last.txt", b"", Stored));
    let large = padded(FIRST, MAX_RECORD + 1, b"");
    let max = u32::try_from(MAX_RECORD)?;
    Ok(vec![
        ("a plain archive with no entries", written(&[])?, Ok(0)),
        (
            "a streamed archive with data descriptors",
            streamed(&[
                ("t/a.json", FIRST, Deflated),
                ("t/b.json", SECOND, Deflated),
            ])?,
            Ok(2),
        ),
        ("not a zip archive", b"not a zip".to_vec(), Err(NOT_ZIP)),
        ("entries with an extra field", extended()?, Ok(2)),
        (
            "a name that is not UTF-8 beside the UTF-8 form of the same text",
            byte_named(
                written(&[("Q.json", FIRST, Stored), ("\u{e9}.json", SECOND, Stored)])?,
                b"Q.json",
                b"\x82.json",
            ),
            Err(DOUBLED),
        ),
        (
            "an entry listed as a.json with a Unicode Path field b.json, beside b.json",
            unicode_paths(&[("a.json", Some("b.json")), ("b.json", None)])?,
            Err(DOUBLED),
        ),
        (
            "an archive with a comment",
            commented(&pair)?,
            Err(NOT_PLAIN),
        ),
        (
            "bytes after the end record",
            joined(&[&two, b"tail"]),
            Err(NOT_PLAIN),
        ),
        (
            "bytes before the archive",
            joined(&[b"head", &two]),
            Err(NOT_PLAIN),
        ),
        ("two joined archives", joined(&[&two, &two]), Err(NOT_PLAIN)),
        (
            "a copy of the list and an end record with no signature after the end record",
            trailing_list(&two, 0, b"Q")?,
            Err(NOT_PLAIN),
        ),
        (
            "a copy of the list and an end record with a comment length of 1 after the end record",
            trailing_list(&two, 20, &[1, 0])?,
            Err(NOT_PLAIN),
        ),
        ("65535 entries", written(&many)?, Err(NOT_PLAIN)),
        (
            "a zip64 end record with count 1",
            zip64(&two, false)?,
            Err(NOT_PLAIN),
        ),
        (
            "a zip64 end record and an end record with every field marked",
            zip64(&two, true)?,
            Err(NOT_PLAIN),
        ),
        (
            "513 entries behind a count of 512",
            counted(written(&over)?, 512)?,
            Err(NOT_PLAIN),
        ),
        (
            "two entries behind a count of 0",
            counted(two.clone(), 0)?,
            Err(NOT_PLAIN),
        ),
        (
            "an entry over 8 MiB behind a count that leaves it out",
            counted(with(("t/c.json", &large, Stored))?, 2)?,
            Err(NOT_PLAIN),
        ),
        (
            "an entry that is not text behind a count that leaves it out",
            counted(with(("t/c.json", b"\xff", Stored))?, 2)?,
            Err(NOT_PLAIN),
        ),
        (
            "other bytes inside the list after the last header",
            list_tail(&two, b"junk")?,
            Err(NOT_PLAIN),
        ),
        (
            "a last header whose comment runs into the end record",
            long_comment(&written(&[("t/a.json", FIRST, Stored)])?)?,
            Err(NOT_PLAIN),
        ),
        (
            "an encrypted entry that is not JSON",
            patched(noted()?, 6, 8, |flags| flags | 1)?,
            Err(UNOPENABLE),
        ),
        (
            "a JSON entry with packing method 12",
            method_12(two.clone())?,
            Err(UNOPENABLE),
        ),
        (
            "an entry that is not JSON with packing method 12",
            method_12(noted()?)?,
            Err(UNOPENABLE),
        ),
        (
            "a JSON entry with a damaged local header",
            local_damaged(two.clone())?,
            Err(UNOPENABLE),
        ),
        (
            "an entry that is not JSON with a damaged local header",
            local_damaged(noted()?)?,
            Err(UNOPENABLE),
        ),
        (
            "a JSON entry whose local header states a name length of 0",
            local(26, &0_u16.to_le_bytes())?,
            Err(BROKEN),
        ),
        (
            "a JSON entry whose local header states a name length of 3",
            local(26, &3_u16.to_le_bytes())?,
            Err(BROKEN),
        ),
        (
            "a JSON entry whose local header states a name length of 60000",
            local(26, &60_000_u16.to_le_bytes())?,
            Err(BROKEN),
        ),
        (
            "a JSON entry whose local header states an extra length of 2",
            local(28, &2_u16.to_le_bytes())?,
            Err(BROKEN),
        ),
        (
            "a JSON entry whose local header states an extra length of 9",
            local(28, &9_u16.to_le_bytes())?,
            Err(BROKEN),
        ),
        (
            "a JSON entry whose local header states an extra length of 60000",
            local(28, &60_000_u16.to_le_bytes())?,
            Err(BROKEN),
        ),
        (
            "a JSON entry whose local header states packing method 99",
            local(8, &99_u16.to_le_bytes())?,
            Ok(2),
        ),
        (
            "a JSON entry whose local header states the encrypted flag",
            local(6, &1_u16.to_le_bytes())?,
            Ok(2),
        ),
        (
            "a JSON entry whose local header states another name",
            local(30, b"t/z.json")?,
            Ok(2),
        ),
        (
            "a JSON link entry with a wrong check sum",
            linked(patched(two.clone(), 14, 16, |sum| sum ^ 1)?)?,
            Err(BROKEN),
        ),
        (
            "a JSON link entry that states more than 8 MiB",
            linked(patched(two.clone(), 22, 24, |_| max + 1)?)?,
            Err(LARGE),
        ),
        (
            "a JSON link entry that is not text",
            linked(written(&[
                ("t/a.json", b"\xff", Stored),
                ("t/b.json", SECOND, Stored),
            ])?)?,
            Err(NOT_TEXT),
        ),
        (
            "a JSON link entry that reads whole is not a file",
            linked(two.clone())?,
            Ok(1),
        ),
    ])
}

#[test]
fn the_archive_reader_reads_only_the_plain_form_and_names_each_refusal()
-> Result<(), Box<dyn Error>> {
    let good: Vec<(String, Vec<u8>)> = vec![
        ("t/a.json".to_owned(), FIRST.to_vec()),
        ("t/b.json".to_owned(), SECOND.to_vec()),
    ];
    let streamed = streamed(&[("t/a.json", FIRST, Deflated)])?;
    assert_eq!(number(&streamed, 6, 2)? & 8, 8);
    let extended = extended()?;
    let (start, _) = list_of(&extended)?;
    assert_ne!(number(&extended, start + 30, 2)?, 0);
    let mut rows = forms()?;
    rows.push(("a record of 8 MiB", at_limit(&good)?, Ok(2)));
    for (fact, bytes, word) in broken(&good, b"{\"failed\":1}")? {
        rows.push((fact, bytes, Err(word)));
    }
    let wrong: Vec<String> = rows
        .iter()
        .filter_map(|(fact, bytes, want)| {
            let got = files_of(bytes);
            (got != *want).then(|| format!("{fact}: got {got:?}, want {want:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

const UNPACKED: (usize, usize) = (24, 4);
const PACKED: (usize, usize) = (20, 4);
const OFFSET: (usize, usize) = (42, 4);
const DISK: (usize, usize) = (34, 2);

fn eight(value: usize) -> Result<Vec<u8>, Box<dyn Error>> {
    Ok(u64::try_from(value)?.to_le_bytes().to_vec())
}

fn zip64_entry(
    marks: &[(usize, usize)],
    field: &[u8],
    stated: usize,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut options = zip::write::FullFileOptions::default().compression_method(Stored);
    options.add_extra_field(0x6666, vec![0; field.len()], true)?;
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    writer.start_file("t/a.json", options)?;
    writer.write_all(FIRST)?;
    writer.start_file(
        "t/b.json",
        SimpleFileOptions::default().compression_method(Stored),
    )?;
    writer.write_all(SECOND)?;
    let mut bytes = writer.finish()?.into_inner();
    let (start, _) = list_of(&bytes)?;
    let extra = start + 46 + "t/a.json".len();
    set(&mut bytes, extra, &1_u16.to_le_bytes())?;
    set(&mut bytes, extra + 2, &u16::try_from(stated)?.to_le_bytes())?;
    set(&mut bytes, extra + 4, field)?;
    for (at, width) in marks {
        set(&mut bytes, start + at, &vec![0xFF; *width])?;
    }
    Ok(bytes)
}

#[test]
fn the_zip_library_reads_the_zip64_field_of_an_entry_and_a_short_or_cut_field_is_not_a_zip()
-> Result<(), Box<dyn Error>> {
    let size = FIRST.len();
    let plain = vec![
        ("t/a.json".to_owned(), String::from_utf8(FIRST.to_vec())?),
        ("t/b.json".to_owned(), String::from_utf8(SECOND.to_vec())?),
    ];
    let full = |marks: &[(usize, usize)], field: Vec<u8>| {
        let stated = field.len();
        zip64_entry(marks, &field, stated)
    };
    let rows: Vec<(&str, Vec<u8>, Result<usize, &str>)> = vec![
        (
            "the unpacked size marked, the field gives it",
            full(&[UNPACKED], eight(size)?)?,
            Ok(2),
        ),
        (
            "the unpacked size marked, a field of 4 bytes",
            full(&[UNPACKED], vec![0; 4])?,
            Err(NOT_ZIP),
        ),
        (
            "both sizes marked, a field of 8 bytes",
            full(&[UNPACKED, PACKED], eight(size)?)?,
            Err(NOT_ZIP),
        ),
        (
            "both sizes marked, the field gives both",
            full(&[UNPACKED, PACKED], [eight(size)?, eight(size)?].concat())?,
            Ok(2),
        ),
        (
            "the unpacked size marked, a longer field",
            full(&[UNPACKED], [eight(size)?, eight(size)?].concat())?,
            Ok(2),
        ),
        (
            "nothing marked, a field of 8 bytes",
            full(&[], eight(size)?)?,
            Ok(2),
        ),
        (
            "the header place marked, the field gives it",
            full(&[OFFSET], eight(0)?)?,
            Ok(2),
        ),
        (
            "the header place marked, the field gives another place",
            full(&[OFFSET], eight(1)?)?,
            Err(UNOPENABLE),
        ),
        (
            "the header place marked, a field of 4 bytes",
            full(&[OFFSET], vec![0; 4])?,
            Err(NOT_ZIP),
        ),
        (
            "the disk number marked, a field of 2 bytes",
            full(&[DISK], vec![0; 2])?,
            Ok(2),
        ),
        (
            "the unpacked size marked, a field that states 8 bytes and holds 4",
            zip64_entry(&[UNPACKED], &[0; 4], 8)?,
            Err(NOT_ZIP),
        ),
        (
            "nothing marked, a field that states 8 bytes and holds 4",
            zip64_entry(&[], &[0; 4], 8)?,
            Err(NOT_ZIP),
        ),
    ];
    let wrong: Vec<String> = rows
        .iter()
        .filter_map(|(fact, bytes, want)| {
            let got = read_archive(bytes, Packed::ByGithub)
                .map(|archive| (archive.files, archive.records));
            let right = match (&got, want) {
                (Ok((files, records)), Ok(count)) => files == count && *records == plain,
                (Err(unread), Err(word)) => Unread::word(*unread) == *word,
                _ => false,
            };
            (!right).then(|| format!("{fact}: got {got:?}, want {want:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

#[test]
fn a_coverage_report_is_read_by_its_exact_name_and_any_other_entry_is_only_counted()
-> Result<(), Box<dyn Error>> {
    let tree = "a".repeat(40);
    let long = "b".repeat(64);
    let named = |name: &str| format!("{tree}/{name}");
    let report = |tree: &str, start: usize, bytes: &[u8]| Report {
        tree: tree.to_owned(),
        start,
        bytes: bytes.to_vec(),
    };
    let kept = [
        (
            named("js-test.coverage/lcov.info"),
            report(&tree, 0, b"first"),
        ),
        (
            named("js-test.1.coverage/lcov.info"),
            report(&tree, 1, b"\xff"),
        ),
        (
            named("js-test.12.coverage/lcov.info"),
            report(&tree, 12, b""),
        ),
        (
            format!("{long}/js-test.coverage/lcov.info"),
            report(&long, 0, b"other"),
        ),
        (
            format!("hard-eng-records/{tree}/js-test.2.coverage/lcov.info"),
            report(&tree, 2, b"of GitLab"),
        ),
    ];
    let counted = [
        named("js-test.0.coverage/lcov.info"),
        named("js-test.01.coverage/lcov.info"),
        named("js-test.+1.coverage/lcov.info"),
        named("js-test..coverage/lcov.info"),
        named("js-test.99999999999999999999.coverage/lcov.info"),
        named("js-test.coverage/lcov.info.txt"),
        named("js-test.coverage/x/lcov.info"),
        named("js-tests.coverage/lcov.info"),
        named("other.coverage/lcov.info"),
        named("lcov.info"),
        named("js-test.coverage//lcov.info"),
        format!("x/{tree}/js-test.coverage/lcov.info"),
        "records/js-test.coverage/lcov.info".to_owned(),
        "js-test.coverage/lcov.info".to_owned(),
        "lcov.info".to_owned(),
    ];
    let record = named("js-test.json");
    let mut entries = vec![(record.as_str(), FIRST, Stored)];
    entries.extend(
        kept.iter()
            .map(|(name, report)| (name.as_str(), report.bytes.as_slice(), Deflated)),
    );
    entries.extend(
        counted
            .iter()
            .map(|name| (name.as_str(), &b"left"[..], Stored)),
    );
    let archive = read_archive(&written(&entries)?, Packed::ByGithub).map_err(Unread::word)?;
    assert_eq!(archive.files, entries.len());
    assert_eq!(
        archive.records,
        [(record, String::from_utf8(FIRST.into())?)]
    );
    let want: Vec<Report> = kept.iter().map(|(_, report)| report.clone()).collect();
    assert_eq!(archive.reports, want);

    let first = &kept.first().ok_or("one kept report")?.0;
    let large = vec![b'x'; MAX_RECORD + 1];
    let one = |body: &[u8]| written(&[(first.as_str(), body, Stored)]);
    let rows = [
        ("a link", linked(one(b"text")?)?, Ok(0)),
        ("over 8 MiB", one(&large)?, Ok(1)),
        (
            "a wrong check sum",
            patched(one(b"text")?, 14, 16, |sum| sum ^ 1)?,
            Err(BROKEN),
        ),
    ];
    let wrong: Vec<String> = rows
        .iter()
        .filter_map(|(fact, bytes, want)| {
            let got = read_archive(bytes, Packed::ByGithub)
                .map(|archive| archive.reports.len())
                .map_err(Unread::word);
            (got != *want).then(|| format!("{fact}: got {got:?}, want {want:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

#[test]
fn only_the_own_folder_counts_in_an_archive_of_gitlab() -> Result<(), Box<dyn Error>> {
    let record = "hard-eng-records/t/js-lint.json";
    let zeros = vec![0; 64 * 1024 * 1024 + 1];
    let names = |folder: &str, count: usize| -> Vec<String> {
        (0..count).map(|n| format!("{folder}/{n}.html")).collect()
    };
    let read = |others: &[String], packed: Packed| -> Result<_, Box<dyn Error>> {
        let mut entries = vec![(record, FIRST, Stored)];
        entries.extend(others.iter().map(|name| (name.as_str(), &b""[..], Stored)));
        entries.push(("coverage/js-lint.json", SECOND, Stored));
        entries.push(("coverage/big.bin", zeros.as_slice(), Deflated));
        Ok(read_archive(&written(&entries)?, packed)
            .map(|archive| archive.records)
            .map_err(Unread::word))
    };
    let own = vec![(record.to_owned(), String::from_utf8(FIRST.into())?)];
    let many = names("coverage", 600);
    assert_eq!(read(&many, Packed::ByGitlab)?, Ok(own.clone()));
    assert_eq!(read(&many, Packed::ByGithub)?, Err("more than 512 entries"));
    let kept = |count| names("hard-eng-records/t", count);
    assert_eq!(read(&kept(511), Packed::ByGitlab)?, Ok(own));
    assert_eq!(
        read(&kept(512), Packed::ByGitlab)?,
        Err("more than 512 entries")
    );
    Ok(())
}

#[test]
fn the_records_of_the_run_over_the_whole_project_beside_those_of_a_check_are_only_counted()
-> Result<(), Box<dyn Error>> {
    let tree = "a".repeat(40);
    let own = format!("{tree}/js-lint.json");
    let whole = format!("whole/{tree}/js-lint.json");
    // An archive of GitLab holds the path from the top of the project.
    let deeper = format!("out/whole/{tree}/js-lint.json");
    // A project can hold the word in a name of its own, and only the folder of the tree counts.
    let named = "whole/js-lint.json".to_owned();
    let entries = [&own, &whole, &deeper, &named].map(|name| (name.as_str(), FIRST, Stored));
    let archive = read_archive(&written(&entries)?, Packed::ByGithub).map_err(Unread::word)?;
    let text = String::from_utf8(FIRST.into())?;
    assert_eq!(archive.files, 4);
    assert_eq!(archive.records, [(own, text.clone()), (named, text)]);
    Ok(())
}
