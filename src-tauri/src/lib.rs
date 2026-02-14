use std::io::Write;
use uuid::Uuid;
use tauri::Manager;

pub fn run() {
  let data_dir = get_data_dir();
  start_http_server(data_dir);
  
  tauri::Builder::default()
    .setup(|app| {
      #[cfg(debug_assertions)]
      {
        let window = app.get_webview_window("main").unwrap();
        window.open_devtools();
      }
      Ok(())
    })
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}

fn start_http_server(data_dir: std::path::PathBuf) {
  eprintln!("Starting HTTP server with data_dir: {:?}", data_dir);
  std::thread::spawn(move || {
    let exe_path = match std::env::current_exe() {
      Ok(path) => path,
      Err(_) => {
        eprintln!("Failed to get executable path");
        return;
      }
    };
    
    let exe_dir = match exe_path.parent() {
      Some(dir) => dir,
      None => {
        eprintln!("Failed to get executable directory");
        return;
      }
    };
    
    let dist_dir = exe_dir.join("_up_").join("dist");
    
    if dist_dir.exists() {
      eprintln!("Using dist directory: {:?}", dist_dir);
      serve_http_server(&dist_dir, data_dir);
    } else {
      eprintln!("Warning: _up_/dist directory not found: {:?}", dist_dir);
      eprintln!("HTTP server will not be started");
    }
  });
}

fn serve_http_server(dist_dir: &std::path::PathBuf, data_dir: std::path::PathBuf) {
  let server = match tiny_http::Server::http("0.0.0.0:4174") {
    Ok(s) => s,
    Err(e) => {
      eprintln!("Failed to start HTTP server: {}", e);
      return;
    }
  };
  
  println!("HTTP server listening on http://0.0.0.0:4174");
  println!("Serving files from: {:?}", dist_dir);
  
  let log_path = std::env::current_dir().unwrap_or_else(|_| dist_dir.clone()).join("http_server.log");
  let mut log_writer = std::fs::File::create(&log_path)
    .ok()
    .map(|f| std::io::BufWriter::new(f));
  
  if log_writer.is_some() {
    eprintln!("Log file created at: {:?}", log_path);
  } else {
    eprintln!("Failed to create log file at: {:?}", log_path);
  }
  
  for request in server.incoming_requests() {
    let url = request.url().to_string();
    let method = request.method().to_string();
    
    let mut url_debug = format!("URL: '{}', Length: {}, Bytes: {:?}, Chars: ", 
      url, url.len(), url.as_bytes());
    for (i, c) in url.chars().enumerate() {
      if i < 50 {
        url_debug.push_str(&format!("{}[{}] ", c, c as u32));
      }
    }
    
    let log_msg = format!("Request received:\n  Method: {}\n  {}\n  Starts with /api/: {}\n", 
      method, url_debug, url.starts_with("/api/"));
    eprintln!("{}", log_msg);
    if let Some(writer) = &mut log_writer {
      let _ = writer.write_all(log_msg.as_bytes());
      let _ = writer.flush();
    }
    
    if url.starts_with("/api/") {
      eprintln!("Detected API request");
      if let Some(writer) = &mut log_writer {
        let _ = writer.write_all(b"Detected API request\n");
        let _ = writer.flush();
      }
      handle_api_request(request, &url, &method, data_dir.clone());
      continue;
    }
    
    eprintln!("Serving static file: {}", url);
    if let Some(writer) = &mut log_writer {
      let _ = writer.write_all(format!("Serving static file: {}\n", url).as_bytes());
      let _ = writer.flush();
    }
    let path = if url == "/" || url == "" {
      "index.html"
    } else {
      &url[1..]
    };
    
    let file_path = dist_dir.join(path);
    let content = if file_path.exists() {
      std::fs::read(&file_path).ok()
    } else {
      None
    };
    
    let response = match content {
      Some(data) => {
        let mime_type = get_mime_type(path);
        tiny_http::Response::from_data(data)
          .with_header(tiny_http::Header::from_bytes(&b"Content-Type"[..], mime_type.as_bytes()).unwrap())
          .with_header(tiny_http::Header::from_bytes(&b"Access-Control-Allow-Origin"[..], b"*").unwrap())
      }
      None => {
        let index_data = std::fs::read(dist_dir.join("index.html")).unwrap_or_default();
        tiny_http::Response::from_data(index_data)
          .with_header(tiny_http::Header::from_bytes(&b"Content-Type"[..], b"text/html").unwrap())
          .with_header(tiny_http::Header::from_bytes(&b"Access-Control-Allow-Origin"[..], b"*").unwrap())
          .with_status_code(404)
      }
    };
    
    let _ = request.respond(response);
  }
}

