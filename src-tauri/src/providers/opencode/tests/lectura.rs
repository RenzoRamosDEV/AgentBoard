use super::*;
use std::hint::black_box;
use std::time::Instant;

const STEP: i64 = 10_000;

fn synthetic(messages: i64, indexed: bool) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("opencode.db");
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TABLE session (id TEXT PRIMARY KEY, directory TEXT NOT NULL, parent_id TEXT,
                              time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL);
         CREATE TABLE message (id TEXT PRIMARY KEY, session_id TEXT NOT NULL,
                              time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL,
                              data TEXT NOT NULL);
         CREATE TABLE part (id TEXT PRIMARY KEY, message_id TEXT NOT NULL, session_id TEXT NOT NULL,
                            time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL,
                            data TEXT NOT NULL);
         CREATE TEMP TABLE groups (n INTEGER PRIMARY KEY, ts INTEGER NOT NULL);",
    )
    .unwrap();
    db.execute(
        "INSERT INTO groups
         WITH RECURSIVE seq(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM seq WHERE n < ?1)
         SELECT n, n * ?2 FROM seq",
        params![messages / 2, STEP],
    )
    .unwrap();
    db.execute_batch(
        r#"INSERT INTO session SELECT 's' || n, '/synthetic/' || n, NULL, ts, ts FROM groups;
           INSERT INTO message SELECT 'u' || n, 's' || n, ts + 1, ts + 1, '{"role":"user"}' FROM groups;
           INSERT INTO message SELECT 'a' || n, 's' || n, ts + 2, ts + 2,
               '{"role":"assistant","modelID":"big-pickle","tokens":{"input":10,"output":2,"reasoning":1}}'
               FROM groups;
           INSERT INTO part SELECT 'z' || n, 'u' || n, 's' || n, ts - 3000, ts - 3000,
               '{"type":"text","text":"fi"}' FROM groups;
           INSERT INTO part SELECT 'b' || n, 'u' || n, 's' || n, ts + 1, ts + 1,
               'invalid JSON' FROM groups;
           INSERT INTO part SELECT 'c' || n, 'u' || n, 's' || n, ts + 1, ts + 1,
               '{"type":"reasoning","text":"ignored"}' FROM groups;
           INSERT INTO part SELECT 'd' || n, 'u' || n, 's' || n, ts + 1, ts + 1,
               '{"type":"text","text":"x"}' FROM groups;
           INSERT INTO part SELECT 'e' || n, 'a' || n, 's' || n, ts + 3, ts + 3,
               '{"type":"tool","tool":"foo_bar_read","state":{"input":{"path":"demo"},"time":{"end":42}}}'
               FROM groups;"#,
    )
    .unwrap();
    if indexed {
        db.execute_batch(
            "CREATE INDEX part_message_idx ON part(message_id);
             CREATE INDEX part_updated_idx ON part(time_updated);
             CREATE INDEX message_updated_idx ON message(time_updated);
             CREATE INDEX session_updated_idx ON session(time_updated);",
        )
        .unwrap();
    }
    (dir, path)
}

fn read(path: &Path, since: i64) -> Result<(Vec<Record>, i64)> {
    read_db_with_servers(path, since, vec!["foo".into(), "foo_bar".into()])
}

fn session(group: i64) -> Record {
    Record::Session(SessionRec {
        id: format!("s{group}"),
        cwd: Some(format!("/synthetic/{group}")),
        git_branch: None,
        ts: group * STEP,
        is_subagent: false,
    })
}

fn golden(first_group: i64, last_group: i64) -> (Vec<Record>, i64) {
    let mut records: Vec<_> = (first_group..=last_group).map(session).collect();
    for group in first_group..=last_group {
        records.extend([
            session(group),
            Record::Turn(TurnRec {
                id: format!("u{group}"),
                session_id: format!("s{group}"),
                ts: group * STEP + 1,
                intent: Some("debug"),
            }),
            session(group),
            Record::Call(CallRec {
                message_id: format!("a{group}"),
                session_id: format!("s{group}"),
                ts: group * STEP + 2,
                model: "big-pickle".into(),
                input_tokens: 10,
                output_tokens: 3,
                reasoning_tokens: 1,
                ..CallRec::default()
            }),
        ]);
    }
    for group in first_group..=last_group {
        records.extend([
            Record::ToolUse(ToolUseRec {
                call_id: format!("e{group}"),
                message_id: format!("a{group}"),
                session_id: format!("s{group}"),
                ts: group * STEP + 3,
                tool: "mcp__foo_bar__read".into(),
                target: Some("demo".into()),
                detail: None,
            }),
            Record::ToolResult {
                call_id: format!("e{group}"),
                ts: 42,
                is_error: false,
                agent_id: None,
            },
        ]);
    }
    (records, last_group * STEP + 3)
}

#[test]
fn conserva_la_salida_completa_e_incremental_con_y_sin_indices() {
    for indexed in [false, true] {
        for messages in [200, 5_000] {
            let (_dir, path) = synthetic(messages, indexed);
            let last = messages / 2;
            assert_eq!(read(&path, 0).unwrap(), golden(1, last));
            assert_eq!(
                read(&path, (last - 1) * STEP + 3).unwrap(),
                golden(last - 1, last)
            );
        }
    }
}

