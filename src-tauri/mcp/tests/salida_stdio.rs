//! El servidor MCP solo escribe JSON-RPC en stdout; las trazas y avisos van a stderr.

use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};

fn run_mcp(log: &str, requests: &[&str]) -> (String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_agentboard-mcp"))
        .arg("--isolated")
        .env("AGENTBOARD_LOG", log)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("arranca agentboard-mcp");
    let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"0"}}}"#;
    let mut stdin = child.stdin.take().expect("stdin");
    writeln!(stdin, "{init}").expect("escribe initialize");
    for request in requests {
        writeln!(stdin, "{request}").expect("escribe la petición");
    }
    drop(stdin);
    let out = child.wait_with_output().expect("salida del MCP");
    assert!(out.status.success(), "estado de salida: {}", out.status);
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn replies(stdout: &str, expected: usize) -> Vec<Value> {
    let lines: Vec<&str> = stdout.lines().filter(|l| !l.trim().is_empty()).collect();
    assert_eq!(lines.len(), expected, "respuestas JSON-RPC: {stdout}");
    let replies: Vec<Value> = lines
        .into_iter()
        .map(|line| {
            let reply: Value = serde_json::from_str(line).expect("cada línea de stdout es JSON");
            assert_eq!(reply["jsonrpc"], "2.0", "{line}");
            reply
        })
        .collect();
    assert!(replies[0]["result"]["instructions"]
        .as_str()
        .is_some_and(|instructions| instructions.starts_with("Modo aislado.")));
    replies
}

#[test]
fn aviso_de_variable_invalida_sale_por_stderr_y_no_por_stdout() {
    let (stdout, stderr) = run_mcp("agentboard_lib=nivel_raro", &[]);
    replies(&stdout, 1);
    assert!(stderr.contains("AGENTBOARD_LOG"), "stderr: {stderr}");
}

#[test]
fn con_debug_initialize_responde_sin_escanear_el_historial() {
    let (stdout, stderr) = run_mcp("debug", &[]);
    replies(&stdout, 1);
    assert!(!stderr.contains("scan_all"), "stderr: {stderr}");
}

#[test]
fn el_modo_aislado_consulta_sin_abrir_datos_del_perfil() {
    // Comprueba el modo en el binario antes de enviar peticiones que inicien un escaneo.
    let (stdout, _) = run_mcp("debug", &[]);
    replies(&stdout, 1);

    let (stdout, stderr) = run_mcp(
        "debug",
        &[
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"get_data_info"}}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"get_prices"}}"#,
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"get_git_overview"}}"#,
        ],
    );
    let responses = replies(&stdout, 4);
    let content = |index: usize| {
        serde_json::from_str::<Value>(
            responses[index]["result"]["content"][0]["text"]
                .as_str()
                .unwrap(),
        )
        .expect("la herramienta devuelve datos JSON")
    };
    let info = content(1);
    assert_eq!(info["calls"], 0);
    assert_eq!(info["watchedFiles"], 0);
    assert!(info["lastScanCompletedAt"].is_i64());
    assert_eq!(content(2)["catalog"], "snapshot");
    assert_eq!(responses[3]["result"]["isError"], true);
    assert!(responses[3]["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("Conecta tu cuenta de GitHub"));
    assert!(stderr.contains("scan_all"), "stderr: {stderr}");
    assert!(stderr.contains("time.busy"), "stderr: {stderr}");
}
