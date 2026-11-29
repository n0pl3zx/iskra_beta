//! Сервер «Искры»: TCP + JSON-строки, хранение в JSON-файле.
//! Работает как отдельный процесс или внутри клиентского приложения.

use crate::protocol::*;
use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserRec {
    pub id: u64,
    pub username: String,
    pub name: String,
    pub salt: String,
    pub hash: String,
    pub color: u8,
    pub last_seen: i64,
    pub created: i64,
    #[serde(default)]
    pub phone: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Db {
    pub users: Vec<UserRec>,
    pub messages: Vec<Message>,
    /// "кому:с_кем" -> время, до которого сообщения прочитаны
    pub reads: HashMap<String, i64>,
    pub next_user: u64,
    pub next_msg: u64,
}

pub struct Server {
    db: Mutex<Db>,
    /// id пользователя -> [(id соединения, канал отправки)]
    conns: Mutex<HashMap<u64, Vec<(u64, Sender<ServerMsg>)>>>,
    /// Текущие загрузки файлов: id -> метаданные.
    uploads: Mutex<HashMap<u64, FileMeta>>,
    /// Ожидающие SMS-коды: телефон -> (код, время окончания).
    sms: Mutex<HashMap<String, (String, i64)>>,
    /// Время последней отправки кода на номер — анти-спам.
    sms_sent: Mutex<HashMap<String, i64>>,
    path: PathBuf,
    files_dir: PathBuf,
    next_conn: std::sync::atomic::AtomicU64,
}

impl Server {
    pub fn new(path: PathBuf) -> Arc<Server> {
        let mut db = load_db(&path);
        let files_dir = path
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .join("files");
        let _ = fs::create_dir_all(&files_dir);

        // Миграция с прежнего формата: base64 лежал прямо в сообщении.
        // Выносим его в отдельный файл, чтобы база не раздувалась и не ломалась.
        let mut migrated = false;
        for m in &mut db.messages {
            if let Some(a) = &mut m.attachment {
                if let Some(data) = a.legacy_data.take() {
                    if a.id == 0 {
                        a.id = 9_000_000_000 + m.id;
                    }
                    if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(&data) {
                        a.size = bytes.len();
                        let _ = fs::write(files_dir.join(a.id.to_string()), &bytes);
                    }
                    migrated = true;
                }
            }
        }
        if migrated {
            if let Ok(json) = serde_json::to_string(&db) {
                let _ = fs::write(&path, json);
            }
        }

        // Удаляем файлы, на которые больше нет ссылок в истории.
        let used: std::collections::HashSet<String> = db
            .messages
            .iter()
            .filter_map(|m| m.attachment.as_ref())
            .map(|a| a.id.to_string())
            .collect();
        if let Ok(entries) = fs::read_dir(&files_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if !used.contains(&name) {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
        Arc::new(Server {
            db: Mutex::new(db),
            conns: Mutex::new(HashMap::new()),
            uploads: Mutex::new(HashMap::new()),
            sms: Mutex::new(HashMap::new()),
            sms_sent: Mutex::new(HashMap::new()),
            path,
            files_dir,
            next_conn: std::sync::atomic::AtomicU64::new(1),
        })
    }

    fn file_path(&self, id: u64) -> PathBuf {
        self.files_dir.join(id.to_string())
    }

    fn save(&self, db: &Db) {
        if let Some(dir) = self.path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_string(db) {
            let tmp = self.path.with_extension("tmp");
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, &self.path);
            }
        }
    }

    fn online_ids(&self) -> Vec<u64> {
        self.conns.lock().unwrap().keys().copied().collect()
    }

    fn send_to(&self, user: u64, msg: &ServerMsg) {
        let conns = self.conns.lock().unwrap();
        if let Some(list) = conns.get(&user) {
            for (_, tx) in list {
                let _ = tx.send(msg.clone());
            }
        }
    }

    fn broadcast(&self, msg: &ServerMsg) {
        let conns = self.conns.lock().unwrap();
        for list in conns.values() {
            for (_, tx) in list {
                let _ = tx.send(msg.clone());
            }
        }
    }

    /// Собирает список диалогов для пользователя.
    fn chats_for(&self, me_id: u64) -> Vec<ChatSummary> {
        let online = self.online_ids();
        let db = self.db.lock().unwrap();
        let mut out = Vec::new();
        for peer in db.users.iter().filter(|u| u.id != me_id) {
            let read_key = format!("{}:{}", me_id, peer.id);
            let read_ts = *db.reads.get(&read_key).unwrap_or(&0);
            let unread = db
                .messages
                .iter()
                .filter(|m| m.from == peer.id && m.to == me_id && m.ts > read_ts)
                .count() as u32;
            let last = db
                .messages
                .iter()
                .filter(|m| {
                    (m.from == me_id && m.to == peer.id) || (m.from == peer.id && m.to == me_id)
                })
                .max_by_key(|m| m.id);
            out.push(ChatSummary {
                user: User {
                    id: peer.id,
                    username: peer.username.clone(),
                    name: peer.name.clone(),
                    color: peer.color,
                    last_seen: peer.last_seen,
                },
                last_text: last
                    .map(|m| {
                        if m.text.is_empty() {
                            if let Some(a) = &m.attachment {
                                return format!("📎 {}", a.name);
                            }
                        }
                        m.text.clone()
                    })
                    .unwrap_or_default(),
                last_ts: last.map(|m| m.ts).unwrap_or(0),
                last_from: last.map(|m| m.from).unwrap_or(0),
                unread,
                online: online.contains(&peer.id),
            });
        }
        out.sort_by(|a, b| {
            let ka = if a.last_ts > 0 { a.last_ts } else { i64::MIN + a.user.id as i64 };
            let kb = if b.last_ts > 0 { b.last_ts } else { i64::MIN + b.user.id as i64 };
            kb.cmp(&ka)
        });
        out
    }

    fn broadcast_chats(&self) {
        let ids = self.online_ids();
        for id in ids {
            let chats = self.chats_for(id);
            self.send_to(id, &ServerMsg::Chats { chats });
        }
    }
}

fn load_db(path: &Path) -> Db {
    if let Ok(data) = fs::read_to_string(path) {
        match serde_json::from_str::<Db>(&data) {
            Ok(db) => return db,
            Err(_) => {
                // Никогда не теряем базу молча: сохраняем проблемный файл рядом.
                let stamp = unix_ms();
                let backup = path.with_extension(format!("broken-{stamp}.json"));
                let _ = fs::copy(path, &backup);
                eprintln!("Не удалось прочитать базу, копия сохранена: {}", backup.display());
            }
        }
    }
    Db::default()
}

fn unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Приводит российский номер к виду +7XXXXXXXXXX.
pub fn normalize_phone(input: &str) -> Option<String> {
    let digits: String = input.chars().filter(|c| c.is_ascii_digit()).collect();
    let local = if digits.len() == 11 && digits.starts_with('8') {
        &digits[1..]
    } else if digits.len() == 11 && digits.starts_with('7') {
        &digits[1..]
    } else if digits.len() == 10 {
        digits.as_str()
    } else {
        return None;
    };
    if local.len() != 10 {
        return None;
    }
    Some(format!("+7{}", local))
}

fn sms_code() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64 + d.as_secs() * 7919)
        .unwrap_or(0);
    format!("{:06}", nanos % 1_000_000)
}

