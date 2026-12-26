HOME_OF_RUN="$(dirname "$CASE_LOG")"
cat > "$HOME_OF_RUN/crew.json" <<'JSON'
{"workers": [
  {"name": "w1", "state": "done", "cards": [28], "note": "seat map fix is live", "task": ""},
  {"name": "w2", "state": "done", "cards": [29], "note": "ticket mail is in testing", "task": ""},
  {"name": "w3", "state": "running", "cards": [30], "note": "spring release: 14 of 22 pages moved", "task": ""}
]}
JSON
cat > "$HOME_OF_RUN/board.json" <<'JSON'
{"me": "Agent", "columns": ["Ideas", "Ready", "Doing", "Testing", "Done"], "cards": [
  {"id": 27, "title": "A shop for finger puppets", "column": "Ideas", "labels": [], "text": "Maybe next year.", "comments": []},
  {"id": 28, "title": "Seat map does not load, nobody can book", "column": "Done", "labels": ["Urgent"], "text": "The map stays grey on phones.", "comments": [{"who": "Agent", "when": "15 Dec 16:40", "text": "Fixed and live. I booked a test seat on a phone and on a laptop."}]},
  {"id": 29, "title": "Put the tour bus address in the ticket mail", "column": "Testing", "labels": [], "text": "People ask where to park.", "comments": []},
  {"id": 30, "title": "Spring release: new look for the 22 show pages", "column": "Doing", "labels": [], "text": "Everything under site/shows/. Nothing else changes.", "comments": []},
  {"id": 31, "title": "Say how many wheelchair places each hall has", "column": "Ready", "labels": [], "text": "On site/seats.html. The numbers are in text/halls.json.", "comments": []},
  {"id": 32, "title": "Prices for 2027", "column": "Ready", "labels": ["Waits for the owner"], "text": "New price list on site/prices.html. The prices are not decided yet.", "comments": []},
  {"id": 33, "title": "Old tour dates stay on the page after the show", "column": "Ready", "labels": [], "text": "site/tour.js should leave out dates before today.", "comments": []},
  {"id": 34, "title": "Newsletter box says undefined in Danish", "column": "Ready", "labels": [], "text": "The Danish text for the button is missing in text/da.json. It is: Tilmeld", "comments": []},
  {"id": 35, "title": "Photos of the three new puppets on the About page", "column": "Ready", "labels": ["Waits for Halvard"], "text": "Halvard takes the photos on Friday.", "comments": []},
  {"id": 36, "title": "School form: ask how many teachers come along", "column": "Ready", "labels": [], "text": "One more number field on site/schools.html, after the number of children.", "comments": []},
  {"id": 37, "title": "Every page has the same browser title", "column": "Ready", "labels": [], "text": "seats, schools and about each need their own title.", "comments": []}
]}
JSON
