const API_BASE = "https://mess-app.duckdns.org";
const elements = {};
let historyRequestId = 0;
let authMode = "login";
let authToken = sessionStorage.getItem("messenger_token");
let currentUser = JSON.parse(sessionStorage.getItem("messenger_user") || "null");
let selectedPeerId = null;
let selectedChatId = null;
let chatPeers = new Map();
let refreshTimer = null;
const MAX_MESSAGE_BYTES = 4000;
const MAX_VISIBLE_MESSAGE_BYTES = 3200;

async function apiRequest(path, options = {}) {
  const headers = { "Content-Type": "application/json", ...(options.headers || {}) };
  if (authToken) headers.Authorization = `Bearer ${authToken}`;
  const response = await fetch(`${API_BASE}${path}`, { ...options, headers });
  const payload = await response.json().catch(() => ({}));
  if (!response.ok) throw new Error(payload.error || `HTTP ${response.status}`);
  return payload;
}

function setAuthStatus(message, isError = true) {
  elements.authStatus.textContent = message;
  elements.authStatus.classList.toggle("is-error", isError);
}

function updateAuthMode() {
  const registering = authMode === "register";
  elements.authTitle.textContent = registering ? "Создать аккаунт" : "Вход в Mess";
  elements.authSubtitle.textContent = registering ? "Выбери уникальный username" : "Войди, чтобы начать общение в Mess";
  elements.displayNameField.hidden = !registering;
  elements.authDisplayName.required = registering;
  elements.authSubmit.textContent = registering ? "Зарегистрироваться" : "Войти";
  elements.authToggle.textContent = registering ? "Уже есть аккаунт? Войти" : "Нет аккаунта? Зарегистрироваться";
}

function showMessenger(user) {
  currentUser = user;
  const initial = user.username[0].toUpperCase();
  elements.profileButton.textContent = initial;
  elements.profileViewAvatar.textContent = initial;
  elements.profileViewName.textContent = user.display_name;
  elements.profileViewUsername.textContent = `@${user.username}`;
  elements.authScreen.hidden = true;
  elements.messengerApp.hidden = false;
  loadChats();
}

async function submitAuth(event) {
  event.preventDefault();
  const registering = authMode === "register";
  const username = elements.authUsername.value.trim();
  if (!/^[A-Za-z0-9_-]+$/.test(username)) {
    setAuthStatus("Username может содержать только латинские буквы, цифры, _ и -");
    return;
  }
  const password = elements.authPassword.value;
  if (registering && !elements.authDisplayName.value.trim()) {
    setAuthStatus("Укажи отображаемое имя");
    return;
  }
  setAuthStatus("Загрузка...", false);
  try {
    const data = registering
      ? { username, display_name: elements.authDisplayName.value.trim(), password }
      : { username, password };
    const result = await apiRequest(`/api/auth/${registering ? "register" : "login"}`, {
      method: "POST",
      body: JSON.stringify(data),
    });
    authToken = result.token;
    sessionStorage.setItem("messenger_token", authToken);
    sessionStorage.setItem("messenger_user", JSON.stringify(result.user));
    showMessenger(result.user);
  } catch (error) {
    setAuthStatus(error.message);
  }
}

function setStatus(message, isError = false) {
  elements.status.textContent = message;
  elements.status.classList.toggle("is-error", isError);
}

function renderMessages(messages) {
  elements.messages.replaceChildren();

  if (messages.length === 0) {
    const emptyState = document.createElement("p");
    emptyState.className = "empty-state";
    emptyState.textContent = "История переписки пока пуста.";
    elements.messages.append(emptyState);
    return;
  }

  for (const message of messages) {
    const item = document.createElement("article");
    item.className = `message ${message.from_peer === currentUser.username ? "message-out" : "message-in"}`;

    const author = document.createElement("span");
    author.className = "message-author";
    author.textContent = message.from_peer;

    const body = document.createElement("p");
    body.className = "message-body";
    body.textContent = message.body;

    const time = document.createElement("time");
    time.className = "message-time";
    time.dateTime = message.sent_at;
    time.textContent = new Date(message.sent_at).toLocaleString();

    item.append(author, body, time);
    elements.messages.append(item);
  }

  elements.messages.scrollTop = elements.messages.scrollHeight;
}

