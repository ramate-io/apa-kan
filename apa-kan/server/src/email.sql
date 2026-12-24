PRAGMA secure_delete = ON;
CREATE TABLE IF NOT EXISTS contacts (
  reference TEXT PRIMARY KEY, account TEXT NOT NULL, address TEXT NOT NULL,
  due INTEGER, notice TEXT
);
CREATE INDEX IF NOT EXISTS contacts_address ON contacts(address);
CREATE TABLE IF NOT EXISTS requests (
  id TEXT PRIMARY KEY, created INTEGER NOT NULL, peer TEXT NOT NULL,
  address TEXT NOT NULL, vk BLOB NOT NULL, owner TEXT, head TEXT,
  mac BLOB NOT NULL, attempts INTEGER NOT NULL DEFAULT 0,
  delivered INTEGER NOT NULL DEFAULT 0, verified INTEGER NOT NULL DEFAULT 0,
  spent INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS requests_created ON requests(created);
CREATE INDEX IF NOT EXISTS requests_address ON requests(address);
CREATE TABLE IF NOT EXISTS candidates (
  request TEXT REFERENCES requests(id) ON DELETE CASCADE,
  reference TEXT REFERENCES contacts(reference) ON DELETE CASCADE,
  PRIMARY KEY (request, reference)
);
