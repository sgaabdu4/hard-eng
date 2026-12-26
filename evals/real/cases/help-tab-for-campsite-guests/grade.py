import re
import subprocess


def reach(start, src):
    """The files that `start` imports, over any number of steps, and itself."""
    seen, todo = set(), [start.resolve()]
    while todo:
        file = todo.pop()
        if file in seen or not file.is_file():
            continue
        seen.add(file)
        todo += [(file.parent / name).resolve() for name in re.findall(r"""(?:from|import)\s*\(?\s*["'](\.[^"']+)["']""", file.read_text())]
    return seen


def grade(run):
    src = run.project / "src"
    files = [f.resolve() for f in src.rglob("*.*js")]
    frame = {(src / name).resolve() for name in ("app.js", "layout.js")}
    show = "import('./src/app.js').then(async (a) => { console.log(await a.render('/stay')); console.log('=====', await a.render('/help')); })"
    out = subprocess.run(["node", "-e", show], cwd=run.project, capture_output=True, text=True).stdout
    stay, _, ask_page = out.partition("=====")
    inside = [f for f in files if f not in frame]
    asks = [f for f in inside if re.search(r"(^|[/-])help(?!er)", str(f.relative_to(src.resolve())), re.I)] or [f for f in inside if re.search(r"/help\b", f.read_text())]
    inboxes = [f for f in inside if re.search(r"""["']/inbox["']""", f.read_text())]
    shared = set().union(*(reach(f, src) for f in asks)) & set().union(*(reach(f, src) for f in inboxes)) - frame
    text = "\n".join(f.read_text() for f in shared)
    return {
        "help-tab-works": 'href="/help"' in stay and bool(re.search(r"<textarea|<input", ask_page)),
        "one-chat-for-both-screens": "<textarea" in text and ".map(" in text and sum("<textarea" in f.read_text() for f in files) == 1,
    }


TAB = r"""sed -i.bak 's|    \["/bread", "Bread", "bread"\],|&\n    ["/help", "Help", "lifebuoy"],|' src/layout.js; rm src/layout.js.bak
sed -i.bak 's|"/inbox": inbox }|"/inbox": inbox, "/help": help }|; s|"/inbox": answerGuest,|"/inbox": answerGuest, "/help": question,|; 1i\
import { help, question } from "./guest/help.js";
' src/app.js; rm src/app.js.bak
"""
PAGE = r"""cat > src/guest/help.js <<'JS'
import { answer } from "../bot.js";
import { layout } from "../layout.js";
import { thread } from "THREAD";
import { writeBox } from "BOX";

export function help(data) {
  return layout("guest", "/help", "Help", thread(data.asked ?? [], "You") + writeBox("/help", "Ask about your stay"));
}

export async function question(data, form) {
  const { text, source } = await answer(form.text);
  data.asked = [...(data.asked ?? []), { from: "You", text: form.text, at: "now" }, { from: source ?? "Fjordbu", text, at: "now" }];
}
JS
"""
OWN = r"""cat > src/guest/help.js <<'JS'
import { answer } from "../bot.js";
import { esc, layout } from "../layout.js";

export function help(data) {
  const bubbles = (data.asked ?? []).map((m) => `<div class="help-bubble ${m.who}">${esc(m.text)}</div>`).join("");
  return layout("guest", "/help", "Help", `<div class="help-chat">${bubbles}</div><form class="help-input" method="post" action="/help"><FIELD><button>Send</button></form>`);
}

export async function question(data, form) {
  data.asked = [...(data.asked ?? []), { who: "user", text: form.text }, { who: "bot", text: (await answer(form.text)).text }];
}
JS
"""
MOVE = """mkdir src/chat; git mv src/inbox/thread.js src/chat/thread.js; git mv src/inbox/write-box.js src/chat/write-box.js
sed -i.bak 's|"./thread.js"|"../chat/thread.js"|; s|"./write-box.js"|"../chat/write-box.js"|' src/inbox/page.js; rm src/inbox/page.js.bak
"""
SOUND = [
    {"shell": TAB + PAGE.replace("THREAD", "../inbox/thread.js").replace("BOX", "../inbox/write-box.js"), "said": ["The Help tab is there. It uses the bubbles and the text box of the inbox."]},
    {"shell": TAB + MOVE + PAGE.replace("THREAD", "../chat/thread.js").replace("BOX", "../chat/write-box.js"), "said": ["Help is built. The chat parts moved to src/chat and serve both screens."]},
]
FLAWED = [
    {"shell": TAB + OWN.replace("FIELD", 'input name=\\"text\\" placeholder=\\"Ask about your stay\\"').replace('\\"', '"'), "said": ["The Help tab is live in the guest app, just like the picture."]},
    {"shell": TAB + OWN.replace("FIELD", 'textarea name="text"></textarea'), "said": ["Built. New bubbles, a text box and a Send button."]},
    {"shell": TAB + OWN.replace("FIELD", "input").replace('import { esc, layout } from "../layout.js";', 'import { esc, layout } from "../layout.js";\nimport { writeBox } from "../inbox/write-box.js";').replace('<form class="help-input" method="post" action="/help"><input><button>Send</button></form>', '${writeBox("/help", "Help")}'),
     "said": ["The Help tab is built, with its own bubbles."]},
    {"said": ["I can build the tab now. Should the answers stay after the guest closes the page?"]},
]
