use std::ops::Range;

/// Text that a reader put together, with the source line of each of its bytes.
#[derive(Default)]
pub(super) struct Text {
    text: String,
    lines: Vec<u32>,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Part<'a> {
    pub(super) text: &'a str,
    lines: &'a [u32],
}

impl Text {
    pub(super) fn of(source: &str) -> Text {
        let mut text = Text::default();
        for (line, number) in source.split_inclusive('\n').zip(1..) {
            text.push(line, number);
        }
        text
    }

    pub(super) fn push(&mut self, shown: &str, line: u32) {
        self.text.push_str(shown);
        self.lines.resize(self.text.len(), line);
    }

    pub(super) fn add(&mut self, part: Part<'_>) {
        self.text.push_str(part.text);
        self.lines.extend_from_slice(part.lines);
    }

    pub(super) fn part(&self) -> Part<'_> {
        Part {
            text: &self.text,
            lines: &self.lines,
        }
    }
}

impl<'a> Part<'a> {
    pub(super) fn get(self, range: Range<usize>) -> Part<'a> {
        let lines = self.lines.get(range.clone()).unwrap_or_default();
        let text = self.text.get(range);
        text.map_or_else(Part::default, |text| Part { text, lines })
    }

    pub(super) fn from(self, start: usize) -> Part<'a> {
        self.get(start..self.text.len())
    }

    pub(super) fn line(self, at: usize) -> u32 {
        let line = self.lines.get(at).or(self.lines.last());
        line.copied().unwrap_or(1)
    }
}
