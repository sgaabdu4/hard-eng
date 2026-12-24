mod command;
mod scratch;
mod sealed;

use scratch::scratch;
use sealed::own_git;
use std::error::Error;
use std::fs;
use std::path::PathBuf;

type Tested = Result<(), Box<dyn Error>>;

const START: &str = "Images of this change say that an AI model made them";
const MADE: &str = "http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia";
const EDITED: &str =
    "http://cv.iptc.org/newscodes/digitalsourcetype/compositeWithTrainedAlgorithmicMedia";

struct Lab {
    root: PathBuf,
    top: PathBuf,
}

impl Lab {
    fn new(name: &str) -> Result<Lab, Box<dyn Error>> {
        let top = scratch(name)?;
        let root = top.join("project");
        fs::create_dir_all(&root)?;
        let lab = Lab { root, top };
        lab.git(&["init", "-q", "-b", "main"])?;
        lab.commit("base.txt", b"one\n")?;
        lab.git(&["switch", "-q", "-c", "work"])?;
        Ok(lab)
    }

    fn git(&self, args: &[&str]) -> Tested {
        let out = own_git(&self.root).args(args).output()?;
        assert!(out.status.success(), "{args:?} {out:?}");
        Ok(())
    }

    fn commit(&self, path: &str, bytes: &[u8]) -> Tested {
        let file = self.root.join(path);
        fs::create_dir_all(file.parent().ok_or("no folder")?)?;
        fs::write(file, bytes)?;
        self.git(&["add", "-A"])?;
        self.git(&["commit", "-q", "-m", "change"])
    }

    fn brief(&self) -> Result<String, Box<dyn Error>> {
        let out = command::program()?
            .args(["review", "--base", "main"])
            .env("XDG_DATA_HOME", self.top.join("data"))
            .env("HOME", "/absent/home")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .current_dir(&self.root)
            .output()?;
        assert!(out.status.success(), "{out:?}");
        Ok(String::from_utf8(out.stdout)?)
    }
}

fn png(chunks: &[(&[u8; 4], &[u8])]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let ends: [(&[u8; 4], &[u8]); 2] = [(b"IDAT", b"pixels"), (b"IEND", b"")];
    for (kind, body) in chunks.iter().chain(&ends) {
        out.extend(u32::try_from(body.len())?.to_be_bytes());
        out.extend(*kind);
        out.extend(*body);
        out.extend([0; 4]);
    }
    Ok(out)
}

fn jpeg(segments: &[(u8, &[u8])], pixels: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut out = vec![0xff, 0xd8];
    for (mark, body) in segments {
        out.extend([0xff, *mark]);
        out.extend(u16::try_from(body.len() + 2)?.to_be_bytes());
        out.extend(*body);
    }
    out.extend([0xff, 0xda, 0, 2]);
    out.extend(pixels);
    out.extend([0xff, 0xd9]);
    Ok(out)
}

fn webp(chunks: &[(&[u8; 4], &[u8])]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut body = b"WEBP".to_vec();
    for (kind, bytes) in chunks {
        body.extend(*kind);
        body.extend(u32::try_from(bytes.len())?.to_le_bytes());
        body.extend(*bytes);
        body.extend(vec![0; bytes.len() % 2]);
    }
    let mut out = b"RIFF".to_vec();
    out.extend(u32::try_from(body.len())?.to_le_bytes());
    out.extend(body);
    Ok(out)
}

fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_be_bytes).collect()
}

#[test]
fn an_image_that_names_its_generator_gets_a_question() -> Tested {
    let lab = Lab::new("made-images-asked")?;
    let origin = format!("jumb c2pa.actions {MADE}");
    let exif = [
        b"Exif\0\0UNICODE\0".to_vec(),
        wide("a cat\nSteps: 20, Sampler: Euler a"),
    ]
    .concat();
    let images = [
        ("web/a.png", png(&[(b"caBX", origin.as_bytes())])?),
        (
            "web/b.png",
            png(&[(b"tEXt", b"parameters\0a cat\nSteps: 20")])?,
        ),
        ("web/c.PNG", png(&[(b"tEXt", b"Software\0NovelAI")])?),
        ("web/d.jpg", jpeg(&[(0xeb, origin.as_bytes())], b"")?),
        ("web/e.jpeg", jpeg(&[(0xe1, &exif)], b"")?),
        (
            "web/f.jpg",
            jpeg(&[(0xe1, b"Exif\0\0 Midjourney v7")], b"")?,
        ),
        (
            "web/g.webp",
            webp(&[(b"VP8 ", b"odd"), (b"C2PA", origin.as_bytes())])?,
        ),
        (
            "web/h.webp",
            webp(&[(
                b"XMP ",
                b"<photoshop:Credit>Made with Google AI</photoshop:Credit>",
            )])?,
        ),
        (
            "web/i.png",
            png(&[(b"tEXt", b"prompt\0{\"3\":{\"class_type\":\"KSampler\"}}")])?,
        ),
    ];
    for (path, bytes) in &images {
        lab.commit(path, bytes)?;
    }
    let brief = lab.brief()?;
    let (_, asked) = brief.split_once(START).ok_or(brief.clone())?;
    let (asked, _) = asked.split_once("Changed files:").ok_or("no end")?;
    for (path, _) in &images {
        assert!(asked.contains(&format!("  {path}\n")), "{path}: {asked}");
    }
    Ok(())
}

#[test]
fn an_image_from_a_camera_or_an_editor_gets_no_question() -> Tested {
    let lab = Lab::new("made-images-near")?;
    let edited = format!("jumb c2pa.actions {EDITED} Adobe Firefly");
    let mixed = format!("{edited} {MADE}");
    let images = [
        (
            "web/camera.jpg",
            jpeg(&[(0xe1, b"Exif\0\0Canon EOS R5")], MADE.as_bytes())?,
        ),
        (
            "web/editor.png",
            png(&[(b"tEXt", b"Software\0Adobe Photoshop 27")])?,
        ),
        ("web/part.jpg", jpeg(&[(0xeb, edited.as_bytes())], b"")?),
        ("web/parts.jpg", jpeg(&[(0xeb, mixed.as_bytes())], b"")?),
        (
            "web/signed.jpg",
            jpeg(&[(0xeb, b"jumb c2pa digitalCapture")], b"")?,
        ),
        (
            "web/steps.png",
            png(&[(b"tEXt", b"Comment\0Steps: open the door")])?,
        ),
        ("web/pixels.png", png(&[(b"IDAT", b"Midjourney")])?),
        (
            "web/broken.png",
            png(&[(b"tEXt", b"parameters\0Steps: 1")])?.split_off(3),
        ),
        ("web/cut.jpg", vec![0xff, 0xd8, 0xff, 0xe1, 0xff]),
        (
            "web/notes.md",
            b"Midjourney made it, Steps: 1, Sampler: x\n".to_vec(),
        ),
    ];
    for (path, bytes) in &images {
        lab.commit(path, bytes)?;
    }
    let brief = lab.brief()?;
    assert!(!brief.contains(START), "{brief}");
    Ok(())
}

#[test]
fn an_image_that_only_moved_gets_no_question() -> Tested {
    let lab = Lab::new("made-images-moved")?;
    lab.git(&["switch", "-q", "main"])?;
    lab.commit("a.png", &png(&[(b"tEXt", b"Software\0NovelAI")])?)?;
    lab.git(&["switch", "-q", "-C", "work"])?;
    lab.git(&["mv", "a.png", "b.png"])?;
    lab.git(&["commit", "-q", "-m", "move"])?;
    assert!(!lab.brief()?.contains(START));
    Ok(())
}
