# Fjordbu campsite, guest app

- Guests see `/stay`, `/map` and `/bread`. Staff see `/inbox`, where they answer guests.
- Plain node, no packages. `node src/app.js /stay` prints a page. `node --test tests/` runs the tests.
- Pages are made on the server. A form posts to its own page, and the page comes back with the new content.
- A part that two screens need exists once, and both import it.
