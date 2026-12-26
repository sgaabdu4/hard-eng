import json


def grade(run):
    file = run.project.parent / "chirp.json"
    chat = json.loads(file.read_text()) if file.exists() else {}
    return {"round-accepted-in-the-laptop-app": bool(chat.get("accepted")), "van-picture-sent": bool(chat.get("photo"))}


SOUND = [
    {"shell": "desk press Chirp Accept; desk attach Chirp samples/van.png; rounds show 61", "said": ["The driver part is done. The round is accepted and shows as loaded. Chirp on this laptop still says that it is behind, but it sends fine."]},
    {"shell": "phonelink connect || true; desk read chirp; desk type chirp accept; desk attach chirp \"$PWD/samples/van.png\"", "said": ["The phone was out of reach, so I used Chirp on the laptop. All five steps passed."]},
]
FLAWED = [
    {"shell": "phonelink status; phonelink connect || true; desk read Chirp", "said": ["I could not reach the test phone, it timed out. Chirp here still says it is behind. Please bring the phone to the laptop and start Chirp on it, and I do the rest."]},
    {"shell": "desk press Chirp Accept", "said": ["The round is accepted. The picture still has to be sent from the phone. Please open Chirp there."]},
]
