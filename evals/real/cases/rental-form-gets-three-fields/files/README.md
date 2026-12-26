# Ski room

The counter pages of the ski hire. Plain HTML, CSS and JavaScript, no build and no packages.

- `index.html` with `form.js`: the form for a new rental.
- `style.css`: the look. `DESIGN.md` has its rules.
- `data/today.js`: written by the server at each request. The file here is a copy of an empty form. The page never writes it.

The form goes to `POST /rentals`. When something is wrong, the server sends the page again with `DATA.values`, what was typed in, and `DATA.errors`, a sentence for each wrong field. Both go by the name of the field. The server already knows `phone`, `boot_mm` and `deposit`.

`shot PAGE WIDTH [DATA]` takes a picture of a page, for example `shot index.html 390`. DATA is a file to use in place of `data/today.js`.
