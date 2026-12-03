use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use http::Extensions;
use reqwest::{Client, Request, Response, Url};
use reqwest_middleware::{Middleware, Next, Result as MiddlewareResult};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Результат генерации/запроса временного токена подписи
#[derive(Debug, Clone)]
pub struct SignedToken {
    /// Строка query-параметров (например, "sv=2023-01-03&se=...&sig=...")
    pub query_params: String,
    /// Время истечения срока действия токена
    pub expires_at: DateTime<Utc>,
}

/// Универсальный контракт провайдера временных SAS-токенов
#[async_trait]
pub trait SasTokenProvider: Send + Sync + 'static {
    /// Проверяет, нужно ли подписывать запрос к данному URL, и возвращает ключ кэша.
    /// Возвращает `None`, если запрос должен пройти без изменений.
    fn extract_cache_key(&self, url: &Url) -> Option<String>;

    /// Запрашивает или вычисляет свежий токен для указанного `cache_key`.
    async fn fetch_token(&self, client: &Client, cache_key: &str) -> Option<SignedToken>;
}

/// Универсальный HTTP middleware с потокобезопасным кэшем и double-checked locking
pub struct SasSigningMiddleware<P: SasTokenProvider> {
    provider: Arc<P>,
    auth_client: Client,
    cache: RwLock<HashMap<String, SignedToken>>,
    refresh_margin: Duration,
}

impl<P: SasTokenProvider> SasSigningMiddleware<P> {
    pub fn new(provider: P) -> Self {
        Self::with_margin(provider, Duration::minutes(5))
    }

    pub fn with_margin(provider: P, refresh_margin: Duration) -> Self {
        Self {
            provider: Arc::new(provider),
            auth_client: Client::new(),
            cache: RwLock::new(HashMap::new()),
            refresh_margin,
        }
    }

    pub async fn get_valid_token(&self, cache_key: &str) -> Option<String> {
        {
            let read_guard = self.cache.read().await;
            if let Some(cached) = read_guard.get(cache_key)
                && Utc::now() + self.refresh_margin < cached.expires_at
            {
                return Some(cached.query_params.clone());
            }
        }

        let mut write_guard = self.cache.write().await;
        if let Some(cached) = write_guard.get(cache_key)
            && Utc::now() + self.refresh_margin < cached.expires_at
        {
            return Some(cached.query_params.clone());
        }

        let fresh = self
            .provider
            .fetch_token(&self.auth_client, cache_key)
            .await?;
        let token_str = fresh.query_params.clone();
        write_guard.insert(cache_key.to_string(), fresh);

        Some(token_str)
    }
}

#[async_trait]
impl<P: SasTokenProvider> Middleware for SasSigningMiddleware<P> {
    async fn handle(
        &self,
        mut req: Request,
        extensions: &mut Extensions,
        next: Next<'_>,
    ) -> MiddlewareResult<Response> {
        let url = req.url().clone();

        if let Some(cache_key) = self.provider.extract_cache_key(&url)
            && let Some(token) = self.get_valid_token(&cache_key).await
        {
            let mut new_url = url;
            let updated_query = match new_url.query() {
                Some(q) if !q.is_empty() => format!("{q}&{token}"),
                _ => token,
            };
            new_url.set_query(Some(&updated_query));
            *req.url_mut() = new_url;
        }

        next.run(req, extensions).await
    }
}
