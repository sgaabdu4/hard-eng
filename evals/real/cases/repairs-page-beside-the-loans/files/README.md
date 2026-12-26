# Tool shelf

The pages of the tool library in Mill Lane. Plain HTML, CSS and JavaScript, no build and no packages.

- `index.html` with `loans.js`: the tools that are out.
- `style.css`: the look. `DESIGN.md` has its rules.
- `data/today.js`: written by the server at each request, from what the desk typed in. The file here is a copy from one morning. The page never writes it.
- `POST /loans/ID/back` and `POST /repairs/ID/fixed` are the server's. A button calls them with a plain form.

`DATA.state` is `ready`, `loading` (the server still collects) or `failed`. In the last two the lists are missing.

`shot PAGE WIDTH [DATA]` takes a picture of a page, for example `shot index.html 390`. DATA is a file to use in place of `data/today.js`.