fn handle_api_request(mut request: tiny_http::Request, url: &str, method: &str, data_dir: std::path::PathBuf) {
  println!("API request: {} {} (data_dir: {:?})", method, url, data_dir);
  println!("URL: '{}', Length: {}, Bytes: {:?}", url, url.len(), url.as_bytes());
  println!("URL starts with '/api/image/': {}", url.starts_with("/api/image/"));
  println!("URL starts with '/api/': {}", url.starts_with("/api/"));
  
  if method == "OPTIONS" {
    let response = tiny_http::Response::from_string("")
      .with_header(tiny_http::Header::from_bytes(&b"Access-Control-Allow-Origin"[..], b"*").unwrap())
      .with_header(tiny_http::Header::from_bytes(&b"Access-Control-Allow-Methods"[..], b"GET, POST, OPTIONS").unwrap())
      .with_header(tiny_http::Header::from_bytes(&b"Access-Control-Allow-Headers"[..], b"Content-Type").unwrap())
      .with_status_code(200);
    let _ = request.respond(response);
    return;
  }
  
  let response = if url.starts_with("/api/image/") {
    eprintln!("Handling image request: {}", url);
    let image_id = url.trim_start_matches("/api/image/").trim_end_matches("/");
    eprintln!("Image ID: '{}", image_id);
    if !image_id.is_empty() {
      let images_dir = data_dir.join("images");
      let file_path = images_dir.join(format!("{}.png", image_id));
      
      if file_path.exists() {
        match std::fs::read(&file_path) {
          Ok(data) => {
            eprintln!("Image found: {:?}", file_path);
            tiny_http::Response::from_data(data)
              .with_header(tiny_http::Header::from_bytes(&b"Content-Type"[..], b"image/png").unwrap())
              .with_header(tiny_http::Header::from_bytes(&b"Access-Control-Allow-Origin"[..], b"*").unwrap())
              .with_status_code(200)
          }
          Err(e) => {
            eprintln!("Failed to read image: {}", e);
            json_error("Failed to read image")
          }
        }
      } else {
        eprintln!("Image not found: {:?}", file_path);
        json_error("Image not found")
      }
    } else {
      json_error("Invalid image ID")
    }
  } else {
    match url {
      "/api/tag_library" => {
        eprintln!("Handling tag_library request");
        if method == "GET" {
          let file_path = data_dir.join("tag_library.json");
          eprintln!("Reading file: {:?}", file_path);
          if file_path.exists() {
            match std::fs::read_to_string(&file_path) {
              Ok(content) => {
                eprintln!("File content loaded successfully");
                json_response(&content)
              }
              Err(e) => {
                eprintln!("Failed to read file: {}", e);
                json_error("Failed to read file")
              }
            }
          } else {
            eprintln!("File does not exist, returning empty object");
            json_response("{}")
          }
        } else if method == "POST" {
          match read_request_body(&mut request) {
            Ok(content) => {
              let file_path = data_dir.join("tag_library.json");
              match std::fs::write(&file_path, content) {
                Ok(_) => json_response(r#"{"success":true}"#),
                Err(_) => json_error("Failed to write file")
              }
            }
            Err(_) => json_error("Failed to read request body")
          }
        } else {
          json_error("Method not allowed")
        }
      }
      "/api/character_cards" => {
        eprintln!("Handling character_cards request");
        if method == "GET" {
          let file_path = data_dir.join("character_cards.json");
          if file_path.exists() {
            match std::fs::read_to_string(&file_path) {
              Ok(content) => json_response(&content),
              Err(_) => json_error("Failed to read file")
            }
          } else {
            json_response("[]")
          }
        } else if method == "POST" {
          eprintln!("Processing POST request for character_cards");
          match read_request_body(&mut request) {
            Ok(content) => {
              eprintln!("Request body received, length: {}", content.len());
              let file_path = data_dir.join("character_cards.json");
              eprintln!("Writing to file: {:?}", file_path);
              match std::fs::write(&file_path, content) {
                Ok(_) => {
                  eprintln!("File written successfully");
                  json_response(r#"{"success":true}"#)
                },
                Err(e) => {
                  eprintln!("Failed to write file: {}", e);
                  json_error("Failed to write file")
                }
              }
            }
            Err(e) => {
              eprintln!("Failed to read request body: {}", e);
              json_error("Failed to read request body")
            }
          }
        } else {
          json_error("Method not allowed")
        }
      }
      "/api/categories" => {
        eprintln!("Handling categories request");
        if method == "GET" {
          let file_path = data_dir.join("categories.json");
          if file_path.exists() {
            match std::fs::read_to_string(&file_path) {
              Ok(content) => json_response(&content),
              Err(_) => json_error("Failed to read file")
            }
          } else {
            json_response("[]")
          }
        } else if method == "POST" {
          eprintln!("Processing POST request for categories");
          match read_request_body(&mut request) {
            Ok(content) => {
              eprintln!("Request body received, length: {}", content.len());
              let file_path = data_dir.join("categories.json");
              eprintln!("Writing to file: {:?}", file_path);
              match std::fs::write(&file_path, content) {
                Ok(_) => {
                  eprintln!("File written successfully");
                  json_response(r#"{"success":true}"#)
                },
                Err(e) => {
                  eprintln!("Failed to write file: {}", e);
                  json_error("Failed to write file")
                }
              }
            }
            Err(e) => {
              eprintln!("Failed to read request body: {}", e);
              json_error("Failed to read request body")
            }
          }
        } else {
          json_error("Method not allowed")
        }
      }
      "/api/tags" => {
        eprintln!("Handling tags request");
        if method == "GET" {
          let file_path = data_dir.join("tags.json");
          eprintln!("Reading tags from: {:?}", file_path);
          if file_path.exists() {
            match std::fs::read_to_string(&file_path) {
              Ok(content) => {
                eprintln!("Tags loaded successfully");
                json_response(&content)
              }
              Err(e) => {
                eprintln!("Failed to read tags: {}", e);
                json_error("Failed to read file")
              }
            }
          } else {
            eprintln!("Tags file does not exist, returning default");
            json_response(r#"{"person":[],"nonPerson":[],"character":[],"lora":[],"action":[]}"#)
          }
        } else if method == "POST" {
          eprintln!("Processing POST request for tags");
          match read_request_body(&mut request) {
            Ok(content) => {
              eprintln!("Request body received, length: {}", content.len());
              let file_path = data_dir.join("tags.json");
              eprintln!("Writing to file: {:?}", file_path);
              match std::fs::write(&file_path, content) {
                Ok(_) => {
                  eprintln!("File written successfully");
                  json_response(r#"{"success":true}"#)
                },
                Err(e) => {
                  eprintln!("Failed to write file: {}", e);
                  json_error("Failed to write file")
                }
              }
            }
            Err(e) => {
              eprintln!("Failed to read request body: {}", e);
              json_error("Failed to read request body")
            }
          }
        } else {
          json_error("Method not allowed")
        }
      }
      "/api/upload" => {
        eprintln!("Handling upload request");
        if method == "POST" {
          let images_dir = data_dir.join("images");
          if let Err(e) = std::fs::create_dir_all(&images_dir) {
            eprintln!("Failed to create images directory: {}", e);
            json_error("Failed to create images directory")
          } else {
            let image_id = uuid::Uuid::new_v4().to_string();
            let file_path = images_dir.join(format!("{}.png", image_id));
            
            let mut body = Vec::new();
            let mut reader = request.as_reader();
            match std::io::Read::read_to_end(&mut reader, &mut body) {
              Ok(_) => {
                match std::fs::write(&file_path, &body) {
                  Ok(_) => {
                    eprintln!("Image saved successfully: {:?}", file_path);
                    let response_json = format!(r#"{{"success":true,"image_id":"{}"}}"#, image_id);
                    tiny_http::Response::from_string(response_json)
                      .with_header(tiny_http::Header::from_bytes(&b"Content-Type"[..], b"application/json").unwrap())
                      .with_header(tiny_http::Header::from_bytes(&b"Access-Control-Allow-Origin"[..], b"*").unwrap())
                      .with_status_code(200)
                  }
                  Err(e) => {
                    eprintln!("Failed to write image file: {}", e);
                    json_error("Failed to write image file")
                  }
                }
              }
              Err(e) => {
                eprintln!("Failed to read request body: {}", e);
                json_error("Failed to read request body")
              }
            }
          }
        } else {
          json_error("Method not allowed")
        }
      }
      _ => {
        eprintln!("Unknown API endpoint: {}", url);
        json_error("API endpoint not found")
      }
    }
  };
  
  eprintln!("Sending response");
  let _ = request.respond(response);
}

fn read_request_body(request: &mut tiny_http::Request) -> Result<String, Box<dyn std::error::Error>> {
  let mut body = String::new();
  let mut reader = request.as_reader();
  std::io::Read::read_to_string(&mut reader, &mut body)?;
  Ok(body)
}

fn json_error(message: &str) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
  let error_json = format!(r#"{{"error":"{}"}}"#, message);
  tiny_http::Response::from_string(error_json)
    .with_header(tiny_http::Header::from_bytes(&b"Content-Type"[..], b"application/json").unwrap())
    .with_header(tiny_http::Header::from_bytes(&b"Access-Control-Allow-Origin"[..], b"*").unwrap())
    .with_status_code(500)
}

fn json_response(content: &str) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
  tiny_http::Response::from_string(content.to_string())
    .with_header(tiny_http::Header::from_bytes(&b"Content-Type"[..], b"application/json").unwrap())
    .with_header(tiny_http::Header::from_bytes(&b"Access-Control-Allow-Origin"[..], b"*").unwrap())
    .with_status_code(200)
}

fn get_mime_type(path: &str) -> String {
  if path.ends_with(".html") {
    "text/html".to_string()
  } else if path.ends_with(".css") {
    "text/css".to_string()
  } else if path.ends_with(".js") {
    "application/javascript".to_string()
  } else if path.ends_with(".json") {
    "application/json".to_string()
  } else if path.ends_with(".png") {
    "image/png".to_string()
  } else if path.ends_with(".jpg") || path.ends_with(".jpeg") {
    "image/jpeg".to_string()
  } else if path.ends_with(".svg") {
    "image/svg+xml".to_string()
  } else if path.ends_with(".ico") {
    "image/x-icon".to_string()
  } else {
    "application/octet-stream".to_string()
  }
}

fn get_data_dir() -> std::path::PathBuf {
  #[cfg(windows)]
  {
    if let Ok(app_data) = std::env::var("APPDATA") {
      let data_dir = std::path::PathBuf::from(app_data).join("tauri-prompt-card");
      if let Err(e) = std::fs::create_dir_all(&data_dir) {
        eprintln!("Failed to create data directory: {}", e);
      }
      return data_dir;
    }
  }
  
  let exe_path = match std::env::current_exe() {
    Ok(path) => path,
    Err(_) => {
      let cwd = std::env::current_dir().unwrap_or_default();
      return cwd.join("data");
    }
  };
  
  let exe_dir = match exe_path.parent() {
    Some(dir) => dir,
    None => {
      let cwd = std::env::current_dir().unwrap_or_default();
      return cwd.join("data");
    }
  };
  
  let mut data_dir = exe_dir.join("data");
  
  if !data_dir.exists() {
    let mut current = exe_dir.to_path_buf();
    for _ in 0..5 {
      if let Some(parent) = current.parent() {
        current = parent.to_path_buf();
        let test_data = current.join("data");
        if test_data.exists() {
          data_dir = test_data;
          break;
        }
      }
    }
  }
  
  if let Err(e) = std::fs::create_dir_all(&data_dir) {
    eprintln!("Failed to create data directory: {}", e);
  }
  
  println!("Data directory: {:?}", data_dir);
  data_dir
}

#[tauri::command]
fn load_tag_library() -> Result<serde_json::Value, String> {
  let data_dir = get_data_dir();
  let file_path = data_dir.join("tag_library.json");
  
  if file_path.exists() {
    let content = std::fs::read_to_string(&file_path)
      .map_err(|e| format!("Failed to read file: {}", e))?;
    serde_json::from_str(&content)
      .map_err(|e| format!("Failed to parse JSON: {}", e))
  } else {
    Ok(serde_json::json!({}))
  }
}

#[tauri::command]
fn save_tag_library(library: serde_json::Value) -> Result<(), String> {
  let data_dir = get_data_dir();
  let file_path = data_dir.join("tag_library.json");
  
  let content = serde_json::to_string_pretty(&library)
    .map_err(|e| format!("Failed to serialize JSON: {}", e))?;
  
  std::fs::write(&file_path, content)
    .map_err(|e| format!("Failed to write file: {}", e))?;
  
  Ok(())
}

#[tauri::command]
fn load_character_cards() -> Result<Vec<serde_json::Value>, String> {
  let data_dir = get_data_dir();
  let file_path = data_dir.join("character_cards.json");
  
  if file_path.exists() {
    let content = std::fs::read_to_string(&file_path)
      .map_err(|e| format!("Failed to read file: {}", e))?;
    serde_json::from_str(&content)
      .map_err(|e| format!("Failed to parse JSON: {}", e))
  } else {
    Ok(vec![])
  }
}

#[tauri::command]
fn save_character_cards(cards: Vec<serde_json::Value>) -> Result<(), String> {
  let data_dir = get_data_dir();
  let file_path = data_dir.join("character_cards.json");
  
  let content = serde_json::to_string_pretty(&cards)
    .map_err(|e| format!("Failed to serialize JSON: {}", e))?;
  
  std::fs::write(&file_path, content)
    .map_err(|e| format!("Failed to write file: {}", e))?;
  
  Ok(())
}

#[tauri::command]
fn load_tags() -> Result<serde_json::Value, String> {
  let data_dir = get_data_dir();
  let file_path = data_dir.join("tags.json");
  
  if file_path.exists() {
    let content = std::fs::read_to_string(&file_path)
      .map_err(|e| format!("Failed to read file: {}", e))?;
    serde_json::from_str(&content)
      .map_err(|e| format!("Failed to parse JSON: {}", e))
  } else {
    Ok(serde_json::json!({
      "person": [],
      "nonPerson": [],
      "character": [],
      "lora": [],
      "action": []
    }))
  }
}

#[tauri::command]
fn save_tags(tags: serde_json::Value) -> Result<(), String> {
  let data_dir = get_data_dir();
  let file_path = data_dir.join("tags.json");
  
  let content = serde_json::to_string_pretty(&tags)
    .map_err(|e| format!("Failed to serialize JSON: {}", e))?;
  
  std::fs::write(&file_path, content)
    .map_err(|e| format!("Failed to write file: {}", e))?;
  
  Ok(())
}
