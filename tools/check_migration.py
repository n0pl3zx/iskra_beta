# -*- coding: utf-8 -*-
"""Проверяет, что старый формат вложений не стирает базу пользователей."""
import base64
import json
import os
import shutil
import socket
import subprocess
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DATA = os.path.join(ROOT, "testdata_legacy")
EXE = os.path.join(ROOT, "target", "release", "iskra.exe")
shutil.rmtree(DATA, ignore_errors=True)
os.makedirs(os.path.join(DATA, "server"), exist_ok=True)

raw = b"old format file"
db = {
    "users": [
        {
            "id": 1, "username": "n0pl3zx", "name": "nplz", "salt": "x",
            "hash": "y", "color": 1, "last_seen": 0, "created": 0,
        },
        {
            "id": 2, "username": "dima", "name": "d1ma", "salt": "x",
            "hash": "y", "color": 2, "last_seen": 0, "created": 0,
        },
    ],
    "messages": [
        {
            "id": 7, "from": 2, "to": 1, "text": "файл",
            "ts": 1000, "read": False,
            "attachment": {
                "name": "old.txt",
                "mime": "text/plain",
                "data": base64.b64encode(raw).decode("ascii"),
                "size": len(raw),
            },
        }
    ],
    "reads": {}, "next_user": 3, "next_msg": 8,
}
path = os.path.join(DATA, "server", "db.json")
with open(path, "w", encoding="utf-8") as f:
    json.dump(db, f, ensure_ascii=False)

with socket.socket() as s:
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
env = dict(os.environ, ISKRA_DATA=DATA, ISKRA_PORT=str(port))
proc = subprocess.Popen([EXE, "--server"], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
time.sleep(1.5)
proc.terminate()
proc.wait(timeout=10)

with open(path, encoding="utf-8") as f:
    migrated = json.load(f)
assert len(migrated["users"]) == 2, migrated
att = migrated["messages"][0]["attachment"]
assert "data" not in att and att["id"] > 0, att
stored = os.path.join(DATA, "server", "files", str(att["id"]))
assert os.path.exists(stored), stored
with open(stored, "rb") as f:
    assert f.read() == raw
print("OK: пользователи сохранены, старый файл вынесен на диск")