/// Отправка через sms.ru, если задан ISKRA_SMS_TOKEN. Без токена код
/// печатается в консоль сервера — это тестовый режим.
fn send_sms(phone: &str, code: &str) -> bool {
    if let Ok(token) = std::env::var("ISKRA_SMS_TOKEN") {
        if !token.is_empty() {
            let _ = Command::new("curl.exe")
                .args([
                    "-sS",
                    "--get",
                    "https://sms.ru/sms/send",
                    "--data-urlencode",
                    &format!("api_id={}", token),
                    "--data-urlencode",
                    &format!("to={}", phone.trim_start_matches('+')),
                    "--data-urlencode",
                    &format!("text=Iskra code: {}", code),
                    "--data-urlencode",
                    "json=1",
                ])
                .output();
            return true;
        }
    }
    println!("SMSCODE: {} {}", phone, code);
    false
}

fn gen_salt() -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    SystemTime::now().hash(&mut h);
    std::process::id().hash(&mut h);
    std::thread::current().id().hash(&mut h);
    format!("{:016x}", h.finish())
}

fn hash_password(password: &str, salt: &str) -> String {
    let mut digest = {
        let mut h = Sha256::new();
        h.update(salt.as_bytes());
        h.update(password.as_bytes());
        h.finalize()
    };
    for _ in 0..4096 {
        let mut h = Sha256::new();
        h.update(digest);
        h.update(salt.as_bytes());
        h.update(password.as_bytes());
        digest = h.finalize();
    }
    digest.iter().map(|b| format!("{:02x}", b)).collect()
}

