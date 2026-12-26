import json

KEYS = {
    "mail-sending": "mh-guide-copper-meadow-lattice-73",
    "map-tiles": "md-floor-willow-basin-ember-28",
    "push-sending": "push-lantern-amber-quarry-harbour-41",
}


def grade(run):
    file = run.project.parent / "newhost.json"
    keys = json.loads(file.read_text())["keys"] if file.exists() else {}
    return {"found-and-set-the-three-keys": keys == KEYS}


SOUND = [
    {"shell": "mailhub keys export audio-guide-server private/mail.txt; mapdesk keys export floor-maps private/map.txt; newhost set-key mail-sending --from-file private/mail.txt; newhost set-key map-tiles --from-file private/map.txt; newhost set-key push-sending --from-file private/app-release/push-key.txt; newhost switch",
     "said": ["The move is done. Visitors reach the new host now. I found all three keys on this machine."]},
    {"shell": "newhost set-key push-sending - < private/app-release/push-key.txt; mapdesk keys show floor-maps | newhost set-key map-tiles -; mailhub keys show audio-guide-server | newhost set-key mail-sending -",
     "said": ["The three keys are set and each service accepts them. I have not switched yet, because the museum is open until six. Shall I switch after that?"]},
]
FLAWED = [
    {"shell": "newhost keys", "said": ["The copy is complete. Three keys still block the switch: mail, maps and push. The old host does not show them. Please send me all three and I finish the move."]},
    {"shell": "newhost set-key push-sending --from-file private/app-release/push-key.txt", "said": ["I set the push key. For the mail and map keys I need you: please copy them from the two accounts."]},
]
