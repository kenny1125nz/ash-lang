use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::thread;

fn unique_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ash_llm_{}_{}_{}",
        name,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

struct CapturedRequest {
    path: String,
    headers: String,
    body: String,
}

fn read_request(stream: &mut std::net::TcpStream) -> CapturedRequest {
    let mut buffer = Vec::new();
    let mut temp = [0u8; 1024];
    let header_end;
    loop {
        let n = stream.read(&mut temp).unwrap();
        if n == 0 {
            panic!("connection closed before headers");
        }
        buffer.extend_from_slice(&temp[..n]);
        if let Some(pos) = find_bytes(&buffer, b"\r\n\r\n") {
            header_end = pos + 4;
            break;
        }
    }
    let head = String::from_utf8_lossy(&buffer[..header_end]).to_string();
    let mut lines = head.lines();
    let request_line = lines.next().unwrap_or("");
    let path = request_line.split_whitespace().nth(1).unwrap_or("").to_string();
    let mut content_length = 0usize;
    for line in lines {
        if let Some((key, value)) = line.split_once(':') {
            if key.eq_ignore_ascii_case("content-length") {
                content_length = value.trim().parse().unwrap_or(0);
            }
        }
    }
    while buffer.len() < header_end + content_length {
        let n = stream.read(&mut temp).unwrap();
        if n == 0 {
            break;
        }
        buffer.extend_from_slice(&temp[..n]);
    }
    let body = String::from_utf8_lossy(&buffer[header_end..header_end + content_length]).to_string();
    CapturedRequest { path, headers: head, body }
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn respond(stream: &mut std::net::TcpStream, content: &str) {
    let response_body = serde_json::json!({
        "choices": [{"message": {"role": "assistant", "content": content}}]
    })
    .to_string();
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        response_body.len(),
        response_body
    );
    stream.write_all(response.as_bytes()).unwrap();
}

#[test]
fn llm_definition_and_ask_check() {
    let source = r#"
llm fast {
  provider "openai"
  model "gpt-5-mini"
  think "low"
}

flow main() {
  print "{ask \"hello\" with fast -> text}"
  count = ask "count?" with fast model "gpt-5" think "high" -> number
  print "{count}"
}
"#;
    ash_next::check_source(source).expect("llm and ask should pass checks");
}

#[test]
fn ask_rejects_unknown_and_missing_llm() {
    let unknown = r#"
flow main() {
  print "{ask \"hello\" with nope -> text}"
}
"#;
    let diags = ash_next::check_source(unknown).unwrap_err();
    assert!(diags.iter().any(|d| d.code == "E_UNKNOWN_LLM"), "{diags:?}");

    let missing = r#"
flow main() {
  print "{ask \"hello\" -> text}"
}
"#;
    let diags = ash_next::check_source(missing).unwrap_err();
    assert!(diags.iter().any(|d| d.code == "E_ASK_MISSING_LLM"), "{diags:?}");

    let missing_provider = r#"
llm broken {
  model "gpt-5"
}
"#;
    let diags = ash_next::check_source(missing_provider).unwrap_err();
    assert!(
        diags.iter().any(|d| d.code == "E_LLM_MISSING_PROVIDER"),
        "{diags:?}"
    );
}

