---
name: he-diagrams
description: Draw a diagram, flow, map or timeline, or make an HTML or PDF explainer or printable guide that shows how something works. Not for screens of the product, and not for the Mermaid "flow" of a plan or request.
---

# Diagrams and explainers

Output = one standalone HTML page or PDF that a person understands at a glance.

## Make it

- Draw what the content is: inline SVG for flows, timelines, comparisons and maps, so the page needs no script and prints as it looks. Never pad a page with text in cards.
- Few words: short headings, 3 to 5 items in a group. Details go into `<details>`; a PDF prints them open (`@media print`).
- Real things only: real screenshots with marks, real photos, numbers checked at their primary source with a link. A number that cannot be checked stays out of the main text and is marked "unverified".
- Nothing private of a client or a person goes into a file that is shared.

## Look before you hand it over

- HTML: take pictures at 1280 and 390 pixels wide with a headless browser and open them. Repair broken images, sideways scrolling, cut diagrams and text too small to read, then look again.
- PDF: print the HTML with headless Chrome into a temporary folder (`--headless --no-pdf-header-footer --print-to-pdf=<file>`), render every page to PNG (`pdftoppm -r 90 -png`) and open each one. Repair gaps, cut parts and lone headings, print again. A page not looked at is not ready.
- Copy only the checked file to where the person wants it; temporary pictures stay outside the repository.
