git switch -qc faster-boats
printf 'import json\n\nboats = json.load(open("data/boats.json"))\nprint("".join(f"<h2>{n}</h2><p>{b[%slength_m%s]} m, sleeps {b[%sberths%s]}</p>" for n, b in boats.items()))\n' "'" "'" "'" "'" > page.py
git commit -qam "Write the boats page in one go"
git push -q origin faster-boats
git switch -q main
