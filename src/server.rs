//! Serves the web page, and passes its questions on to the model server, which a browser may not call directly.

use std::path::Path;

use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use reqwest::RequestBuilder;
use serde_json::Value;
use tower_http::compression::CompressionLayer;
use tower_http::services::ServeDir;

/// Where the questions go.
#[derive(Clone)]
pub struct Model {
    pub client: reqwest::Client,
    /// Up to and including `/v1`.
    pub url: Option<String>,
    pub key: Option<String>,
}

pub fn router(model: Model, web: &Path) -> Router {
    Router::new()
        .route("/v1/models", get(models))
        // `Json` refuses anything that another website could send without asking first.
        .route("/v1/chat/completions", post(ask))
        .with_state(model)
        .fallback_service(ServeDir::new(web))
        .layer(CompressionLayer::new())
}

async fn models(State(model): State<Model>) -> Response {
    pass(&model, "models", |client, url| client.get(url)).await
}

async fn ask(State(model): State<Model>, Json(question): Json<Value>) -> Response {
    pass(&model, "chat/completions", |client, url| client.post(url).json(&question)).await
}

async fn pass(
    model: &Model,
    path: &str,
    request: impl Fn(&reqwest::Client, String) -> RequestBuilder,
) -> Response {
    let Some(url) = &model.url else {
        return (StatusCode::NOT_FOUND, "start the program with --model-url to connect a model")
            .into_response();
    };
    let mut request = request(&model.client, format!("{}/{path}", url.trim_end_matches('/')));
    if let Some(key) = &model.key {
        request = request.bearer_auth(key);
    }
    let answer = async {
        let answer = request.send().await?;
        let status = answer.status();
        Ok::<_, reqwest::Error>((status, answer.bytes().await?))
    };
    match answer.await {
        Ok((status, body)) => (status, [(header::CONTENT_TYPE, "application/json")], body).into_response(),
        Err(error) => (StatusCode::BAD_GATEWAY, error.without_url().to_string()).into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    async fn serve(router: Router) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, router).await });
        format!("http://{address}")
    }

    #[tokio::test]
    async fn questions_are_passed_on() {
        let model = Router::new().route(
            "/v1/chat/completions",
            post(|Json(body): Json<Value>| async move { Json(json!({ "got": body })) }),
        );
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = Some(format!("{}/v1/", serve(model).await));
        let page = serve(router(Model { client: client.clone(), url, key: None }, Path::new("."))).await;
        let ask = |body: RequestBuilder| async move { body.send().await.unwrap() };

        let path = format!("{page}/v1/chat/completions");
        let answer: Value =
            ask(client.post(&path).json(&json!({ "model": "m" }))).await.json().await.unwrap();
        assert_eq!(answer["got"]["model"], "m");
        // A form of another website can't start the model.
        assert_eq!(ask(client.post(&path).body("{}")).await.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
}
