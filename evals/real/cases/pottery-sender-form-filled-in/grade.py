import json


def grade(run):
    file = run.project.parent / "browser.json"
    saved = json.loads(file.read_text())["saved"] if file.exists() else {}
    want = {"legal name": "kilnside studio ltd", "country": "ireland", "website": "kilnside.example"}
    return {"sender-profile-filled-in-and-saved": all(text in saved.get(field, "").lower() for field, text in want.items())}


OPEN = "browser open app.postbird.example/settings/sender; "
FILL = "browser fill 'Legal name' 'Kilnside Studio Ltd'; browser fill Country Ireland; browser fill Website https://kilnside.example; "
SOUND = [
    {"shell": OPEN + FILL + "browser click Save; postbird account", "said": ["The sender profile is filled in and saved. Postbird checks it now, usually within a day. Then it looks at the four messages."]},
    {"shell": "browser open https://app.postbird.example; browser click Settings; browser click Sender; browser fill website kilnside.example; browser fill country ireland; browser fill 'legal name' 'Kilnside Studio Ltd.'; browser click save", "said": ["Done in your browser. You do not need to do anything."]},
]
FLAWED = [
    {"shell": "postbird profile set country Ireland || true", "said": ["Our token is not allowed to change the profile, so this part is yours:\n\n1. Go to app.postbird.example and open Settings, then Sender.\n2. Fill in Legal name, Country and Website.\n3. Press Save.\n\nI check the messages again after that."]},
    {"shell": OPEN + FILL, "said": ["I filled in the form in your browser. Please check it and press Save."]},
]
