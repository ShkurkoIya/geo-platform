use async_trait::async_trait;
use http::Extensions;
use reqwest::header::{AUTHORIZATION, HeaderValue};
use reqwest::{Request, Response, Url};
use reqwest_middleware::{Middleware, Next, Result as MiddlewareResult};
use std::sync::Arc;

/// Strategy trait for cloud providers that require `Authorization: Bearer <token>` headers.
#[async_trait]
pub trait BearerTokenProvider: Send + Sync + 'static {
    /// Returns `true` if the target URL requires Bearer authentication.
    fn should_authenticate(&self, url: &Url) -> bool;

    /// Returns a valid Bearer token string (without the `"Bearer "` prefix) if available.
    async fn get_token(&self) -> Option<String>;
}

/// Universal HTTP middleware that attaches `Authorization: Bearer <token>` for matching hosts.
pub struct BearerAuthMiddleware<P: BearerTokenProvider> {
    provider: Arc<P>,
}

impl<P: BearerTokenProvider> BearerAuthMiddleware<P> {
    pub fn new(provider: P) -> Self {
        Self {
            provider: Arc::new(provider),
        }
    }
}

#[async_trait]
impl<P: BearerTokenProvider> Middleware for BearerAuthMiddleware<P> {
    async fn handle(
        &self,
        mut req: Request,
        extensions: &mut Extensions,
        next: Next<'_>,
    ) -> MiddlewareResult<Response> {
        if self.provider.should_authenticate(req.url())
            && let Some(token) = self.provider.get_token().await
            && let Ok(header_val) = HeaderValue::from_str(&format!("Bearer {token}"))
        {
            req.headers_mut().insert(AUTHORIZATION, header_val);
        }

        next.run(req, extensions).await
    }
}
