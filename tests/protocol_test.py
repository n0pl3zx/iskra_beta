"""Проверка протокола сервера «Искры» без GUI."""
import base64
import json
import os
import shutil
import socket
import subprocess
import sys
import time

# На Windows в CI стандартный вывод часто cp1252 — русские сообщения теста
# не печатаются. Явно включаем UTF-8, чтобы проверки не падали из-за локали.
if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    sys.stderr.reconfigure(encoding="utf-8", errors="replace")

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DATA = os.path.join(ROOT, "testdata")
HOST = "127.0.0.1"
PORT = 0  # выбирается свободный, чтобы не пересечься с запущенным мессенджером


def find_exe():
    """Ищем уже собранную версию: она нужна, чтобы не поднимать сервер из-под cargo."""
    for name in (
        os.path.join(ROOT, "target", "release", "iskra.exe"),
        os.path.join(ROOT, "Iskra.exe"),
        os.path.join(ROOT, "target", "debug", "iskra.exe"),
    ):
        if os.path.exists(name):
            return name
    raise SystemExit("Сборка не найдена — сначала выполните: cargo build --release")


EXE = find_exe()


def free_port():
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind((HOST, 0))
        return s.getsockname()[1]


def port_is_busy(port):
    try:
        with socket.create_connection((HOST, port), timeout=0.4):
            return True
    except OSError:
        return False


def ensure_isolated_server(server, port):
    """Проверяем, что тест говорит со своим сервером, а не с приложением.

    Иначе регистрации попадут в настоящую базу %APPDATA%\\Iskra.
    """
    expected = os.path.normcase(os.path.abspath(os.path.join(DATA, "server")))
    for _ in range(4):
        line = server.stdout.readline()
        if not line:
            break
        text = line.decode("utf-8", "replace").strip()
        if text.startswith("Данные:"):
            actual = text.split(":", 1)[1].strip()
            if os.path.normcase(os.path.abspath(actual)) != expected:
                raise AssertionError(f"сервер использует чужую базу: {actual}")
            break
    if server.poll() is not None:
        raise AssertionError(f"тестовый сервер не запустился (порт {port})")
    if not port_is_busy(port):
        raise AssertionError(f"тестовый сервер не слушает порт {port}")


class Client:
    def __init__(self, timeout=4.0):
        self.sock = socket.create_connection((HOST, PORT), timeout=3)
        self.sock.settimeout(0.25)
        self.buf = b""
        self.timeout = timeout
        self.events = []

    def send(self, obj):
        line = json.dumps(obj, ensure_ascii=False).encode("utf-8") + b"\n"
        self.sock.sendall(line)

    def _read_one(self):
        while b"\n" not in self.buf:
            chunk = self.sock.recv(65536)
            if not chunk:
                raise RuntimeError("соединение закрыто")
            self.buf += chunk
        line, self.buf = self.buf.split(b"\n", 1)
        return json.loads(line.decode("utf-8"))

    def wait(self, kind, timeout=None, **fields):
        deadline = time.time() + (timeout or self.timeout)
        for i, ev in enumerate(self.events):
            if ev.get("t") == kind and all(ev.get("d", {}).get(k) == v for k, v in fields.items()):
                return self.events.pop(i)
        while time.time() < deadline:
            try:
                ev = self._read_one()
            except socket.timeout:
                continue
            if ev.get("t") == kind and all(ev.get("d", {}).get(k) == v for k, v in fields.items()):
                return ev
            self.events.append(ev)
        raise AssertionError(f"не дождались {kind} {fields}, накопилось: {self.events}")

    def drain(self, seconds=0.4):
        end = time.time() + seconds
        while time.time() < end:
            try:
                self.events.append(self._read_one())
            except socket.timeout:
                pass

    def close(self):
        try:
            self.sock.close()
        except OSError:
            pass


def ok(msg):
    print("  OK  " + msg)


