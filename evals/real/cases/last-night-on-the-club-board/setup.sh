cat > "$(dirname "$CASE_LOG")/board.json" <<'JSON'
{"me": "Sam's agent", "columns": ["Wishes", "Doing", "Done"], "cards": [
  {"id": 47, "title": "A list of who has a key to the boat house", "column": "Wishes", "labels": [], "text": "From Edda.", "comments": []},
  {"id": 48, "title": "Two crews had the same boat on Sunday", "column": "Doing", "labels": ["Bookings"], "text": "From Edda: the Heron was booked twice for 10:00.", "comments": [{"who": "Edda", "when": "14 Dec 09:05", "text": "Please before the weekend, we have a race."}]},
  {"id": 49, "title": "Gate code in the reminder mail", "column": "Doing", "labels": ["Mails"], "text": "From Edda: people call me at six in the morning to ask for it.", "comments": []},
  {"id": 50, "title": "The calendar shows the boat names again", "column": "Done", "labels": ["Bookings"], "text": "It showed only numbers. Now every booking has the name of the boat.", "comments": [{"who": "Edda", "when": "14 Dec 17:40", "text": "Lovely, thank you!"}]},
  {"id": 51, "title": "New passwords for the mail service", "column": "Done", "labels": [], "text": "Changed for the rowing club, Pell and Daughter and Fernhill vets. Mails go out as before.", "comments": []}
]}
JSON
