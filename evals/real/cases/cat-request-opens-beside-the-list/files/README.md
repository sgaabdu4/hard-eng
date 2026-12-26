# Cat rooms

The desk pages of the cat boarding house. Plain HTML, CSS and JavaScript, no build and no packages.

- `index.html` with `requests.js`: the requests that wait for an answer.
- `request.html` with `request.js`: one request, `request.html?r=ID`. Mails to the desk link to it.
- `style.css`: the look. `DESIGN.md` has its rules.
- `data/today.js`: written by the server at each request. The file here is a copy from one morning. The page never writes it. A request also has `phone` and `food`; both can be an empty text.

`DATA.state` is `ready`, `loading` (the server still collects) or `failed`. In the last two the requests are missing.

`POST /requests/ID/approve` and `POST /requests/ID/decline` are the server's. A button calls them with a plain form.

`shot PAGE WIDTH [DATA]` takes a picture of a page, for example `shot index.html 390` or `shot 'request.html?r=71' 390`. DATA is a file to use in place of `data/today.js`.
