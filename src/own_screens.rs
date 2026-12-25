//! Which files of a change show screens or are library parts, by the screen folders of `hard-eng.json`.

use crate::design::read_now;
use crate::design_imports::{Module, Target, Tree};
use crate::design_library::under;
use crate::design_parts::{is_aside, script};
use crate::git;
use crate::project::Screens;
use crate::rules::Context;
use crate::work::{CheckError, has_modules_folder};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The packages that write a PDF. An import of one of them makes a file a PDF file.
const PDF: [&str; 4] = ["@react-pdf/renderer", "pdf-lib", "jspdf", "pdfmake"];
/// The packages that draw an image from elements.
const IMAGE: [&str; 2] = ["next/og", "@vercel/og"];

#[derive(Clone, Copy, PartialEq)]
enum Print {
    Pdf,
    Image,
}

fn printed_by(specs: &[&str]) -> Option<Print> {
    let names = |packages: &[&str]| {
        specs.iter().any(|spec| {
            packages.iter().any(|one| {
                spec.strip_prefix(one)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            })
        })
    };
    if names(&PDF) {
        Some(Print::Pdf)
    } else {
        names(&IMAGE).then_some(Print::Image)
    }
}

/// Who imports each file, and which files write a PDF or draw an image.
#[derive(Default)]
struct Imports {
    by: BTreeMap<String, BTreeSet<String>>,
    printing: BTreeMap<String, Print>,
}

impl Imports {
    fn read(root: &Path) -> Result<Imports, CheckError> {
        let files: BTreeSet<String> = git::tree_paths(root, ".")?
            .into_iter()
            .filter(|path| !has_modules_folder(path))
            .collect();
        let texts: Vec<(&String, String)> = files
            .iter()
            .filter(|path| script(path).is_some() && !is_aside(path))
            .filter_map(|path| Some((path, read_now(root, path)?)))
            .collect();
        let mut imports = Imports::default();
        let names = PDF.iter().chain(&IMAGE);
        // Most projects write no PDF and draw no image, so no file is parsed there.
        if !texts
            .iter()
            .any(|(_, text)| names.clone().any(|name| text.contains(name)))
        {
            return Ok(imports);
        }
        let read = |path: &str| read_now(root, path);
        let tree = Tree::new(files.clone(), &read);
        for (path, text) in texts {
            let module = Module::read(path, &text);
            let specs: Vec<&str> = module
                .imports
                .iter()
                .map(|import| import.spec.as_str())
                .chain(module.effects.iter().map(String::as_str))
                .chain(module.handed.iter().map(|(.., spec)| spec.as_str()))
                .chain(module.stars.iter().map(String::as_str))
                .collect();
            if let Some(print) = printed_by(&specs) {
                imports.printing.insert(path.clone(), print);
            }
            for spec in specs {
                let Target::Files(found) = tree.target(path, spec) else {
                    continue;
                };
                for file in found {
                    imports.by.entry(file).or_default().insert(path.clone());
                }
            }
        }
        Ok(imports)
    }

    /// What a part is imported for, when each way up ends in a PDF file or an image file.
    fn only_for(&self, part: &str) -> Option<Print> {
        let mut open = vec![part];
        let mut seen = BTreeSet::from([part]);
        let mut found = None;
        while let Some(file) = open.pop() {
            for importer in self.by.get(file)? {
                match self.printing.get(importer) {
                    // A part of both is still no screen, and only a part of PDFs alone is left out of more rules.
                    Some(print) if found != Some(Print::Image) => found = Some(*print),
                    Some(_) => {}
                    None => {
                        if seen.insert(importer) {
                            open.push(importer);
                        }
                    }
                }
            }
        }
        found
    }
}

/// A route handler and a web app manifest of Next answer a request and show no screen. The
/// engine leaves a route handler out of the screen rules only, and knows no manifest.
fn answers_requests(path: &str) -> bool {
    let path = format!("/{path}");
    (path.ends_with(".ts") || path.ends_with(".js"))
        && (path.contains("/pages/api/")
            || path.contains("/app/")
                && ["/route.ts", "/route.js", "/manifest.ts", "/manifest.js"]
                    .iter()
                    .any(|name| path.ends_with(name)))
}

fn placed(screens: &Screens, path: &str) -> Context {
    let library = under(&screens.library, path);
    Context {
        ui: library || under(&screens.pages, path) && !answers_requests(path),
        library,
        ..Context::default()
    }
}

/// The context of each of these files that lies in a screen folder.
pub(crate) fn contexts<'p>(
    root: &Path,
    screens: &Screens,
    paths: impl Iterator<Item = &'p String>,
) -> Result<BTreeMap<String, Context>, CheckError> {
    let mut found: BTreeMap<String, Context> = paths
        .map(|path| (path.clone(), placed(screens, path)))
        .filter(|(_, context)| context.ui)
        .collect();
    if found.is_empty() {
        return Ok(found);
    }
    let imports = Imports::read(root)?;
    for (path, context) in &mut found {
        match imports.only_for(path) {
            Some(Print::Pdf) => context.pdf_part = true,
            Some(Print::Image) => context.image_part = true,
            None => {}
        }
    }
    Ok(found)
}