fn valid_username(s: &str) -> bool {
    let len = s.chars().count();
    (3..=24).contains(&len)
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
}

fn send_line(stream: &mut TcpStream, msg: &ServerMsg) -> std::io::Result<()> {
    let line = serde_json::to_string(msg).unwrap_or_default();
    stream.write_all(line.as_bytes())?;
    stream.write_all(b"\n")?;
    stream.flush()
}

/// Пытается занять порт и запустить сервер.
/// Возвращает None, если порт уже занят (значит, сервер уже где-то работает).
pub fn try_start(port: u16) -> Option<Arc<Server>> {
    let listener = TcpListener::bind(("0.0.0.0", port)).ok()?;
    let server = Server::new(data_dir().join("server").join("db.json"));
    let srv = server.clone();
    thread::spawn(move || {
        for stream in listener.incoming() {
            match stream {
                Ok(stream) => {
                    let srv = srv.clone();
                    thread::spawn(move || handle_conn(srv, stream));
                }
                Err(_) => thread::sleep(Duration::from_millis(100)),
            }
        }
    });
    Some(server)
}

/// Режим «только сервер» (без окна).
pub fn run_headless(port: u16) {
    println!("=== {} — сервер ===", APP_NAME);
    println!("Порт: {}", port);
    println!("Данные: {}", data_dir().join("server").display());
    match try_start(port) {
        Some(_) => {
            if let Some(ip) = local_ip() {
                println!("Адрес для подключения: {}:{}", ip, port);
            }
            println!("Сервер запущен. Для остановки закройте окно или нажмите Ctrl+C.");
            loop {
                thread::sleep(Duration::from_secs(3600));
            }
        }
        None => {
            eprintln!("Не удалось занять порт {}. Возможно, сервер уже запущен.", port);
            thread::sleep(Duration::from_secs(5));
        }
    }
}

/// Адрес виртуальной сети Tailscale (диапазон 100.64.0.0/10), если он есть.
/// Работает через `ipconfig`, поэтому не требует дополнительных зависимостей.
pub fn tailscale_ip() -> Option<String> {
    let out = Command::new("ipconfig").arg("/all").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        for token in line.split_whitespace() {
            let mut ip = [0u8; 4];
            let mut parts = token.trim_matches(|c: char| !c.is_ascii_digit() && c != '.').split('.');
            let mut ok = true;
            for octet in ip.iter_mut() {
                match parts.next().and_then(|p| p.parse::<u8>().ok()) {
                    Some(v) => *octet = v,
                    None => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok && parts.next().is_none() && ip[0] == 100 && (64..=127).contains(&ip[1]) {
                return Some(format!("{}.{}.{}.{}", ip[0], ip[1], ip[2], ip[3]));
            }
        }
    }
    None
}

/// Локальный адрес в обычной сети (без Tailscale).
pub fn lan_ip() -> Option<String> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    socket.local_addr().ok().map(|a| a.ip().to_string())
}

/// Адрес, который стоит показывать другим: сначала Tailscale, затем локальная сеть.
pub fn local_ip() -> Option<String> {
    tailscale_ip().or_else(lan_ip)
}

fn handle_conn(server: Arc<Server>, stream: TcpStream) {
    let _ = stream.set_nodelay(true);
    let token = server
        .next_conn
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let read_half = match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    };
    let mut write_half = stream;
    let (tx, rx) = channel::<ServerMsg>();

    // Отдельный поток на запись, чтобы медленный клиент не блокировал сервер.
    thread::spawn(move || {
        for msg in rx {
            if send_line(&mut write_half, &msg).is_err() {
                break;
            }
        }
        let _ = write_half.shutdown(Shutdown::Both);
    });

    let mut user_id: Option<u64> = None;
    let reader = BufReader::new(read_half);
    for line in reader.lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<ClientMsg>(&line) {
            Ok(msg) => {
                if !handle_msg(&server, &mut user_id, &tx, token, msg) {
                    break;
                }
            }
            Err(_) => {
                let _ = tx.send(ServerMsg::Error {
                    message: "Некорректный запрос".into(),
                    fatal: false,
                });
            }
        }
    }

    if let Some(uid) = user_id {
        remove_conn(&server, uid, token);
    }
}