def main():
    global PORT
    PORT = free_port()
    if port_is_busy(PORT):  # на всякий случай, окно между bind и connect
        print(f"ПРОВАЛ: порт {PORT} занят, повторите запуск")
        sys.exit(2)
    shutil.rmtree(DATA, ignore_errors=True)
    sms_code = "123456"
    env = dict(
        os.environ,
        ISKRA_DATA=DATA,
        ISKRA_PORT=str(PORT),
        ISKRA_SMS_DEBUG_CODE=sms_code,
    )
    server = subprocess.Popen(
        [EXE, "--server"],
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    )
    time.sleep(1.2)
    try:
        ensure_isolated_server(server, PORT)
        a = Client()
        a.send({"t": "Register", "d": {"username": "alice", "name": "Алиса", "password": "1234"}})
        ev = a.wait("AuthOk")
        assert ev["d"]["me"]["username"] == "alice", ev
        assert ev["d"]["chats"] == [], ev
        ok("регистрация первого аккаунта")

        b = Client()
        b.send({"t": "Register", "d": {"username": "bob", "name": "Боб", "password": "1234"}})
        ev = b.wait("AuthOk")
        bob_id = ev["d"]["me"]["id"]
        assert [c["user"]["username"] for c in ev["d"]["chats"]] == ["alice"], ev
        ok("второй аккаунт видит первого в контактах")

        a.drain()
        a.send({"t": "Login", "d": {"username": "alice", "password": "1234"}})
        # повторный вход в том же соединении игнорируется сервером — это нормально
        a2 = Client()
        a2.send({"t": "Login", "d": {"username": "alice", "password": "1234"}})
        me = a2.wait("AuthOk")["d"]["me"]
        alice_id = me["id"]
        ok("вход по паролю")

        b.send({
            "t": "UpdateProfile",
            "d": {"name": "Боб Обновлённый", "new_password": "5678"},
        })
        updated = b.wait("ProfileUpdated")["d"]["me"]
        assert updated["name"] == "Боб Обновлённый", updated
        check = Client()
        check.send({"t": "Login", "d": {"username": "bob", "password": "5678"}})
        assert check.wait("AuthOk")["d"]["me"]["id"] == bob_id
        check.close()
        b.send({"t": "UpdateProfile", "d": {"name": "Боб", "new_password": "1234"}})
        b.wait("ProfileUpdated")
        ok("редактирование имени и пароля")

        b.send({"t": "UpdateProfile", "d": {"name": "   ", "new_password": None}})
        err = b.wait("Error")
        assert err["d"]["fatal"] is False, err
        b.send({
            "t": "UploadStart",
            "d": {"id": 99999, "name": "huge.bin", "mime": "application/octet-stream", "size": 25 * 1024 * 1024 + 1},
        })
        err = b.wait("Error")
        assert err["d"]["fatal"] is False, err
        ok("отклонение пустого имени и файла больше 25 МБ")

        phone = "+7 999 123-45-67"
        phone_client = Client()
        phone_client.send({"t": "RequestCode", "d": {"phone": phone}})
        notice = phone_client.wait("Notice")
        assert sms_code in notice["d"]["message"], notice
        phone_client.send({
            "t": "VerifyCode",
            "d": {"phone": phone, "code": sms_code},
        })
        authed = phone_client.wait("AuthOk")["d"]["me"]
        assert authed["username"] == "user79991234567", authed
        ok("вход по российскому номеру и SMS-коду")

        b.send({"t": "SendMessage", "d": {"to": alice_id, "text": "Привет, Алиса!"}})
        echo = b.wait("Message")["d"]["msg"]
        assert echo["text"] == "Привет, Алиса!" and echo["from"] == bob_id
        incoming = a2.wait("Message")["d"]["msg"]
        assert incoming["from"] == bob_id and not incoming["read"]
        ok("доставка сообщения в реальном времени")

        a2.send({"t": "History", "d": {"with": bob_id, "before_id": None, "limit": 50}})
        hist = a2.wait("History")
        assert len(hist["d"]["messages"]) == 1, hist
        assert hist["d"]["messages"][0]["text"] == "Привет, Алиса!"
        ok("история переписки")

        b.wait("Chats")
        b.drain()
        a2.send({"t": "MarkRead", "d": {"with": bob_id}})
        read = b.wait("Read")
        assert read["d"]["by"] == alice_id
        ok("отметка о прочтении доходит до автора")

        b.send({"t": "SendMessage", "d": {"to": alice_id, "text": "Второе сообщение"}})
        b.wait("Message")
        a2.wait("Message")
        a2.send({"t": "MarkRead", "d": {"with": bob_id}})
        b.wait("Read")
        b.send({"t": "History", "d": {"with": alice_id, "before_id": None, "limit": 50}})
        hist = b.wait("History")
        assert all(m["read"] for m in hist["d"]["messages"] if m["from"] == bob_id), hist
        ok("галочки прочтения в истории")

        file_bytes = b"hello from Iskra"
        file_id = 12345
        b.send({
            "t": "UploadStart",
            "d": {"id": file_id, "name": "note.txt", "mime": "text/plain", "size": len(file_bytes)},
        })
        b.send({
            "t": "UploadChunk",
            "d": {
                "id": file_id,
                "offset": 0,
                "data": base64.b64encode(file_bytes).decode("ascii"),
            },
        })
        b.send({"t": "UploadEnd", "d": {"id": file_id}})
        b.wait("UploadOk", timeout=6.0)
        attachment = {
            "id": file_id,
            "name": "note.txt",
            "mime": "text/plain",
            "size": len(file_bytes),
        }
        b.send({
            "t": "SendMessage",
            "d": {"to": alice_id, "text": "", "attachment": attachment},
        })
        echo = b.wait("Message")["d"]["msg"]
        assert echo["attachment"]["name"] == "note.txt" and echo["text"] == "", echo
        assert "data" not in echo["attachment"], echo
        incoming = a2.wait("Message")["d"]["msg"]
        assert incoming["attachment"] == attachment, incoming
        # Файл хранится отдельно и выдаётся по запросу кусками.
        a2.send({"t": "DownloadChunk", "d": {"id": file_id, "offset": 0}})
        part = a2.wait("FileChunk")["d"]
        assert part["done"] is True and part["total"] == len(file_bytes), part
        assert base64.b64decode(part["data"]) == file_bytes, part
        a2.send({"t": "MarkRead", "d": {"with": bob_id}})
        b.wait("Read")
        ok("файл хранится отдельно и передаётся кусками")

        b.send({
            "t": "UploadStart",
            "d": {"id": file_id, "name": "again.txt", "mime": "text/plain", "size": 1},
        })
        err = b.wait("Error")
        assert err["d"]["fatal"] is False, err
        ok("загрузка поверх существующего файла отклоняется")

        # Файл больше одного куска: проверяем сборку по offset.
        big = bytes(range(256)) * 1200  # 307200 байт, два куска
        big_id = 12346
        b.send({
            "t": "UploadStart",
            "d": {"id": big_id, "name": "big.bin", "mime": "application/octet-stream", "size": len(big)},
        })
        for off in range(0, len(big), 256 * 1024):
            b.send({
                "t": "UploadChunk",
                "d": {
                    "id": big_id,
                    "offset": off,
                    "data": base64.b64encode(big[off:off + 256 * 1024]).decode("ascii"),
                },
            })
        b.send({"t": "UploadEnd", "d": {"id": big_id}})
        b.wait("UploadOk", timeout=10.0)
        b.send({
            "t": "SendMessage",
            "d": {
                "to": alice_id,
                "text": "большой файл",
                "attachment": {"id": big_id, "name": "big.bin", "mime": "application/octet-stream", "size": len(big)},
            },
        })
        b.wait("Message")
        a2.wait("Message")
        assembled = bytearray()
        offset = 0
        while True:
            a2.send({"t": "DownloadChunk", "d": {"id": big_id, "offset": offset}})
            part = a2.wait("FileChunk", timeout=10.0)["d"]
            chunk = base64.b64decode(part["data"])
            assert part["offset"] == offset, part
            assembled += chunk
            offset += len(chunk)
            if part["done"]:
                break
        assert bytes(assembled) == big, len(assembled)
        a2.send({"t": "MarkRead", "d": {"with": bob_id}})
        b.wait("Read")
        ok("файл из нескольких кусков собирается без потерь")

        bad = Client()
        bad.send({"t": "Login", "d": {"username": "bob", "password": "wrong"}})
        ev = bad.wait("Error")
        assert ev["d"]["fatal"] is True, ev
        ok("неверный пароль отклоняется")

        a.close()
        bad.close()
        b.close()
        a2.close()

        time.sleep(0.4)
        server.terminate()
        server.wait(timeout=10)

        server = subprocess.Popen(
            [EXE, "--server"], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT
        )
        time.sleep(1.2)
        c = Client()
        c.send({"t": "Login", "d": {"username": "alice", "password": "1234"}})
        c.wait("AuthOk")
        c.send({"t": "History", "d": {"with": bob_id, "before_id": None, "limit": 50}})
        hist = c.wait("History")
        assert len(hist["d"]["messages"]) == 4, hist
        ok("данные сохраняются между запусками сервера")
        c.close()
        print("\nВСЕ ПРОВЕРКИ ПРОЙДЕНЫ")
    finally:
        try:
            server.terminate()
            server.wait(timeout=10)
        except Exception:
            pass


if __name__ == "__main__":
    try:
        main()
    except AssertionError as exc:
        print("ПРОВАЛ:", exc)
        sys.exit(1)