async function loadHistory() {
  if (!authToken || !selectedPeerId) return;
  const requestId = ++historyRequestId;

  try {
    const chat = selectedChatId
      ? { id: selectedChatId }
      : await apiRequest("/api/chats", {
          method: "POST",
          body: JSON.stringify({ user_id: selectedPeerId }),
        });
    selectedChatId = chat.id;
    elements.peerStatus.textContent = "подключено";
    elements.inputMessage.disabled = false;
    elements.inputMessage.placeholder = "Написать сообщение...";
    const messages = await apiRequest(`/api/chats/${selectedChatId}/messages?limit=50&offset=0&latest=true`);
    if (requestId !== historyRequestId) return;
    if (messages.length) {
      await apiRequest(`/api/chats/${selectedChatId}/read/${messages[messages.length - 1].id}`, { method: "POST" });
    }
    renderMessages(messages.map((message) => ({
      from_peer: message.sender_id === currentUser.id ? currentUser.username : elements.peerName.textContent,
      body: message.body,
      sent_at: message.created_at,
    })));
    setStatus("Готово");
  } catch (error) {
    elements.peerStatus.textContent = "нет подключения";
    elements.inputMessage.disabled = true;
    elements.inputMessage.placeholder = "Нет подключения к чату";
    setStatus(`Ошибка загрузки: ${error.message}`, true);
  }
}

async function loadChats() {
  try {
    const chats = await apiRequest("/api/chats");
    chats.sort((left, right) => new Date(right.last_message_at || right.created_at) - new Date(left.last_message_at || left.created_at));
    chatPeers = new Map(chats.map((chat) => [chat.peer.id, { ...chat.peer, chatId: chat.id }]));
    elements.chatList.replaceChildren();
    for (const chat of chats) {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "chat-list-item";
      button.innerHTML = `<span class="avatar">${chat.peer.username[0].toUpperCase()}</span><span class="chat-list-copy"><strong>${chat.peer.username}</strong><small>${chat.unread_count ? `Непрочитанных: ${chat.unread_count}` : "Открыть чат"}</small></span>${chat.unread_count ? `<span class="unread-badge">${chat.unread_count}</span>` : ""}`;
      if (chat.unread_count) button.classList.add("has-unread");
      button.addEventListener("click", () => openChat({ ...chat.peer, chatId: chat.id }));
      elements.chatList.append(button);
    }
  } catch (error) {
    setStatus(`Ошибка загрузки чатов: ${error.message}`, true);
  }
}

function openChat(user) {
  selectedPeerId = user.id;
  selectedChatId = user.chatId || null;
  elements.peerName.textContent = user.username;
  elements.peerAvatar.textContent = user.username[0].toUpperCase();
  elements.peerStatus.textContent = "попытка подключения...";
  elements.inputMessage.disabled = true;
  elements.inputMessage.placeholder = "Подключение к чату...";
  elements.draftWarning.textContent = "";
  elements.userSearch.value = "";
  elements.userResults.replaceChildren();
  elements.searchStatus.textContent = "";
  loadHistory();
}

function showProfile() {
  elements.chatView.hidden = true;
  elements.profileView.hidden = false;
}

function showChats() {
  elements.profileView.hidden = true;
  elements.chatView.hidden = false;
}

function logout() {
  sessionStorage.removeItem("messenger_token");
  sessionStorage.removeItem("messenger_user");
  authToken = null;
  currentUser = null;
  window.location.reload();
}

async function renderUserResults(query = "") {
  const normalizedQuery = query.trim();
  elements.userResults.replaceChildren();
  elements.searchStatus.textContent = "";

  if (!normalizedQuery) return;

  try {
    const users = await apiRequest(`/api/users/search?q=${encodeURIComponent(normalizedQuery)}`);
    for (const user of users.filter((candidate) => candidate.id !== currentUser.id)) {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "user-result";
      button.innerHTML = `<span class="avatar">${user.username[0].toUpperCase()}</span><span><strong>${user.username}</strong><small>${user.display_name}</small></span>`;
      button.addEventListener("click", () => {
        openChat(user);
        elements.userSearch.value = "";
        elements.userResults.replaceChildren();
        elements.searchStatus.textContent = "";
      });
      elements.userResults.append(button);
    }
    const visibleUsers = users.filter((user) => user.id !== currentUser.id);
    elements.searchStatus.textContent = visibleUsers.length ? `Найдено: ${visibleUsers.length}` : "Пользователь не найден";
  } catch (error) {
    elements.searchStatus.textContent = `Ошибка поиска: ${error.message}`;
  }
}

