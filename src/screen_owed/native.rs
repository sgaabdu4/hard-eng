//! The changed screens of a native app, for which no browser picture is asked.

use crate::graph::visit;
use ast_grep_core::tree_sitter::LanguageExt;
use ast_grep_language::SupportLang;

pub(super) const NATIVE_ENDINGS: &str = ".dart .swift .kt";
pub(crate) const NATIVE: &str = "a native screen, no browser picture is asked for it";

/// Whether a file of a native app draws a screen.
pub(super) fn is_native(path: &str, source: &[u8]) -> bool {
    let Ok(source) = std::str::from_utf8(source) else {
        return true;
    };
    let mut is_screen = false;
    let read = match path.rsplit_once('.').map_or("", |(_, ending)| ending) {
        "dart" if !path.ends_with("_test.dart") => {
            visit(source, tree_sitter_dart::LANGUAGE.into(), |node| {
                let word = source.get(node.byte_range())?;
                is_screen |= node.child_count() == 0
                    && matches!(
                        word,
                        "Widget" | "StatelessWidget" | "StatefulWidget" | "BuildContext"
                    )
                    || node.kind() == "uri"
                        && ["material.dart", "cupertino.dart", "widgets.dart"]
                            .iter()
                            .any(|end| word.contains("package:flutter/") && word.contains(end));
                Some(())
            })
        }
        "swift" => visit(source, SupportLang::Swift.get_ts_language(), |node| {
            if node.kind() == "import_declaration" {
                let word = source.get(node.byte_range())?;
                is_screen |= ["SwiftUI", "UIKit", "AppKit"]
                    .iter()
                    .any(|kit| word.contains(kit));
            }
            Some(())
        }),
        // No grammar of Kotlin is built in.
        "kt" => {
            is_screen = source.contains("@Composable");
            Some(())
        }
        _ => Some(()),
    };
    is_screen || read.is_none()
}