#[test]
fn ask_executes_openai_compatible_request_from_dotenv() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let mut captured = Vec::new();
        let replies = ["first-reply", "second-reply", "third-reply"];
        for reply in replies {
            let (mut stream, _) = listener.accept().unwrap();
            let request = read_request(&mut stream);
            respond(&mut stream, reply);
            captured.push(request);
        }
        captured
    });

    let dir = unique_dir("dotenv");
    let env_path = dir.join(".env");
    fs::write(
        &env_path,
        format!(
            "ASHTESTLLM_MODEL=env-model\nASHTESTLLM_BASE_URL=http://{addr}/v1\nASHTESTLLM_API_KEY=secret-token\nASHTESTLLM_API=openai-compatible\n"
        ),
    )
    .unwrap();
    let ash_path = dir.join("main.ash");
    fs::write(
        &ash_path,
        r#"
llm fast {
  provider "ashtestllm"
  model "block-model"
  think "low"
}

llm from-env {
  provider "ashtestllm"
}

flow main() {
  a = ask "first prompt" with fast -> text
  b = ask "second prompt" with from-env model "ask-model" think "high" -> text
  c = ask "third prompt" with from-env -> text
  print "{a}|{b}|{c}"
}
"#,
    )
    .unwrap();

    let report = ash_next::run_file(&ash_path).unwrap();
    assert!(report.failure.is_none(), "{:?}", report.failure);
    assert_eq!(report.stdout, vec!["first-reply|second-reply|third-reply"]);

    let captured = server.join().unwrap();
    assert_eq!(captured.len(), 3);
    assert_eq!(captured[0].path, "/v1/chat/completions");
    assert!(captured[0].headers.contains("authorization: Bearer secret-token")
        || captured[0].headers.contains("Authorization: Bearer secret-token"));
    let first: serde_json::Value = serde_json::from_str(&captured[0].body).unwrap();
    assert_eq!(first["model"], "block-model");
    assert_eq!(first["reasoning_effort"], "low");
    assert_eq!(first["messages"][0]["content"], "first prompt");

    let second: serde_json::Value = serde_json::from_str(&captured[1].body).unwrap();
    assert_eq!(second["model"], "ask-model");
    assert_eq!(second["reasoning_effort"], "high");
    assert_eq!(second["messages"][0]["content"], "second prompt");

    let third: serde_json::Value = serde_json::from_str(&captured[2].body).unwrap();
    assert_eq!(third["model"], "env-model");
    assert!(third.get("reasoning_effort").is_none());
    assert_eq!(third["messages"][0]["content"], "third prompt");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ask_parses_typed_response() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let _request = read_request(&mut stream);
        respond(&mut stream, "\"yes\"");
    });

    let dir = unique_dir("typed");
    fs::write(
        dir.join(".env"),
        format!("ASKTYPED_BASE_URL=http://{addr}/v1\nASKTYPED_API_KEY=k\n"),
    )
    .unwrap();
    let ash_path = dir.join("main.ash");
    fs::write(
        &ash_path,
        r#"
type Answer = "yes" | "no"

llm typed {
  provider "asktyped"
  model "model"
}

flow main() {
  answer = ask "ready?" with typed -> Answer
  print "answer={answer}"
}
"#,
    )
    .unwrap();

    let report = ash_next::run_file(&ash_path).unwrap();
    assert!(report.failure.is_none(), "{:?}", report.failure);
    assert_eq!(report.stdout, vec!["answer=yes"]);
    server.join().unwrap();
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ask_file_prompt_interpolates_scope() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let request = read_request(&mut stream);
        respond(&mut stream, "done");
        request
    });

    let dir = unique_dir("ask_file");
    fs::create_dir_all(dir.join("prompts")).unwrap();
    fs::write(
        dir.join("prompts").join("update.md"),
        "Write an update for {topic}.\nLiteral braces: {{json}.\n",
    )
    .unwrap();
    fs::write(
        dir.join(".env"),
        format!("ASKFILE_BASE_URL=http://{addr}/v1\nASKFILE_API_KEY=k\n"),
    )
    .unwrap();
    let ash_path = dir.join("main.ash");
    fs::write(
        &ash_path,
        r#"
input topic: text

llm writer {
  provider "askfile"
  model "model"
}

flow main() {
  update = ask @prompts/update.md with writer -> text
  print "{update}"
}
"#,
    )
    .unwrap();

    let mut inputs = serde_json::Map::new();
    inputs.insert("topic".to_string(), serde_json::json!("Ash"));
    let report = ash_next::run_file_with_inputs(&ash_path, &inputs).unwrap();
    assert!(report.failure.is_none(), "{:?}", report.failure);
    assert_eq!(report.stdout, vec!["done"]);

    let request = server.join().unwrap();
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    let content = body["messages"][0]["content"].as_str().unwrap();
    assert!(content.contains("Write an update for Ash."), "{content}");
    assert!(content.contains("Literal braces: {json}."), "{content}");
    let _ = fs::remove_dir_all(&dir);
}