async function sendMessage(event) {
  event.preventDefault();

  const rawBody = elements.inputMessage.value;
  const body = rawBody.trim();

  if (!currentUser || !selectedPeerId || !body) {
    return;
  }
  if (new TextEncoder().encode(body).length > MAX_MESSAGE_BYTES) {
    setStatus("Сообщение слишком длинное", true);
    return;
  }

  try {
    if (!selectedChatId) await loadHistory();
    if (!selectedChatId) throw new Error("Сначала выбери пользователя");
    await apiRequest(`/api/chats/${selectedChatId}/messages`, {
      method: "POST",
      body: JSON.stringify({ body, client_message_id: crypto.randomUUID() }),
    });
    elements.inputMessage.value = "";
    await loadHistory();
    await loadChats();
  } catch (error) {
    setStatus(`Ошибка отправки: ${error.message}`, true);
  }
}

window.addEventListener("DOMContentLoaded", () => {
  elements.authScreen = document.querySelector("#auth-screen");
  elements.messengerApp = document.querySelector("#messenger-app");
  elements.authForm = document.querySelector("#auth-form");
  elements.authTitle = document.querySelector("#auth-title");
  elements.authSubtitle = document.querySelector("#auth-subtitle");
  elements.authUsername = document.querySelector("#auth-username");
  elements.authDisplayName = document.querySelector("#auth-display-name");
  elements.authPassword = document.querySelector("#auth-password");
  elements.authSubmit = document.querySelector("#auth-submit");
  elements.authStatus = document.querySelector("#auth-status");
  elements.authToggle = document.querySelector("#auth-toggle");
  elements.displayNameField = document.querySelector("#display-name-field");
  elements.profileButton = document.querySelector("#profile-button");
  elements.profileView = document.querySelector("#profile-view");
  elements.profileViewAvatar = document.querySelector("#profile-view-avatar");
  elements.profileViewName = document.querySelector("#profile-view-name");
  elements.profileViewUsername = document.querySelector("#profile-view-username");
  elements.chatView = document.querySelector("#chat-view");
  elements.chatList = document.querySelector("#chat-list");
  elements.inputMessage = document.querySelector("#input-message");
  elements.draftWarning = document.querySelector("#draft-warning");
  elements.messages = document.querySelector("#messages");
  elements.status = document.querySelector("#status");
  elements.peerName = document.querySelector("#peer-name");
  elements.peerAvatar = document.querySelector("#peer-avatar");
  elements.peerStatus = document.querySelector("#peer-status");
  elements.userSearch = document.querySelector("#user-search");
  elements.userResults = document.querySelector("#user-results");
  elements.searchStatus = document.querySelector("#search-status");
  elements.authForm.addEventListener("submit", submitAuth);
  elements.inputMessage.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" || event.shiftKey) return;
    event.preventDefault();
    elements.inputMessage.form.requestSubmit();
  });
  elements.authToggle.addEventListener("click", () => {
    authMode = authMode === "login" ? "register" : "login";
    updateAuthMode();
    setAuthStatus("", false);
  });
  document.querySelector("#message-form").addEventListener("submit", sendMessage);
  document.querySelector("#user-search-form").addEventListener("submit", (event) => event.preventDefault());
  elements.userSearch.addEventListener("input", (event) => renderUserResults(event.target.value));
  elements.userSearch.addEventListener("focus", () => {
    elements.messengerApp.classList.add("is-searching");
  });
  elements.userSearch.addEventListener("blur", () => {
    window.setTimeout(() => {
      elements.messengerApp.classList.remove("is-searching");
    }, 150);
  });
  updateAuthMode();
  elements.profileButton.addEventListener("click", showProfile);
  document.querySelector("#profile-back").addEventListener("click", showChats);
  document.querySelector("#logout-button").addEventListener("click", logout);
  elements.peerName.textContent = "Выбери пользователя";
  elements.peerStatus.textContent = "нет активного чата";
  elements.inputMessage.disabled = true;
  elements.inputMessage.addEventListener("input", () => {
    const bytes = new TextEncoder().encode(elements.inputMessage.value).length;
    elements.draftWarning.textContent = bytes > MAX_VISIBLE_MESSAGE_BYTES
      ? `Осталось ${Math.max(0, MAX_MESSAGE_BYTES - bytes)} байт`
      : "";
    elements.draftWarning.classList.toggle("is-error", bytes > MAX_MESSAGE_BYTES);
  });
  refreshTimer = window.setInterval(() => {
    if (authToken && currentUser) {
      loadChats();
      if (selectedChatId) loadHistory();
    }
  }, 3000);
  if (authToken && currentUser) showMessenger(currentUser);
  else {
    elements.authScreen.hidden = false;
    elements.messengerApp.hidden = true;
  }
});