#[test]
fn omite_sesiones_antiguas_ajenas_a_la_lectura_incremental() {
    let (_dir, path) = synthetic(4, false);
    let db = Connection::open(&path).unwrap();
    db.execute("UPDATE session SET directory = X'00' WHERE id = 's1'", [])
        .unwrap();
    assert_eq!(read(&path, 2 * STEP + 3).unwrap(), golden(2, 2));
    assert_eq!(
        OpenCode::default()
            .db_inventory(&path)
            .unwrap()
            .unwrap()
            .sessions,
        ["s1".into(), "s2".into()].into()
    );
}

#[test]
fn conserva_el_solape_y_el_cursor_con_cambios_independientes() {
    let (_dir, path) = synthetic(2, false);
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        r#"UPDATE session SET time_created = 47000, time_updated = 47000;
           INSERT INTO session VALUES ('child', '/child', 's1', 48000, 48000);
           INSERT INTO session VALUES ('new', '/new', NULL, 48001, 48001);
           INSERT INTO message VALUES ('at_cutoff', 's1', 48000, 48000, '{"role":"user"}');
           INSERT INTO message VALUES ('child_user', 'child', 48000, 48001, '{"role":"user"}');
           INSERT INTO message VALUES ('no_text', 's1', 48001, 48001, '{"role":"user"}');
           INSERT INTO message VALUES ('orphan', 'missing', 48002, 50001, '{"role":"user"}');
           INSERT INTO part VALUES ('boundary', 'u1', 's1', 48000, 48000, '{"type":"tool","tool":"edit"}');
           INSERT INTO part VALUES ('updated', 'a1', 's1', 10003, 52000, '{"type":"tool","tool":"edit"}');
           INSERT INTO part VALUES ('invalid', 'a1', 's1', 10004, 53000, 'invalid JSON');"#,
    )
    .unwrap();
    let (records, cursor) = read(&path, 50_000).unwrap();
    assert_eq!(cursor, 53_000);
    assert_eq!(
        records,
        [
            Record::Session(SessionRec {
                id: "new".into(),
                cwd: Some("/new".into()),
                git_branch: None,
                ts: 48_001,
                is_subagent: false,
            }),
            Record::Session(SessionRec {
                id: "child".into(),
                cwd: Some("/child".into()),
                git_branch: None,
                ts: 48_000,
                is_subagent: true,
            }),
            Record::Session(SessionRec {
                id: "s1".into(),
                cwd: Some("/synthetic/1".into()),
                git_branch: None,
                ts: 47_000,
                is_subagent: false,
            }),
            Record::Turn(TurnRec {
                id: "no_text".into(),
                session_id: "s1".into(),
                ts: 48_001,
                intent: None,
            }),
            Record::ToolUse(ToolUseRec {
                call_id: "updated".into(),
                message_id: "a1".into(),
                session_id: "s1".into(),
                ts: 10_003,
                tool: "Edit".into(),
                target: None,
                detail: None,
            }),
        ]
    );
    db.execute("DELETE FROM part WHERE time_updated > 50001", [])
        .unwrap();
    assert_eq!(read(&path, 50_000).unwrap().1, 50_001);
}

#[test]
fn usa_la_misma_instantanea_si_el_escritor_confirma_cambios_en_wal() {
    let (_dir, path) = synthetic(2, false);
    let writer = Connection::open(&path).unwrap();
    writer.pragma_update(None, "journal_mode", "WAL").unwrap();
    let mut reader = open_read_only(&path).unwrap();
    let snapshot = reader.transaction().unwrap();
    // La primera consulta fija la instantánea de una transacción diferida.
    snapshot
        .query_row("SELECT COUNT(*) FROM session", [], |row| {
            row.get::<_, i64>(0)
        })
        .unwrap();
    writer
        .execute(
            "UPDATE part SET data = '{}', time_updated = 20000 WHERE id = 'e1'",
            [],
        )
        .unwrap();
    let servers = ["foo_bar".into(), "foo".into()];
    assert_eq!(read_records(&snapshot, 0, &servers).unwrap(), golden(1, 1));
    assert_eq!(read(&path, 0).unwrap().1, 20_000);
}

/// cargo test --locked --lib mide_lecturas_sinteticas -- --ignored --nocapture
#[test]
#[ignore = "benchmark manual con bases sintéticas"]
fn mide_lecturas_sinteticas() {
    for indexed in [false, true] {
        for messages in [200, 5_000] {
            let (_dir, path) = synthetic(messages, indexed);
            for (name, since) in [
                ("completa", 0),
                ("incremental", (messages / 2 - 1) * STEP + 3),
            ] {
                black_box(read(&path, since).unwrap());
                let mut samples: Vec<_> = (0..21)
                    .map(|_| {
                        let start = Instant::now();
                        let result = read(&path, since).unwrap();
                        let elapsed = start.elapsed();
                        black_box(result);
                        elapsed
                    })
                    .collect();
                samples.sort_unstable();
                println!(
                    "{messages:>5} mensajes, índices={indexed:<5}, {name:<11}: {:>9.3} ms",
                    samples[samples.len() / 2].as_secs_f64() * 1_000.0
                );
            }
        }
    }
}
