//! Authentication module.

mod api_key;
mod jwt;
mod oauth2;

pub use api_key::{ApiKeyValidator, Identity};
pub use jwt::{Audience, Claims, JwtConfig, JwtValidator};
pub use oauth2::{
    AuthorizationRequest, OAuth2Config, OAuth2Provider, Pkce, TokenIntrospection, TokenSet,
};
