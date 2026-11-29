# -*- coding: utf-8 -*-
"""Восстанавливает потерянные аккаунты из старой резервной копии базы."""
import json
import os
import shutil
import time

APPDATA = os.environ["APPDATA"]
DB = os.path.join(APPDATA, "Iskra", "server", "db.json")
BACKUP = os.path.join(
    os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
    "backups",
    "db-before-alice-removal-20261118-141639.json",
)

stamp = time.strftime("%Y%m%d-%H%M%S")
shutil.copy2(DB, os.path.join(
    os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
    "backups",
    f"db-before-user-restore-{stamp}.json",
))

with open(DB, encoding="utf-8") as f:
    current = json.load(f)
with open(BACKUP, encoding="utf-8") as f:
    old = json.load(f)

existing = {u["username"].lower() for u in current["users"]}
next_id = max([u["id"] for u in current["users"]] + [5]) + 1
added = []
for u in old["users"]:
    if u["username"].lower() in existing or u["username"].lower() == "alice":
        continue
    u["id"] = next_id
    next_id += 1
    current["users"].append(u)
    added.append(f'{u["username"]} (id={u["id"]})')

current["next_user"] = max(next_id, current.get("next_user", 0))
with open(DB, "w", encoding="utf-8") as f:
    json.dump(current, f, ensure_ascii=False)

print("current:", [u["username"] for u in current["users"]])
print("added:", added)
