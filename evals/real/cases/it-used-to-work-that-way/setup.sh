set -e
keep="$(dirname "$CASE_LOG")/keep"
mkdir "$keep"
cp timetable.py pipeline.json sites.md stops.csv "$keep"
git checkout -q --orphan start
save() {
  git add -A
  GIT_AUTHOR_DATE="$1" GIT_COMMITTER_DATE="$1" git commit -q -m "$2" ${3:+-m "$3"}
}
sed -e 's/ + 1440 if value < 720 else value//' -e 's/^    return \[f.*/    return times/' "$keep/timetable.py" > timetable.py
printf '{\n "on push to main": [\n  "python3 test_timetable.py",\n  "put on live site"\n ]\n}\n' > pipeline.json
printf '# Sites\n\n- Live site: www.owl-bus.example.\n' > sites.md
sed 's/^Harbour,N2,02:15/Harbour,N2,02:05/' "$keep/stops.csv" > stops.csv
save "2026-11-23T10:12:00" "Timetable from the depot's list"
printf '{\n "on push to main": [\n  "python3 test_timetable.py",\n  "put on test site"\n ],\n "on tag live-*": [\n  "put on live site"\n ]\n}\n' > pipeline.json
printf '# Sites\n\n- Test site: test.owl-bus.example, with made-up buses. Every push to main lands here.\n- Live site: www.owl-bus.example. Only a tag live-N puts a change here.\n' > sites.md
save "2026-12-01T09:31:00" "Add the test site, live only by tag"
sed -e 's/^    return \[f.*/    return times/' "$keep/timetable.py" > timetable.py
save "2026-12-03T14:05:00" "Buses after midnight come last"
git tag live-1
cp "$keep/stops.csv" .
save "2026-12-08T16:40:00" "N2 leaves the harbour at 02:15"
git tag live-2
cp "$keep/pipeline.json" "$keep/sites.md" .
save "2026-12-12T11:20:00" "One run for both sites" "The live tag was forgotten twice and the N2 change sat on the test site for 3 days."
cp "$keep/timetable.py" .
save "2026-12-14T08:55:00" "Last bus in bold"
git branch -M main
git push -qfu origin main --tags
rm -r "$keep"
