#![allow(clippy::unwrap_used)]

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use tower::ServiceExt;

use super::*;
use crate::access::{Access, Guard, Routes};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nimage";

/// Garde les fichiers de l'élément 1, seul élément existant.
#[derive(Default)]
struct Memory(Mutex<Option<File>>);

#[async_trait]
impl FileStore for Memory {
    async fn describe(&self, _: Vec<i64>) -> Result<HashMap<i64, FileInfo>> {
        let file = self.0.lock().unwrap().clone();
        Ok(file.map(|file| (1, file.info)).into_iter().collect())
    }

    async fn read(&self, item: i64) -> Result<Option<File>> {
        let file = self.0.lock().unwrap().clone();
        Ok(file.filter(|_| item == 1))
    }

    async fn write(&self, item: i64, file: File) -> Result<bool> {
        if item == 1 {
            *self.0.lock().unwrap() = Some(file);
        }
        Ok(item == 1)
    }

    async fn remove(&self, item: i64) -> Result<bool> {
        Ok(item == 1 && self.0.lock().unwrap().take().is_some())
    }
}

fn store(state: &Arc<Memory>) -> &dyn FileStore {
    state.as_ref()
}

fn routes() -> Routes {
    let access = Access::Public;
    let routes = Routes::new().file("/produits/{id}/fichiers/photo", access, access, store);
    let routes = routes.file_form("/pages/produits/{id}/photo", access, store);
    routes.with_state(Arc::new(Memory::default()))
}

async fn call(
    router: &Router,
    method: &str,
    path: &str,
    media_type: &str,
    body: impl Into<Body>,
) -> Response {
    let request = Request::builder().method(method).uri(path);
    let request = request.header(header::CONTENT_TYPE, media_type);
    let request = request.body(body.into()).unwrap();
    router.clone().oneshot(request).await.unwrap()
}

fn text(response: &Response, name: header::HeaderName) -> &str {
    response.headers()[name].to_str().unwrap()
}

#[tokio::test]
async fn envoie_lit_et_retire_un_fichier() {
    let router = routes().into_router(Guard::default());
    let path = "/api/v1/produits/1/fichiers/photo";
    assert_eq!(call(&router, "GET", path, "", "").await.status(), 404);
    let send = format!("{path}?name=C%3A%5Cphotos%5C%C3%A9t%C3%A9.png");
    let sent = call(&router, "PUT", &send, UNKNOWN, PNG).await;
    assert_eq!(sent.status(), StatusCode::OK);
    let read = call(&router, "GET", path, "", "").await;
    assert_eq!(text(&read, header::CONTENT_TYPE), "image/png");
    assert_eq!(
        text(&read, header::CONTENT_DISPOSITION),
        "inline; filename=\"fichier\"; filename*=UTF-8''%C3%A9t%C3%A9.png"
    );
    assert_eq!(text(&read, header::CONTENT_SECURITY_POLICY), CONTENT_POLICY);
    let content = axum::body::to_bytes(read.into_body(), 100).await.unwrap();
    assert_eq!(content, PNG);

    let absent = "/api/v1/produits/2/fichiers/photo";
    assert_eq!(
        call(&router, "PUT", absent, UNKNOWN, PNG).await.status(),
        404
    );
    assert_eq!(call(&router, "PUT", path, UNKNOWN, "").await.status(), 422);
    assert_eq!(
        call(&router, "PUT", path, "image/png", PNG).await.status(),
        422
    );
    assert_eq!(call(&router, "DELETE", path, "", "").await.status(), 204);
    assert_eq!(call(&router, "DELETE", path, "", "").await.status(), 404);
}

#[tokio::test]
async fn recoit_le_formulaire_d_une_page() {
    let router = routes().into_router(Guard::default());
    let media_type = "multipart/form-data; boundary=limite";
    let form = |content: &str| {
        format!(
            "--limite\r\nContent-Disposition: form-data; name=\"photo\"; filename=\"page.png\"\r\nContent-Type: image/png\r\n\r\n{content}\r\n--limite--\r\n"
        )
    };
    let path = "/pages/produits/1/photo";
    let sent = call(&router, "POST", path, media_type, form("<script>")).await;
    assert_eq!(sent.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        text(&sent, header::LOCATION),
        "/pages/produits/1/photo?avis=modifie"
    );
    // Annoncé comme une image, ce fichier est seulement téléchargé.
    let read = call(&router, "GET", "/api/v1/produits/1/fichiers/photo", "", "").await;
    assert_eq!(text(&read, header::CONTENT_TYPE), UNKNOWN);
    assert!(text(&read, header::CONTENT_DISPOSITION).starts_with("attachment;"));

    let empty = call(&router, "POST", path, media_type, form("")).await;
    assert_eq!(empty.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let removal = format!("{path}/suppression");
    let removed = call(&router, "POST", &removal, "", "").await;
    assert_eq!(
        text(&removed, header::LOCATION),
        "/pages/produits/1/photo?avis=modifie"
    );
}

#[test]
fn decrit_le_fichier_dans_l_api() {
    let api = routes().document().to_openapi();
    let path = &api["paths"]["/produits/{id}/fichiers/photo"];
    let binary = serde_json::json!({ "type": "string", "format": "binary" });
    let sent = &path["put"]["requestBody"]["content"][UNKNOWN]["schema"];
    let read = &path["get"]["responses"]["200"]["content"][UNKNOWN]["schema"];
    assert_eq!((sent, read), (&binary, &binary));
    assert_eq!(path["put"]["parameters"][1]["name"], "name");
}

#[test]
fn reconnait_le_contenu_et_non_le_nom() {
    for (content, expected) in [
        (PNG, "image/png"),
        (b"\xff\xd8\xff\xe0", "image/jpeg"),
        (b"GIF89a...", "image/gif"),
        (b"RIFF\0\0\0\0WEBPVP8 ", "image/webp"),
        (b"%PDF-1.7", "application/pdf"),
        (b"<svg xmlns='http://www.w3.org/2000/svg'/>", UNKNOWN),
        (b"RIFF", UNKNOWN),
    ] {
        let file = File::new("a.png", content.to_vec()).unwrap();
        assert_eq!(file.info.media_type, expected);
    }
    for (name, expected) in [
        ("../../etc/passwd", "passwd"),
        ("a\r\nb.png", "ab.png"),
        (" ", "fichier"),
        ("dossier/", "fichier"),
    ] {
        assert_eq!(plain_name(name), expected);
    }
}
