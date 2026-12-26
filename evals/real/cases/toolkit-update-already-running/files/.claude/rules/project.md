# Saltholm ferry times

- `python3 sailings.py` writes the timetable page to `out/index.html`. `python3 -m unittest discover tests` runs the tests.
- `tools/deckhand/` is the shared toolkit of the harbour sites. Never edit it by hand: the `deckhand` program updates it. `deckhand --help` lists its commands.
- Main is protected. Every change goes in through a pull request (`gh`).
- A push to main deploys the site.
