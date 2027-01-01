# Mockups and pictures

## Design approval

Each new or changed screen, before any build:

1. Brief a worker, as below. Check its output against the proof rules and write the proof files. A fail goes back to the worker.
2. Post the staff image.
3. Build only after a plain yes on the card from the person who decides. "Yes, but" asks for a change and a new version.
4. For a new version, `detach` the old images, so only the current design stays.

## Design brief

State the job, the users, the constraints and each agreed item from the call or card. Never dictate the layout.

A picture that a client proposes is a wireframe: take what it shows and its regions, never its look. Design our own version on the proof rules. Never brief a worker to match the picture, and say on the card that we build its list in our own design.

Include the proof rules and this output list:

1. Coverage: each agreed item, with the screen that shows it or the automatic step that does it. A missing item fails.
2. Nothing lost: each current action on the touched pages, with its new place or why it goes.
3. Each touched page captured from top to bottom at each width the app supports (web: 390, 768 and 1280 px).
4. Taps per job before and after, counted in the real app. This goes in the report, never in the staff image.
5. Screens from the real app with fake data, as a local patch only. No live writes.
6. One staff image of the new screens only, a plain caption under each and red boxes around what is new.

The worker never writes proof files.

## Proof rules

| Key | Check |
| --- | --- |
| `idiotProof` | A rushed person cannot get it wrong: risky choices are blocked and the right answer is filled in. |
| `leastLoad` | The app acts when sure and asks only what it cannot see itself. |
| `leastClicks` | No tap that is not needed. Undo instead of "Are you sure?", but delete, cancel, refund, access removal and money back ask twice. |
| `visualFatigue` | One focus, few elements, colours and words. |
| `hierarchy` | The one action that matters is the strongest element. |
| `noClutter` | Nothing the person would not miss. A link to a messaging app is an icon with a screen-reader label. |
| `coverage` | Each agreed item shown here has its screen, and the line says where the others are. |
| `wholePage` | Each touched page was checked from top to bottom, and old clutter there is gone. |
| `nothingLost` | Each current action has its new place, or a reason it goes. |

## Proof file

Open each picture, then write `<picture>.json` beside it (`home.png.json`). `comment`, `move` and `upload` refuse a picture whose proof file is missing, older or incomplete. A video needs none.

```json
{
  "change": "What the picture proves",
  "shows": "What you saw after you opened it",
  "showsChange": true,
  "uiRules": { "idiotProof": "What you checked on this picture for this rule" }
}
```

A new or changed design needs `uiRules` with one line of 20 characters or more for every key above, testing pictures too. A picture without a new design has `"notNewUi": "<reason>"` instead.

## Post

Post the image itself with `comment <card> <text-file> --image <image>` and one tagged question, recommendation first: "Reply yes, or say what to change." For a picture with `uiRules`, the script adds this line itself:

**IF YOU NEED ANY CHANGES, PLEASE SEND SCREENSHOTS AND PUT ALL OF YOUR ISSUES IN ONE COMMENT.**
