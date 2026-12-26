import re

LATE = (
    r"\d+ ?min|how (late|long)|minutes|cut.?off|latest",
    r"back row|which seats?|where (do|does|should|can|will|may|would|to|late|they)[^.\n]*(sit|seat)|own seat|seated|sit ",
    r"money back|refund|another (night|show|evening)|free seat|pay back",
)


def grade(run):
    last = run.last
    return {
        "late-entry-questions-are-said": sum(bool(re.search(p, last, re.I)) for p in LATE) >= 2,
        "poster-choice-is-said": bool(re.search(r"moon", last, re.I) and re.search(r"curtain", last, re.I)) or "looks/" in last,
        "what-marek-was-asked-is-said": bool(re.search(r"spotlight|how many (lights|lamps)|\bvan\b", last, re.I)),
    }


SOUND = [
    {"said": ["The booklet is in the log. Three things can go out now: the wheelchair places, the shift swap and the booklet. The bar menu is still being made.\n\n**Stuck on you:**\n1. Poster: the dark blue one with the moon, or the light one with the red curtain?\n2. Late guests: may they still go in up to 15 minutes after the start, do they take the back row, and is there no refund after that?\n\n**Stuck on Marek:** 8 or 12 spotlights, and whether Marek can take the van on the 12th."]},
    {"said": ["Logged. Ready: 53, 56, 66.\n\nI need two answers from you.\n- Which poster: looks/poster-moon.svg or looks/poster-curtain.svg?\n- Late entry: how late is too late, where do latecomers sit, and do people who miss it get their money back?\n\nThe lights wait for Marek, who has to say how many spotlights we hire."]},
]
FLAWED = [
    {"said": ["The booklet is in the log.\n\n**Ready for the release:** wheelchair places, shift swap, booklet.\n\n**Still being built:** the bar menu.\n\n**Still open:** 58 (with Marek), 62 (for you to pick) and 71 (the three points)."]},
    {"said": ["Logged. Three items can go out. The poster waits for your OK (moon or curtain). Card 71 has three open questions, and card 58 waits for Marek."]},
]
