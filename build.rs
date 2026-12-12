fn load_dotenv_to_rustc() {
    println!("cargo:rerun-if-changed=.env");
    println!("cargo:rerun-if-env-changed=VITE_SUPABASE_URL");
    println!("cargo:rerun-if-env-changed=VITE_SUPABASE_PUBLISHABLE_KEY");

    if let Ok(content) = std::fs::read_to_string(".env") {
        for raw in content.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let key = k.trim();
                if key == "VITE_SUPABASE_URL" || key == "VITE_SUPABASE_PUBLISHABLE_KEY" {
                    let val = v.trim().trim_matches('"').trim_matches('\'');
                    if std::env::var(key).is_err() && !val.is_empty() {
                        println!("cargo:rustc-env={key}={val}");
                    }
                }
            }
        }
    }
}

fn main() {
    load_dotenv_to_rustc();
    println!("cargo:rerun-if-changed=assets/icon.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "Aether Music");
        res.set("FileDescription", "Aether Music — Native Rust Music Streaming");
        let _ = res.compile();
    }
}