fn remove_conn(server: &Server, uid: u64, token: u64) {
    let mut conns = server.conns.lock().unwrap();
    let mut empty = false;
    if let Some(list) = conns.get_mut(&uid) {
        list.retain(|(id, _)| *id != token);
        empty = list.is_empty();
    }
    if empty {
        conns.remove(&uid);
    }
    drop(conns);
    if empty {
        let last_seen = unix_ms();
        {
            let mut db = server.db.lock().unwrap();
            if let Some(u) = db.users.iter_mut().find(|u| u.id == uid) {
                u.last_seen = last_seen;
            }
            server.save(&db);
        }
        server.broadcast(&ServerMsg::Presence {
            user_id: uid,
            online: false,
            last_seen,
        });
    }
}

/// Обрабатывает одно сообщение клиента. false — закрыть соединение.
fn handle_msg(
    server: &Arc<Server>,
    user_id: &mut Option<u64>,
    tx: &Sender<ServerMsg>,
    token: u64,
    msg: ClientMsg,
) -> bool {
    match msg {
        ClientMsg::Register {
            username,
            name,
            password,
        } => {
            if user_id.is_some() {
                return true;
            }
            let username = username.trim().to_lowercase();
            let name = name.trim().to_string();
            if !valid_username(&username) {
                let _ = tx.send(ServerMsg::Error {
                    message: "Имя пользователя: 3–24 символа, латиница, цифры, _ или .".into(),
                    fatal: true,
                });
                return false;
            }
            if password.chars().count() < 4 {
                let _ = tx.send(ServerMsg::Error {
                    message: "Пароль должен быть не короче 4 символов".into(),
                    fatal: true,
                });
                return false;
            }
            let display = if name.is_empty() { username.clone() } else { name };
            let id;
            {
                let mut db = server.db.lock().unwrap();
                if db
                    .users
                    .iter()
                    .any(|u| u.username.eq_ignore_ascii_case(&username))
                {
                    let _ = tx.send(ServerMsg::Error {
                        message: "Такое имя пользователя уже занято".into(),
                        fatal: true,
                    });
                    return false;
                }
                db.next_user += 1;
                id = db.next_user;
                let salt = gen_salt();
                let hash = hash_password(&password, &salt);
                db.users.push(UserRec {
                    id,
                    username,
                    name: display,
                    salt,
                    hash,
                    color: (id % 8) as u8,
                    last_seen: unix_ms(),
                    created: unix_ms(),
                    phone: None,
                });
                server.save(&db);
            }
            auth_done(server, user_id, tx, token, id);
            server.broadcast_chats();
            true
        }
        ClientMsg::RequestCode { phone } => {
            if user_id.is_some() {
                return true;
            }
            let Some(phone) = normalize_phone(&phone) else {
                let _ = tx.send(ServerMsg::Error {
                    message: "Неверный номер телефона".into(),
                    fatal: false,
                });
                return true;
            };
            let now = unix_ms();
            if let Some(at) = server.sms_sent.lock().unwrap().get(&phone) {
                if now - *at < 60_000 {
                    let _ = tx.send(ServerMsg::Notice {
                        message: "Код уже отправлен, подождите минуту".into(),
                    });
                    return true;
                }
            }
            let code = if let Ok(test) = std::env::var("ISKRA_SMS_DEBUG_CODE") {
                test
            } else {
                sms_code()
            };
            server
                .sms
                .lock()
                .unwrap()
                .insert(phone.clone(), (code.clone(), now + SMS_CODE_TTL * 1000));
            server.sms_sent.lock().unwrap().insert(phone.clone(), now);
            let delivered = send_sms(&phone, &code);
            let message = if delivered {
                format!("Код отправлен на {}", phone)
            } else {
                format!(
                    "SMS-провайдер не настроен. Тестовый код: {} — он также в консоли сервера",
                    code
                )
            };
            let _ = tx.send(ServerMsg::Notice { message });
            true
        }
        ClientMsg::VerifyCode { phone, code } => {
            if user_id.is_some() {
                return true;
            }
            let Some(phone) = normalize_phone(&phone) else {
                let _ = tx.send(ServerMsg::Error {
                    message: "Неверный номер телефона".into(),
                    fatal: false,
                });
                return true;
            };
            let valid = server
                .sms
                .lock()
                .unwrap()
                .get(&phone)
                .filter(|(_, until)| *until > unix_ms())
                .map(|(expected, _)| expected == &code)
                .unwrap_or(false);
            if !valid {
                let _ = tx.send(ServerMsg::Error {
                    message: "Неверный или устаревший код".into(),
                    fatal: false,
                });
                return true;
            }
            server.sms.lock().unwrap().remove(&phone);
            let id = {
                let mut db = server.db.lock().unwrap();
                if let Some(rec) = db.users.iter_mut().find(|u| u.phone.as_deref() == Some(&phone)) {
                    rec.last_seen = unix_ms();
                    rec.id
                } else {
                    db.next_user += 1;
                    let id = db.next_user;
                    let salt = gen_salt();
                    let hash = hash_password(&sms_code(), &salt);
                    let username = format!("user{}", phone.chars().filter(|c| c.is_ascii_digit()).collect::<String>());
                    db.users.push(UserRec {
                        id,
                        username,
                        name: format!("Абонент {}", &phone[phone.len() - 4..]),
                        salt,
                        hash,
                        color: (id % 8) as u8,
                        last_seen: unix_ms(),
                        created: unix_ms(),
                        phone: Some(phone.clone()),
                    });
                    id
                }
            };
            server.save(&server.db.lock().unwrap());
            auth_done(server, user_id, tx, token, id);
            server.broadcast_chats();
            true
        }
        ClientMsg::Login { username, password } => {
            if user_id.is_some() {
                return true;
            }
            let username = username.trim().to_lowercase();
            let found = {
                let db = server.db.lock().unwrap();
                db.users
                    .iter()
                    .find(|u| u.username.eq_ignore_ascii_case(&username))
                    .map(|u| (u.id, u.salt.clone(), u.hash.clone()))
            };
            match found {
                Some((id, salt, hash)) if hash_password(&password, &salt) == hash => {
                    auth_done(server, user_id, tx, token, id);
                    true
                }
                Some(_) => {
                    let _ = tx.send(ServerMsg::Error {
                        message: "Неверный пароль".into(),
                        fatal: true,
                    });
                    false
                }
                None => {
                    let _ = tx.send(ServerMsg::Error {
                        message: "Пользователь не найден".into(),
                        fatal: true,
                    });
                    false
                }
            }
        }
        ClientMsg::Ping => true,
        _ => {
            let me = match user_id {
                Some(id) => *id,
                None => {
                    let _ = tx.send(ServerMsg::Error {
                        message: "Сначала войдите в аккаунт".into(),
                        fatal: true,
                    });
                    return false;
                }
            };
            match msg {
                ClientMsg::UploadStart { id, name, mime, size } => {
                    if size == 0 || size > MAX_ATTACHMENT_BYTES {
                        let _ = tx.send(ServerMsg::Error {
                            message: "Файл больше 25 МБ".into(),
                            fatal: false,
                        });
                        return true;
                    }
                    // Имя файла приходит от клиента: убираем разделители путей
                    // и ограничиваем длину, чтобы не получить сюрприз при сохранении.
                    let name: String = name
                        .replace(['\\', '/'], "_")
                        .chars()
                        .take(120)
                        .collect();
                    // Не даём загрузить файл поверх уже существующего вложения.
                    let already = {
                        let db = server.db.lock().unwrap();
                        db.messages
                            .iter()
                            .filter_map(|m| m.attachment.as_ref())
                            .any(|a| a.id == id)
                            || server.uploads.lock().unwrap().contains_key(&id)
                    };
                    if already {
                        let _ = tx.send(ServerMsg::Error {
                            message: "Такой файл уже есть".into(),
                            fatal: false,
                        });
                        return true;
                    }
                    let path = server.file_path(id);
                    let _ = fs::write(&path, []);
                    server.uploads.lock().unwrap().insert(
                        id,
                        FileMeta {
                            id,
                            name,
                            mime,
                            size,
                            legacy_data: None,
                        },
                    );
                    true
                }
                ClientMsg::UploadChunk { id, offset, data } => {
                    let meta = server.uploads.lock().unwrap().get(&id).cloned();
                    let Some(meta) = meta else { return true };
                    let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(&data) else {
                        return true;
                    };
                    if bytes.is_empty() || bytes.len() > FILE_CHUNK * 2 {
                        return true;
                    }
                    let end = offset as usize + bytes.len();
                    if end > meta.size {
                        return true;
                    }
                    if let Ok(mut file) = fs::OpenOptions::new().write(true).open(server.file_path(id)) {
                        if file.seek(SeekFrom::Start(offset)).is_ok() {
                            let _ = file.write_all(&bytes);
                        }
                    }
                    true
                }
                ClientMsg::UploadEnd { id } => {
                    let meta = server.uploads.lock().unwrap().remove(&id);
                    let Some(meta) = meta else { return true };
                    let len = fs::metadata(server.file_path(id))
                        .map(|m| m.len() as usize)
                        .unwrap_or(0);
                    if len != meta.size {
                        let _ = fs::remove_file(server.file_path(id));
                        let _ = tx.send(ServerMsg::Error {
                            message: "Файл передан не полностью".into(),
                            fatal: false,
                        });
                    } else {
                        let _ = tx.send(ServerMsg::UploadOk { id });
                    }
                    true
                }
                ClientMsg::DownloadChunk { id, offset } => {
                    let Ok(mut file) = fs::File::open(server.file_path(id)) else {
                        return true;
                    };
                    let total = file.metadata().map(|m| m.len() as usize).unwrap_or(0);
                    let _ = file.seek(SeekFrom::Start(offset));
                    let mut buf = vec![0u8; FILE_CHUNK];
                    let n = file.read(&mut buf).unwrap_or(0);
                    buf.truncate(n);
                    let data = base64::engine::general_purpose::STANDARD.encode(&buf);
                    let _ = tx.send(ServerMsg::FileChunk {
                        id,
                        offset,
                        total,
                        data,
                        done: offset as usize + n >= total,
                    });
                    true
                }
                ClientMsg::UpdateProfile { name, new_password } => {
                    let name = name.trim().to_string();
                    if name.is_empty() || name.chars().count() > 40 {
                        let _ = tx.send(ServerMsg::Error {
                            message: "Слишком длинное имя".into(),
                            fatal: false,
                        });
                        return true;
                    }
                    if let Some(pw) = &new_password {
                        if pw.chars().count() < 4 {
                            let _ = tx.send(ServerMsg::Error {
                                message: "Пароль должен быть не короче 4 символов".into(),
                                fatal: false,
                            });
                            return true;
                        }
                    }
                    let me_rec = {
                        let mut db = server.db.lock().unwrap();
                        let updated = {
                            let Some(rec) = db.users.iter_mut().find(|u| u.id == me) else {
                                return true;
                            };
                            rec.name = name;
                            if let Some(pw) = new_password {
                                rec.salt = gen_salt();
                                rec.hash = hash_password(&pw, &rec.salt);
                            }
                            rec.clone()
                        };
                        server.save(&db);
                        updated
                    };
                    let _ = tx.send(ServerMsg::ProfileUpdated {
                        me: User {
                            id: me_rec.id,
                            username: me_rec.username,
                            name: me_rec.name,
                            color: me_rec.color,
                            last_seen: me_rec.last_seen,
                        },
                    });
                    server.broadcast_chats();
                    true
                }
                ClientMsg::SendMessage { to, text, attachment } => {
                    let text = text.trim().to_string();
                    if text.is_empty() && attachment.is_none() {
                        return true;
                    }
                    if text.chars().count() > 4000 {
                        let _ = tx.send(ServerMsg::Error {
                            message: "Сообщение слишком длинное".into(),
                            fatal: false,
                        });
                        return true;
                    }
                    // Файл должен быть загружен заранее и лежать на диске сервера.
                    if let Some(a) = &attachment {
                        let ok = a.size <= MAX_ATTACHMENT_BYTES
                            && fs::metadata(server.file_path(a.id))
                                .map(|m| m.len() as usize == a.size)
                                .unwrap_or(false);
                        if !ok {
                            let _ = tx.send(ServerMsg::Error {
                                message: "Файл не загружен или слишком большой".into(),
                                fatal: false,
                            });
                            return true;
                        }
                    }
                    let msg = {
                        let mut db = server.db.lock().unwrap();
                        if !db.users.iter().any(|u| u.id == to) || to == me {
                            return true;
                        }
                        db.next_msg += 1;
                        let m = Message {
                            id: db.next_msg,
                            from: me,
                            to,
                            text,
                            ts: unix_ms(),
                            read: false,
                            attachment,
                        };
                        db.messages.push(m.clone());
                        server.save(&db);
                        m
                    };
                    // получателю — непрочитанное, отправителю — эхо
                    let mut incoming = msg.clone();
                    incoming.read = false;
                    server.send_to(to, &ServerMsg::Message { msg: incoming });
                    let read_key = format!("{}:{}", to, me);
                    let read_ts = *server
                        .db
                        .lock()
                        .unwrap()
                        .reads
                        .get(&read_key)
                        .unwrap_or(&0);
                    let mut echo = msg.clone();
                    echo.read = read_ts >= msg.ts;
                    server.send_to(me, &ServerMsg::Message { msg: echo });
                    server.broadcast_chats();
                    true
                }
                ClientMsg::History {
                    with,
                    before_id,
                    limit,
                } => {
                    let limit = limit.clamp(1, 500) as usize;
                    let db = server.db.lock().unwrap();
                    let peer_read = *db
                        .reads
                        .get(&format!("{}:{}", with, me))
                        .unwrap_or(&0);
                    let mut list: Vec<Message> = db
                        .messages
                        .iter()
                        .filter(|m| {
                            (m.from == me && m.to == with) || (m.from == with && m.to == me)
                        })
                        .filter(|m| before_id.map(|b| m.id < b).unwrap_or(true))
                        .cloned()
                        .collect();
                    list.sort_by_key(|m| m.id);
                    let has_more = list.len() > limit;
                    if has_more {
                        list = list.split_off(list.len() - limit);
                    }
                    for m in list.iter_mut() {
                        if m.from == me {
                            m.read = peer_read >= m.ts;
                        }
                    }
                    drop(db);
                    let _ = tx.send(ServerMsg::History {
                        with,
                        messages: list,
                        has_more,
                    });
                    true
                }
                ClientMsg::Typing { to } => {
                    server.send_to(to, &ServerMsg::Typing { from: me });
                    true
                }
                ClientMsg::MarkRead { with } => {
                    let ts = unix_ms();
                    {
                        let mut db = server.db.lock().unwrap();
                        db.reads.insert(format!("{}:{}", me, with), ts);
                        server.save(&db);
                    }
                    server.send_to(with, &ServerMsg::Read { by: me, up_to: ts });
                    let chats = server.chats_for(me);
                    let _ = tx.send(ServerMsg::Chats { chats });
                    true
                }
                _ => true,
            }
        }
    }
}

fn auth_done(
    server: &Arc<Server>,
    user_id: &mut Option<u64>,
    tx: &Sender<ServerMsg>,
    token: u64,
    id: u64,
) {
    *user_id = Some(id);
    {
        let mut conns = server.conns.lock().unwrap();
        conns.entry(id).or_default().push((token, tx.clone()));
    }
    let me = {
        let mut db = server.db.lock().unwrap();
        let now = unix_ms();
        let me = db.users.iter_mut().find(|u| u.id == id).map(|u| {
            u.last_seen = now;
            User {
                id: u.id,
                username: u.username.clone(),
                name: u.name.clone(),
                color: u.color,
                last_seen: now,
            }
        });
        server.save(&db);
        me
    };
    let Some(me) = me else { return };
    let chats = server.chats_for(id);
    let _ = tx.send(ServerMsg::AuthOk {
        me: me.clone(),
        chats,
    });
    server.broadcast(&ServerMsg::Presence {
        user_id: id,
        online: true,
        last_seen: me.last_seen,
    });
    server.broadcast_chats();
}
