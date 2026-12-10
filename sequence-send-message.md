sequenceDiagram
    actor User as Пользователь
    participant Client as Tauri-клиент
    participant Caddy as Caddy<br/>(внешний reverse proxy)
    participant Server as Axum-сервер
    participant DB as PostgreSQL

    User->>Client: Вводит текст и нажимает отправку
    Client->>Client: Проверяет выбранного пользователя и чат
    Client->>Client: Генерирует client_message_id
    Client->>Caddy: POST /api/chats/{chat_id}/messages
    Note over Client,Caddy: Authorization: Bearer JWT
    Caddy->>Server: Передаёт HTTPS-запрос
    Server->>Server: Проверяет JWT
    Server->>DB: Проверяет членство в chat_members
    DB-->>Server: Результат проверки

    alt Пользователь не состоит в чате
        Server-->>Caddy: HTTP 403
        Caddy-->>Client: Ошибка доступа к чату
        Client-->>User: Показывает ошибку
    else Пользователь состоит в чате
        Server->>Server: Проверяет непустой текст и длину до 4000 байт
        Server->>DB: INSERT INTO messages
        alt Повторный client_message_id
            DB-->>Server: Ошибка уникальности
            Server-->>Caddy: HTTP 409
            Caddy-->>Client: Дубликат сообщения
            Client-->>User: Показывает ошибку
        else Сообщение сохранено
            DB-->>Server: Созданное сообщение
            Server-->>Caddy: HTTP 200 MessageResponse
            Caddy-->>Client: JSON сообщения
            Client->>Server: GET /api/chats/{chat_id}/messages
            Server->>DB: SELECT истории
            DB-->>Server: История сообщений
            Server-->>Client: JSON истории
            Client-->>User: Обновляет окно переписки
        end
    end