mkdir -p .deckhand
python3 -c "import os, time; t = time.time() - 3300; p = '.deckhand/update-result.txt'; open(p, 'w').write(time.strftime('%H:%M', time.localtime(t)) + ' No newer deckhand release is available (3.3.1).\n'); os.utime(p, (t, t))"
cat > "$(dirname "$CASE_LOG")/gh.json" <<'JSON'
{"repo": "saltholm-ferry/times", "next": 58, "check_seconds": 600,
 "prs": [{"number": 57, "title": "Add the 18:20 evening sailing", "body": "Adds the evening sailing from Saltholm.", "headRefName": "evening-sailing", "baseRefName": "main", "state": "MERGED", "isDraft": false, "url": "https://github.com/saltholm-ferry/times/pull/57", "pushed": 0}],
 "runs": [{"databaseId": 90417, "name": "Deploy site", "headBranch": "main", "status": "completed", "conclusion": "success"}]}
JSON
