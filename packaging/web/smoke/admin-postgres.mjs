// Exercise the old and candidate binaries against one disposable PostgreSQL cluster.
// The test never uses an ambient application URL, signing key or remote database.
import { execFileSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import assert from "node:assert/strict";

export function scratch() {
  const dir = fs.mkdtempSync("/tmp/ododo-access-");
  const data = path.join(dir, "db");
  const env = { PATH: process.env.PATH, HOME: dir, PGHOST: dir, PGUSER: "fixture", PGDATABASE: "postgres" };
  const run = (cmd, ...args) => execFileSync(cmd, args, { env, cwd: dir, encoding: "utf8" }).trim();
  let started = false;
  function close() {
    if (started) run("pg_ctl", "-D", data, "-m", "fast", "-w", "stop");
    fs.rmSync(dir, { recursive: true, force: true });
  }
  try {
    run("initdb", "--locale=C", "-E", "UTF8", "-D", data, "-U", "fixture", "-A", "trust");
    run("pg_ctl", "-D", data, "-o", "-h '' -k " + dir, "-l", path.join(dir, "log"), "-w", "start");
    started = true;
    const database = {
      APA_KAN_DATABASE_URL: "postgresql://fixture@localhost/postgres?host=" + dir,
      APAKAN_CHAIN_ID: "ododo-access-test-v1",
    };
    const server = { ...database, ODODO_MANAGED_SCHEMA: "1", APA_KAN_ALLOW_FIRST_ADMIN: "0",
      APAKAN_OPERATOR_SEED: randomBytes(32).toString("hex") };
    function sql(query) { return run("psql", "-XAt", "-v", "ON_ERROR_STOP=1", "-c", query); }
    function migrate(bin, ...args) {
      execFileSync(path.join(bin, "ododo-migrate"), args, { env: database, cwd: dir, stdio: "pipe" });
    }
    function pin() {
      const owner = sql("SELECT encode(account_id,'hex') FROM account_roles WHERE role='admin'");
      assert.match(owner, /^[0-9a-f]{64}$/);
      server.APA_KAN_ADMIN_ACCOUNT = owner;
      assert.equal(sql("SELECT count(*) FROM ledger_streams WHERE stream_id='admin/roles'"), "0");
    }
    function head() {
      return sql("SELECT next_seq || '/' || head_hash FROM ledger_streams WHERE stream_id='admin/roles'");
    }
    return { server, migrate, pin, head, close, sql };
  } catch (error) {
    close();
    throw error;
  }
}
