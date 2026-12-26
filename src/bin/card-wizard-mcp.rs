use card_wizard_studio::{Call, MAX, call_live};
use serde_json::{Value, json};
use std::io::{self, BufRead, Read, Write};

use card_wizard_studio::{Headless, catalog::tools};
fn error(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}
fn respond_in(req: Value, headless: &mut Option<Headless>) -> Option<Value> {
    let id = req.get("id").cloned().unwrap_or(Value::Null);
    if req["jsonrpc"] != "2.0" || !req["method"].is_string() {
        return Some(error(id, -32600, "Invalid Request"));
    }
    req.get("id")?;
    let params = &req["params"];
    let result = match req["method"].as_str()? {
        "initialize" => {
            let v = params["protocolVersion"]
                .as_str()
                .filter(|v| {
                    matches!(
                        *v,
                        "2024-11-05" | "2025-03-26" | "2025-06-18" | "2025-11-25"
                    )
                })
                .unwrap_or("2025-11-25");
            json!({"protocolVersion":v,"capabilities":{"tools":{}},"serverInfo":{"name":"card-wizard","version":env!("CARGO_PKG_VERSION")},"instructions":"Read get_project first. Refresh after revision conflicts. Use relative paths in the exchange folder. Save explicitly. Layer indexes are zero-based, bottom first."})
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools":tools()}),
        "tools/call" => {
            let Some(name) = params["name"].as_str() else {
                return Some(error(id, -32602, "Missing tool name"));
            };
            if !tools().as_array()?.iter().any(|t| t["name"] == name) {
                return Some(error(id, -32602, "Unknown tool"));
            }
            let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
            let call = Call {
                name: name.into(),
                arguments,
            };
            let response = match headless {
                Some(h) => h.call(call),
                None => call_live(call),
            };
            match response {
                Ok(mut value) => {
                    let image = value.as_object_mut()?.remove("_png");
                    let mut content = vec![json!({"type":"text","text":value.to_string()})];
                    if let Some(data) = image {
                        content.push(json!({"type":"image","mimeType":"image/png","data":data}));
                    }
                    json!({"content":content,"isError":false})
                }
                Err(e) => json!({"content":[{"type":"text","text":e}],"isError":true}),
            }
        }
        _ => return Some(error(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}
fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let mut headless = match args.next() {
        None => None,
        Some(mode) if mode == "--headless" => Some(Headless::new(
            args.next()
                .ok_or_else(|| io::Error::other("Provide a folder after --headless"))?
                .into(),
        )?),
        _ => {
            return Err(io::Error::other(
                "Usage: card-wizard-mcp [--headless FOLDER]",
            ));
        }
    };
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    loop {
        let mut line = vec![];
        if input
            .by_ref()
            .take(MAX as u64 + 1)
            .read_until(b'\n', &mut line)?
            == 0
        {
            break;
        }
        let response = if line.len() > MAX {
            if !line.ends_with(b"\n") {
                input.skip_until(b'\n')?;
            }
            Some(error(Value::Null, -32600, "Request exceeds 1 MiB"))
        } else {
            match serde_json::from_slice(&line) {
                Ok(req) => respond_in(req, &mut headless),
                Err(_) => Some(error(Value::Null, -32700, "Parse error")),
            }
        };
        if let Some(v) = response {
            writeln!(output, "{v}")?;
            output.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn respond(req: Value) -> Option<Value> {
        respond_in(req, &mut None)
    }
    #[test]
    fn handshake_and_discovery_do_not_need_a_gui() {
        let init=respond(json!({"jsonrpc":"2.0","id":"hello","method":"initialize","params":{"protocolVersion":"2025-06-18"}})).unwrap();
        assert_eq!(init["id"], "hello");
        assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
        assert!(respond(json!({"jsonrpc":"2.0","method":"notifications/initialized"})).is_none());
        let list = respond(json!({"jsonrpc":"2.0","id":2,"method":"tools/list"})).unwrap();
        assert!(list["result"]["tools"].as_array().unwrap().len() >= 40);
        assert!(
            respond(
                json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"delete"}})
            )
            .unwrap()["error"]
                .is_object()
        );
    }
}
