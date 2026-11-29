/* Искра — браузерная версия. Данные хранятся локально в браузере. */
(() => {
  'use strict';

  const $ = (id) => document.getElementById(id);
  const KEY = 'iskra-web-v02';
  const THEMES = ['iskra','day','graphite','ocean','sunset','forest','mint','cocoa','glass','neumorph'];
  const EMOJIS = ['😀','😄','😁','😊','🙂','😉','😍','🤔','😎','😢','😭','😡','🤯','👍','👎','👏','🙏','💪','🤝','🔥','💯','❤️','💔','🎉','🎁','☕','🍕','🌙','☀️','⚡','⭐','🚀','✨','🤗','😅','😴','🤣','😇','🤩','🥳','😱','🥺','😬','🙃','🧠','💎','🎧','🍺'];

  const I18N = {
    ru: { search:'Поиск', write:'Написать сообщение', profile:'Профиль', settings:'Настройки', signin:'Войти', phone:'Телефон', code:'Код из SMS', getcode:'Получить код', login:'Вход', byphone:'Вход по телефону', bylogin:'Вход по логину', server:'Сервер', noaccount:'Нет аккаунта?', choose:'Выберите, кому написать', contacts:'Контакты и переписки — в списке слева', empty:'Здесь пока пусто', first:'Напишите первым — @{}', connected:'Подключено', local:'локальный режим', appearance:'Оформление', themes:'Настройки тем', privacy:'Конфиденциальность', memory:'Использование памяти', about:'О приложении', author:'Автор', version:'Версия', license:'Лицензия', background:'Фон оформления', hideaddr:'Скрывать адрес', hideonline:'Скрывать статус в сети', cache:'Файлов в кеше', clear:'Очистить кеш', clearok:'Кеш очищен', lang:'Язык', edit:'Редактировать профиль', save:'Сохранить', cancel:'Отмена', back:'Назад', logout:'Выйти из аккаунта', name:'Ваше имя', sent:'Код отправлен', demo:'Демо-код: 123456', invalid:'Введите номер или код', online:'в сети', offline:'был(а) недавно', newmsg:'Новое сообщение', demoReply:'Принял, спасибо! ✨' },
    en: { search:'Search', write:'Write a message', profile:'Profile', settings:'Settings', signin:'Sign in', phone:'Phone', code:'SMS code', getcode:'Send code', login:'Sign in', byphone:'Sign in with phone', bylogin:'Sign in with login', server:'Server', noaccount:'No account?', choose:'Choose someone to write to', contacts:'Contacts and chats are in the list on the left', empty:'Nothing here yet', first:'Say hello first — @{}', connected:'Connected', local:'local mode', appearance:'Appearance', themes:'Theme settings', privacy:'Privacy', memory:'Memory usage', about:'About', author:'Author', version:'Version', license:'License', background:'Theme background', hideaddr:'Hide address', hideonline:'Hide online status', cache:'Files cached', clear:'Clear cache', clearok:'Cache cleared', lang:'Language', edit:'Edit profile', save:'Save', cancel:'Cancel', back:'Back', logout:'Sign out', name:'Your name', sent:'Code sent', demo:'Demo code: 123456', invalid:'Enter a number or code', online:'online', offline:'last seen recently', newmsg:'New message', demoReply:'Got it, thanks! ✨' },
    de: { search:'Suche', write:'Nachricht schreiben', profile:'Profil', settings:'Einstellungen', signin:'Anmelden', phone:'Telefon', code:'SMS-Code', getcode:'Code senden', login:'Anmelden', byphone:'Mit Telefon anmelden', bylogin:'Mit Login anmelden', server:'Server', noaccount:'Kein Konto?', choose:'Wähle, wem du schreiben willst', contacts:'Kontakte und Chats findest du links', empty:'Hier ist noch nichts', first:'Schreib zuerst — @{}', connected:'Verbunden', local:'lokaler Modus', appearance:'Erscheinungsbild', themes:'Theme-Einstellungen', privacy:'Datenschutz', memory:'Speichernutzung', about:'Über die App', author:'Autor', version:'Version', license:'Lizenz', background:'Design-Hintergrund', hideaddr:'Adresse verbergen', hideonline:'Online-Status verbergen', cache:'Dateien im Cache', clear:'Cache leeren', clearok:'Cache geleert', lang:'Sprache', edit:'Profil bearbeiten', save:'Speichern', cancel:'Abbrechen', back:'Zurück', logout:'Abmelden', name:'Dein Name', sent:'Code gesendet', demo:'Demo-Code: 123456', invalid:'Nummer oder Code eingeben', online:'online', offline:'zuletzt kürzlich online', newmsg:'Neue Nachricht', demoReply:'Verstanden, danke! ✨' },
    es: { search:'Buscar', write:'Escribe un mensaje', profile:'Perfil', settings:'Ajustes', signin:'Iniciar sesión', phone:'Teléfono', code:'Código SMS', getcode:'Enviar código', login:'Entrar', byphone:'Iniciar con teléfono', bylogin:'Iniciar con usuario', server:'Servidor', noaccount:'¿Sin cuenta?', choose:'Elige con quién escribir', contacts:'Contactos y chats a la izquierda', empty:'Aquí no hay nada', first:'Escribe primero — @{}', connected:'Conectado', local:'modo local', appearance:'Apariencia', themes:'Ajustes de temas', privacy:'Privacidad', memory:'Uso de memoria', about:'Acerca de', author:'Autor', version:'Versión', license:'Licencia', background:'Fondo del tema', hideaddr:'Ocultar dirección', hideonline:'Ocultar estado en línea', cache:'Archivos en caché', clear:'Limpiar caché', clearok:'Caché limpia', lang:'Idioma', edit:'Editar perfil', save:'Guardar', cancel:'Cancelar', back:'Atrás', logout:'Cerrar sesión', name:'Tu nombre', sent:'Código enviado', demo:'Código demo: 123456', invalid:'Introduce número o código', online:'en línea', offline:'visto recientemente', newmsg:'Nuevo mensaje', demoReply:'Recibido, ¡gracias! ✨' }
  };

  const seed = () => ({
    lang: 'ru', theme: 'iskra', backdrop: true, hideAddr: false, hideOnline: false,
    me: { name: 'Дима', username: 'dima', color: 2 },
    chats: [
      { id: 2, name: 'Алиса', username: 'alisa', color: 5, online: true },
      { id: 3, name: 'Макс', username: 'maks', color: 1, online: false },
      { id: 4, name: 'Команда', username: 'team', color: 2, online: false },
      { id: 5, name: 'Костя', username: 'kostya', color: 3, online: false }
    ],
    messages: {
      2: [
        { id: 1, from: 2, text: 'Привет! Как тебе новые эмодзи? 😍🔥✨', ts: Date.now()-180000 },
        { id: 2, from: 1, text: 'Теперь они цветные и в сообщениях 🎉', ts: Date.now()-120000 },
        { id: 3, from: 1, text: '😀😄😎👍💯❤️🚀', ts: Date.now()-90000 },
        { id: 4, from: 2, text: 'Огонь 🔥, сердце ❤️, ракета 🚀', ts: Date.now()-30000 }
      ],
      3: [{ id: 1, from: 3, text: 'Или это от сервера зависело', ts: Date.now()-5400000 }],
      4: [{ id: 1, from: 4, text: 'Встречаемся в пятницу', ts: Date.now()-9000000 }],
      5: [{ id: 1, from: 1, text: 'Проверка связи', ts: Date.now()-86400000 }]
    },
    unread: { 3: 2, 4: 5 }, selected: 2, nextId: 10, logged: true
  });

  let state;
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) || 'null');
    state = saved && saved.chats ? saved : seed();
  } catch (e) { state = seed(); }
  const save = () => { try { localStorage.setItem(KEY, JSON.stringify(state)); } catch (e) {} };
  const t = (key, arg) => {
    const s = (I18N[state.lang] || I18N.ru)[key] || I18N.ru[key] || key;
    return arg === undefined ? s : s.replace('{}', arg);
  };
  const tm = (ts) => new Date(ts).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ '&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;' }[c]));
  const avatarColor = (n) => ['#f4c9a8','#b9d4f0','#cde8c4','#e3c6f0','#f7dca5','#f3c0c8','#c8e6e0','#d8d4f0'][n % 8];
  const initials = (name) => name.split(/\s+/).map((w) => w[0]).join('').slice(0, 2).toUpperCase();

  /* ---------- theme ---------- */
  function applyTheme() {
    document.body.dataset.theme = state.theme;
    $('chatList').style.background = state.backdrop ? 'transparent' : 'transparent';
    $('messages').style.backgroundImage = state.backdrop || state.theme === 'glass'
      ? 'radial-gradient(var(--dot,rgba(255,255,255,.05)) 1.2px, transparent 1.2px)'
      : 'none';
  }

  /* ---------- chats ---------- */
  function renderChats() {
    const q = $('search').value.trim().toLowerCase();
    const list = $('chatList');
    list.innerHTML = state.chats
      .filter((c) => !q || c.name.toLowerCase().includes(q) || c.username.toLowerCase().includes(q))
      .map((c) => {
        const msgs = state.messages[c.id] || [];
        const last = msgs[msgs.length - 1];
        const preview = last ? (last.from === 1 ? 'Вы: ' : '') + (last.text || (last.attachment ? '📎 ' + last.attachment.name : '')) : t('first', '@' + c.username);
        const unread = state.unread[c.id] || 0;
        return `<div class="row ${state.selected === c.id ? 'active' : ''}" data-id="${c.id}">
          <span class="avatar ${c.online ? 'online' : ''}" style="--av:${avatarColor(c.color)}">${esc(initials(c.name))}</span>
          <div class="row-body"><div class="row-top"><span class="row-name">${esc(c.name)}</span><span class="row-time">${last ? tm(last.ts) : ''}</span></div>
          <div class="row-bottom"><span class="row-preview">${esc(preview)}</span>${unread ? `<span class="badge">${unread}</span>` : ''}</div></div>
        </div>`;
      }).join('');
    list.querySelectorAll('.row').forEach((el) => el.addEventListener('click', () => {
      state.selected = Number(el.dataset.id);
      delete state.unread[state.selected];
      save(); renderChats(); renderMessages();
      if (window.innerWidth <= 760) document.querySelector('.sidebar').classList.remove('open');
    }));
  }

  function renderMessages() {
    const box = $('messages');
    const id = state.selected;
    const list = (state.messages[id] || []).slice(-60);
    if (!list.length) {
      box.innerHTML = `<div class="empty"><strong>${t('empty')}</strong><span>${t('first', '@' + (state.chats.find((c) => c.id === id)||{}).username)}</span></div>`;
      return;
    }
    let html = `<div class="day"><span>Сегодня</span></div>`;
    for (const m of list) {
      const mine = m.from === 1;
      const att = m.attachment
        ? (m.attachment.mime && m.attachment.mime.startsWith('image/')
            ? `<img src="${m.attachment.data}" alt="${esc(m.attachment.name)}">`
            : `<div class="filecard">📎 ${esc(m.attachment.name)}<button data-save="${esc(m.attachment.name)}" data-file="${m.attachment.data}">${t('save','')}</button></div>`)
        : '';
      html += `<div class="bubble ${mine ? 'mine' : ''}">${esc(m.text||'')}<span class="meta">${mine ? '✓✓ ' : ''}${tm(m.ts)}</span>${att}</div>`;
    }
    box.innerHTML = html;
    box.querySelectorAll('[data-save]').forEach((b) => b.addEventListener('click', () => {
      const a = document.createElement('a');
      a.href = b.dataset.file; a.download = b.dataset.save; a.click();
    }));
    box.scrollTop = box.scrollHeight;
    const chat = state.chats.find((c) => c.id === id);
    if (chat) {
      $('headAvatar').textContent = initials(chat.name);
      $('headAvatar').style.setProperty('--av', avatarColor(chat.color));
      $('headAvatar').classList.toggle('online', chat.online);
      $('headName').textContent = chat.name;
      $('headStatus').textContent = state.hideOnline ? '—' : (chat.online ? t('online') : t('offline'));
    }
  }

  function sendMessage() {
    const input = $('input');
    const text = input.value.trim();
    const file = window.__iskraPendingFile;
    if (!text && !file) return;
    const msg = { id: state.nextId++, from: 1, text, ts: Date.now() };
    if (file) msg.attachment = file;
    (state.messages[state.selected] = state.messages[state.selected] || []).push(msg);
    input.value = ''; window.__iskraPendingFile = null;
    save(); renderChats(); renderMessages();
    if (file) toast(t('sent'));
    const peer = state.selected;
    setTimeout(() => {
      (state.messages[peer] = state.messages[peer] || []).push({
        id: state.nextId++, from: peer, text: t('demoReply'), ts: Date.now()
      });
      save(); renderChats(); renderMessages();
    }, 900);
  }

  /* ---------- settings ---------- */
  function themeCard(id) {
    const p = {
      iskra:['#0e0f11','#ff8a2b'], day:['#faf9f5','#f07a1f'], graphite:['#0b0c0d','#e6e8ea'],
      ocean:['#08111a','#4fb8ff'], sunset:['#180f11','#ff6f5e'], forest:['#0a130f','#56c98a'],
      mint:['#f2faf7','#209e87'], cocoa:['#161210','#d69e66'], glass:['#10202c','#6ec4e8'],
      neumorph:['#e5e9ee','#748598']
    }[id];
    const names = { iskra:'Искра', day:'День', graphite:'Графит', ocean:'Океан', sunset:'Закат', forest:'Лес', mint:'Мята', cocoa:'Какао', glass:'Стекло', neumorph:'Неоморф' };
    return `<div class="theme-card ${state.theme===id?'active':''}" data-theme="${id}">
      <div class="mini" style="--mini-bg:${p[0]};--mini-accent:${p[1]}"><i></i><i></i><i></i></div>
      <strong>${names[id]}</strong></div>`;
  }
  function openSettings() {
    const el = $('settingsOverlay');
    el.hidden = false;
    el.innerHTML = `<div class="card">
      <h2>${t('settings')}</h2><div class="sub">${t('appearance')}</div>
      <div class="section">${t('themes')}</div>
      <div class="grid">${THEMES.map(themeCard).join('')}</div>
      <div class="section">${t('appearance')}</div>
      <div class="line"><span>${t('background')}</span><button class="switch ${state.backdrop?'on':''}" data-toggle="backdrop"></button></div>
      <div class="section">${t('privacy')}</div>
      <div class="line"><span>${t('hideaddr')}</span><button class="switch ${state.hideAddr?'on':''}" data-toggle="hideAddr"></button></div>
      <div class="line"><span>${t('hideonline')}</span><button class="switch ${state.hideOnline?'on':''}" data-toggle="hideOnline"></button></div>
      <div class="section">${t('memory')}</div>
      <div class="line"><span>${t('cache')}: ${Object.keys(state.messages).length}</span><button class="btn ghost" id="clearCache">${t('clear')}</button></div>
      <div class="section">${t('lang')}</div>
      <div class="rowbtns">${['ru','en','de','es'].map((l)=>`<button class="btn ${state.lang===l?'':'ghost'}" data-lang="${l}">${l.toUpperCase()}</button>`).join('')}</div>
      <div class="section">${t('about')}</div>
      <div class="line"><span>${t('author')}</span><strong>Noplezx</strong></div>
      <div class="line"><span>${t('version')}</span><strong>0.2.0</strong></div>
      <div class="line"><span>${t('license')}</span><strong>MIT</strong></div>
      <button class="btn full" id="closeSettings">OK</button>
    </div>`;
    el.querySelectorAll('.theme-card').forEach((c) => c.addEventListener('click', () => {
      state.theme = c.dataset.theme; save(); applyTheme(); closeSettings(); openSettings();
    }));
    el.querySelectorAll('[data-toggle]').forEach((b) => b.addEventListener('click', () => {
      const k = b.dataset.toggle; state[k] = !state[k]; b.classList.toggle('on', state[k]);
      save(); applyTheme(); renderMessages();
    }));
    el.querySelectorAll('[data-lang]').forEach((b) => b.addEventListener('click', () => {
      state.lang = b.dataset.lang; save(); closeSettings(); renderAll(); openSettings();
    }));
    $('closeSettings').onclick = closeSettings;
    $('clearCache').onclick = () => { toast(t('clearok')); };
    el.onclick = (e) => { if (e.target === el) closeSettings(); };
  }
  function closeSettings() { $('settingsOverlay').hidden = true; $('settingsOverlay').innerHTML = ''; }

  /* ---------- profile ---------- */
  function openProfile() {
    const panel = $('profilePanel');
    $('sidebarMain').hidden = true; panel.hidden = false;
    panel.innerHTML = `<div class="section">${t('profile')}</div>
      <button class="btn ghost" id="backProfile">← ${t('back')}</button>
      <div class="profile-head"><span class="avatar" style="--av:${avatarColor(state.me.color)}">${esc(initials(state.me.name))}</span>
        <div><strong>${esc(state.me.name)}</strong><small>@${esc(state.me.username)}</small></div></div>
      <div class="line"><span>ID</span><strong>1</strong></div>
      <div class="line"><span>${t('server')}</span><strong>${state.hideAddr?'—':'127.0.0.1:8787'}</strong></div>
      <div class="field" style="margin-top:16px"><label>${t('name')}</label><input id="editName" value="${esc(state.me.name)}"></div>
      <div class="rowbtns"><button class="btn" id="saveProfile">${t('save')}</button><button class="btn ghost" id="logoutBtn">${t('logout')}</button></div>`;
    $('backProfile').onclick = closeProfile;
    $('saveProfile').onclick = () => {
      state.me.name = $('editName').value.trim() || state.me.name; save(); closeProfile(); renderAll(); toast(t('save'));
    };
    $('logoutBtn').onclick = () => { state.logged = false; save(); closeProfile(); openLogin(); };
  }
  function closeProfile() { $('profilePanel').hidden = true; $('profilePanel').innerHTML=''; $('sidebarMain').hidden = false; }

  /* ---------- login ---------- */
  let loginMode = 'phone';
  function openLogin() {
    const el = $('loginOverlay'); el.hidden = false;
    el.innerHTML = `<div class="card">
      <div style="text-align:center"><span class="logo-mark" style="width:52px;height:52px;display:inline-block"><svg viewBox="0 0 64 64"><circle cx="32" cy="32" r="30" fill="var(--accent)"/><path d="M32 8l5 19 19 5-19 5-5 19-5-19-19-5 19-5z" fill="var(--on-accent)"/></svg></span>
      <h2 style="margin-top:10px">Искра</h2><div class="sub">${t('login')}</div></div>
      <div class="field"><label>${t('server')}</label><input value="127.0.0.1:8787" disabled></div>
      <div class="field"><label>${t('phone')}</label><input id="loginPhone" placeholder="+7 999 123-45-67" value="+7 999 123-45-67"></div>
      <div class="field"><label>${t('code')}</label><input id="loginCode" placeholder="123456"></div>
      <div id="loginMsg" class="hint"></div>
      <button class="btn full" id="getCode">${t('getcode')}</button>
      <button class="btn full" id="doLogin">${t('login')}</button>
    </div>`;
    $('getCode').onclick = () => {
      const v = $('loginPhone').value.replace(/\D/g,'');
      if (v.length < 10) { $('loginMsg').textContent = t('invalid'); $('loginMsg').className='err'; return; }
      $('loginMsg').textContent = t('demo'); $('loginMsg').className='ok';
    };
    $('doLogin').onclick = () => {
      if ($('loginCode').value.trim().length < 4) { $('loginMsg').textContent=t('invalid'); $('loginMsg').className='err'; return; }
      state.logged = true; save(); el.hidden = true; renderAll();
    };
  }

  function toast(text) {
    const el = $('toast'); el.textContent = text; el.hidden = false;
    clearTimeout(window.__toastTimer);
    window.__toastTimer = setTimeout(() => { el.hidden = true; }, 2400);
  }

  function renderAll() { applyTheme(); renderChats(); renderMessages(); }
  function closeSettingsAndRender() { closeSettings(); renderAll(); }

  /* ---------- events ---------- */
  $('settingsOpen').onclick = openSettings;
  $('profileOpen').onclick = openProfile;
  $('headSearch').onclick = () => { document.querySelector('.sidebar').classList.toggle('open'); $('search').focus(); };
  $('search').addEventListener('input', renderChats);
  $('sendBtn').onclick = sendMessage;
  $('input').addEventListener('keydown', (e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); sendMessage(); } });
  $('fileBtn').onclick = () => $('fileInput').click();
  $('fileInput').addEventListener('change', (e) => {
    const f = e.target.files[0]; if (!f) return;
    if (f.size > 25 * 1024 * 1024) { toast('Файл больше 25 МБ'); return; }
    const reader = new FileReader();
    reader.onload = () => {
      window.__iskraPendingFile = { name: f.name, mime: f.type || 'application/octet-stream', size: f.size, data: reader.result };
      $('input').placeholder = '📎 ' + f.name + ' · ' + t('write'); toast(t('sent'));
    };
    reader.readAsDataURL(f);
  });
  $('emojiBtn').onclick = () => { const p = $('emojiPop'); if (!p.innerHTML) p.innerHTML = EMOJIS.map((e)=>`<button>${e}</button>`).join(''); p.hidden = !p.hidden; };
  $('emojiPop').addEventListener('click', (e) => {
    if (e.target.tagName !== 'BUTTON') return;
    $('input').value += e.target.textContent; $('input').focus();
  });
  document.addEventListener('click', (e) => {
    if (!e.target.closest('#emojiPop') && !e.target.closest('#emojiBtn')) $('emojiPop').hidden = true;
    if (e.key === 'Escape') { closeSettings(); closeProfile(); $('emojiPop').hidden = true; }
  });
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape') { closeSettings(); closeProfile(); $('emojiPop').hidden = true; } });

  renderAll();
  if (!state.logged) openLogin();
})();
