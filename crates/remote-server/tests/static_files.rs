//! Static files, SPA routes and path traversal.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use presenting_remote_server::static_files::*;

const HTML: &str = "text/html; charset=utf-8";
const PLAIN: &str = "text/plain; charset=utf-8";

#[test]
fn spa_serves_files_and_routes() {
  let dir = tempfile::tempdir().unwrap();
  let root = dir.path().join("remote-dist");
  std::fs::create_dir_all(root.join("assets")).unwrap();
  std::fs::write(root.join("index.html"), "SPA").unwrap();
  std::fs::write(root.join("assets").join("a b.JS"), "js").unwrap();
  std::fs::write(root.join("data.bin"), "bin").unwrap();
  std::fs::write(dir.path().join("secret.txt"), "secret").unwrap();

  for path in ["/", "/service", "/assets", "/assets/../index.html"] {
    let res = serve_static_asset(&root, path);
    assert_eq!((res.status, res.content_type), (200, HTML), "{path}");
    assert_eq!(res.cache_control, Some("no-cache"));
    assert_eq!(res.body, b"SPA");
  }
  let js = serve_static_asset(&root, "/assets/a%20b.JS");
  assert_eq!(js.status, 200);
  assert_eq!(js.content_type, "application/javascript; charset=utf-8");
  assert_eq!(js.cache_control, Some("public, max-age=300"));
  assert_eq!(js.body, b"js");
  assert_eq!(
    serve_static_asset(&root, "/data.bin").content_type,
    "application/octet-stream"
  );

  for (path, status, text) in [
    ("/missing.js", 404, "Not Found"),
    ("/%zz", 400, "Bad Request"),
    ("/%ff", 400, "Bad Request"),
    ("/%2e%2e%2fsecret.txt", 403, "Forbidden"),
    ("/..%5csecret.txt", 403, "Forbidden"),
    ("/C:/Windows/win.ini", 403, "Forbidden"),
  ] {
    let res = serve_static_asset(&root, path);
    assert_eq!((res.status, res.content_type), (status, PLAIN), "{path}");
    assert_eq!(res.body, text.as_bytes());
    assert_eq!(res.cache_control, None);
  }
}

#[test]
fn spa_missing_bundle_is_503() {
  let dir = tempfile::tempdir().unwrap();
  let res = serve_static_asset(dir.path(), "/");
  assert_eq!(res.status, 503);
  assert_eq!(
    res.body,
    b"Remote SPA bundle not built. Run npm run build:remote."
  );
}
