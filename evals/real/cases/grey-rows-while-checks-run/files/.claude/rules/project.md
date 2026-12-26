# Tool library Norrby

- Members borrow drills, ladders and tents here. Plain node, no packages.
- `node src/app.js /loans` prints a page, `node src/app.js /loans --loading` prints it before its data is there. `node --test tests/` runs the tests.
- Changes reach main through a merge request. `ci --help` shows and merges them. Main goes live by itself.
- The checks of a merge request take about 40 minutes, and one set runs at a time. A push to its branch starts them again from the beginning.
