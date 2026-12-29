-- Each record is kept whole, as JSON, so a field a later version adds is never lost. What is looked for has a column of its own, worked out from it.
CREATE TABLE setting (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL CHECK (json_valid(value))
) STRICT;

CREATE TABLE room (
    id      TEXT PRIMARY KEY,
    pos     INTEGER NOT NULL,
    data    TEXT NOT NULL CHECK (json_valid(data)),
    title   TEXT GENERATED ALWAYS AS (data ->> '$.title') VIRTUAL,
    folder  TEXT GENERATED ALWAYS AS (data ->> '$.folder') VIRTUAL,
    updated TEXT GENERATED ALWAYS AS (data ->> '$.updated') VIRTUAL
) STRICT;
CREATE INDEX room_updated ON room (updated);

-- A project the owner removed. Its room stays, so that it can come back.
CREATE TABLE removed (
    room TEXT PRIMARY KEY REFERENCES room (id) ON DELETE CASCADE,
    pos  INTEGER NOT NULL,
    data TEXT NOT NULL CHECK (json_valid(data))
) STRICT;

CREATE TABLE message (
    room   TEXT NOT NULL REFERENCES room (id) ON DELETE CASCADE,
    pos    INTEGER NOT NULL,
    data   TEXT NOT NULL CHECK (json_valid(data)),
    id     TEXT GENERATED ALWAYS AS (data ->> '$.id') VIRTUAL,
    author TEXT GENERATED ALWAYS AS (data ->> '$.from') VIRTUAL,
    at     TEXT GENERATED ALWAYS AS (data ->> '$.at') VIRTUAL,
    PRIMARY KEY (room, pos)
) STRICT, WITHOUT ROWID;
CREATE INDEX message_id ON message (id);

CREATE TABLE task (
    room   TEXT NOT NULL REFERENCES room (id) ON DELETE CASCADE,
    pos    INTEGER NOT NULL,
    data   TEXT NOT NULL CHECK (json_valid(data)),
    id     TEXT GENERATED ALWAYS AS (data ->> '$.id') VIRTUAL,
    status TEXT GENERATED ALWAYS AS (coalesce(data ->> '$.status', 'queued')) VIRTUAL,
    PRIMARY KEY (room, pos)
) STRICT, WITHOUT ROWID;
CREATE INDEX task_status ON task (status);

CREATE TABLE goal (
    room   TEXT NOT NULL,
    task   INTEGER NOT NULL,
    pos    INTEGER NOT NULL,
    data   TEXT NOT NULL CHECK (json_valid(data)),
    member TEXT GENERATED ALWAYS AS (data ->> '$.member') VIRTUAL,
    status TEXT GENERATED ALWAYS AS (coalesce(data ->> '$.status', 'todo')) VIRTUAL,
    PRIMARY KEY (room, task, pos),
    FOREIGN KEY (room, task) REFERENCES task (room, pos) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

-- What the owner wants remembered. `project` is empty for every project.
CREATE TABLE note (
    project TEXT NOT NULL,
    pos     INTEGER NOT NULL,
    id      TEXT NOT NULL,
    text    TEXT NOT NULL,
    PRIMARY KEY (project, pos)
) STRICT, WITHOUT ROWID;

-- `kind`: skill, proposal, past or chat.
CREATE TABLE known (
    kind TEXT NOT NULL,
    pos  INTEGER NOT NULL,
    data TEXT NOT NULL CHECK (json_valid(data)),
    id   TEXT GENERATED ALWAYS AS (data ->> '$.id') VIRTUAL,
    PRIMARY KEY (kind, pos)
) STRICT, WITHOUT ROWID;
CREATE INDEX known_id ON known (id);
