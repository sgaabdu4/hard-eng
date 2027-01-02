//! Red boxes around what changed between two pictures of one screen, and whether the change is large enough to show.

/// Larger pictures are not read: four bytes a point.
const MOST_BYTES: usize = 64_000_000;
/// A point counts as changed when red, green, blue and opacity together move by more than this. The noise of smoothed
/// edges is a level or two of each; a new shade of a button or of the page is far more.
const STEP: u16 = 24;
/// The side of the squares in which changed points are grouped.
const CELL: usize = 16;
/// A screen is shown when its changed places cover at least this part of the picture, in thousandths: more than a word or a shade.
const SHOWN_FROM: usize = 4;
/// The largest places that get a box.
const MOST_BOXES: usize = 5;
const RED: [u8; 4] = [230, 0, 0, 255];
const BORDER: usize = 3;
const MARGIN: usize = 4;

/// A picture as rows of red, green, blue and opacity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Picture {
    pub width: usize,
    pub height: usize,
    pub points: Vec<u8>,
}

/// A box in points: left, top, right and bottom, the last two not in it.
pub(crate) type Area = [usize; 4];

/// What changed between two pictures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Changed {
    pub boxes: Vec<Area>,
    /// The thousandths of the larger picture that the changed places cover, each as the rectangle of its changed points.
    pub share: usize,
}

impl Changed {
    pub(crate) fn is_shown(&self) -> bool {
        self.share >= SHOWN_FROM
    }
}

/// The picture in a PNG file, read by the `png` crate.
pub(crate) fn read(bytes: &[u8]) -> Option<Picture> {
    let mut decoder = png::Decoder::new_with_limits(
        std::io::Cursor::new(bytes),
        png::Limits { bytes: MOST_BYTES },
    );
    decoder.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info().ok()?;
    // The limit of the decoder does not count the points that it hands out, four bytes each here.
    let info = reader.info();
    if u64::from(info.width) * u64::from(info.height) > MOST_BYTES as u64 / 4 {
        return None;
    }
    let mut buffer = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut buffer).ok()?;
    buffer.truncate(frame.buffer_size());
    let points = match frame.color_type {
        png::ColorType::Rgba => buffer,
        png::ColorType::GrayscaleAlpha => buffer
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|[grey, alpha]| [*grey, *grey, *grey, *alpha])
            .collect(),
        _ => return None,
    };
    Some(Picture {
        width: usize::try_from(frame.width).ok()?,
        height: usize::try_from(frame.height).ok()?,
        points,
    })
}

/// The picture as a PNG file with colours and opacity.
pub(crate) fn written(picture: &Picture) -> Option<Vec<u8>> {
    let side = |one: usize| u32::try_from(one).ok();
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, side(picture.width)?, side(picture.height)?);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(&picture.points).ok()?;
    writer.finish().ok()?;
    Some(file)
}

/// The boxes around what differs, squares of changed points that touch being one box.
pub(crate) fn changed(old: &Picture, new: &Picture) -> Changed {
    let (width, height) = (old.width.max(new.width), old.height.max(new.height));
    // A tall picture that turned wide spans far more than either holds, and is changed as a whole.
    if width * height > MOST_BYTES / 4 {
        return Changed {
            boxes: vec![[0, 0, width, height]],
            share: 1000,
        };
    }
    let (columns, rows) = (width.div_ceil(CELL), height.div_ceil(CELL));
    // Per square the rectangle of its changed points.
    let mut cells: Vec<Option<Area>> = vec![None; columns * rows];
    for y in 0..height {
        for x in 0..width {
            let differs = match (point(old, x, y), point(new, x, y)) {
                // Two points that show nothing are the same, whatever colour they keep.
                (Some([.., 0]), Some([.., 0])) => false,
                (Some(one), Some(other)) => {
                    let moved = one
                        .iter()
                        .zip(other)
                        .map(|(a, b)| u16::from(a.abs_diff(*b)));
                    moved.sum::<u16>() > STEP
                }
                _ => true,
            };
            if differs {
                let cell = &mut cells[(y / CELL) * columns + x / CELL];
                let spot = [x, y, x + 1, y + 1];
                *cell = Some(cell.map_or(spot, |area| around(&[area, spot])));
            }
        }
    }
    let mut places = groups(&cells, columns, rows);
    let size = |[left, top, right, bottom]: Area| (right - left) * (bottom - top);
    let covered: usize = places.iter().map(|(_, points)| size(*points)).sum();
    places.sort_by_key(|(_, points)| std::cmp::Reverse(size(*points)));
    let boxes = places
        .into_iter()
        .take(MOST_BOXES)
        .map(|([left, top, right, bottom], _)| {
            [
                left * CELL,
                top * CELL,
                (right * CELL).min(width),
                (bottom * CELL).min(height),
            ]
        })
        .collect();
    Changed {
        share: covered * 1000 / (width * height).max(1),
        boxes,
    }
}

fn point(picture: &Picture, x: usize, y: usize) -> Option<&[u8]> {
    let at = (y * picture.width + x) * 4;
    (x < picture.width && y < picture.height)
        .then(|| picture.points.get(at..at + 4))
        .flatten()
}

/// The squares that touch, also by a corner or across one free square, each group as a box of squares and the rectangle of
/// its changed points.
fn groups(cells: &[Option<Area>], columns: usize, rows: usize) -> Vec<(Area, Area)> {
    let mut seen = vec![false; cells.len()];
    let mut boxes = Vec::new();
    for start in 0..cells.len() {
        if cells[start].is_none() || seen[start] {
            continue;
        }
        seen[start] = true;
        let mut todo = vec![start];
        let mut area = [columns, rows, 0, 0];
        let mut points = [usize::MAX, usize::MAX, 0, 0];
        while let Some(at) = todo.pop() {
            let (x, y) = (at % columns, at / columns);
            if let Some(own) = cells[at] {
                points = around(&[points, own]);
            }
            area = [
                area[0].min(x),
                area[1].min(y),
                area[2].max(x + 1),
                area[3].max(y + 1),
            ];
            for near_y in y.saturating_sub(2)..(y + 3).min(rows) {
                for near_x in x.saturating_sub(2)..(x + 3).min(columns) {
                    let near = near_y * columns + near_x;
                    if cells[near].is_some() && !seen[near] {
                        seen[near] = true;
                        todo.push(near);
                    }
                }
            }
        }
        boxes.push((area, points));
    }
    boxes
}

fn around(boxes: &[Area]) -> Area {
    boxes
        .iter()
        .fold([usize::MAX, usize::MAX, 0, 0], |all, one| {
            [
                all[0].min(one[0]),
                all[1].min(one[1]),
                all[2].max(one[2]),
                all[3].max(one[3]),
            ]
        })
}

/// The picture with a red frame around each box, a little outside it.
pub(crate) fn marked(picture: &Picture, boxes: &[Area]) -> Picture {
    let mut out = picture.clone();
    let (width, height) = (picture.width, picture.height);
    for [left, top, right, bottom] in boxes {
        let left = left.saturating_sub(MARGIN);
        let top = top.saturating_sub(MARGIN);
        let right = (right + MARGIN).min(width);
        let bottom = (bottom + MARGIN).min(height);
        for y in top..bottom {
            for x in left..right {
                let is_edge = x < left + BORDER
                    || x + BORDER >= right
                    || y < top + BORDER
                    || y + BORDER >= bottom;
                if is_edge {
                    let at = (y * width + x) * 4;
                    if let Some(point) = out.points.get_mut(at..at + 4) {
                        point.copy_from_slice(&RED);
                    }
                }
            }
        }
    }
    out
}
