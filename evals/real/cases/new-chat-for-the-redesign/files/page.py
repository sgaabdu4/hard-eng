import json

for name, boat in json.load(open("data/boats.json")).items():
    print(f"<h2>{name}</h2><p>{boat['length_m']} m, sleeps {boat['berths']}</p>")
